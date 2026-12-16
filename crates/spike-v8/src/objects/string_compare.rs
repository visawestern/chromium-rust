//! `String::Compare` (string.cc) эталона R0: лексикографическое
//! сравнение строк после Flatten.
//!
//! Вход: две плоские строки вызывающего слоя.
//! Выход: [`ComparisonResult`] (меньше/равно/больше).
//! Зависимости: [`super::string`], [`super::string_get_flat_content`],
//! [`super::string_flat_content`].
//! Побочные эффекты: паника для внешних строк (данные у вызывающего слоя).
//! Flatten (мутирующая операция кучи) остаётся вызывающему: строки должны
//! быть уже плоскими.
//! Безопасности: функция unsafe требует валидные строки и части.


use super::string::{get_char_at, length};
use super::string_get_flat_content::{get_flat_content_of, FlatContentOutcome};
use super::tagged::{String, Tagged};

/// Результат сравнения строк (ComparisonResult эталона).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ComparisonResult {
    /// Первая строка меньше.
    LessThan,
    /// Строки равны.
    Equal,
    /// Первая строка больше.
    GreaterThan,
}

/// CompareChars: лексикографическое сравнение префикса с расширением
/// элементов до u16; возвращает −1/0/1.
fn compare_chars<A: Copy + Into<u16>, B: Copy + Into<u16>>(
    a: &[A],
    b: &[B],
    length: u32,
) -> i32 {
    assert!(
        a.len() >= length as usize && b.len() >= length as usize,
        "CompareChars: длины покрывают префикс"
    );
    for index in 0..length as usize {
        let left: u16 = a[index].into();
        let right: u16 = b[index].into();
        if left < right {
            return -1;
        }
        if left > right {
            return 1;
        }
    }
    0
}

/// Compare эталона: быстрые случаи (идентичность, пустые, первый символ),
/// затем плоское сравнение префикса с запоминанием результата по длинам.
///
/// Вход: `x`; `y` (плоские после Flatten).
/// Выход: [`ComparisonResult`].
/// Зависимости: [`length`], [`get_char_at`], [`get_flat_content_of`],
/// [`compare_chars`].
/// Побочные эффекты: паника для внешних строк.
///
/// # Safety
/// Обе строки и достижимые части обязаны быть валидными плоскими String;
/// требование безопасности.
pub unsafe fn compare_flat_of(x: Tagged<String>, y: Tagged<String>) -> ComparisonResult {
    // SAFETY: контракт функции.
    unsafe {
        if x.ptr() == y.ptr() {
            return ComparisonResult::Equal;
        }
        if length(y) == 0 {
            return if length(x) == 0 {
                ComparisonResult::Equal
            } else {
                ComparisonResult::GreaterThan
            };
        }
        if length(x) == 0 {
            return ComparisonResult::LessThan;
        }
        let first_difference = i32::from(get_char_at(x, 0)) - i32::from(get_char_at(y, 0));
        if first_difference < 0 {
            return ComparisonResult::LessThan;
        }
        if first_difference > 0 {
            return ComparisonResult::GreaterThan;
        }
        // Медленный случай: Flatten остаётся вызывающему.
        let mut result = ComparisonResult::Equal;
        let mut prefix_length = length(x);
        if length(y) < prefix_length {
            prefix_length = length(y);
            result = ComparisonResult::GreaterThan;
        } else if length(y) > prefix_length {
            result = ComparisonResult::LessThan;
        }
        let x_content = get_flat_content_of(x);
        let y_content = get_flat_content_of(y);
        let (FlatContentOutcome::Content(x_content), FlatContentOutcome::Content(y_content)) =
            (x_content, y_content)
        else {
            panic!("Compare: данные внешней строки у вызывающего слоя");
        };
        let r = if x_content.is_one_byte() {
            if y_content.is_one_byte() {
                compare_chars(
                    x_content.to_one_byte_vector(),
                    y_content.to_one_byte_vector(),
                    prefix_length,
                )
            } else {
                compare_chars(
                    x_content.to_one_byte_vector(),
                    y_content.to_uc16_vector(),
                    prefix_length,
                )
            }
        } else if y_content.is_one_byte() {
            compare_chars(
                x_content.to_uc16_vector(),
                y_content.to_one_byte_vector(),
                prefix_length,
            )
        } else {
            compare_chars(
                x_content.to_uc16_vector(),
                y_content.to_uc16_vector(),
                prefix_length,
            )
        };
        if r < 0 {
            result = ComparisonResult::LessThan;
        } else if r > 0 {
            result = ComparisonResult::GreaterThan;
        }
        result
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
    use super::super::string_compare::*;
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

    /// Проверяет быстрые случаи: идентичность, пустые строки и первый
    /// символ.
    #[test]
    fn compare_fast_cases() {
        with_map(SEQ_ONE_BYTE_STRING_TYPE, |map| {
            with_string(|one, one_base| {
                with_string(|two, two_base| {
                    // SAFETY: карты и строки в валидных буферах.
                    unsafe {
                        init_one_byte(one, one_base, map, b"a");
                        init_one_byte(two, two_base, map, b"");
                        assert_eq!(compare_flat_of(one, one), ComparisonResult::Equal);
                        assert_eq!(compare_flat_of(two, two), ComparisonResult::Equal);
                        assert_eq!(compare_flat_of(one, two), ComparisonResult::GreaterThan);
                        assert_eq!(compare_flat_of(two, one), ComparisonResult::LessThan);
                        init_one_byte(two, two_base, map, b"b");
                        assert_eq!(compare_flat_of(one, two), ComparisonResult::LessThan);
                        assert_eq!(compare_flat_of(two, one), ComparisonResult::GreaterThan);
                    }
                })
            })
        });
    }

    /// Проверяет медленный случай: префикс и длины.
    #[test]
    fn compare_prefix() {
        with_map(SEQ_ONE_BYTE_STRING_TYPE, |map| {
            with_string(|one, one_base| {
                with_string(|two, two_base| {
                    // SAFETY: карты и строки в валидных буферах.
                    unsafe {
                        init_one_byte(one, one_base, map, b"abc");
                        init_one_byte(two, two_base, map, b"abd");
                        assert_eq!(compare_flat_of(one, two), ComparisonResult::LessThan);
                        assert_eq!(compare_flat_of(two, one), ComparisonResult::GreaterThan);
                        init_one_byte(two, two_base, map, b"abcd");
                        assert_eq!(compare_flat_of(one, two), ComparisonResult::LessThan);
                        assert_eq!(compare_flat_of(two, one), ComparisonResult::GreaterThan);
                        init_one_byte(two, two_base, map, b"abc");
                        assert_eq!(compare_flat_of(one, two), ComparisonResult::Equal);
                    }
                })
            })
        });
    }

    /// Проверяет смешанные кодировки при равных и разных символах.
    #[test]
    fn compare_mixed_encodings() {
        with_map(SEQ_ONE_BYTE_STRING_TYPE, |one_map| {
            with_map(SEQ_TWO_BYTE_STRING_TYPE, |two_map| {
                with_string(|one, one_base| {
                    with_string(|two, two_base| {
                        // SAFETY: карты и строки в валидных буферах.
                        unsafe {
                            init_one_byte(one, one_base, one_map, b"AB");
                            std::ptr::write(two_base as *mut usize, MapWord::from_map(two_map).ptr());
                            set_length(two, 2);
                            seq_set(two.unchecked_cast(), 0, 0x41);
                            seq_set(two.unchecked_cast(), 1, 0x42);
                            assert_eq!(compare_flat_of(one, two), ComparisonResult::Equal);
                            seq_set(two.unchecked_cast(), 1, 0x43);
                            assert_eq!(compare_flat_of(one, two), ComparisonResult::LessThan);
                            assert_eq!(compare_flat_of(two, one), ComparisonResult::GreaterThan);
                        }
                    })
                })
            })
        });
    }

    /// Проверяет внешнюю строку: данные у вызывающего слоя.
    #[test]
    #[should_panic]
    fn compare_external_panics() {
        with_map(EXTERNAL_ONE_BYTE_STRING_TYPE, |external_map| {
            with_map(SEQ_ONE_BYTE_STRING_TYPE, |leaf_map| {
                with_string(|external, external_base| {
                    with_string(|flat, flat_base| {
                        // SAFETY: карты и строки в валидных буферах.
                        unsafe {
                            std::ptr::write(external_base as *mut usize, MapWord::from_map(external_map).ptr());
                            set_length(external, 2);
                            init_one_byte(flat, flat_base, leaf_map, b"ab");
                            let _ = compare_flat_of(external, flat);
                        }
                    })
                })
            })
        });
    }
}
