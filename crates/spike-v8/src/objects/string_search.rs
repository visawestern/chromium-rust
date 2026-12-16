//! Ядро `StringSearch` (string-search.h) эталона R0: выбор стратегии,
//! `FindFirstCharacter`, `CharCompare`, `SingleCharSearch`, `LinearSearch`.
//!
//! Вход: срезы шаблона и строки вызывающего слоя, начальный индекс.
//! Выход: индекс найденного шаблона или −1; стратегия поиска.
//! Зависимости: нет (чистые срезы).
//! Побочные эффекты: нет.
//! Boyer-Moore/InitialSearch с таблицами Isolate остаются следующему
//! слою; memchr эталона реализован последовательным поиском байта
//! (семантика та же).
//! Безопасности: unsafe нет, кроме чтения байтового представления среза
//! двухбайтных символов (валидная память среза).


/// Символ поиска: значение u16, размер и старший байт.
pub trait SearchChar: Copy {
    /// Значение как u16 (сравнение эталона после целочисленного
    /// расширения).
    fn as_u16(self) -> u16;

    /// Размер символа в байтах (sizeof(Char) эталона).
    fn char_size() -> usize;

    /// Старший байт значения (GetHighestValueByte эталона).
    fn highest_value_byte(self) -> u8;

    /// Усечение как static_cast<Char> эталона.
    fn from_u16(value: u16) -> Self;

    /// Всё ли содержимое Latin1 (IsOneByteString эталона).
    fn content_is_one_byte(chars: &[Self]) -> bool;
}

impl SearchChar for u8 {
    /// Однобайтный символ: расширение.
    fn as_u16(self) -> u16 {
        u16::from(self)
    }

    /// Размер однобайтного символа.
    fn char_size() -> usize {
        1
    }

    /// Старший байт однобайтного символа он сам.
    fn highest_value_byte(self) -> u8 {
        self
    }

    /// Усечение до байта.
    fn from_u16(value: u16) -> Self {
        value as u8
    }

    /// Однобайтное содержимое всегда Latin1.
    fn content_is_one_byte(_chars: &[Self]) -> bool {
        true
    }
}

impl SearchChar for u16 {
    /// Двухбайтный символ: как есть.
    fn as_u16(self) -> u16 {
        self
    }

    /// Размер двухбайтного символа.
    fn char_size() -> usize {
        2
    }

    /// Максимум из младшего и старшего байтов.
    fn highest_value_byte(self) -> u8 {
        std::cmp::max((self & 0xFF) as u8, (self >> 8) as u8)
    }

    /// Значение без изменений.
    fn from_u16(value: u16) -> Self {
        value
    }

    /// Все ли коды не больше 0xFF.
    fn content_is_one_byte(chars: &[Self]) -> bool {
        chars.iter().all(|c| *c <= 0xFF)
    }
}

/// Минимальная длина шаблона для Boyer-Moore (kBMMinPatternLength).
pub const K_BM_MIN_PATTERN_LENGTH: i32 = 7;

/// Стратегия поиска StringSearch.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SearchStrategy {
    /// Шаблон шире строки и не Latin1: поиск невозможен.
    Fail,
    /// Одиночный символ.
    SingleChar,
    /// Линейный поиск короткого шаблона.
    Linear,
    /// Гибрид InitialSearch/Boyer-Moore.
    Initial,
}

/// Выбор стратегии конструктором StringSearch: ширина шаблона против
/// ширины строки (не-Latin1 двухбайтный шаблон в однобайтной строке
/// невозможен), затем длина (1 — одиночный символ, меньше 7 — линейный,
/// иначе Initial).
pub const fn search_strategy_of(
    pattern_length: i32,
    pattern_char_size: usize,
    subject_char_size: usize,
    pattern_content_is_one_byte: bool,
) -> SearchStrategy {
    if pattern_char_size > subject_char_size && !pattern_content_is_one_byte {
        return SearchStrategy::Fail;
    }
    if pattern_length < K_BM_MIN_PATTERN_LENGTH {
        if pattern_length == 1 {
            return SearchStrategy::SingleChar;
        }
        return SearchStrategy::Linear;
    }
    SearchStrategy::Initial
}

/// memchr: позиция байта начиная с `start`.
fn memchr_position(haystack: &[u8], needle: u8, start: usize) -> Option<usize> {
    haystack[start..]
        .iter()
        .position(|byte| *byte == needle)
        .map(|position| position + start)
}

/// FindFirstCharacter эталона: поиск первого символа шаблона в строке
/// с позиции `index`; для двухбайтной строки и нулевого символа
/// используется особый случай без memchr.
pub fn find_first_character_of<P: SearchChar, S: SearchChar>(
    pattern: &[P],
    subject: &[S],
    index: i32,
) -> i32 {
    assert!(!pattern.is_empty(), "FindFirstCharacter: шаблон не пуст");
    let pattern_first_char = pattern[0];
    let max_n = subject.len() as i32 - pattern.len() as i32 + 1;
    if S::char_size() == 2 && pattern_first_char.as_u16() == 0 {
        let mut i = index;
        while i < max_n {
            if subject[i as usize].as_u16() == 0 {
                return i;
            }
            i += 1;
        }
        return -1;
    }
    let search_byte = pattern_first_char.highest_value_byte();
    let search_char = pattern_first_char.as_u16();
    let byte_limit = max_n as usize * S::char_size();
    let mut pos = index;
    loop {
        assert!(max_n - pos >= 0, "FindFirstCharacter: позиция в пределах");
        // SAFETY: срез байтов строки валиден, ограничен длиной строки.
        let bytes = unsafe {
            std::slice::from_raw_parts(subject.as_ptr() as *const u8, subject.len() * S::char_size())
        };
        let Some(byte_pos) = memchr_position(&bytes[..byte_limit], search_byte, pos as usize * S::char_size()) else {
            return -1;
        };
        pos = (byte_pos / S::char_size()) as i32;
        if subject[pos as usize].as_u16() == search_char {
            return pos;
        }
        pos += 1;
        if pos >= max_n {
            return -1;
        }
    }
}

/// CharCompare эталона: поэлементное сравнение с расширением до u16.
pub fn char_compare_of<P: SearchChar, S: SearchChar>(
    pattern: &[P],
    subject: &[S],
    length: i32,
) -> bool {
    assert!(length > 0, "CharCompare: длина больше нуля");
    assert!(
        pattern.len() >= length as usize && subject.len() >= length as usize,
        "CharCompare: длины покрывают окно"
    );
    for pos in 0..length as usize {
        if pattern[pos].as_u16() != subject[pos].as_u16() {
            return false;
        }
    }
    true
}

/// SingleCharSearch эталона: для шаблона из одного символа; не-Latin1
/// двухбайтный символ в однобайтной строке не ищется.
pub fn single_char_search_of<P: SearchChar, S: SearchChar>(
    pattern: &[P],
    subject: &[S],
    index: i32,
) -> i32 {
    assert_eq!(pattern.len(), 1, "SingleCharSearch: шаблон из одного символа");
    let pattern_first_char = pattern[0];
    if P::char_size() > S::char_size() && pattern_first_char.as_u16() > 0xFF {
        return -1;
    }
    find_first_character_of(pattern, subject, index)
}

/// LinearSearch эталона: короткий шаблон (больше одного символа);
/// сначала общий первый символ, затем сравнение остатка.
pub fn linear_search_of<P: SearchChar, S: SearchChar>(
    pattern: &[P],
    subject: &[S],
    index: i32,
) -> i32 {
    assert!(pattern.len() > 1, "LinearSearch: шаблон длиннее одного");
    let pattern_length = pattern.len() as i32;
    let mut i = index;
    let n = subject.len() as i32 - pattern_length;
    while i <= n {
        i = find_first_character_of(pattern, subject, i);
        if i == -1 {
            return -1;
        }
        assert!(i <= n, "LinearSearch: найденная позиция в пределах");
        i += 1;
        if char_compare_of(&pattern[1..], &subject[i as usize..], pattern_length - 1) {
            return i - 1;
        }
    }
    -1
}

#[cfg(test)]
mod tests {
    use super::super::string_search::*;

    /// Проверяет выбор стратегии по длине шаблона и ширине символов.
    #[test]
    fn strategy() {
        assert_eq!(search_strategy_of(1, 1, 1, true), SearchStrategy::SingleChar);
        assert_eq!(search_strategy_of(6, 1, 1, true), SearchStrategy::Linear);
        assert_eq!(search_strategy_of(7, 1, 1, true), SearchStrategy::Initial);
        // Двухбайтный шаблон с не-Latin1 содержимым не ищется в однобайтной
        // строке.
        assert_eq!(search_strategy_of(3, 2, 1, false), SearchStrategy::Fail);
        // Latin1-содержимое двухбайтного шаблона допустимо.
        assert_eq!(search_strategy_of(3, 2, 1, true), SearchStrategy::Linear);
        // Однобайтный шаблон и двухбайтная строка: ограничения нет.
        assert_eq!(search_strategy_of(3, 1, 2, true), SearchStrategy::Linear);
    }

    /// Проверяет поиск первого символа шаблона в однобайтной строке.
    #[test]
    fn find_first_one_byte() {
        let subject = b"abcabc";
        let pattern = *b"b";
        assert_eq!(find_first_character_of(&pattern, subject, 0), 1);
        assert_eq!(find_first_character_of(&pattern, subject, 2), 4);
        assert_eq!(find_first_character_of(&pattern, subject, 5), -1);
        assert_eq!(find_first_character_of(b"z", subject, 0), -1);
    }

    /// Проверяет поиск первого символа в двухбайтной строке: общего и
    /// нулевого (особый случай эталона).
    #[test]
    fn find_first_two_byte() {
        let subject = [0x41u16, 0x4F60, 0x42, 0x4F60];
        let pattern = [0x4F60u16];
        assert_eq!(find_first_character_of(&pattern, &subject, 0), 1);
        assert_eq!(find_first_character_of(&pattern, &subject, 2), 3);
        let zeros = [0x41u16, 0, 0x42];
        assert_eq!(find_first_character_of(&[0u16], &zeros, 0), 1);
    }

    /// Проверяет сравнение шаблона и строки.
    #[test]
    fn char_compare() {
        assert!(char_compare_of(b"bc", b"bcd", 2));
        assert!(!char_compare_of(b"bc", b"bdd", 2));
        assert!(char_compare_of(&[0x41u16], b"A", 1));
    }

    /// Проверяет поиск одиночного символа и отказ при не-Latin1 шаблоне
    /// в однобайтной строке.
    #[test]
    fn single_char() {
        assert_eq!(single_char_search_of(b"c", b"abcabc", 0), 2);
        assert_eq!(single_char_search_of(b"c", b"abcabc", 3), 5);
        assert_eq!(single_char_search_of(&[0x4F60u16], b"abc", 0), -1);
    }

    /// Проверяет линейный поиск короткого шаблона.
    #[test]
    fn linear() {
        let subject = b"xxabcxx";
        assert_eq!(linear_search_of(b"abc", subject, 0), 2);
        assert_eq!(linear_search_of(b"xx", subject, 0), 0);
        assert_eq!(linear_search_of(b"abc", subject, 3), -1);
        assert_eq!(linear_search_of(b"ab", b"aab", 0), 1);
        assert_eq!(linear_search_of(b"zz", subject, 0), -1);
    }
}
