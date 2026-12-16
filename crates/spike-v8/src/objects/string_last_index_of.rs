//! `StringMatchBackwards` и ядро `String::LastIndexOf` (string.cc)
//! эталона R0.
//!
//! Вход: плоские строки приёмника и шаблона, стартовый индекс после
//! ToInteger/ToValidIndex вызывающего слоя.
//! Выход: последний индекс вхождения или −1.
//! Зависимости: [`super::string`], [`super::string_get_flat_content`],
//! [`super::string_search`].
//! Побочные эффекты: паника для внешних строк (данные у вызывающего слоя).
//! Flatten (мутирующая операция кучи) и приведение позиции остаются
//! вызывающему.
//! Безопасности: функция string_last_index_of unsafe требует валидные
//! строки и части.


use super::string::length;
use super::string_get_flat_content::{get_flat_content_of, FlatContentOutcome};
use super::string_search::SearchChar;
use super::tagged::{String, Tagged};

/// StringMatchBackwards эталона: последнее вхождение шаблона не позже
/// `idx`; для однобайтной строки и не-Latin1 двухбайтного шаблона поиск
/// невозможен. `idx` может быть отрицательным (шаблон длиннее строки),
/// тогда поиск сразу завершается.
pub fn string_match_backwards_of<S: SearchChar, P: SearchChar>(
    subject: &[S],
    pattern: &[P],
    idx: i32,
) -> i32 {
    let pattern_length = pattern.len() as i32;
    assert!(pattern_length >= 1, "StringMatchBackwards: шаблон не пуст");
    assert!(
        idx + pattern_length <= subject.len() as i32,
        "StringMatchBackwards: окно в пределах строки"
    );
    if S::char_size() == 1 && P::char_size() > 1 {
        for c in pattern {
            if c.as_u16() > 0xFF {
                return -1;
            }
        }
    }
    let pattern_first_char = pattern[0];
    let mut i = idx;
    while i >= 0 {
        if subject[i as usize].as_u16() == pattern_first_char.as_u16() {
            let mut j = 1usize;
            while j < pattern.len() {
                if pattern[j].as_u16() != subject[i as usize + j].as_u16() {
                    break;
                }
                j += 1;
            }
            if j == pattern.len() {
                return i;
            }
        }
        i -= 1;
    }
    -1
}

/// LastIndexOf-ядро эталона после вычисления start_index вызывающим
/// слоем (ToInteger/NaN/ToValidIndex): ограничение старта длиной,
/// пустой шаблон и диспетчеризация обратного поиска по кодировкам.
///
/// Вход: `receiver`; `search`; `start_index`.
/// Выход: последний индекс или −1.
/// Зависимости: [`length`], [`get_flat_content_of`],
/// [`string_match_backwards_of`].
/// Побочные эффекты: паника для внешних строк.
///
/// # Safety
/// Строки обязаны быть валидными плоскими String; требование безопасности.
pub unsafe fn string_last_index_of(
    receiver: Tagged<String>,
    search: Tagged<String>,
    start_index: u32,
) -> i32 {
    // SAFETY: контракт функции.
    unsafe {
        let mut start_index = start_index;
        let pattern_length = length(search);
        let receiver_length = length(receiver);
        if u64::from(start_index) + u64::from(pattern_length) > u64::from(receiver_length) {
            start_index = receiver_length.wrapping_sub(pattern_length);
        }
        if pattern_length == 0 {
            return start_index as i32;
        }
        let receiver_content = get_flat_content_of(receiver);
        let search_content = get_flat_content_of(search);
        let (FlatContentOutcome::Content(receiver_content), FlatContentOutcome::Content(search_content)) =
            (receiver_content, search_content)
        else {
            panic!("LastIndexOf: данные внешней строки у вызывающего слоя");
        };
        let idx = start_index as i32;
        match (receiver_content.is_one_byte(), search_content.is_one_byte()) {
            (true, true) => string_match_backwards_of(
                receiver_content.to_one_byte_vector(),
                search_content.to_one_byte_vector(),
                idx,
            ),
            (true, false) => string_match_backwards_of(
                receiver_content.to_one_byte_vector(),
                search_content.to_uc16_vector(),
                idx,
            ),
            (false, true) => string_match_backwards_of(
                receiver_content.to_uc16_vector(),
                search_content.to_one_byte_vector(),
                idx,
            ),
            (false, false) => string_match_backwards_of(
                receiver_content.to_uc16_vector(),
                search_content.to_uc16_vector(),
                idx,
            ),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::super::instance_type::{
        EXTERNAL_ONE_BYTE_STRING_TYPE, SEQ_ONE_BYTE_STRING_TYPE, SEQ_TWO_BYTE_STRING_TYPE,
    };
    use super::super::map::set_instance_type;
    use super::super::map_word::MapWord;
    use super::super::seq_one_byte_string::seq_set_chars;
    use super::super::seq_two_byte_string::seq_set;
    use super::super::string::set_length;
    use super::super::string_last_index_of::*;
    use super::super::tagged::{Map, String, Tagged};

    /// Выровненный буфер строки на 48 байт.
    #[repr(align(8))]
    struct StringBuffer([u8; 48]);

    /// Выровненный буфер карты на 72 байта.
    #[repr(align(8))]
    struct MapBytes([u8; 72]);

    /// Создаёт карту заданного типа и отдаёт замыканию.
    fn with_map<R>(instance_type: u16, f: impl FnOnce(Tagged<Map>) -> R) -> R {
        let mut buf = MapBytes([0u8; 72]);
        let map = Tagged::<Map>::from_heap_address(std::ptr::addr_of_mut!(buf.0) as usize);
        // SAFETY: карта внутри валидного выровненного буфера.
        unsafe { set_instance_type(map, instance_type) };
        f(map)
    }

    /// Создаёт строку в буфере и отдаёт замыканию её и адрес буфера.
    fn with_string<R>(f: impl FnOnce(Tagged<String>, usize) -> R) -> R {
        let mut buf = StringBuffer([0u8; 48]);
        let base = std::ptr::addr_of_mut!(buf.0) as usize;
        let string = Tagged::<String>::from_heap_address(base);
        f(string, base)
    }

    /// Инициализирует однобайтную строку.
    ///
    /// # Safety
    /// Буфер строки обязан быть валидным. Требование безопасности.
    unsafe fn init_one_byte(string: Tagged<String>, base: usize, map: Tagged<Map>, chars: &[u8]) {
        // SAFETY: буфер строки валиден.
        unsafe {
            std::ptr::write(base as *mut usize, MapWord::from_map(map).ptr());
            set_length(string, chars.len() as u32);
            seq_set_chars(string.unchecked_cast(), 0, chars);
        }
    }

    /// Инициализирует двухбайтную строку.
    ///
    /// # Safety
    /// Буфер строки обязан быть валидным. Требование безопасности.
    unsafe fn init_two_byte(string: Tagged<String>, base: usize, map: Tagged<Map>, chars: &[u16]) {
        // SAFETY: буфер строки валиден.
        unsafe {
            std::ptr::write(base as *mut usize, MapWord::from_map(map).ptr());
            set_length(string, chars.len() as u32);
            for (index, c) in chars.iter().enumerate() {
                seq_set(string.unchecked_cast(), index as u32, *c);
            }
        }
    }

    /// Проверяет обратный поиск по срезу: последнее вхождение до idx.
    #[test]
    fn match_backwards() {
        let subject = b"abab";
        assert_eq!(string_match_backwards_of(subject, b"ab", 2), 2);
        assert_eq!(string_match_backwards_of(subject, b"ab", 1), 0);
        assert_eq!(string_match_backwards_of(subject, b"ba", 2), 1);
        assert_eq!(string_match_backwards_of(subject, b"zz", 2), -1);
        // Шаблон длиннее строки: индекс отрицательный, поиска нет.
        assert_eq!(string_match_backwards_of(b"abc", b"abcd", -1), -1);
    }

    /// Проверяет смешанные ширины: не-Latin1 шаблон не ищется в
    /// однобайтной строке, Latin1 ищется.
    #[test]
    fn match_backwards_mixed() {
        let subject = [0x41u16, 0x42, 0x41, 0x42];
        assert_eq!(string_match_backwards_of(&subject, b"AB", 2), 2);
        let subject_one = b"ABAB";
        assert_eq!(string_match_backwards_of(subject_one, &[0x41u16, 0x42], 2), 2);
        assert_eq!(string_match_backwards_of(subject_one, &[0x4F60u16], 3), -1);
    }

    /// Проверяет LastIndexOf-ядро: ограничение старта, пустой шаблон и
    /// отсутствие.
    #[test]
    fn last_index_of() {
        with_map(SEQ_ONE_BYTE_STRING_TYPE, |map| {
            with_string(|receiver, receiver_base| {
                with_string(|search, search_base| {
                    // SAFETY: карты и строки в валидных буферах.
                    unsafe {
                        init_one_byte(receiver, receiver_base, map, b"abcabc");
                        init_one_byte(search, search_base, map, b"abc");
                        assert_eq!(string_last_index_of(receiver, search, 5), 3);
                        assert_eq!(string_last_index_of(receiver, search, 2), 0);
                        init_one_byte(search, search_base, map, b"");
                        assert_eq!(string_last_index_of(receiver, search, 4), 4);
                        init_one_byte(search, search_base, map, b"abcd");
                        assert_eq!(string_last_index_of(receiver, search, 6), -1);
                        init_one_byte(search, search_base, map, b"zzz");
                        assert_eq!(string_last_index_of(receiver, search, 6), -1);
                    }
                })
            })
        });
    }

    /// Проверяет LastIndexOf для двухбайтного приёмника.
    #[test]
    fn last_index_of_two_byte() {
        with_map(SEQ_TWO_BYTE_STRING_TYPE, |two_map| {
            with_map(SEQ_ONE_BYTE_STRING_TYPE, |one_map| {
                with_string(|receiver, receiver_base| {
                    with_string(|search, search_base| {
                        // SAFETY: карты и строки в валидных буферах.
                        unsafe {
                            init_two_byte(receiver, receiver_base, two_map, &[0x41, 0x42, 0x41, 0x42]);
                            init_one_byte(search, search_base, one_map, b"AB");
                            assert_eq!(string_last_index_of(receiver, search, 3), 2);
                        }
                    })
                })
            })
        });
    }

    /// Проверяет внешнюю строку: данные у вызывающего слоя.
    #[test]
    #[should_panic]
    fn last_index_of_external_panics() {
        with_map(EXTERNAL_ONE_BYTE_STRING_TYPE, |external_map| {
            with_map(SEQ_ONE_BYTE_STRING_TYPE, |leaf_map| {
                with_string(|receiver, receiver_base| {
                    with_string(|search, search_base| {
                        // SAFETY: карты и строки в валидных буферах.
                        unsafe {
                            std::ptr::write(receiver_base as *mut usize, MapWord::from_map(external_map).ptr());
                            set_length(receiver, 2);
                            init_one_byte(search, search_base, leaf_map, b"a");
                            let _ = string_last_index_of(receiver, search, 1);
                        }
                    })
                })
            })
        });
    }
}
