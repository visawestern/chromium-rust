//! `String::IndexOf(Isolate*, receiver, search, start_index)` и
//! `ToValidIndex` (string.cc) эталона R0 поверх SearchString.
//!
//! Вход: плоские строки, начальный индекс и таблицы сдвигов вызывающего
//! слоя.
//! Выход: индекс найденного шаблона или −1 (пустой шаблон даёт
//! start_index).
//! Зависимости: [`super::string_search`], [`super::string_search_boyer_moore`],
//! [`super::string_get_flat_content`], [`super::string`].
//! Побочные эффекты: паника для внешних строк (данные у вызывающего слоя).
//! Flatten (мутирующая операция кучи) остаётся вызывающему: строки должны
//! быть уже плоскими.
//! Безопасности: функция unsafe требует валидные строки, части и таблицы.


use super::string::length;
use super::string_get_flat_content::{get_flat_content_of, FlatContentOutcome};
use super::string_search_boyer_moore::{search_of, SearchTables};
use super::tagged::{String, Tagged};

/// ToValidIndex эталона после PositiveNumberToUint32: индекс не больше
/// длины строки.
pub const fn to_valid_index_of(length: u32, index: u32) -> u32 {
    if index > length {
        length
    } else {
        index
    }
}

/// IndexOf эталона после Flatten: DCHECK границ как assert, пустой шаблон
/// даёт start_index, шаблон длиннее остатка даёт −1, затем
/// диспетчеризация SearchString по кодировкам приёмника и шаблона.
///
/// Вход: `receiver`; `search`; `start_index`; `tables`.
/// Выход: индекс или −1.
/// Зависимости: [`length`], [`get_flat_content_of`], [`search_of`].
/// Побочные эффекты: заполняет таблицы; паника для внешних строк.
///
/// # Safety
/// Строки обязаны быть валидными плоскими String, а таблицы достаточны
/// для шаблона; требование безопасности.
pub unsafe fn string_index_of(
    receiver: Tagged<String>,
    search: Tagged<String>,
    start_index: u32,
    tables: &mut SearchTables,
) -> i32 {
    // SAFETY: контракт функции.
    unsafe {
        assert!(
            start_index <= length(receiver),
            "IndexOf: start_index в пределах получателя"
        );
        let search_length = length(search);
        if search_length == 0 {
            return start_index as i32;
        }
        let receiver_length = length(receiver);
        if u64::from(start_index) + u64::from(search_length) > u64::from(receiver_length) {
            return -1;
        }
        let receiver_content = get_flat_content_of(receiver);
        let search_content = get_flat_content_of(search);
        let (FlatContentOutcome::Content(receiver_content), FlatContentOutcome::Content(search_content)) =
            (receiver_content, search_content)
        else {
            panic!("IndexOf: данные внешней строки у вызывающего слоя");
        };
        match (receiver_content.is_one_byte(), search_content.is_one_byte()) {
            (true, true) => search_of(
                search_content.to_one_byte_vector(),
                receiver_content.to_one_byte_vector(),
                start_index as i32,
                tables,
            ),
            (true, false) => search_of(
                search_content.to_uc16_vector(),
                receiver_content.to_one_byte_vector(),
                start_index as i32,
                tables,
            ),
            (false, true) => search_of(
                search_content.to_one_byte_vector(),
                receiver_content.to_uc16_vector(),
                start_index as i32,
                tables,
            ),
            (false, false) => search_of(
                search_content.to_uc16_vector(),
                receiver_content.to_uc16_vector(),
                start_index as i32,
                tables,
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
    use super::super::string_index_of::*;
    use super::super::string_search_boyer_moore::{start_of, SearchTables};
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

    /// Таблицы под шаблон длины `pattern_length`.
    fn with_tables<R>(pattern_length: usize, f: impl FnOnce(&mut SearchTables) -> R) -> R {
        let start = start_of(pattern_length as i32) as usize;
        let table_length = pattern_length - start + 1;
        let mut bad = vec![-1i32; 256];
        let mut good = vec![0i32; table_length];
        let mut suffix = vec![0i32; table_length];
        let mut tables = SearchTables {
            bad_char_occurrence: &mut bad,
            good_suffix_shift: &mut good,
            suffix_table: &mut suffix,
        };
        f(&mut tables)
    }

    /// Проверяет пустой шаблон, слишком длинный и границу start_index.
    #[test]
    fn index_of_ranges() {
        with_map(SEQ_ONE_BYTE_STRING_TYPE, |map| {
            with_string(|receiver, receiver_base| {
                with_string(|search, search_base| {
                    // SAFETY: карты и строки в валидных буферах.
                    unsafe {
                        init_one_byte(receiver, receiver_base, map, b"abc");
                        init_one_byte(search, search_base, map, b"");
                        with_tables(1, |tables| {
                            assert_eq!(string_index_of(receiver, search, 2, tables), 2);
                        });
                        init_one_byte(search, search_base, map, b"abcd");
                        with_tables(4, |tables| {
                            assert_eq!(string_index_of(receiver, search, 0, tables), -1);
                        });
                        init_one_byte(search, search_base, map, b"b");
                        with_tables(1, |tables| {
                            assert_eq!(string_index_of(receiver, search, 3, tables), -1);
                        });
                    }
                })
            })
        });
    }

    /// Проверяет DCHECK start_index не больше длины.
    #[test]
    #[should_panic]
    fn index_of_start_out_of_bounds_panics() {
        with_map(SEQ_ONE_BYTE_STRING_TYPE, |map| {
            with_string(|receiver, receiver_base| {
                with_string(|search, search_base| {
                    // SAFETY: карты и строки в валидных буферах.
                    unsafe {
                        init_one_byte(receiver, receiver_base, map, b"abc");
                        init_one_byte(search, search_base, map, b"a");
                        with_tables(1, |tables| {
                            let _ = string_index_of(receiver, search, 4, tables);
                        });
                    }
                })
            })
        });
    }

    /// Проверяет поиск в однобайтной строке со смещением.
    #[test]
    fn index_of_one_byte() {
        with_map(SEQ_ONE_BYTE_STRING_TYPE, |map| {
            with_string(|receiver, receiver_base| {
                with_string(|search, search_base| {
                    // SAFETY: карты и строки в валидных буферах.
                    unsafe {
                        init_one_byte(receiver, receiver_base, map, b"xxabcxxabc");
                        init_one_byte(search, search_base, map, b"abc");
                        with_tables(3, |tables| {
                            assert_eq!(string_index_of(receiver, search, 0, tables), 2);
                            assert_eq!(string_index_of(receiver, search, 3, tables), 7);
                            assert_eq!(string_index_of(receiver, search, 8, tables), -1);
                        });
                        init_one_byte(search, search_base, map, b"zzz");
                        with_tables(3, |tables| {
                            assert_eq!(string_index_of(receiver, search, 0, tables), -1);
                        });
                    }
                })
            })
        });
    }

    /// Проверяет смешанные кодировки приёмника и шаблона.
    #[test]
    fn index_of_mixed_encodings() {
        with_map(SEQ_TWO_BYTE_STRING_TYPE, |two_map| {
            with_map(SEQ_ONE_BYTE_STRING_TYPE, |one_map| {
                with_string(|receiver, receiver_base| {
                    with_string(|search, search_base| {
                        // SAFETY: карты и строки в валидных буферах.
                        unsafe {
                            init_two_byte(receiver, receiver_base, two_map, &[0x41, 0x42, 0x43]);
                            init_one_byte(search, search_base, one_map, b"BC");
                            with_tables(2, |tables| {
                                assert_eq!(string_index_of(receiver, search, 0, tables), 1);
                            });
                            init_one_byte(receiver, receiver_base, one_map, b"abc");
                            init_two_byte(search, search_base, two_map, &[0x4F60]);
                            // Не-Latin1 двухбайтный шаблон в однобайтном приёмнике
                            // не ищется (стратегия Fail).
                            with_tables(1, |tables| {
                                assert_eq!(string_index_of(receiver, search, 0, tables), -1);
                            });
                        }
                    })
                })
            })
        });
    }

    /// Проверяет внешнюю строку: данные у вызывающего слоя.
    #[test]
    #[should_panic]
    fn index_of_external_panics() {
        with_map(EXTERNAL_ONE_BYTE_STRING_TYPE, |external_map| {
            with_map(SEQ_ONE_BYTE_STRING_TYPE, |leaf_map| {
                with_string(|receiver, receiver_base| {
                    with_string(|search, search_base| {
                        // SAFETY: карты и строки в валидных буферах.
                        unsafe {
                            std::ptr::write(receiver_base as *mut usize, MapWord::from_map(external_map).ptr());
                            set_length(receiver, 2);
                            init_one_byte(search, search_base, leaf_map, b"a");
                            with_tables(1, |tables| {
                                let _ = string_index_of(receiver, search, 0, tables);
                            });
                        }
                    })
                })
            })
        });
    }
}
