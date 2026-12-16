//! `String::IsEqualToImpl`/`IsConsStringEqualToImpl`/`HasOneBytePrefix`
//! (string-inl.h, string.cc) эталона R0: сравнение строки с вектором
//! символов по типу проверки.
//!
//! Вход: плоская строка, запрос и тип проверки (whole/prefix/no-length).
//! Выход: равно ли содержимое.
//! Зависимости: [`super::string_shape`], [`super::string`],
//! [`super::cons_string_iterator`], [`super::string_search`], аксессоры
//! sliced/thin, chars_slice последовательных строк.
//! Побочные эффекты: паника для внешних строк (данные у вызывающего слоя).
//! Безопасности: функции unsafe требуют валидные строки и части.


use super::cons_string_iterator::ConsStringIterator;
use super::seq_one_byte_string::chars_slice as one_byte_chars_slice;
use super::seq_two_byte_string::chars_slice as two_byte_chars_slice;
use super::sliced_string::{offset as sliced_offset, parent as sliced_parent};
use super::string::length;
use super::string_search::SearchChar;
use super::string_shape::{SpecificStringType, StringShape};
use super::tagged::{ConsString, String, Tagged};
use super::thin_string::actual as thin_actual;

/// Тип проверки равенства (EqualityType эталона).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum EqualityType {
    /// Длина строки равна длине запроса.
    WholeString,
    /// Длина строки не меньше запроса.
    Prefix,
    /// Длина уже проверена вызывающим.
    NoLengthCheck,
}

/// CompareCharsEqual: поэлементное сравнение с расширением до u16.
fn compare_chars_equal_of<A: SearchChar, B: SearchChar>(
    a: &[A],
    b: &[B],
    length: usize,
) -> bool {
    assert!(
        a.len() >= length && b.len() >= length,
        "CompareCharsEqual: длины покрывают окно"
    );
    for index in 0..length {
        if a[index].as_u16() != b[index].as_u16() {
            return false;
        }
    }
    true
}

/// IsConsStringEqualToImpl эталона: сегменты cons-дерева сравниваются с
/// остатком запроса.
///
/// Вход: `cons`; `str`.
/// Выход: равны ли сегменты запросу.
/// Зависимости: [`ConsStringIterator`], [`is_equal_to_impl_of`], [`length`].
/// Побочные эффекты: нет; паника при нарушении DCHECK.
///
/// # Safety
/// Cons и достижимые части обязаны быть валидными String; требование
/// безопасности.
pub unsafe fn is_cons_string_equal_to_impl_of<C: SearchChar>(
    cons: Tagged<ConsString>,
    str: &[C],
) -> bool {
    // SAFETY: контракт функции.
    unsafe {
        assert!(
            length(cons.unchecked_cast()) as usize >= str.len(),
            "IsConsStringEqualToImpl: длина не меньше запроса"
        );
        let mut iter = ConsStringIterator::new();
        iter.reset(Some(cons), 0);
        let mut remaining_pos = 0usize;
        let mut offset = 0u32;
        while let Some(segment) = iter.next(&mut offset) {
            assert_eq!(offset, 0, "IsConsStringEqualToImpl: offset_out ноль");
            let segment_length = length(segment) as usize;
            let remaining = &str[remaining_pos..];
            let len = std::cmp::min(segment_length, remaining.len());
            if !is_equal_to_impl_of(segment, &remaining[..len], EqualityType::NoLengthCheck) {
                return false;
            }
            remaining_pos += len;
            if remaining_pos == str.len() {
                break;
            }
        }
        assert_eq!(remaining_pos, str.len(), "IsConsStringEqualToImpl: остаток исчерпан");
        true
    }
}

/// IsEqualToImpl эталона: проверка длины по типу, затем обход строки
/// (нарезка накапливает смещение, thin разыменовывается, cons уходит в
/// обработчик) и сравнение с запросом.
///
/// Вход: `string`; `str`; `equality`.
/// Выход: равно ли содержимое.
/// Зависимости: [`length`], [`StringShape`], [`one_byte_chars_slice`],
/// [`two_byte_chars_slice`], [`sliced_offset`], [`sliced_parent`],
/// [`thin_actual`], [`is_cons_string_equal_to_impl_of`].
/// Побочные эффекты: паника для внешних строк и при нарушении проверок.
/// Отклонение: DCHECK_EQ для NoLengthCheck портирован как активная проверка
/// «не меньше» (GE): в cons-обработчике последний сегмент может быть длиннее
/// остатка запроса-префикса, и release-семантика эталона сравнивает
/// доступные символы.
///
/// # Safety
/// Строка и достижимые части обязаны быть валидными String; требование
/// безопасности.
pub unsafe fn is_equal_to_impl_of<C: SearchChar>(
    string: Tagged<String>,
    str: &[C],
    equality: EqualityType,
) -> bool {
    // SAFETY: контракт функции.
    unsafe {
        let len = str.len();
        match equality {
            EqualityType::WholeString => {
                if length(string) as usize != len {
                    return false;
                }
            }
            EqualityType::Prefix => {
                if (length(string) as usize) < len {
                    return false;
                }
            }
            EqualityType::NoLengthCheck => {
                assert!(
                    (length(string) as usize) >= len,
                    "IsEqualToImpl: NoLengthCheck покрывает окно"
                );
            }
        }
        let mut slice_offset = 0u32;
        let mut current = string;
        loop {
            match StringShape::new_from_string(current).specific_type() {
                SpecificStringType::SeqOneByte => {
                    let chars = one_byte_chars_slice(current.unchecked_cast());
                    return compare_chars_equal_of(&chars[slice_offset as usize..], str, len);
                }
                SpecificStringType::SeqTwoByte => {
                    let chars = two_byte_chars_slice(current.unchecked_cast());
                    return compare_chars_equal_of(&chars[slice_offset as usize..], str, len);
                }
                SpecificStringType::ExternalOneByte | SpecificStringType::ExternalTwoByte => {
                    panic!("IsEqualToImpl: данные внешней строки у вызывающего слоя")
                }
                SpecificStringType::Sliced => {
                    let slice = current.unchecked_cast();
                    slice_offset += sliced_offset(slice) as u32;
                    current = sliced_parent(slice);
                }
                SpecificStringType::Thin => {
                    current = thin_actual(current.unchecked_cast()).unchecked_cast();
                }
                SpecificStringType::Cons => {
                    assert_eq!(
                        slice_offset, 0,
                        "IsEqualToImpl: смещение нарезки нулевое для cons"
                    );
                    return is_cons_string_equal_to_impl_of(current.unchecked_cast(), str);
                }
            }
        }
    }
}

/// IsEqualTo<kWholeString> эталона: равенство всей строки запросу.
///
/// Вход: `string`; `str`. Выход: равны ли.
/// Зависимости: [`is_equal_to_impl_of`]. Побочные эффекты: см. там.
///
/// # Safety
/// Строка и достижимые части обязаны быть валидными String; требование
/// безопасности.
pub unsafe fn is_equal_to_of<C: SearchChar>(string: Tagged<String>, str: &[C]) -> bool {
    // SAFETY: контракт функции.
    unsafe { is_equal_to_impl_of(string, str, EqualityType::WholeString) }
}

/// IsOneByteEqualTo эталона: целое равенство однобайтному запросу.
///
/// Вход: `string`; `str`. Выход: равны ли.
/// Зависимости: [`is_equal_to_of`]. Побочные эффекты: см. там.
///
/// # Safety
/// Строка и достижимые части обязаны быть валидными String; требование
/// безопасности.
pub unsafe fn is_one_byte_equal_to_of(string: Tagged<String>, str: &[u8]) -> bool {
    // SAFETY: контракт функции.
    unsafe { is_equal_to_of(string, str) }
}

/// HasOneBytePrefix эталона: проверка префикса по однобайтному запросу.
///
/// Вход: `string`; `prefix`.
/// Выход: начинается ли строка с префикса.
/// Зависимости: [`is_equal_to_impl_of`].
/// Побочные эффекты: см. [`is_equal_to_impl_of`].
///
/// # Safety
/// Строка и достижимые части обязаны быть валидными String; требование
/// безопасности.
pub unsafe fn has_one_byte_prefix_of(string: Tagged<String>, prefix: &[u8]) -> bool {
    // SAFETY: контракт функции.
    unsafe { is_equal_to_impl_of(string, prefix, EqualityType::Prefix) }
}

#[cfg(test)]
mod tests {
    use super::super::cons_string::{K_CONS_STRING_FIRST_OFFSET, K_CONS_STRING_SECOND_OFFSET};
    use super::super::instance_type::{
        CONS_TWO_BYTE_STRING_TYPE, SEQ_ONE_BYTE_STRING_TYPE, SEQ_TWO_BYTE_STRING_TYPE,
        SLICED_ONE_BYTE_STRING_TYPE,
    };
    use super::super::map::set_instance_type;
    use super::super::map_word::MapWord;
    use super::super::seq_one_byte_string::seq_set_chars;
    use super::super::seq_two_byte_string::seq_set;
    use super::super::sliced_string::{set_offset, K_SLICED_STRING_PARENT_OFFSET};
    use super::super::string::set_length;
    use super::super::string_is_equal_to::*;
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

    /// Проверяет прямое сравнение: whole, prefix и обе кодировки.
    #[test]
    fn equal_to_direct() {
        with_map(SEQ_ONE_BYTE_STRING_TYPE, |map| {
            with_string(|string, base| {
                // SAFETY: карта и строка в валидных буферах.
                unsafe {
                    init_one_byte(string, base, map, b"abcdef");
                    assert!(is_equal_to_impl_of(string, b"abcdef", EqualityType::WholeString));
                    assert!(!is_equal_to_impl_of(string, b"abcde", EqualityType::WholeString));
                    assert!(is_equal_to_impl_of(string, b"abc", EqualityType::Prefix));
                    assert!(!is_equal_to_impl_of(string, b"abcdefg", EqualityType::Prefix));
                    assert!(has_one_byte_prefix_of(string, b"abc"));
                    assert!(!has_one_byte_prefix_of(string, b"abd"));
                }
            })
        });
        with_map(SEQ_TWO_BYTE_STRING_TYPE, |map| {
            with_string(|string, base| {
                // SAFETY: карта и строка в валидных буферах.
                unsafe {
                    std::ptr::write(base as *mut usize, MapWord::from_map(map).ptr());
                    set_length(string, 2);
                    seq_set(string.unchecked_cast(), 0, 0x41);
                    seq_set(string.unchecked_cast(), 1, 0x4F60);
                    assert!(is_equal_to_impl_of(string, &[0x41u16, 0x4F60], EqualityType::WholeString));
                    assert!(!is_equal_to_impl_of(string, &[0x41u16, 0x42], EqualityType::WholeString));
                    assert!(is_equal_to_impl_of(string, b"A", EqualityType::Prefix));
                }
            })
        });
    }

    /// Проверяет обёртки: целое равенство и однобайтное равенство.
    #[test]
    fn equal_to_wrappers() {
        with_map(SEQ_ONE_BYTE_STRING_TYPE, |map| {
            with_string(|string, base| {
                // SAFETY: карта и строка в валидных буферах.
                unsafe {
                    init_one_byte(string, base, map, b"abcdef");
                    assert!(is_equal_to_of(string, b"abcdef"));
                    assert!(!is_equal_to_of(string, b"abcde"));
                    assert!(is_one_byte_equal_to_of(string, b"abcdef"));
                    assert!(!is_one_byte_equal_to_of(string, b"abcdeg"));
                }
            })
        });
    }

    /// Проверяет DCHECK равенства длины NoLengthCheck.
    #[test]
    #[should_panic]
    fn no_length_check_mismatch_panics() {
        with_map(SEQ_ONE_BYTE_STRING_TYPE, |map| {
            with_string(|string, base| {
                // SAFETY: карта и строка в валидных буферах.
                unsafe {
                    init_one_byte(string, base, map, b"abc");
                    let _ = is_equal_to_impl_of(string, b"abcd", EqualityType::NoLengthCheck);
                }
            })
        });
    }

    /// Проверяет нарезку: смещение накапливается, сравнивается окно.
    #[test]
    fn equal_to_sliced() {
        with_map(SLICED_ONE_BYTE_STRING_TYPE, |slice_map| {
            with_map(SEQ_ONE_BYTE_STRING_TYPE, |parent_map| {
                with_string(|parent, parent_base| {
                    with_string(|slice, slice_base| {
                        // SAFETY: карты и строки в валидных буферах.
                        unsafe {
                            init_one_byte(parent, parent_base, parent_map, b"abcdef");
                            std::ptr::write(slice_base as *mut usize, MapWord::from_map(slice_map).ptr());
                            set_length(slice, 3);
                            std::ptr::write(
                                (slice_base + K_SLICED_STRING_PARENT_OFFSET) as *mut usize,
                                parent.ptr(),
                            );
                            set_offset(slice.unchecked_cast(), 2);
                            assert!(is_equal_to_impl_of(slice, b"cde", EqualityType::WholeString));
                            assert!(is_equal_to_impl_of(slice, b"cd", EqualityType::Prefix));
                            assert!(!is_equal_to_impl_of(slice, b"de", EqualityType::WholeString));
                        }
                    })
                })
            })
        });
    }

    /// Проверяет cons: сегменты сравниваются с остатком строки.
    #[test]
    fn equal_to_cons() {
        with_map(CONS_TWO_BYTE_STRING_TYPE, |cons_map| {
            with_map(SEQ_ONE_BYTE_STRING_TYPE, |leaf_map| {
                with_string(|left, left_base| {
                    with_string(|right, right_base| {
                        with_string(|cons, cons_base| {
                            // SAFETY: карты и строки в валидных буферах.
                            unsafe {
                                init_one_byte(left, left_base, leaf_map, b"ab");
                                init_one_byte(right, right_base, leaf_map, b"cd");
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
                                assert!(is_equal_to_impl_of(cons, b"abcd", EqualityType::WholeString));
                                assert!(is_equal_to_impl_of(cons, b"ab", EqualityType::Prefix));
                                assert!(is_equal_to_impl_of(cons, b"abc", EqualityType::Prefix));
                                assert!(!is_equal_to_impl_of(cons, b"abce", EqualityType::WholeString));
                            }
                        })
                    })
                })
            })
        });
    }
}
