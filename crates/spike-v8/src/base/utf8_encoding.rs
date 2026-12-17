//! `Utf8::Encode<Char>` и `WriteLeadingAscii` (`unicode-inl.h`,
//! `unicode.cc`) эталона R0: кодирование строки в UTF-8.
//!
//! Вход: источник символов, буфер, ёмкость, флаги нуля и замены.
//! Выход: число записанных байт и обработанных символов.
//! Зависимости: [`super::unicode`].
//! Побочные эффекты: пишет в буфер.
//! Скалярный эквивалент SIMD-копирования ведущих ASCII-байтов.
//! Безопасности: unsafe нет.

use super::unicode::{
    is_surrogate_pair, utf8_encode_at, utf8_encode_one_byte_at, utf8_length_of,
    utf8_length_one_byte_of, K_UTF16_NO_PREVIOUS_CHARACTER, K_UTF8_SIZE_OF_UNMATCHED_SURROGATE,
};

/// Результат кодирования строки в UTF-8 (EncodingResult эталона).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Utf8EncodingResult {
    /// Записанных байт.
    pub bytes_written: usize,
    /// Обработанных символов источника.
    pub characters_processed: usize,
}

/// Скалярный эквивалент SIMD-копирования ведущих ASCII-байтов
/// (WriteLeadingAscii<uint8_t>): копирует ASCII-префикс и возвращает его
/// длину.
fn write_leading_ascii_one_byte(string: &[u8], buffer: &mut [u8], writeable: usize) -> usize {
    let mut count = 0usize;
    while count < writeable && string[count] < 0x80 {
        buffer[count] = string[count];
        count += 1;
    }
    count
}

/// Общее ядро Utf8::Encode эталона для источника символов C.
fn utf8_encode_of<C: Copy + Into<u16>>(
    string: &[C],
    buffer: &mut [u8],
    capacity: usize,
    write_null: bool,
    replace_invalid_utf8: bool,
    one_byte: bool,
) -> Utf8EncodingResult {
    assert!(buffer.len() >= capacity, "Utf8::Encode: буфер вмещает ёмкость");
    // Для однобайтного источника невалидных символов не бывает.
    let replace_invalid_utf8 = if one_byte { false } else { replace_invalid_utf8 };
    let mut write_index = 0usize;
    let content_capacity = capacity - usize::from(write_null);
    assert!(content_capacity <= capacity, "Utf8::Encode: ёмкость под содержимое");
    let mut read_index = 0usize;
    if one_byte {
        let writeable = std::cmp::min(string.len(), content_capacity);
        let ascii_length = write_leading_ascii_one_byte(
            &string.iter().map(|c| (*c).into() as u8).collect::<Vec<u8>>(),
            buffer,
            writeable,
        );
        read_index = ascii_length;
        write_index = ascii_length;
    }
    let mut last: u16 = K_UTF16_NO_PREVIOUS_CHARACTER as u16;
    while read_index < string.len() {
        let character = string[read_index];
        let character16: u16 = character.into();
        let required_capacity = if one_byte {
            utf8_length_one_byte_of(character16 as u8) as usize
        } else {
            utf8_length_of(u32::from(character16), i32::from(last)) as usize
        };
        let remaining_capacity = content_capacity - write_index;
        if remaining_capacity < required_capacity {
            // Места не хватает: при разрезанной паре откатываем свинцовую часть.
            if is_surrogate_pair(i32::from(last), i32::from(character16)) {
                assert!(
                    write_index >= K_UTF8_SIZE_OF_UNMATCHED_SURROGATE as usize,
                    "Utf8::Encode: свинцовая часть записана"
                );
                write_index -= K_UTF8_SIZE_OF_UNMATCHED_SURROGATE as usize;
                assert!(read_index != 0, "Utf8::Encode: был прочитан свинцовый символ");
                read_index -= 1;
            }
            break;
        }
        if one_byte {
            write_index += utf8_encode_one_byte_at(buffer, write_index, character16 as u8) as usize;
        } else if read_index + 1 < string.len()
            && is_surrogate_pair(i32::from(character16), i32::from(string[read_index + 1].into()))
        {
            // Резервируем место: хвост пары перекодирует точку на 3 байта раньше.
            write_index += K_UTF8_SIZE_OF_UNMATCHED_SURROGATE as usize;
        } else {
            write_index += utf8_encode_at(
                buffer,
                write_index,
                u32::from(character16),
                i32::from(last),
                replace_invalid_utf8,
            ) as usize;
        }
        last = character16;
        read_index += 1;
    }
    assert!(write_index <= capacity, "Utf8::Encode: записано не больше ёмкости");
    if write_null {
        assert!(write_index < capacity, "Utf8::Encode: место под ноль");
        buffer[write_index] = 0;
        write_index += 1;
    }
    Utf8EncodingResult {
        bytes_written: write_index,
        characters_processed: read_index,
    }
}

/// Utf8::Encode<uint8_t> эталона: кодирует однобайтный источник.
pub fn utf8_encode_one_byte_of(
    string: &[u8],
    buffer: &mut [u8],
    capacity: usize,
    write_null: bool,
    replace_invalid_utf8: bool,
) -> Utf8EncodingResult {
    utf8_encode_of(string, buffer, capacity, write_null, replace_invalid_utf8, true)
}

/// Utf8::Encode<uint16_t> эталона: кодирует двухбайтный источник.
pub fn utf8_encode_two_byte_of(
    string: &[u16],
    buffer: &mut [u8],
    capacity: usize,
    write_null: bool,
    replace_invalid_utf8: bool,
) -> Utf8EncodingResult {
    utf8_encode_of(string, buffer, capacity, write_null, replace_invalid_utf8, false)
}

#[cfg(test)]
mod tests {
    use super::super::utf8_encoding::*;

    /// Проверяет кодирование однобайтного источника в UTF-8.
    #[test]
    fn utf8_encode_string_one_byte() {
        let mut buffer = [0u8; 4];
        let result = utf8_encode_one_byte_of(b"abc", &mut buffer, 3, false, false);
        assert_eq!(&buffer[..3], b"abc");
        assert_eq!(result.bytes_written, 3);
        assert_eq!(result.characters_processed, 3);
        let mut buffer = [0u8; 4];
        let result = utf8_encode_one_byte_of(&[b'a', 0x80], &mut buffer, 4, false, false);
        assert_eq!(&buffer[..3], &[b'a', 0xC2, 0x80]);
        assert_eq!(result.bytes_written, 3);
        assert_eq!(result.characters_processed, 2);
        // Ёмкости хватает только на 'a'.
        let mut buffer = [0u8; 4];
        let result = utf8_encode_one_byte_of(&[b'a', 0x80], &mut buffer, 2, false, false);
        assert_eq!(result.bytes_written, 1);
        assert_eq!(result.characters_processed, 1);
        // Завершающий ноль.
        let mut buffer = [0u8; 2];
        let result = utf8_encode_one_byte_of(b"a", &mut buffer, 2, true, false);
        assert_eq!(&buffer[..2], b"a\0");
        assert_eq!(result.bytes_written, 2);
    }

    /// Проверяет кодирование двухбайтного источника, пару суррогатов и
    /// замену невалидного.
    #[test]
    fn utf8_encode_string_two_byte() {
        let mut buffer = [0u8; 3];
        let result = utf8_encode_two_byte_of(&[0x4F60], &mut buffer, 3, false, false);
        assert_eq!(&buffer[..3], &[0xE4, 0xBD, 0xA0]);
        assert_eq!(result.characters_processed, 1);
        // Пара суррогатов помещается в 4 байта.
        let mut buffer = [0u8; 4];
        let result = utf8_encode_two_byte_of(&[0xD83D, 0xDE00], &mut buffer, 4, false, false);
        assert_eq!(&buffer[..4], &[0xF0, 0x9F, 0x98, 0x80]);
        assert_eq!(result.bytes_written, 4);
        assert_eq!(result.characters_processed, 2);
        // Не хватает места под хвост пары: свинцовая часть откатывается.
        let mut buffer = [0u8; 4];
        let result = utf8_encode_two_byte_of(&[0xD83D, 0xDE00], &mut buffer, 3, false, false);
        assert_eq!(result.bytes_written, 0);
        assert_eq!(result.characters_processed, 0);
        // Одиночный хвостовой суррогат с заменой на U+FFFD.
        let mut buffer = [0u8; 3];
        let result = utf8_encode_two_byte_of(&[0xDE00], &mut buffer, 3, false, true);
        assert_eq!(&buffer[..3], &[0xEF, 0xBF, 0xBD]);
        assert_eq!(result.characters_processed, 1);
    }
}
