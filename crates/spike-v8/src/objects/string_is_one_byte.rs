//! `String::NonOneByteStart`/`IsOneByte` (string.h) эталона R0:
//! позиция первого символа больше Latin1 со сканированием словами.
//!
//! Вход: срез символов uc16 (или байтов).
//! Выход: позиция первого не-Latin1 символа; предикат «всё Latin1».
//! Зависимости: нет.
//! Побочные эффекты: нет.
//! Безопасности: unsafe только чтение выровненного слова в пределах
//! среза.


/// NonOneByteStart эталона: невыровненные символы, затем выровненные
/// слова с маской старших байтов, затем остаток.
pub fn non_one_byte_start_of(chars: &[u16]) -> u32 {
    let start = chars.as_ptr();
    let length = chars.len();
    let mut position = 0usize;
    let word_chars = std::mem::size_of::<usize>() / std::mem::size_of::<u16>();
    if length >= word_chars {
        while !(start as usize + position * 2).is_multiple_of(std::mem::size_of::<usize>()) {
            if chars[position] > 0xFF {
                return position as u32;
            }
            position += 1;
        }
        let non_one_byte_mask = usize::MAX / 0xFFFF * 0xFF00;
        while position + word_chars <= length {
            // SAFETY: адрес выровнен на слово, слово в пределах среза.
            let word = unsafe { std::ptr::read(start.add(position) as *const usize) };
            if word & non_one_byte_mask != 0 {
                break;
            }
            position += word_chars;
        }
    }
    while position < length {
        if chars[position] > 0xFF {
            return position as u32;
        }
        position += 1;
    }
    position as u32
}

/// IsOneByte для uc16: все символы Latin1.
pub fn is_one_byte_of(chars: &[u16]) -> bool {
    non_one_byte_start_of(chars) as usize >= chars.len()
}

/// IsOneByte для байтов: перегрузка эталона всегда истинна.
pub fn is_one_byte_u8_of(_chars: &[u8]) -> bool {
    true
}

#[cfg(test)]
mod tests {
    use super::super::string_is_one_byte::*;

    /// Проверяет пустой и полностью однобайтный массив.
    #[test]
    fn one_byte_all() {
        assert_eq!(non_one_byte_start_of(&[]), 0);
        assert!(is_one_byte_of(&[]));
        let chars: Vec<u16> = b"hello world, this is long".iter().map(|b| u16::from(*b)).collect();
        assert_eq!(non_one_byte_start_of(&chars), chars.len() as u32);
        assert!(is_one_byte_of(&chars));
        assert!(is_one_byte_u8_of(b"abc"));
    }

    /// Проверяет нахождение первого не-Latin1 символа в невыровненной
    /// фазе и в слове.
    #[test]
    fn non_one_byte_positions() {
        let mut chars: Vec<u16> = (0..20).map(|i| u16::from(b'a') + i).collect();
        chars[1] = 0x4F60;
        assert_eq!(non_one_byte_start_of(&chars), 1);
        assert!(!is_one_byte_of(&chars));
        let mut chars: Vec<u16> = (0..20).map(|i| u16::from(b'a') + i).collect();
        chars[7] = 0x4F60;
        assert_eq!(non_one_byte_start_of(&chars), 7);
        let mut chars: Vec<u16> = (0..20).map(|i| u16::from(b'a') + i).collect();
        chars[19] = 0x100;
        assert_eq!(non_one_byte_start_of(&chars), 19);
    }
}
