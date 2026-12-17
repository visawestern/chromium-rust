//! Чтение заголовка секции модуля wasm и идентификация custom-секций
//! (`module-decoder-impl.h`, `module-decoder.h`) эталона R0.
//!
//! Вход: байты модуля и позиция; payload custom-секции.
//! Выход: границы секции и её код либо ошибка; имя UTF-8.
//! Зависимости: [`super::wasm_constants`], [`super::wasm_decoder_leb`],
//! [`crate::base::unicode`].
//! Побочные эффекты: нет (чистые функции над срезом).
//! В эталоне ошибки пишутся в состояние декодера; здесь Result.
//! Безопасности: unsafe нет.


use super::wasm_constants::{
    K_BRANCH_HINTS_SECTION_CODE, K_BRANCH_HINTS_STRING, K_BUILD_ID_SECTION_CODE,
    K_BUILD_ID_STRING, K_CALL_TARGETS_SECTION_CODE, K_CALL_TARGETS_STRING,
    K_COMPILATION_PRIORITY_SECTION_CODE, K_COMPILATION_PRIORITY_STRING, K_DEBUG_INFO_SECTION_CODE,
    K_DEBUG_INFO_STRING, K_EXTERNAL_DEBUG_INFO_SECTION_CODE, K_EXTERNAL_DEBUG_INFO_STRING,
    K_INST_FREQUENCIES_SECTION_CODE, K_INST_TRACE_SECTION_CODE, K_INST_TRACE_STRING,
    K_INSTRUCTION_FREQUENCIES_STRING, K_LAST_KNOWN_MODULE_SECTION, K_NAME_SECTION_CODE,
    K_NAME_STRING, K_SOURCE_MAPPING_URL_SECTION_CODE, K_SOURCE_MAPPING_URL_STRING,
    K_UNKNOWN_SECTION_CODE,
};
use super::wasm_decoder_leb::{read_leb_u32, LebError};
use crate::base::unicode::is_valid_utf8_of;

/// Ошибка чтения UTF-8-имени секции.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SectionNameError {
    /// Ошибка LEB-длины.
    Leb(LebError),
    /// Байтов имени меньше объявленной длины.
    OutOfBounds {
        /// Объявленная длина.
        length: u32,
        /// Доступно байтов.
        remaining: usize,
    },
    /// Имя не является корректным UTF-8.
    InvalidUtf8,
}

/// Допустимый ли код секции (IsValidSectionCode): не больше последней
/// известной секции модуля.
pub const fn is_valid_section_code_of(byte: u8) -> bool {
    (byte as i16) <= K_LAST_KNOWN_MODULE_SECTION as i16
}

/// Читает UTF-8-строку из `payload` с позиции: LEB-длина, байты,
/// проверка UTF-8. Возвращает срез имени и позицию после него.
pub fn consume_utf8_string_of(
    payload: &[u8],
    position: usize,
) -> Result<(&[u8], usize), SectionNameError> {
    let result =
        read_leb_u32(&payload[position..]).map_err(SectionNameError::Leb)?;
    let start = position + result.length as usize;
    let length = result.value as usize;
    if payload.len() - start < length {
        return Err(SectionNameError::OutOfBounds {
            length: result.value,
            remaining: payload.len() - start,
        });
    }
    let name = &payload[start..start + length];
    if !is_valid_utf8_of(name) {
        return Err(SectionNameError::InvalidUtf8);
    }
    Ok((name, start + length))
}

/// Имя custom-секции → код (kSpecialSections эталона) или unknown.
pub fn identify_section_name_of(name: &[u8]) -> i8 {
    let mut special: [(&&str, i8); 10] = [
        (&K_NAME_STRING, K_NAME_SECTION_CODE),
        (&K_SOURCE_MAPPING_URL_STRING, K_SOURCE_MAPPING_URL_SECTION_CODE),
        (&K_INST_TRACE_STRING, K_INST_TRACE_SECTION_CODE),
        (&K_BRANCH_HINTS_STRING, K_BRANCH_HINTS_SECTION_CODE),
        (&K_COMPILATION_PRIORITY_STRING, K_COMPILATION_PRIORITY_SECTION_CODE),
        (&K_INSTRUCTION_FREQUENCIES_STRING, K_INST_FREQUENCIES_SECTION_CODE),
        (&K_CALL_TARGETS_STRING, K_CALL_TARGETS_SECTION_CODE),
        (&K_DEBUG_INFO_STRING, K_DEBUG_INFO_SECTION_CODE),
        (&K_EXTERNAL_DEBUG_INFO_STRING, K_EXTERNAL_DEBUG_INFO_SECTION_CODE),
        (&K_BUILD_ID_STRING, K_BUILD_ID_SECTION_CODE),
    ];
    for (string, code) in special.iter_mut() {
        if name == string.as_bytes() {
            return *code;
        }
    }
    K_UNKNOWN_SECTION_CODE
}

/// IdentifyUnknownSectionInternal: читает имя custom-секции и
/// идентифицирует её. При ошибке возвращает unknown и нулевую позицию
/// (в эталоне декодер уже в состоянии ошибки).
pub fn identify_unknown_section_of(payload: &[u8]) -> (i8, usize) {
    match consume_utf8_string_of(payload, 0) {
        Err(_) => (K_UNKNOWN_SECTION_CODE, 0),
        Ok((name, position)) => (identify_section_name_of(name), position),
    }
}

/// Заголовок секции: границы и код.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct SectionHeader {
    /// Начало заголовка секции.
    pub section_start: usize,
    /// Код секции (после идентификации custom).
    pub section_code: i8,
    /// Объявленная длина payload.
    pub section_length: u32,
    /// Начало payload (для custom — после имени).
    pub payload_start: usize,
    /// Конец секции.
    pub section_end: usize,
}

/// Ошибка чтения заголовка секции.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SectionHeaderError {
    /// Секций больше нет.
    ReachedEnd,
    /// Ошибка LEB-длины.
    Leb(LebError),
    /// Секция выходит за конец модуля.
    SectionExtendsPastEnd {
        /// Код секции.
        code: u8,
        /// Объявленная длина.
        length: u32,
        /// Доступно байтов.
        remaining: u32,
    },
    /// Недопустимый код секции.
    UnknownSectionCode {
        /// Код.
        code: u8,
    },
}

/// Читает заголовок секции с позиции: код (u8), LEB-длина, границы;
/// custom-секция идентифицируется по имени, payload начинается после него.
pub fn read_section_header_of(
    bytes: &[u8],
    position: usize,
) -> Result<SectionHeader, SectionHeaderError> {
    if position >= bytes.len() {
        return Err(SectionHeaderError::ReachedEnd);
    }
    let section_start = position;
    let code = bytes[position];
    let result =
        read_leb_u32(&bytes[position + 1..]).map_err(SectionHeaderError::Leb)?;
    let payload_start = position + 1 + result.length as usize;
    let available = bytes.len() - payload_start;
    if result.value as usize > available {
        return Err(SectionHeaderError::SectionExtendsPastEnd {
            code,
            length: result.value,
            remaining: available as u32,
        });
    }
    let section_end = payload_start + result.value as usize;
    let (section_code, payload_start) = if code == K_UNKNOWN_SECTION_CODE as u8 {
        let (identified, consumed) = identify_unknown_section_of(&bytes[payload_start..section_end]);
        (identified, payload_start + consumed)
    } else {
        if !is_valid_section_code_of(code) {
            return Err(SectionHeaderError::UnknownSectionCode { code });
        }
        (code as i8, payload_start)
    };
    Ok(SectionHeader {
        section_start,
        section_code,
        section_length: result.value,
        payload_start,
        section_end,
    })
}

#[cfg(test)]
mod tests {
    use super::super::wasm_constants::{
        K_CODE_SECTION_CODE, K_NAME_SECTION_CODE, K_TYPE_SECTION_CODE,
        K_UNKNOWN_SECTION_CODE,
    };
    use super::super::wasm_decoder_leb::LebError;
    use super::super::wasm_section_header::*;

    /// Проверяет допустимость кодов секций.
    #[test]
    fn valid_section_codes() {
        for code in 0u8..=14 {
            assert!(is_valid_section_code_of(code), "{code}");
        }
        assert!(!is_valid_section_code_of(15));
        assert!(!is_valid_section_code_of(255));
    }

    /// Чтение UTF-8-имени: успех, обрезание и невалидный UTF-8.
    #[test]
    fn names() {
        assert_eq!(
            consume_utf8_string_of(&[0x03, b'a', b'b', b'c', 0xAA], 0),
            Ok((&b"abc"[..], 4))
        );
        assert_eq!(
            consume_utf8_string_of(&[0x03, b'a'], 0),
            Err(SectionNameError::OutOfBounds {
                length: 3,
                remaining: 1
            })
        );
        assert_eq!(
            consume_utf8_string_of(&[0x01, 0xFF], 0),
            Err(SectionNameError::InvalidUtf8)
        );
        assert_eq!(
            consume_utf8_string_of(&[0x80], 0),
            Err(SectionNameError::Leb(LebError::ReachedEnd))
        );
        // Позиция не с начала.
        assert_eq!(
            consume_utf8_string_of(&[0xAA, 0x01, b'x'], 1),
            Ok((&b"x"[..], 3))
        );
    }

    /// Проверяет заголовок обычной секции.
    #[test]
    fn regular_section_header() {
        let bytes = [0x01, 0x03, 0xAA, 0xBB, 0xCC, 0xDD];
        let header = read_section_header_of(&bytes, 0).expect("заголовок");
        assert_eq!(header.section_start, 0);
        assert_eq!(header.section_code, K_TYPE_SECTION_CODE);
        assert_eq!(header.section_length, 3);
        assert_eq!(header.payload_start, 2);
        assert_eq!(header.section_end, 5);
        // Позиция не с начала.
        let bytes = [0xFF, 0x01, 0x02, 0xAA, 0xBB];
        let header = read_section_header_of(&bytes, 1).expect("заголовок");
        assert_eq!(header.section_code, K_TYPE_SECTION_CODE);
        assert_eq!(header.section_length, 2);
        assert_eq!(header.payload_start, 3);
        assert_eq!(header.section_end, 5);
    }

    /// Проверяет custom-секцию: имя идентифицируется, payload начинается
    /// после имени.
    #[test]
    fn custom_section_identification() {
        let mut bytes = vec![0x00, 0x05, 0x04];
        bytes.extend_from_slice(b"name");
        let header = read_section_header_of(&bytes, 0).expect("заголовок");
        assert_eq!(header.section_code, K_NAME_SECTION_CODE);
        assert_eq!(header.payload_start, 7);
        assert_eq!(header.section_end, 7);
        let mut bytes = vec![0x00, 0x04, 0x03];
        bytes.extend_from_slice(b"xyz");
        let header = read_section_header_of(&bytes, 0).expect("заголовок");
        assert_eq!(header.section_code, K_UNKNOWN_SECTION_CODE);
        assert_eq!(header.payload_start, 6);
        assert_eq!(header.section_end, 6);
        assert_eq!(identify_section_name_of(b"name"), K_NAME_SECTION_CODE);
        assert_eq!(
            identify_section_name_of(b"metadata.code.trace_inst"),
            super::super::wasm_constants::K_INST_TRACE_SECTION_CODE
        );
        assert_eq!(identify_section_name_of(b"other"), K_UNKNOWN_SECTION_CODE);
    }

    /// Проверяет ошибки заголовка: конец данных, длина сверх модуля,
    /// недопустимый код и обрезанный LEB.
    #[test]
    fn section_header_errors() {
        assert_eq!(
            read_section_header_of(&[], 0),
            Err(SectionHeaderError::ReachedEnd)
        );
        assert_eq!(
            read_section_header_of(&[0x01, 0x05, 0x00], 0),
            Err(SectionHeaderError::SectionExtendsPastEnd {
                code: 0x01,
                length: 5,
                remaining: 1
            })
        );
        assert_eq!(
            read_section_header_of(&[0x0F, 0x00], 0),
            Err(SectionHeaderError::UnknownSectionCode { code: 0x0F })
        );
        assert_eq!(
            read_section_header_of(&[0x01, 0x80], 0),
            Err(SectionHeaderError::Leb(LebError::ReachedEnd))
        );
        assert_eq!(K_CODE_SECTION_CODE, 10);
    }
}
