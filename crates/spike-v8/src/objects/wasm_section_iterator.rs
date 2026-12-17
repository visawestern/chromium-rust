//! `wasm::WasmSectionIterator` (`module-decoder-impl.h`) эталона R0:
//! итератор по секциям модуля, автоматически пропускающий unknown-секции.
//!
//! Вход: байты модуля.
//! Выход: заголовки известных секций по порядку или ошибка заголовка.
//! Зависимости: [`super::wasm_section_header`],
//! [`super::wasm_constants`].
//! Побочные эффекты: позиция итератора продвигается.
//! В эталоне декодер потребляет payload секции перед следующей; здесь
//! payload возвращается срезом через заголовок, поэтому позиция сразу
//! переходит на конец секции.
//! Безопасности: unsafe нет.


use super::wasm_constants::K_UNKNOWN_SECTION_CODE;
use super::wasm_section_header::{read_section_header_of, SectionHeader, SectionHeaderError};

/// Итератор секций модуля.
#[derive(Debug, Clone, Copy)]
pub struct WasmSectionIterator<'a> {
    bytes: &'a [u8],
    position: usize,
}

impl<'a> WasmSectionIterator<'a> {
    /// Итератор над байтами модуля.
    pub const fn new(bytes: &'a [u8]) -> Self {
        Self { bytes, position: 0 }
    }

    /// Есть ли ещё байты после текущей позиции.
    pub const fn more(&self) -> bool {
        self.position < self.bytes.len()
    }

    /// Следующая известная секция: unknown-секции пропускаются целиком,
    /// None в конце модуля.
    pub fn next_section(&mut self) -> Result<Option<SectionHeader>, SectionHeaderError> {
        while self.position < self.bytes.len() {
            let header = read_section_header_of(self.bytes, self.position)?;
            self.position = header.section_end;
            if header.section_code != K_UNKNOWN_SECTION_CODE {
                return Ok(Some(header));
            }
        }
        Ok(None)
    }
}

#[cfg(test)]
mod tests {
    use super::super::wasm_constants::{K_CODE_SECTION_CODE, K_TYPE_SECTION_CODE};
    use super::super::wasm_section_header::SectionHeaderError;
    use super::super::wasm_section_iterator::*;

    /// Модуль: type-секция (payload 2), custom "xyz", code-секция (payload 0).
    fn module() -> Vec<u8> {
        let mut bytes = vec![0x01, 0x02, 0xAA, 0xBB];
        bytes.extend_from_slice(&[0x00, 0x04, 0x03, b'x', b'y', b'z']);
        bytes.extend_from_slice(&[0x0A, 0x00]);
        bytes
    }

    /// Итератор отдаёт известные секции и пропускает unknown.
    #[test]
    fn iterates_known_sections() {
        let bytes = module();
        let mut iter = WasmSectionIterator::new(&bytes);
        assert!(iter.more());
        let first = iter.next_section().expect("ок").expect("секция");
        assert_eq!(first.section_code, K_TYPE_SECTION_CODE);
        assert_eq!(first.payload_start, 2);
        assert_eq!(first.section_end, 4);
        // Вторая известная секция после пропущенной custom.
        let second = iter.next_section().expect("ок").expect("секция");
        assert_eq!(second.section_code, K_CODE_SECTION_CODE);
        assert_eq!(second.payload_start, 12);
        assert_eq!(iter.next_section(), Ok(None));
        assert!(!iter.more());
    }

    /// Пустой модуль не даёт секций.
    #[test]
    fn empty_module() {
        let mut iter = WasmSectionIterator::new(&[]);
        assert!(!iter.more());
        assert_eq!(iter.next_section(), Ok(None));
    }

    /// Секция за концом модуля даёт ошибку заголовка.
    #[test]
    fn section_past_end_is_error() {
        let bytes = [0x01, 0x05, 0x00];
        let mut iter = WasmSectionIterator::new(&bytes);
        assert_eq!(
            iter.next_section(),
            Err(SectionHeaderError::SectionExtendsPastEnd {
                code: 1,
                length: 5,
                remaining: 1
            })
        );
    }
}
