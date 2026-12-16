//! Примитивы `wasm::Decoder` и `DecodeModuleHeader` (`decoder.h`,
//! `module-decoder-impl.h`) эталона R0.
//!
//! Вход: байты модуля.
//! Выход: little-endian значения с продвижением позиции или ошибка;
//! проверка магии и версии заголовка.
//! Зависимости: [`super::wasm_constants`].
//! Побочные эффекты: продвигает позицию декодера (после ошибки — на конец).
//! Трассировка эталона не моделируется; ошибки ValidationTag сведены к
//! Result.
//! Безопасности: unsafe нет.


use super::wasm_constants::{K_WASM_MAGIC, K_WASM_VERSION};
use super::wasm_decoder_leb::{read_leb_u32, LebError};

/// Ошибка чтения примитива.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum DecodeError {
    /// Данных меньше, чем нужно типу.
    ReachedEnd,
}

/// Ошибка заголовка модуля.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ModuleHeaderError {
    /// Заголовок обрезан.
    ReachedEnd,
    /// Неверная магия (найденное значение).
    InvalidMagic {
        /// Прочитанное слово.
        found: u32,
    },
    /// Неверная версия (найденное значение).
    InvalidVersion {
        /// Прочитанное слово.
        found: u32,
    },
}

/// Ошибка чтения префиксной операции.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PrefixedOpcodeError {
    /// Ошибка LEB-индекса.
    Leb(LebError),
    /// Индекс больше 0xfff.
    InvalidIndex {
        /// Прочитанный индекс.
        index: u32,
    },
}

/// read_prefixed_opcode эталона: префиксный байт и LEB-индекс; возвращает
/// (WasmOpcode, длину с префиксом). При недопустимом индексе эталон
/// возвращает unreachable с нулевой длиной, здесь — ошибку.
pub fn read_prefixed_opcode_of(
    bytes: &[u8],
    position: usize,
) -> Result<(u32, u32), PrefixedOpcodeError> {
    let prefix = bytes[position];
    let result = read_leb_u32(&bytes[position + 1..]).map_err(PrefixedOpcodeError::Leb)?;
    let index = result.value;
    let length = result.length + 1;
    if index > 0xfff {
        return Err(PrefixedOpcodeError::InvalidIndex { index });
    }
    if index > 0xff {
        Ok(((u32::from(prefix) << 12) | index, length))
    } else {
        Ok(((u32::from(prefix) << 8) | index, length))
    }
}

/// Минимальная модель Decoder: байты модуля и позиция.
#[derive(Debug, Clone, Copy)]
pub struct ByteDecoder<'a> {
    bytes: &'a [u8],
    position: usize,
}

impl<'a> ByteDecoder<'a> {
    /// Декодер над байтами модуля.
    pub const fn new(bytes: &'a [u8]) -> Self {
        Self { bytes, position: 0 }
    }

    /// Текущая позиция.
    pub const fn position(&self) -> usize {
        self.position
    }

    /// read_little_endian эталона для u8.
    fn read_u8(&self) -> Result<u8, DecodeError> {
        assert!(
            self.position <= self.bytes.len(),
            "Decoder: pc в пределах"
        );
        if self.position >= self.bytes.len() {
            return Err(DecodeError::ReachedEnd);
        }
        Ok(self.bytes[self.position])
    }

    /// read_little_endian эталона для u32.
    fn read_u32(&self) -> Result<u32, DecodeError> {
        assert!(
            self.position <= self.bytes.len(),
            "Decoder: pc в пределах"
        );
        if self.bytes.len() - self.position < 4 {
            return Err(DecodeError::ReachedEnd);
        }
        let mut array = [0u8; 4];
        array.copy_from_slice(&self.bytes[self.position..self.position + 4]);
        Ok(u32::from_le_bytes(array))
    }

    /// read_little_endian эталона для u64.
    fn read_u64(&self) -> Result<u64, DecodeError> {
        assert!(
            self.position <= self.bytes.len(),
            "Decoder: pc в пределах"
        );
        if self.bytes.len() - self.position < 8 {
            return Err(DecodeError::ReachedEnd);
        }
        let mut array = [0u8; 8];
        array.copy_from_slice(&self.bytes[self.position..self.position + 8]);
        Ok(u64::from_le_bytes(array))
    }

    /// consume_u8 эталона: чтение с продвижением; при ошибке позиция на
    /// конце.
    pub fn consume_u8(&mut self) -> Result<u8, DecodeError> {
        match self.read_u8() {
            Ok(value) => {
                self.position += 1;
                Ok(value)
            }
            Err(error) => {
                self.position = self.bytes.len();
                Err(error)
            }
        }
    }

    /// consume_u32 эталона: чтение с продвижением; при ошибке позиция на
    /// конце.
    pub fn consume_u32(&mut self) -> Result<u32, DecodeError> {
        match self.read_u32() {
            Ok(value) => {
                self.position += 4;
                Ok(value)
            }
            Err(error) => {
                self.position = self.bytes.len();
                Err(error)
            }
        }
    }

    /// consume_u64 эталона: чтение с продвижением; при ошибке позиция на
    /// конце.
    pub fn consume_u64(&mut self) -> Result<u64, DecodeError> {
        match self.read_u64() {
            Ok(value) => {
                self.position += 8;
                Ok(value)
            }
            Err(error) => {
                self.position = self.bytes.len();
                Err(error)
            }
        }
    }

    /// DecodeModuleHeader эталона: магия и версия; первая ошибка
    /// побеждает (в эталоне последующие errorf игнорируются после failed).
    pub fn decode_module_header(&mut self) -> Result<(), ModuleHeaderError> {
        let magic_word = self
            .consume_u32()
            .map_err(|_| ModuleHeaderError::ReachedEnd)?;
        if magic_word != K_WASM_MAGIC {
            return Err(ModuleHeaderError::InvalidMagic { found: magic_word });
        }
        let magic_version = self
            .consume_u32()
            .map_err(|_| ModuleHeaderError::ReachedEnd)?;
        if magic_version != K_WASM_VERSION {
            return Err(ModuleHeaderError::InvalidVersion {
                found: magic_version,
            });
        }
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::super::wasm_constants::{K_WASM_MAGIC, K_WASM_VERSION};
    use super::super::wasm_decoder_leb::LebError;
    use super::super::wasm_decoder::*;

    /// Проверяет little-endian чтения и переход через конец данных.
    #[test]
    fn reads_little_endian() {
        let bytes = [0x01, 0x02, 0x03, 0x04, 0x05, 0x06, 0x07, 0x08, 0x09];
        let mut decoder = ByteDecoder::new(&bytes);
        assert_eq!(decoder.consume_u8(), Ok(0x01));
        assert_eq!(decoder.consume_u32(), Ok(0x05040302));
        assert_eq!(decoder.consume_u32(), Ok(0x09080706));
        assert_eq!(decoder.consume_u8(), Err(DecodeError::ReachedEnd));
        // После ошибки позиция на конце.
        assert_eq!(decoder.position(), bytes.len());
        let mut decoder = ByteDecoder::new(&bytes);
        assert_eq!(decoder.consume_u64(), Ok(0x0807060504030201));
        assert_eq!(decoder.consume_u8(), Ok(0x09));
        assert_eq!(decoder.consume_u8(), Err(DecodeError::ReachedEnd));
    }

    /// Проверяет чтение префиксной операции: короткий и длинный индекс,
    /// префикс со смещением, недопустимый индекс и обрезанный LEB.
    #[test]
    fn reads_prefixed_opcode() {
        // Короткий индекс: (0xfd << 8) | 0x0b.
        assert_eq!(
            read_prefixed_opcode_of(&[0xfd, 0x0b], 0),
            Ok((0xfd0b, 2))
        );
        // Длинный индекс 0x105: (0xfd << 12) | 0x105.
        assert_eq!(
            read_prefixed_opcode_of(&[0xfd, 0x85, 0x02], 0),
            Ok((0xfd105, 3))
        );
        // Позиция не с начала.
        assert_eq!(
            read_prefixed_opcode_of(&[0xAA, 0xfd, 0x0b], 1),
            Ok((0xfd0b, 2))
        );
        // Индекс сверх 0xfff недопустим.
        assert_eq!(
            read_prefixed_opcode_of(&[0xfd, 0x80, 0x20], 0),
            Err(PrefixedOpcodeError::InvalidIndex { index: 0x1000 })
        );
        // Обрезанный LEB индекса.
        assert_eq!(
            read_prefixed_opcode_of(&[0xfd, 0x80], 0),
            Err(PrefixedOpcodeError::Leb(LebError::ReachedEnd))
        );
    }

    /// Проверяет декодирование заголовка модуля: магия, версия, позиция.
    #[test]
    fn decodes_header() {
        assert_eq!(K_WASM_MAGIC, 0x6d736100);
        assert_eq!(K_WASM_VERSION, 0x01);
        let bytes = [0x00, 0x61, 0x73, 0x6d, 0x01, 0x00, 0x00, 0x00, 0xAA];
        let mut decoder = ByteDecoder::new(&bytes);
        assert_eq!(decoder.decode_module_header(), Ok(()));
        assert_eq!(decoder.position(), 8);
        assert_eq!(decoder.consume_u8(), Ok(0xAA));
    }

    /// Проверяет ошибки заголовка: неверная магия, версия и обрезание.
    #[test]
    fn header_errors() {
        let bad_magic = [0x01, 0x61, 0x73, 0x6d, 0x01, 0x00, 0x00, 0x00];
        let mut decoder = ByteDecoder::new(&bad_magic);
        assert_eq!(
            decoder.decode_module_header(),
            Err(ModuleHeaderError::InvalidMagic {
                found: 0x6d736101
            })
        );
        let bad_version = [0x00, 0x61, 0x73, 0x6d, 0x02, 0x00, 0x00, 0x00];
        let mut decoder = ByteDecoder::new(&bad_version);
        assert_eq!(
            decoder.decode_module_header(),
            Err(ModuleHeaderError::InvalidVersion { found: 2 })
        );
        let truncated = [0x00, 0x61, 0x73, 0x6d, 0x01];
        let mut decoder = ByteDecoder::new(&truncated);
        assert_eq!(
            decoder.decode_module_header(),
            Err(ModuleHeaderError::ReachedEnd)
        );
    }
}
