//! `String::PrintOn` (string.cc) эталона R0: последовательность символов
//! строки для печати.
//!
//! Вход: строка вызывающего слоя.
//! Выход: байты Get(i), усечённые до char (как %c и ostream.put).
//! Зависимости: [`super::string`].
//! Побочные эффекты: паника для внешних строк (данные у вызывающего слоя).
//! Сама печать в FILE* или ostream остаётся вызывающему.
//! Безопасности: функция unsafe требует валидную строку.


use super::string::{get_char_at, length};
use super::tagged::{String, Tagged};

/// PrintOn эталона (обе перегрузки): символы строки по одному,
/// усечённые до байта.
///
/// Вход: `string`. Выход: байты для печати.
/// Зависимости: [`length`], [`get_char_at`].
/// Побочные эффекты: паника для внешних строк.
///
/// # Safety
/// Строка и достижимые части обязаны быть валидными String; требование
/// безопасности.
pub unsafe fn print_on_bytes_of(string: Tagged<String>) -> Vec<u8> {
    // SAFETY: контракт функции.
    unsafe {
        let total = length(string);
        let mut bytes = Vec::with_capacity(total as usize);
        for index in 0..total {
            bytes.push(get_char_at(string, index) as u8);
        }
        bytes
    }
}

#[cfg(test)]
mod tests {
    use super::super::cons_string::{K_CONS_STRING_FIRST_OFFSET, K_CONS_STRING_SECOND_OFFSET};
    use super::super::instance_type::{CONS_TWO_BYTE_STRING_TYPE, SEQ_ONE_BYTE_STRING_TYPE, SEQ_TWO_BYTE_STRING_TYPE};
    use super::super::map::set_instance_type;
    use super::super::map_word::MapWord;
    use super::super::seq_one_byte_string::seq_set_chars;
    use super::super::seq_two_byte_string::seq_set;
    use super::super::string::set_length;
    use super::super::string_print_on::*;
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

    /// Проверяет печать последовательных строк: однобайтные как есть,
    /// двухбайтные усекаются до char.
    #[test]
    fn print_on_sequential() {
        with_map(SEQ_ONE_BYTE_STRING_TYPE, |map| {
            with_string(|string, base| {
                // SAFETY: карта и строка в валидных буферах.
                unsafe {
                    std::ptr::write(base as *mut usize, MapWord::from_map(map).ptr());
                    set_length(string, 3);
                    seq_set_chars(string.unchecked_cast(), 0, b"abc");
                    assert_eq!(print_on_bytes_of(string), b"abc".to_vec());
                    set_length(string, 0);
                    assert!(print_on_bytes_of(string).is_empty());
                }
            })
        });
        with_map(SEQ_TWO_BYTE_STRING_TYPE, |map| {
            with_string(|string, base| {
                // SAFETY: карта и строка в валидных буферах.
                unsafe {
                    std::ptr::write(base as *mut usize, MapWord::from_map(map).ptr());
                    set_length(string, 2);
                    seq_set(string.unchecked_cast(), 0, 0x4F60);
                    seq_set(string.unchecked_cast(), 1, 0x0141);
                    assert_eq!(print_on_bytes_of(string), vec![0x60, 0x41]);
                }
            })
        });
    }

    /// Проверяет печать cons-дерева: последовательность символов.
    #[test]
    fn print_on_cons() {
        with_map(CONS_TWO_BYTE_STRING_TYPE, |cons_map| {
            with_map(SEQ_ONE_BYTE_STRING_TYPE, |leaf_map| {
                with_string(|left, left_base| {
                    with_string(|right, right_base| {
                        with_string(|cons, cons_base| {
                            // SAFETY: карты и строки в валидных буферах.
                            unsafe {
                                std::ptr::write(left_base as *mut usize, MapWord::from_map(leaf_map).ptr());
                                set_length(left, 2);
                                seq_set_chars(left.unchecked_cast(), 0, b"ab");
                                std::ptr::write(right_base as *mut usize, MapWord::from_map(leaf_map).ptr());
                                set_length(right, 2);
                                seq_set_chars(right.unchecked_cast(), 0, b"cd");
                                std::ptr::write(cons_base as *mut usize, MapWord::from_map(cons_map).ptr());
                                set_length(cons, 4);
                                std::ptr::write(
                                    (cons_base + K_CONS_STRING_FIRST_OFFSET) as *mut usize,
                                    left.ptr(),
                                );
                                std::ptr::write(
                                    (cons_base + K_CONS_STRING_SECOND_OFFSET) as *mut usize,
                                    right.ptr(),
                                );
                                assert_eq!(print_on_bytes_of(cons), b"abcd".to_vec());
                            }
                        })
                    })
                })
            })
        });
    }
}
