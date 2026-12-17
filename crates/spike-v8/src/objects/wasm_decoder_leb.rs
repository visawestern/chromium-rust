//! Ядро `wasm::Decoder::read_leb` (`src/wasm/decoder.h`) эталона R0:
//! LEB128 с валидацией для u32/i32/u64/i64.
//!
//! Вход: байты источника.
//! Выход: значение и число прочитанных байт или ошибка (конец данных,
//! переполнение длины, лишние биты последнего байта).
//! Зависимости: нет.
//! Побочные эффекты: нет.
//! Ошибки эталона (ValidationTag) моделируются Result вместо изолята;
//! трассировка и чтение с продвижением pc_ остаются вызывающему слою.
//! Безопасности: unsafe нет.


/// Ошибка LEB-декодирования.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum LebError {
    /// Данные кончились до завершения последовательности.
    ReachedEnd,
    /// Последовательность длиннее максимума для типа.
    LengthOverflow,
    /// Ненулевые лишние биты последнего байта.
    ExtraBits,
}

/// Результат LEB-декодирования: значение и число байт.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct LebResult<T> {
    /// Декодированное значение.
    pub value: T,
    /// Число прочитанных байт.
    pub length: u32,
}

/// Целочисленный тип LEB-декодера (IntType эталона).
pub trait LebInt: Copy {
    /// Разрядность типа.
    const SIZE_IN_BITS: u32;
    /// Знаковый ли тип.
    const IS_SIGNED: bool;

    /// Ноль.
    fn zero() -> Self;

    /// Побитное ИЛИ со сдвинутой цифрой
    /// (`|= Unsigned(IntType(b) & 0x7f) << shift`).
    fn or_shift(self, b: u8, shift: u32) -> Self;

    /// Расширение знака сдвигом влево-вправо.
    fn sign_extend(self, shift: u32) -> Self;
}

impl LebInt for u32 {
    /// Разрядность u32.
    const SIZE_IN_BITS: u32 = 32;
    /// u32 беззнаковый.
    const IS_SIGNED: bool = false;

    /// Ноль.
    fn zero() -> Self {
        0
    }

    /// Побитное ИЛИ цифры.
    fn or_shift(self, b: u8, shift: u32) -> Self {
        self | (u32::from(b & 0x7f) << shift)
    }

    /// Беззнаковому расширение знака не нужно.
    fn sign_extend(self, _shift: u32) -> Self {
        self
    }
}

impl LebInt for i32 {
    /// Разрядность i32.
    const SIZE_IN_BITS: u32 = 32;
    /// i32 знаковый.
    const IS_SIGNED: bool = true;

    /// Ноль.
    fn zero() -> Self {
        0
    }

    /// Побитное ИЛИ цифры через беззнаковое представление.
    fn or_shift(self, b: u8, shift: u32) -> Self {
        ((self as u32) | (u32::from(b & 0x7f) << shift)) as i32
    }

    /// Арифметическое расширение знака.
    fn sign_extend(self, shift: u32) -> Self {
        (self << shift) >> shift
    }
}

impl LebInt for u64 {
    /// Разрядность u64.
    const SIZE_IN_BITS: u32 = 64;
    /// u64 беззнаковый.
    const IS_SIGNED: bool = false;

    /// Ноль.
    fn zero() -> Self {
        0
    }

    /// Побитное ИЛИ цифры.
    fn or_shift(self, b: u8, shift: u32) -> Self {
        self | (u64::from(b & 0x7f) << shift)
    }

    /// Беззнаковому расширение знака не нужно.
    fn sign_extend(self, _shift: u32) -> Self {
        self
    }
}

impl LebInt for i64 {
    /// Разрядность i64.
    const SIZE_IN_BITS: u32 = 64;
    /// i64 знаковый.
    const IS_SIGNED: bool = true;

    /// Ноль.
    fn zero() -> Self {
        0
    }

    /// Побитное ИЛИ цифры через беззнаковое представление.
    fn or_shift(self, b: u8, shift: u32) -> Self {
        ((self as u64) | (u64::from(b & 0x7f) << shift)) as i64
    }

    /// Арифметическое расширение знака.
    fn sign_extend(self, shift: u32) -> Self {
        (self << shift) >> shift
    }
}

/// 33-битное знаковое значение LEB (IntType i64 с size_in_bits = 33).
#[derive(Clone, Copy)]
struct Int33(i64);

impl LebInt for Int33 {
    /// Разрядность 33.
    const SIZE_IN_BITS: u32 = 33;
    /// Тип знаковый.
    const IS_SIGNED: bool = true;

    /// Ноль.
    fn zero() -> Self {
        Self(0)
    }

    /// Побитное ИЛИ цифры.
    fn or_shift(self, b: u8, shift: u32) -> Self {
        Self((self.0 as u64 | (u64::from(b & 0x7f) << shift)) as i64)
    }

    /// Расширение знака из 33-битного поля после сдвига.
    fn sign_extend(self, left_shift: u32) -> Self {
        let shifted = ((self.0 as u64) << left_shift) as i64;
        // Знак 33-битного значения живёт в бите 32.
        let sign_extended = (shifted << 31) >> 31;
        Self(sign_extended >> left_shift)
    }
}

/// Общее ядро read_leb эталона: по байту на разряд, проверка длины,
/// лишних битов последнего байта и расширение знака.
fn read_leb_of<T: LebInt>(bytes: &[u8]) -> Result<LebResult<T>, LebError> {
    let max_length = T::SIZE_IN_BITS.div_ceil(7);
    let mut intermediate = T::zero();
    let mut byte_index = 0u32;
    loop {
        let shift = byte_index * 7;
        let is_last_byte = byte_index == max_length - 1;
        let at_end = byte_index as usize >= bytes.len();
        let mut b = 0u8;
        if !at_end {
            b = bytes[byte_index as usize];
            intermediate = intermediate.or_shift(b, shift);
        }
        if !is_last_byte && (b & 0x80) != 0 {
            byte_index += 1;
            continue;
        }
        if at_end || (b & 0x80) != 0 {
            return Err(if at_end {
                LebError::ReachedEnd
            } else {
                LebError::LengthOverflow
            });
        }
        if is_last_byte {
            // Дополнительные биты последнего байта: для беззнаковых обязаны
            // быть нулём; для знаковых либо нулём, либо всеми единицами.
            let extra_bits = T::SIZE_IN_BITS - (max_length - 1) * 7;
            let sign_ext_bits = extra_bits - if T::IS_SIGNED { 1 } else { 0 };
            let checked_bits = b & (0xFFu8 << sign_ext_bits);
            let sign_extended_extra_bits = 0x7f & (0xFFu8 << sign_ext_bits);
            let valid_extra_bits = checked_bits == 0
                || (T::IS_SIGNED && checked_bits == sign_extended_extra_bits);
            if !valid_extra_bits {
                return Err(LebError::ExtraBits);
            }
        }
        let sign_ext_shift = if T::IS_SIGNED {
            T::SIZE_IN_BITS.saturating_sub(shift + 7)
        } else {
            0
        };
        intermediate = intermediate.sign_extend(sign_ext_shift);
        return Ok(LebResult {
            value: intermediate,
            length: byte_index + 1,
        });
    }
}

/// Читает беззнаковый LEB32.
pub fn read_leb_u32(bytes: &[u8]) -> Result<LebResult<u32>, LebError> {
    read_leb_of(bytes)
}

/// Читает знаковый LEB32.
pub fn read_leb_i32(bytes: &[u8]) -> Result<LebResult<i32>, LebError> {
    read_leb_of(bytes)
}

/// Читает знаковый LEB33 (heap type эталона).
pub fn read_leb_i33(bytes: &[u8]) -> Result<LebResult<i64>, LebError> {
    let result = read_leb_of::<Int33>(bytes)?;
    Ok(LebResult {
        value: result.value.0,
        length: result.length,
    })
}

/// Читает беззнаковый LEB64.
pub fn read_leb_u64(bytes: &[u8]) -> Result<LebResult<u64>, LebError> {
    read_leb_of(bytes)
}

/// Читает знаковый LEB64.
pub fn read_leb_i64(bytes: &[u8]) -> Result<LebResult<i64>, LebError> {
    read_leb_of(bytes)
}

#[cfg(test)]
mod tests {
    use super::super::wasm_decoder_leb::*;
    use super::super::wasm_leb_helper::{write_i32v, write_i64v, write_u32v, write_u64v};

    /// Проверяет беззнаковый LEB32: значения, обрезание, переполнение и
    /// лишние биты последнего байта.
    #[test]
    fn reads_u32() {
        assert_eq!(read_leb_u32(&[0x00]), Ok(LebResult { value: 0, length: 1 }));
        assert_eq!(
            read_leb_u32(&[0x7F]),
            Ok(LebResult {
                value: 127,
                length: 1
            })
        );
        assert_eq!(
            read_leb_u32(&[0x80, 0x01]),
            Ok(LebResult {
                value: 128,
                length: 2
            })
        );
        assert_eq!(
            read_leb_u32(&[0xE5, 0x8E, 0x26]),
            Ok(LebResult {
                value: 624485,
                length: 3
            })
        );
        assert_eq!(
            read_leb_u32(&[0xFF, 0xFF, 0xFF, 0xFF, 0x0F]),
            Ok(LebResult {
                value: u32::MAX,
                length: 5
            })
        );
        assert_eq!(read_leb_u32(&[0x80]), Err(LebError::ReachedEnd));
        assert_eq!(
            read_leb_u32(&[0x80, 0x80, 0x80, 0x80, 0x80]),
            Err(LebError::LengthOverflow)
        );
        assert_eq!(
            read_leb_u32(&[0xFF, 0xFF, 0xFF, 0xFF, 0x1F]),
            Err(LebError::ExtraBits)
        );
    }

    /// Проверяет знаковый LEB32: расширение знака и проверку лишних битов.
    #[test]
    fn reads_i32() {
        assert_eq!(read_leb_i32(&[0x00]), Ok(LebResult { value: 0, length: 1 }));
        assert_eq!(read_leb_i32(&[0x7F]), Ok(LebResult { value: -1, length: 1 }));
        assert_eq!(read_leb_i32(&[0x40]), Ok(LebResult { value: -64, length: 1 }),);
        assert_eq!(
            read_leb_i32(&[0xBF, 0x7F]),
            Ok(LebResult {
                value: -65,
                length: 2
            })
        );
        assert_eq!(
            read_leb_i32(&[0xE5, 0x8E, 0x26]),
            Ok(LebResult {
                value: 624485,
                length: 3
            })
        );
        assert_eq!(
            read_leb_i32(&[0xFF, 0xFF, 0xFF, 0xFF, 0x07]),
            Ok(LebResult {
                value: i32::MAX,
                length: 5
            })
        );
        assert_eq!(
            read_leb_i32(&[0xFF, 0xFF, 0xFF, 0xFF, 0x0F]),
            Err(LebError::ExtraBits)
        );
    }

    /// Проверяет LEB64: крайние значения обеих знаковостей.
    #[test]
    fn reads_64() {
        let max_u64 = [0xFF, 0xFF, 0xFF, 0xFF, 0xFF, 0xFF, 0xFF, 0xFF, 0xFF, 0x01];
        assert_eq!(
            read_leb_u64(&max_u64),
            Ok(LebResult {
                value: u64::MAX,
                length: 10
            })
        );
        let min_i64 = [0x80, 0x80, 0x80, 0x80, 0x80, 0x80, 0x80, 0x80, 0x80, 0x7F];
        assert_eq!(
            read_leb_i64(&min_i64),
            Ok(LebResult {
                value: i64::MIN,
                length: 10
            })
        );
        assert_eq!(read_leb_i64(&[0x7F]), Ok(LebResult { value: -1, length: 1 }));
    }

    /// Проверяет знаковый LEB33: границы 33-битного диапазона.
    #[test]
    fn reads_i33() {
        assert_eq!(read_leb_i33(&[0x00]), Ok(LebResult { value: 0, length: 1 }));
        assert_eq!(read_leb_i33(&[0x7F]), Ok(LebResult { value: -1, length: 1 }));
        assert_eq!(read_leb_i33(&[0x40]), Ok(LebResult { value: -64, length: 1 }));
        assert_eq!(
            read_leb_i33(&[0xBF, 0x7F]),
            Ok(LebResult {
                value: -65,
                length: 2
            })
        );
        assert_eq!(
            read_leb_i33(&[0xFF, 0xFF, 0xFF, 0xFF, 0x0F]),
            Ok(LebResult {
                value: (1i64 << 32) - 1,
                length: 5
            })
        );
        assert_eq!(
            read_leb_i33(&[0x80, 0x80, 0x80, 0x80, 0x70]),
            Ok(LebResult {
                value: -(1i64 << 32),
                length: 5
            })
        );
        assert_eq!(read_leb_i33(&[0x80]), Err(LebError::ReachedEnd));
        assert_eq!(
            read_leb_i33(&[0x80, 0x80, 0x80, 0x80, 0x80]),
            Err(LebError::LengthOverflow)
        );
    }

    /// Проверяет круговой обход с записывающим LEBHelper раунда 317.
    #[test]
    fn roundtrip_with_writer() {
        for value in [0u32, 1, 127, 128, 624485, u32::MAX] {
            let mut bytes = Vec::new();
            write_u32v(&mut bytes, value);
            assert_eq!(read_leb_u32(&bytes), Ok(LebResult { value, length: bytes.len() as u32 }));
        }
        for value in [0i32, 63, 64, -1, -65, i32::MAX, i32::MIN] {
            let mut bytes = Vec::new();
            write_i32v(&mut bytes, value);
            assert_eq!(read_leb_i32(&bytes), Ok(LebResult { value, length: bytes.len() as u32 }));
        }
        for value in [0u64, u64::MAX] {
            let mut bytes = Vec::new();
            write_u64v(&mut bytes, value);
            assert_eq!(read_leb_u64(&bytes), Ok(LebResult { value, length: bytes.len() as u32 }));
        }
        for value in [0i64, i64::MIN, i64::MAX] {
            let mut bytes = Vec::new();
            write_i64v(&mut bytes, value);
            assert_eq!(read_leb_i64(&bytes), Ok(LebResult { value, length: bytes.len() as u32 }));
        }
    }
}
