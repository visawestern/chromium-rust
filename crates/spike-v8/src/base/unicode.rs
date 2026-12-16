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

/// Маска младших 6 бит продолжения UTF-8 (kMask = ~(1 << 6)).
const K_UTF8_CONTINUATION_MASK: u32 = !(1 << 6);

/// EncodeOneByte эталона: записывает UTF-8 однобайтного символа в буфер
/// с позиции, возвращает число байт.
///
/// Вход: `buffer`; `index`; `c`. Выход: число записанных байт (1 или 2).
/// Зависимости: нет. Побочные эффекты: записывает байты; паника при
/// недостатке места.
pub fn utf8_encode_one_byte_at(buffer: &mut [u8], index: usize, c: u8) -> u32 {
    if (c as u32) <= K_UTF8_MAX_ONE_BYTE_CHAR {
        assert!(index < buffer.len(), "EncodeOneByte: место под 1 байт");
        buffer[index] = c;
        1
    } else {
        assert!(buffer.len() >= index + 2, "EncodeOneByte: место под 2 байта");
        buffer[index] = 0xC0 | (c >> 6);
        buffer[index + 1] = 0x80 | (c & (K_UTF8_CONTINUATION_MASK as u8));
        2
    }
}

/// Encode эталона: кодирует кодовый юнит `c` с учётом предыдущего
/// `previous` в буфер с позиции, собирая пары суррогатов в одну точку.
/// При `replace_invalid` одиночный суррогат заменяется на kBadChar.
///
/// Вход: `buffer`; `index` (позиция записи); `c`; `previous`;
/// `replace_invalid`. Выход: число записанных байт (1–4).
/// Зависимости: [`is_surrogate_pair`], [`combine_surrogate_pair`],
/// [`is_lead_surrogate`], [`is_trail_surrogate`].
/// Побочные эффекты: записывает байты; паника при недостатке места.
/// DCHECK оригинала о kNoPreviousCharacter статически истинен и не
/// переносится.
pub fn utf8_encode_at(
    buffer: &mut [u8],
    index: usize,
    c: u32,
    previous: i32,
    replace_invalid: bool,
) -> u32 {
    let mut c = c;
    if c <= K_UTF8_MAX_ONE_BYTE_CHAR {
        assert!(index < buffer.len(), "Encode: место под 1 байт");
        buffer[index] = c as u8;
        1
    } else if c <= K_UTF8_MAX_TWO_BYTE_CHAR {
        assert!(buffer.len() >= index + 2, "Encode: место под 2 байта");
        buffer[index] = 0xC0 | (c >> 6) as u8;
        buffer[index + 1] = 0x80 | (c & K_UTF8_CONTINUATION_MASK) as u8;
        2
    } else if c <= K_UTF8_MAX_THREE_BYTE_CHAR {
        if is_surrogate_pair(previous, c as i32) {
            assert!(index >= 3, "Encode: свинцовый суррогат уже записан");
            let combined = combine_surrogate_pair(previous as u32, c);
            return utf8_encode_at(
                buffer,
                index - 3,
                combined,
                K_UTF16_NO_PREVIOUS_CHARACTER,
                replace_invalid,
            ) - K_UTF8_SIZE_OF_UNMATCHED_SURROGATE;
        } else if replace_invalid
            && (is_lead_surrogate(c as i32) || is_trail_surrogate(c as i32))
        {
            c = K_UTF8_BAD_CHAR;
        }
        assert!(buffer.len() >= index + 3, "Encode: место под 3 байта");
        buffer[index] = 0xE0 | (c >> 12) as u8;
        buffer[index + 1] = 0x80 | ((c >> 6) & K_UTF8_CONTINUATION_MASK) as u8;
        buffer[index + 2] = 0x80 | (c & K_UTF8_CONTINUATION_MASK) as u8;
        3
    } else {
        assert!(buffer.len() >= index + 4, "Encode: место под 4 байта");
        buffer[index] = 0xF0 | (c >> 18) as u8;
        buffer[index + 1] = 0x80 | ((c >> 12) & K_UTF8_CONTINUATION_MASK) as u8;
        buffer[index + 2] = 0x80 | ((c >> 6) & K_UTF8_CONTINUATION_MASK) as u8;
        buffer[index + 3] = 0x80 | (c & K_UTF8_CONTINUATION_MASK) as u8;
        4
    }
}

/// Есть ли непарный суррогат (Utf16::HasUnpairedSurrogate): эквивалент
/// отрицания simdutf::validate_utf16. Свинцовый суррогат обязан иметь
/// хвостовой следом, хвостовой без свинцового недопустим.
pub fn has_unpaired_surrogate_of(code_units: &[u16]) -> bool {
    let mut index = 0usize;
    while index < code_units.len() {
        let c = i32::from(code_units[index]);
        if is_lead_surrogate(c) {
            if index + 1 < code_units.len()
                && is_trail_surrogate(i32::from(code_units[index + 1]))
            {
                index += 2;
                continue;
            }
            return true;
        }
        if is_trail_surrogate(c) {
            return true;
        }
        index += 1;
    }
    false
}

/// Замена непарных суррогатов на U+FFFD (Utf16::ReplaceUnpairedSurrogates):
/// эквивалент simdutf::to_well_formed_utf16. Пара сохраняется, одиночный
/// свинцовый или хвостовой заменяется.
pub fn replace_unpaired_surrogates_of(source: &[u16]) -> Vec<u16> {
    let mut result = Vec::with_capacity(source.len());
    let mut index = 0usize;
    while index < source.len() {
        let c = source[index];
        if is_lead_surrogate(i32::from(c)) {
            if index + 1 < source.len() && is_trail_surrogate(i32::from(source[index + 1])) {
                result.push(c);
                result.push(source[index + 1]);
                index += 2;
                continue;
            }
            result.push(K_UTF8_BAD_CHAR as u16);
            index += 1;
            continue;
        }
        if is_trail_surrogate(i32::from(c)) {
            result.push(K_UTF8_BAD_CHAR as u16);
            index += 1;
            continue;
        }
        result.push(c);
        index += 1;
    }
    result
}

/// ASCII-ли строка (IsAscii эталона): эквивалент simdutf::validate_ascii,
/// все байты меньше 0x80.
pub fn is_ascii_of(bytes: &[u8]) -> bool {
    bytes.iter().all(|b| *b < 0x80)
}

/// Допустимый ли UTF-8 (Utf8::ValidateEncoding): эквивалент
/// simdutf::validate_utf8 по RFC 3629. Overlong-формы, суррогаты,
/// точки сверх U+10FFFF, обрезанные последовательности и битые
/// продолжения отвергаются.
pub fn is_valid_utf8_of(bytes: &[u8]) -> bool {
    let mut index = 0usize;
    while index < bytes.len() {
        let first = bytes[index];
        if first < 0x80 {
            index += 1;
            continue;
        }
        let (continuations, minimum, mut value) = match first {
            0xC2..=0xDF => (1usize, 0x80u32, u32::from(first & 0x1F)),
            0xE0..=0xEF => (2, 0x800, u32::from(first & 0x0F)),
            0xF0..=0xF4 => (3, 0x10000, u32::from(first & 0x07)),
            _ => return false,
        };
        if index + continuations >= bytes.len() {
            return false;
        }
        for k in 1..=continuations {
            let b = bytes[index + k];
            if b & 0xC0 != 0x80 {
                return false;
            }
            value = (value << 6) | u32::from(b & 0x3F);
        }
        if value < minimum || value > 0x10FFFF || (0xD800..=0xDFFF).contains(&value) {
            return false;
        }
        index += continuations + 1;
    }
    true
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

    /// Проверяет поиск непарных суррогатов: пары, одиночные свинцовые и
    /// хвостовые, а также обычные коды.
    #[test]
    fn unpaired_surrogate() {
        assert!(!has_unpaired_surrogate_of(&[]));
        assert!(!has_unpaired_surrogate_of(&[0x41, 0x4F60]));
        assert!(!has_unpaired_surrogate_of(&[0xD83D, 0xDE00]));
        assert!(has_unpaired_surrogate_of(&[0xD83D]));
        assert!(has_unpaired_surrogate_of(&[0xDE00]));
        assert!(has_unpaired_surrogate_of(&[0xD83D, 0x41]));
        assert!(has_unpaired_surrogate_of(&[0x41, 0xDE00]));
        assert!(has_unpaired_surrogate_of(&[0xD83D, 0xD83D, 0xDE00]));
    }

    /// Проверяет ASCII-проверку (эквивалент simdutf::validate_ascii).
    #[test]
    fn ascii() {
        assert!(is_ascii_of(b""));
        assert!(is_ascii_of(b"hello\n"));
        assert!(!is_ascii_of(&[0x80]));
        assert!(!is_ascii_of(b"ab\xFF"));
    }

    /// Проверяет валидацию UTF-8: корректные последовательности обеих
    /// длин и отказ для overlong, суррогатов, сверх максимума, обрезанных
    /// и битых продолжений.
    #[test]
    fn valid_utf8() {
        assert!(is_valid_utf8_of(b""));
        assert!(is_valid_utf8_of(b"abc"));
        assert!(is_valid_utf8_of("ä".as_bytes()));
        assert!(is_valid_utf8_of("\u{4F60}".as_bytes()));
        assert!(is_valid_utf8_of("\u{1F600}".as_bytes()));
        assert!(is_valid_utf8_of("a\u{4F60}\u{1F600}z".as_bytes()));
        // Overlong.
        assert!(!is_valid_utf8_of(&[0xC0, 0x80]));
        assert!(!is_valid_utf8_of(&[0xE0, 0x80, 0x80]));
        assert!(!is_valid_utf8_of(&[0xF0, 0x80, 0x80, 0x80]));
        // Суррогат.
        assert!(!is_valid_utf8_of(&[0xED, 0xA0, 0x80]));
        // Сверх максимума.
        assert!(!is_valid_utf8_of(&[0xF4, 0x90, 0x80, 0x80]));
        // Обрезано.
        assert!(!is_valid_utf8_of(&[0xE4, 0xBD]));
        // Битое продолжение.
        assert!(!is_valid_utf8_of(&[0xE4, 0x41, 0xA0]));
        // Недопустимый свинцовый байт.
        assert!(!is_valid_utf8_of(&[0x80]));
        assert!(!is_valid_utf8_of(&[0xF5, 0x80, 0x80, 0x80]));
    }

    /// Проверяет замену непарных суррогатов на U+FFFD с сохранением пар.
    #[test]
    fn replace_unpaired_surrogates() {
        assert_eq!(replace_unpaired_surrogates_of(&[]), Vec::<u16>::new());
        assert_eq!(
            replace_unpaired_surrogates_of(&[0xD83D, 0xDE00]),
            vec![0xD83D, 0xDE00]
        );
        assert_eq!(replace_unpaired_surrogates_of(&[0xD83D]), vec![0xFFFD]);
        assert_eq!(replace_unpaired_surrogates_of(&[0xDE00]), vec![0xFFFD]);
        assert_eq!(
            replace_unpaired_surrogates_of(&[0x41, 0xD83D, 0x41, 0xDE00]),
            vec![0x41, 0xFFFD, 0x41, 0xFFFD]
        );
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

    /// Проверяет кодирование однобайтного символа.
    #[test]
    fn utf8_encode_one_byte() {
        let mut buf = [0u8; 2];
        assert_eq!(utf8_encode_one_byte_at(&mut buf, 0, 0x41), 1);
        assert_eq!(buf[0], 0x41);
        assert_eq!(utf8_encode_one_byte_at(&mut buf, 0, 0xFF), 2);
        assert_eq!(&buf[..2], &[0xC3, 0xBF]);
    }

    /// Проверяет кодирование 1–4 байтных кодовых точек.
    #[test]
    fn utf8_encode() {
        let no_prev = K_UTF16_NO_PREVIOUS_CHARACTER;
        let mut buf = [0u8; 4];
        assert_eq!(utf8_encode_at(&mut buf, 0, 0x7F, no_prev, false), 1);
        assert_eq!(buf[0], 0x7F);
        assert_eq!(utf8_encode_at(&mut buf, 0, 0x80, no_prev, false), 2);
        assert_eq!(&buf[..2], &[0xC2, 0x80]);
        assert_eq!(utf8_encode_at(&mut buf, 0, 0x7FF, no_prev, false), 2);
        assert_eq!(&buf[..2], &[0xDF, 0xBF]);
        assert_eq!(utf8_encode_at(&mut buf, 0, 0x800, no_prev, false), 3);
        assert_eq!(&buf[..3], &[0xE0, 0xA0, 0x80]);
        assert_eq!(utf8_encode_at(&mut buf, 0, 0x4F60, no_prev, false), 3);
        assert_eq!(&buf[..3], &[0xE4, 0xBD, 0xA0]);
        assert_eq!(utf8_encode_at(&mut buf, 0, 0x10000, no_prev, false), 4);
        assert_eq!(&buf[..4], &[0xF0, 0x90, 0x80, 0x80]);
        assert_eq!(utf8_encode_at(&mut buf, 0, 0x1F600, no_prev, false), 4);
        assert_eq!(&buf[..4], &[0xF0, 0x9F, 0x98, 0x80]);
    }

    /// Проверяет сборку пары суррогатов: свинцовый уже записан, пара
    /// перекодирует точку на 3 байта раньше и возвращает 1.
    #[test]
    fn utf8_encode_surrogate_pair() {
        let no_prev = K_UTF16_NO_PREVIOUS_CHARACTER;
        let mut buf = [0u8; 4];
        assert_eq!(utf8_encode_at(&mut buf, 0, 0xD83D, no_prev, false), 3);
        assert_eq!(utf8_encode_at(&mut buf, 3, 0xDE00, 0xD83D, false), 1);
        assert_eq!(&buf[..4], &[0xF0, 0x9F, 0x98, 0x80]);
    }

    /// Проверяет замену одиночного суррогата на kBadChar при
    /// replace_invalid и сырое кодирование без неё.
    #[test]
    fn utf8_encode_orphan_surrogate() {
        let no_prev = K_UTF16_NO_PREVIOUS_CHARACTER;
        let mut buf = [0u8; 3];
        assert_eq!(utf8_encode_at(&mut buf, 0, 0xDE00, no_prev, true), 3);
        assert_eq!(&buf[..3], &[0xEF, 0xBF, 0xBD]);
        assert_eq!(utf8_encode_at(&mut buf, 0, 0xDE00, no_prev, false), 3);
        assert_eq!(&buf[..3], &[0xED, 0xB8, 0x80]);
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
