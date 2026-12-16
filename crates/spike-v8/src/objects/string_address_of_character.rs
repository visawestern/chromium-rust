//! `String::AddressOfCharacterAt` (string.cc) эталона R0: байтовый адрес
//! символа плоской строки после разрешения cons/sliced/thin.
//!
//! Вход: строка и индекс символа.
//! Выход: адрес как usize (для двухбайтной строки — адрес uc16,
//! приведённый к байтовому указателю, как reinterpret_cast эталона).
//! Зависимости: [`super::string`], [`super::string_shape`],
//! аксессоры cons/sliced/thin, [`super::seq_one_byte_string`],
//! [`super::seq_two_byte_string`].
//! Побочные эффекты: паника для не-плоской строки, индекса вне строки и
//! внешних строк (данные у вызывающего слоя).
//! Безопасности: функция unsafe требует валидную строку.


use super::cons_string::first as cons_first;
use super::seq_one_byte_string::chars_address as one_byte_chars_address;
use super::seq_two_byte_string::chars_address as two_byte_chars_address;
use super::sliced_string::{offset as sliced_offset, parent as sliced_parent};
use super::string::{is_flat, length};
use super::string_shape::{SpecificStringType, StringShape};
use super::tagged::{String, Tagged};
use super::thin_string::actual as thin_actual;

/// AddressOfCharacterAt эталона: DCHECK плоской строки, разрешение
/// cons (first), sliced (offset + parent) и thin (actual), CHECK индекса
/// и диспетчеризация адреса.
///
/// Вход: `string`; `start_index`.
/// Выход: байтовый адрес символа.
/// Зависимости: [`is_flat`], [`length`], [`StringShape`], [`cons_first`],
/// [`sliced_offset`], [`sliced_parent`], [`thin_actual`],
/// [`one_byte_chars_address`], [`two_byte_chars_address`].
/// Побочные эффекты: см. документацию модуля.
///
/// # Safety
/// Строка и достижимые части обязаны быть валидными String; требование
/// безопасности.
pub unsafe fn address_of_character_at_of(string: Tagged<String>, start_index: u32) -> usize {
    // SAFETY: контракт функции.
    unsafe {
        assert!(is_flat(string), "AddressOfCharacterAt: строка плоская");
        let mut subject = string;
        let mut start_index = start_index;
        let mut shape = StringShape::new_from_string(subject);
        if shape.is_cons() {
            subject = cons_first(subject.unchecked_cast());
            shape = StringShape::new_from_string(subject);
        } else if shape.is_sliced() {
            start_index += sliced_offset(subject.unchecked_cast()) as u32;
            subject = sliced_parent(subject.unchecked_cast());
            shape = StringShape::new_from_string(subject);
        }
        if shape.is_thin() {
            subject = thin_actual(subject.unchecked_cast()).unchecked_cast();
            shape = StringShape::new_from_string(subject);
        }
        // CHECK_LE(0, start_index) тривиален для u32.
        assert!(
            start_index <= length(subject),
            "AddressOfCharacterAt: индекс в пределах строки"
        );
        match shape.specific_type() {
            SpecificStringType::SeqOneByte => {
                one_byte_chars_address(subject.unchecked_cast()) + start_index as usize
            }
            SpecificStringType::SeqTwoByte => {
                two_byte_chars_address(subject.unchecked_cast()) + start_index as usize * 2
            }
            SpecificStringType::ExternalOneByte | SpecificStringType::ExternalTwoByte => {
                panic!("AddressOfCharacterAt: данные внешней строки у вызывающего слоя")
            }
            _ => panic!("AddressOfCharacterAt: UNREACHABLE"),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::super::instance_type::{
        CONS_TWO_BYTE_STRING_TYPE, EXTERNAL_ONE_BYTE_STRING_TYPE, SEQ_ONE_BYTE_STRING_TYPE,
        SEQ_TWO_BYTE_STRING_TYPE, SLICED_ONE_BYTE_STRING_TYPE, THIN_TWO_BYTE_STRING_TYPE,
    };
    use super::super::map::set_instance_type;
    use super::super::map_word::MapWord;
    use super::super::seq_one_byte_string::chars_address as one_byte_chars_address;
    use super::super::seq_two_byte_string::chars_address as two_byte_chars_address;
    use super::super::sliced_string::{set_offset, K_SLICED_STRING_PARENT_OFFSET};
    use super::super::string::set_length;
    use super::super::string_address_of_character::*;
    use super::super::tagged::{Map, String, Tagged};
    use super::super::thin_string::K_THIN_STRING_ACTUAL_OFFSET;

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

    /// Проверяет адрес символа последовательных строк: байтовый адрес
    /// для одной кодировки и двухбайтный шаг для другой.
    #[test]
    fn addresses_sequential() {
        with_map(SEQ_ONE_BYTE_STRING_TYPE, |map| {
            with_string(|string, base| {
                // SAFETY: карта и строка в валидных буферах.
                unsafe {
                    std::ptr::write(base as *mut usize, MapWord::from_map(map).ptr());
                    set_length(string, 6);
                    assert_eq!(
                        address_of_character_at_of(string, 2),
                        one_byte_chars_address(string.unchecked_cast()) + 2
                    );
                }
            })
        });
        with_map(SEQ_TWO_BYTE_STRING_TYPE, |map| {
            with_string(|string, base| {
                // SAFETY: карта и строка в валидных буферах.
                unsafe {
                    std::ptr::write(base as *mut usize, MapWord::from_map(map).ptr());
                    set_length(string, 4);
                    assert_eq!(
                        address_of_character_at_of(string, 3),
                        two_byte_chars_address(string.unchecked_cast()) + 6
                    );
                }
            })
        });
    }

    /// Проверяет разрешение нарезки (смещение+родитель) и тонкой строки
    /// (actual).
    #[test]
    fn addresses_sliced_and_thin() {
        with_map(SLICED_ONE_BYTE_STRING_TYPE, |slice_map| {
            with_map(SEQ_ONE_BYTE_STRING_TYPE, |parent_map| {
                with_string(|parent, parent_base| {
                    with_string(|slice, slice_base| {
                        // SAFETY: карты и строки в валидных буферах.
                        unsafe {
                            std::ptr::write(parent_base as *mut usize, MapWord::from_map(parent_map).ptr());
                            set_length(parent, 5);
                            std::ptr::write(slice_base as *mut usize, MapWord::from_map(slice_map).ptr());
                            set_length(slice, 4);
                            std::ptr::write(
                                (slice_base + K_SLICED_STRING_PARENT_OFFSET) as *mut usize,
                                parent.ptr(),
                            );
                            set_offset(slice.unchecked_cast(), 1);
                            assert_eq!(
                                address_of_character_at_of(slice, 2),
                                one_byte_chars_address(parent.unchecked_cast()) + 3
                            );
                        }
                    })
                })
            })
        });
        with_map(THIN_TWO_BYTE_STRING_TYPE, |thin_map| {
            with_map(SEQ_TWO_BYTE_STRING_TYPE, |actual_map| {
                with_string(|actual, actual_base| {
                    with_string(|thin, thin_base| {
                        // SAFETY: карты и строки в валидных буферах.
                        unsafe {
                            std::ptr::write(actual_base as *mut usize, MapWord::from_map(actual_map).ptr());
                            set_length(actual, 3);
                            std::ptr::write(thin_base as *mut usize, MapWord::from_map(thin_map).ptr());
                            set_length(thin, 3);
                            std::ptr::write(
                                (thin_base + K_THIN_STRING_ACTUAL_OFFSET) as *mut usize,
                                actual.ptr(),
                            );
                            assert_eq!(
                                address_of_character_at_of(thin, 1),
                                two_byte_chars_address(actual.unchecked_cast()) + 2
                            );
                        }
                    })
                })
            })
        });
    }

    /// Проверяет плоскую cons: адрес в первой части.
    #[test]
    fn addresses_cons_first() {
        with_map(CONS_TWO_BYTE_STRING_TYPE, |cons_map| {
            with_map(SEQ_ONE_BYTE_STRING_TYPE, |leaf_map| {
                with_string(|left, left_base| {
                    with_string(|empty, empty_base| {
                        with_string(|cons, cons_base| {
                            // SAFETY: карты и строки в валидных буферах.
                            unsafe {
                                std::ptr::write(left_base as *mut usize, MapWord::from_map(leaf_map).ptr());
                                set_length(left, 3);
                                std::ptr::write(empty_base as *mut usize, MapWord::from_map(leaf_map).ptr());
                                set_length(empty, 0);
                                std::ptr::write(cons_base as *mut usize, MapWord::from_map(cons_map).ptr());
                                set_length(cons, 3);
                                std::ptr::write(
                                    (cons_base + super::super::cons_string::K_CONS_STRING_FIRST_OFFSET) as *mut usize,
                                    left.ptr(),
                                );
                                std::ptr::write(
                                    (cons_base + super::super::cons_string::K_CONS_STRING_SECOND_OFFSET) as *mut usize,
                                    empty.ptr(),
                                );
                                assert_eq!(
                                    address_of_character_at_of(cons, 1),
                                    one_byte_chars_address(left.unchecked_cast()) + 1
                                );
                            }
                        })
                    })
                })
            })
        });
    }

    /// Проверяет DCHECK плоской строки для неплоской cons.
    #[test]
    #[should_panic]
    fn non_flat_panics() {
        with_map(CONS_TWO_BYTE_STRING_TYPE, |cons_map| {
            with_map(SEQ_ONE_BYTE_STRING_TYPE, |leaf_map| {
                with_string(|left, left_base| {
                    with_string(|right, right_base| {
                        with_string(|cons, cons_base| {
                            // SAFETY: карты и строки в валидных буферах.
                            unsafe {
                                std::ptr::write(left_base as *mut usize, MapWord::from_map(leaf_map).ptr());
                                set_length(left, 2);
                                std::ptr::write(right_base as *mut usize, MapWord::from_map(leaf_map).ptr());
                                set_length(right, 1);
                                std::ptr::write(cons_base as *mut usize, MapWord::from_map(cons_map).ptr());
                                set_length(cons, 3);
                                std::ptr::write(
                                    (cons_base + super::super::cons_string::K_CONS_STRING_FIRST_OFFSET) as *mut usize,
                                    left.ptr(),
                                );
                                std::ptr::write(
                                    (cons_base + super::super::cons_string::K_CONS_STRING_SECOND_OFFSET) as *mut usize,
                                    right.ptr(),
                                );
                                let _ = address_of_character_at_of(cons, 0);
                            }
                        })
                    })
                })
            })
        });
    }

    /// Проверяет CHECK границы индекса.
    #[test]
    #[should_panic]
    fn index_out_of_bounds_panics() {
        with_map(SEQ_ONE_BYTE_STRING_TYPE, |map| {
            with_string(|string, base| {
                // SAFETY: карта и строка в валидных буферах.
                unsafe {
                    std::ptr::write(base as *mut usize, MapWord::from_map(map).ptr());
                    set_length(string, 3);
                    let _ = address_of_character_at_of(string, 4);
                }
            })
        });
    }

    /// Проверяет внешнюю строку: данные у вызывающего слоя.
    #[test]
    #[should_panic]
    fn external_panics() {
        with_map(EXTERNAL_ONE_BYTE_STRING_TYPE, |map| {
            with_string(|string, base| {
                // SAFETY: карта и строка в валидных буферах.
                unsafe {
                    std::ptr::write(base as *mut usize, MapWord::from_map(map).ptr());
                    set_length(string, 2);
                    let _ = address_of_character_at_of(string, 0);
                }
            })
        });
    }
}
