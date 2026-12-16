//! `String::VisitFlat` (string-inl.h) эталона R0: посещение плоской
//! части строки с накоплением смещения нарезки.
//!
//! Вход: строка и начальное смещение.
//! Выход: вид посещённого содержимого (последовательное окно обеих
//! кодировок, внешняя строка-маркер или cons для продолжения итератором).
//! Зависимости: [`super::string_shape`], [`super::string`],
//! [`super::sliced_string`], [`super::thin_string`], chars_address
//! последовательных строк.
//! Побочные эффекты: нет; вызов посетителя и внешние данные остаются
//! вызывающему.
//! Безопасности: функция unsafe требует валидную строку и части.


use super::seq_one_byte_string::chars_address as one_byte_chars_address;
use super::seq_two_byte_string::chars_address as two_byte_chars_address;
use super::sliced_string::{offset as sliced_offset, parent as sliced_parent};
use super::string::length;
use super::string_shape::{SpecificStringType, StringShape};
use super::tagged::{ConsString, String, Tagged};
use super::thin_string::actual as thin_actual;

/// Исход VisitFlat: вид посещённого содержимого.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum VisitFlatOutcome {
    /// Посетителю передан однобайтный диапазон.
    OneByte {
        /// Адрес первого символа окна.
        start: usize,
        /// Длина окна.
        length: u32,
    },
    /// Посетителю передан двухбайтный диапазон.
    TwoByte {
        /// Адрес первого символа окна.
        start: usize,
        /// Длина окна.
        length: u32,
    },
    /// Внешняя однобайтная строка: указатель данных у вызывающего.
    ExternalOneByte {
        /// Длина окна.
        length: u32,
    },
    /// Внешняя двухбайтная строка: указатель данных у вызывающего.
    ExternalTwoByte {
        /// Длина окна.
        length: u32,
    },
    /// Cons-строка: продолжить ConsStringIterator-ом.
    Cons(Tagged<ConsString>),
}

/// VisitFlat эталона: цикл по конкретному типу; последовательные и
/// внешние строки завершают посещение, нарезка накапливает смещение и
/// идёт к родителю, тонкая идёт к actual, cons возвращается.
///
/// Вход: `string`; `offset`. Выход: [`VisitFlatOutcome`].
/// Зависимости: [`StringShape::specific_type`], [`length`],
/// [`sliced_offset`], [`sliced_parent`], [`thin_actual`],
/// [`one_byte_chars_address`], [`two_byte_chars_address`].
/// Побочные эффекты: паника при смещении больше длины.
///
/// # Safety
/// Строка и достижимые части обязаны быть валидными String; требование
/// безопасности.
pub unsafe fn visit_flat_of(string: Tagged<String>, offset: u32) -> VisitFlatOutcome {
    // SAFETY: контракт функции — валидная строка и части.
    unsafe {
        let mut current = string;
        let mut slice_offset = offset;
        let total_length = length(string);
        assert!(offset <= total_length, "VisitFlat: смещение не больше длины");
        loop {
            let shape = StringShape::new_from_string(current);
            match shape.specific_type() {
                SpecificStringType::SeqOneByte => {
                    return VisitFlatOutcome::OneByte {
                        start: one_byte_chars_address(current.unchecked_cast())
                            + slice_offset as usize,
                        length: total_length - offset,
                    }
                }
                SpecificStringType::SeqTwoByte => {
                    return VisitFlatOutcome::TwoByte {
                        start: two_byte_chars_address(current.unchecked_cast())
                            + slice_offset as usize * 2,
                        length: total_length - offset,
                    }
                }
                SpecificStringType::ExternalOneByte => {
                    return VisitFlatOutcome::ExternalOneByte {
                        length: total_length - offset,
                    }
                }
                SpecificStringType::ExternalTwoByte => {
                    return VisitFlatOutcome::ExternalTwoByte {
                        length: total_length - offset,
                    }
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
                    return VisitFlatOutcome::Cons(current.unchecked_cast())
                }
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::super::cons_string::K_CONS_STRING_FIRST_OFFSET;
    use super::super::instance_type::{
        CONS_TWO_BYTE_STRING_TYPE, EXTERNAL_ONE_BYTE_STRING_TYPE, SEQ_ONE_BYTE_STRING_TYPE,
        SEQ_TWO_BYTE_STRING_TYPE, SLICED_ONE_BYTE_STRING_TYPE, THIN_TWO_BYTE_STRING_TYPE,
    };
    use super::super::map::set_instance_type;
    use super::super::map_word::MapWord;
    use super::super::seq_one_byte_string::chars_address;
    use super::super::sliced_string::{set_offset, K_SLICED_STRING_PARENT_OFFSET};
    use super::super::string::set_length;
    use super::super::string_visit_flat::*;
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

    /// Проверяет прямое посещение последовательных строк с ненулевым
    /// смещением: окно начинается со смещения, длина уменьшается.
    #[test]
    fn visits_sequential() {
        with_map(SEQ_ONE_BYTE_STRING_TYPE, |map| {
            with_string(|string, base| {
                // SAFETY: карта и строка внутри валидных буферов.
                unsafe {
                    std::ptr::write(base as *mut usize, MapWord::from_map(map).ptr());
                    set_length(string, 6);
                    assert_eq!(
                        visit_flat_of(string, 2),
                        VisitFlatOutcome::OneByte {
                            start: chars_address(string.unchecked_cast()) + 2,
                            length: 4
                        }
                    );
                }
            })
        });
        with_map(SEQ_TWO_BYTE_STRING_TYPE, |map| {
            with_string(|string, base| {
                // SAFETY: карта и строка внутри валидных буферов.
                unsafe {
                    std::ptr::write(base as *mut usize, MapWord::from_map(map).ptr());
                    set_length(string, 3);
                    assert_eq!(
                        visit_flat_of(string, 1),
                        VisitFlatOutcome::TwoByte {
                            start: super::super::seq_two_byte_string::chars_address(string.unchecked_cast()) + 2,
                            length: 2
                        }
                    );
                }
            })
        });
    }

    /// Проверяет, что нарезка накапливает смещение и посещает родителя.
    #[test]
    fn visits_sliced_parent() {
        with_map(SLICED_ONE_BYTE_STRING_TYPE, |slice_map| {
            with_map(SEQ_ONE_BYTE_STRING_TYPE, |parent_map| {
                with_string(|parent, parent_base| {
                    with_string(|slice, slice_base| {
                        // SAFETY: карты и строки внутри валидных буферов.
                        unsafe {
                            std::ptr::write(parent_base as *mut usize, MapWord::from_map(parent_map).ptr());
                            set_length(parent, 5);
                            std::ptr::write(slice_base as *mut usize, MapWord::from_map(slice_map).ptr());
                            std::ptr::write(
                                (slice_base + K_SLICED_STRING_PARENT_OFFSET) as *mut usize,
                                parent.ptr(),
                            );
                            set_offset(slice.unchecked_cast(), 2);
                            set_length(slice, 3);
                            assert_eq!(
                                visit_flat_of(slice, 1),
                                VisitFlatOutcome::OneByte {
                                    start: chars_address(parent.unchecked_cast()) + 3,
                                    length: 2
                                }
                            );
                        }
                    })
                })
            })
        });
    }

    /// Проверяет, что тонкая строка посещает actual.
    #[test]
    fn visits_thin_actual() {
        with_map(THIN_TWO_BYTE_STRING_TYPE, |thin_map| {
            with_map(SEQ_TWO_BYTE_STRING_TYPE, |actual_map| {
                with_string(|actual, actual_base| {
                    with_string(|thin, thin_base| {
                        // SAFETY: карты и строки внутри валидных буферов.
                        unsafe {
                            std::ptr::write(actual_base as *mut usize, MapWord::from_map(actual_map).ptr());
                            set_length(actual, 2);
                            std::ptr::write(thin_base as *mut usize, MapWord::from_map(thin_map).ptr());
                            std::ptr::write(
                                (thin_base + K_THIN_STRING_ACTUAL_OFFSET) as *mut usize,
                                actual.ptr(),
                            );
                            set_length(thin, 2);
                            assert_eq!(
                                visit_flat_of(thin, 0),
                                VisitFlatOutcome::TwoByte {
                                    start: super::super::seq_two_byte_string::chars_address(actual.unchecked_cast()),
                                    length: 2
                                }
                            );
                        }
                    })
                })
            })
        });
    }

    /// Проверяет возврат cons-строки для продолжения итератором.
    #[test]
    fn visits_returns_cons() {
        with_map(CONS_TWO_BYTE_STRING_TYPE, |map| {
            with_string(|string, base| {
                // SAFETY: карта и строка внутри валидных буферов.
                unsafe {
                    std::ptr::write(base as *mut usize, MapWord::from_map(map).ptr());
                    set_length(string, 4);
                    assert_eq!(
                        visit_flat_of(string, 0),
                        VisitFlatOutcome::Cons(string.unchecked_cast())
                    );
                    assert_eq!(K_CONS_STRING_FIRST_OFFSET, 16);
                }
            })
        });
    }

    /// Проверяет внешнюю строку: данные не читаются, длина остаётся.
    #[test]
    fn visits_external() {
        with_map(EXTERNAL_ONE_BYTE_STRING_TYPE, |map| {
            with_string(|string, base| {
                // SAFETY: карта и строка внутри валидных буферов.
                unsafe {
                    std::ptr::write(base as *mut usize, MapWord::from_map(map).ptr());
                    set_length(string, 4);
                    assert_eq!(
                        visit_flat_of(string, 1),
                        VisitFlatOutcome::ExternalOneByte { length: 3 }
                    );
                }
            })
        });
    }

    /// Проверяет DCHECK смещения не больше длины.
    #[test]
    #[should_panic]
    fn visit_offset_out_of_bounds_panics() {
        with_map(SEQ_ONE_BYTE_STRING_TYPE, |map| {
            with_string(|string, base| {
                // SAFETY: карта и строка внутри валидных буферов.
                unsafe {
                    std::ptr::write(base as *mut usize, MapWord::from_map(map).ptr());
                    set_length(string, 3);
                    let _ = visit_flat_of(string, 4);
                }
            })
        });
    }
}
