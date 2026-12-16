//! Порт `unibrow::Utf16`/`Utf8` (`src/strings/unicode.h`,
//! `unicode-inl.h`) эталона R0: суррогаты UTF-16, длина UTF-8 одного
//! кодового юнита и допустимость кодовой точки.
//!
//! Вход: кодовые юниты/точки вызывающего слоя.
//! Выход: классификация суррогатов, длина UTF-8, допустимость.
//! Зависимости: нет.
//! Побочные эффекты: нет.
//! Безопасности: unsafe нет.

/// Нет предыдущего символа (Utf16::kNoPreviousCharacter).
pub const K_UTF16_NO_PREVIOUS_CHARACTER: i32 = -1;
/// Максимальный однобайтный символ UTF-8 (kMaxOneByteChar).
pub const K_UTF8_MAX_ONE_BYTE_CHAR: u32 = 0x7f;
/// Максимальный двухбайтный символ UTF-8 (kMaxTwoByteChar).
pub const K_UTF8_MAX_TWO_BYTE_CHAR: u32 = 0x7ff;
/// Максимальный трёхбайтный символ UTF-8 (kMaxThreeByteChar).
pub const K_UTF8_MAX_THREE_BYTE_CHAR: u32 = 0xffff;
/// Замена недопустимого символа (kBadChar).
pub const K_UTF8_BAD_CHAR: u32 = 0xFFFD;
/// Экономия байт при сборке пары суррогатов.
pub const K_UTF8_BYTES_SAVED_BY_COMBINING_SURROGATES: u32 = 2;
/// Размер одиночного суррогата в UTF-8.
pub const K_UTF8_SIZE_OF_UNMATCHED_SURROGATE: u32 = 3;

/// Свинцовый суррогат (Utf16::IsLeadSurrogate).
pub const fn is_lead_surrogate(code: i32) -> bool {
    (code & 0x1ffc00) == 0xd800
}

/// Хвостовой суррогат (Utf16::IsTrailSurrogate).
pub const fn is_trail_surrogate(code: i32) -> bool {
    (code & 0x1ffc00) == 0xdc00
}

/// Пара суррогатов (Utf16::IsSurrogatePair).
pub const fn is_surrogate_pair(lead: i32, trail: i32) -> bool {
    is_lead_surrogate(lead) && is_trail_surrogate(trail)
}

/// Кодовая точка пары (Utf16::CombineSurrogatePair).
pub const fn combine_surrogate_pair(lead: u32, trail: u32) -> u32 {
    0x10000 + ((lead & 0x3ff) << 10) + (trail & 0x3ff)
}

/// Длина UTF-8 для однобайтного символа (Utf8::LengthOneByte).
pub const fn utf8_length_one_byte_of(c: u8) -> u32 {
    if (c as u32) <= K_UTF8_MAX_ONE_BYTE_CHAR {
        1
    } else {
        2
    }
}

/// Длина UTF-8 одного кодового юнита с учётом предыдущего
/// (Utf8::Length): пара суррогатов экономит байты.
pub const fn utf8_length_of(c: u32, previous: i32) -> u32 {
    if c <= K_UTF8_MAX_ONE_BYTE_CHAR {
        1
    } else if c <= K_UTF8_MAX_TWO_BYTE_CHAR {
        2
    } else if c <= K_UTF8_MAX_THREE_BYTE_CHAR {
        if is_surrogate_pair(previous, c as i32) {
            return K_UTF8_SIZE_OF_UNMATCHED_SURROGATE
                - K_UTF8_BYTES_SAVED_BY_COMBINING_SURROGATES;
        }
        3
    } else {
        4
    }
}

/// Допустимая ли кодовая точка (Utf8::IsValidCharacter): не суррогат,
/// не noncharacter и не замена.
pub const fn is_valid_character(c: u32) -> bool {
    c < 0xD800
        || (c >= 0xE000 && c < 0xFDD0)
        || (c > 0xFDEF && c <= 0x10FFFF && (c & 0xFFFE) != 0xFFFE && c != K_UTF8_BAD_CHAR)
}

#[cfg(test)]
mod tests {
    use super::super::unicode::*;

    /// Проверяет классификацию UTF-16 суррогатов и сборку пары.
    #[test]
    fn utf16_surrogates() {
        assert_eq!(K_UTF16_NO_PREVIOUS_CHARACTER, -1);
        assert!(is_lead_surrogate(0xD800));
        assert!(is_lead_surrogate(0xDBFF));
        assert!(!is_lead_surrogate(0xDC00));
        assert!(is_trail_surrogate(0xDC00));
        assert!(is_trail_surrogate(0xDFFF));
        assert!(!is_trail_surrogate(0xD800));
        assert!(is_surrogate_pair(0xD83D, 0xDE00));
        assert!(!is_surrogate_pair(0xDE00, 0xD83D));
        assert_eq!(combine_surrogate_pair(0xD83D, 0xDE00), 0x1F600);
    }

    /// Проверяет длину UTF-8 одного кодового юнита с учётом предыдущего.
    #[test]
    fn utf8_length() {
        assert_eq!(utf8_length_of(0x41, K_UTF16_NO_PREVIOUS_CHARACTER), 1);
        assert_eq!(utf8_length_of(0x7F, K_UTF16_NO_PREVIOUS_CHARACTER), 1);
        assert_eq!(utf8_length_of(0x80, K_UTF16_NO_PREVIOUS_CHARACTER), 2);
        assert_eq!(utf8_length_of(0x7FF, K_UTF16_NO_PREVIOUS_CHARACTER), 2);
        assert_eq!(utf8_length_of(0x800, K_UTF16_NO_PREVIOUS_CHARACTER), 3);
        assert_eq!(utf8_length_of(0xFFFF, K_UTF16_NO_PREVIOUS_CHARACTER), 3);
        assert_eq!(utf8_length_of(0x10000, K_UTF16_NO_PREVIOUS_CHARACTER), 4);
        // Пара суррогатов: свинцовый уже занял 3 байта, пара добавляет 1.
        assert_eq!(utf8_length_of(0xDE00, 0xD83D), 1);
        // Одиночный суррогат кодируется тремя байтами.
        assert_eq!(utf8_length_of(0xDE00, 0x41), 3);
        assert_eq!(utf8_length_of(0xD83D, 0xDE00), 3);
    }

    /// Проверяет длину UTF-8 для однобайтного символа.
    #[test]
    fn utf8_length_one_byte() {
        assert_eq!(utf8_length_one_byte_of(0x00), 1);
        assert_eq!(utf8_length_one_byte_of(0x7F), 1);
        assert_eq!(utf8_length_one_byte_of(0x80), 2);
        assert_eq!(utf8_length_one_byte_of(0xFF), 2);
    }

    /// Проверяет допустимость кодовой точки.
    #[test]
    fn valid_character() {
        assert!(is_valid_character(0x41));
        assert!(!is_valid_character(0xD800));
        assert!(is_valid_character(0xE000));
        assert!(!is_valid_character(0xFDD0));
        assert!(!is_valid_character(0xFFFD));
        assert!(!is_valid_character(0xFFFF));
        assert!(is_valid_character(0x10FFFD));
        assert!(!is_valid_character(0x10FFFF));
        assert!(!is_valid_character(0x110000));
    }
}
