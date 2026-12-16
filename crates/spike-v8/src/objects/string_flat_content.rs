//! `String::SlowGetFlatContent` (string.cc) эталона R0: план разрешения
//! строки до прямой с окном символов.
//!
//! Вход: строка вызывающего слоя.
//! Выход: окно [`FlatWindow`] или None для неплоской cons.
//! Зависимости: [`super::string_shape`], аксессоры cons/sliced/thin,
//! [`super::string::length`].
//! Побочные эффекты: нет; паника при нарушении DCHECK.
//! Безопасности: функция unsafe требует валидную строку и части.

use super::string::length;
use super::tagged::{String, Tagged};

/// Окно плоского содержимого строки: подлежащая прямая строка, смещение
/// и длина исходной строки (FlatContent эталона без вектора символов).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct FlatWindow {
    /// Прямая строка, в которой лежат символы.
    pub string: Tagged<String>,
    /// Смещение начала окна в строке.
    pub offset: u32,
    /// Длина исходной строки.
    pub length: u32,
}

/// План SlowGetFlatContent эталона: извлечение cons (только плоской),
/// sliced (смещение и родитель) и thin (actual), затем требование прямой
/// строки. Содержимое прямой строки (TryGetFlatContentFromDirectString:
/// внешние данные и векторы символов) остаётся слою кучи.
///
/// Вход: `string`. Выход: окно [`FlatWindow`] или None для неплоской cons
/// (пустое FlatContent).
/// Зависимости: [`super::string_shape::StringShape`], аксессоры cons/
/// sliced/thin. Побочные эффекты: нет; паника при нарушении DCHECK.
///
/// # Safety
/// Строка и достижимые части обязаны быть валидными String; требование
/// безопасности.
pub unsafe fn slow_get_flat_content_plan_of(string: Tagged<String>) -> Option<FlatWindow> {
    // SAFETY: контракт функции — валидная строка и части.
    unsafe {
        let mut current = string;
        let mut shape = super::string_shape::StringShape::new_from_string(current);
        let mut offset = 0u32;
        if shape.is_cons() {
            let cons = current.unchecked_cast();
            if !super::cons_string::is_flat(cons) {
                return None;
            }
            current = super::cons_string::first(cons);
            shape = super::string_shape::StringShape::new_from_string(current);
        } else if shape.is_sliced() {
            let slice = current.unchecked_cast();
            offset = super::sliced_string::offset(slice) as u32;
            current = super::sliced_string::parent(slice);
            shape = super::string_shape::StringShape::new_from_string(current);
        }
        assert!(!shape.is_cons(), "SlowGetFlatContent: cons извлечён");
        assert!(!shape.is_sliced(), "SlowGetFlatContent: sliced извлечён");
        if shape.is_thin() {
            let thin = current.unchecked_cast();
            current = super::thin_string::actual(thin).unchecked_cast();
            shape = super::string_shape::StringShape::new_from_string(current);
        }
        assert!(shape.is_direct(), "SlowGetFlatContent: прямая строка");
        Some(FlatWindow {
            string: current,
            offset,
            length: length(string),
        })
    }
}

#[cfg(test)]
mod tests {
    use super::super::cons_string::{K_CONS_STRING_FIRST_OFFSET, K_CONS_STRING_SECOND_OFFSET};
    use super::super::instance_type::{
        CONS_TWO_BYTE_STRING_TYPE, INTERNALIZED_TWO_BYTE_STRING_TYPE, SEQ_ONE_BYTE_STRING_TYPE,
        SLICED_ONE_BYTE_STRING_TYPE, THIN_TWO_BYTE_STRING_TYPE,
    };
    use super::super::map::set_instance_type;
    use super::super::map_word::MapWord;
    use super::super::sliced_string::{set_offset, K_SLICED_STRING_PARENT_OFFSET};
    use super::super::string::set_length;
    use super::super::string_flat_content::*;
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

    /// Проверяет SlowGetFlatContent для прямой строки.
    #[test]
    fn flat_content_direct() {
        with_map(SEQ_ONE_BYTE_STRING_TYPE, |map| {
            with_string(|string, base| {
                // SAFETY: карта и строка внутри валидных буферов.
                unsafe {
                    std::ptr::write(base as *mut usize, MapWord::from_map(map).ptr());
                    set_length(string, 5);
                    assert_eq!(
                        slow_get_flat_content_plan_of(string),
                        Some(FlatWindow { string, offset: 0, length: 5 })
                    );
                }
            })
        });
    }

    /// Проверяет SlowGetFlatContent для нарезанной строки: окно родителя
    /// со смещением и длиной исходной строки.
    #[test]
    fn flat_content_sliced() {
        with_map(SLICED_ONE_BYTE_STRING_TYPE, |slice_map| {
            with_map(SEQ_ONE_BYTE_STRING_TYPE, |parent_map| {
                with_string(|parent, parent_base| {
                    with_string(|slice, slice_base| {
                        // SAFETY: карты и строки внутри валидных буферов.
                        unsafe {
                            std::ptr::write(parent_base as *mut usize, MapWord::from_map(parent_map).ptr());
                            set_length(parent, 7);
                            std::ptr::write(slice_base as *mut usize, MapWord::from_map(slice_map).ptr());
                            std::ptr::write(
                                (slice_base + K_SLICED_STRING_PARENT_OFFSET) as *mut usize,
                                parent.ptr(),
                            );
                            set_offset(slice.unchecked_cast(), 3);
                            set_length(slice, 4);
                            assert_eq!(
                                slow_get_flat_content_plan_of(slice),
                                Some(FlatWindow { string: parent, offset: 3, length: 4 })
                            );
                        }
                    })
                })
            })
        });
    }

    /// Проверяет SlowGetFlatContent для тонкой строки: переход к actual.
    #[test]
    fn flat_content_thin() {
        with_map(THIN_TWO_BYTE_STRING_TYPE, |thin_map| {
            with_map(INTERNALIZED_TWO_BYTE_STRING_TYPE, |actual_map| {
                with_string(|actual, actual_base| {
                    with_string(|thin, thin_base| {
                        // SAFETY: карты и строки внутри валидных буферов.
                        unsafe {
                            std::ptr::write(actual_base as *mut usize, MapWord::from_map(actual_map).ptr());
                            set_length(actual, 3);
                            std::ptr::write(thin_base as *mut usize, MapWord::from_map(thin_map).ptr());
                            std::ptr::write(
                                (thin_base + K_THIN_STRING_ACTUAL_OFFSET) as *mut usize,
                                actual.ptr(),
                            );
                            set_length(thin, 3);
                            assert_eq!(
                                slow_get_flat_content_plan_of(thin),
                                Some(FlatWindow { string: actual, offset: 0, length: 3 })
                            );
                        }
                    })
                })
            })
        });
    }

    /// Проверяет SlowGetFlatContent для cons: плоская даёт первую часть,
    /// неплоская — пустое содержимое.
    #[test]
    fn flat_content_cons() {
        with_map(CONS_TWO_BYTE_STRING_TYPE, |cons_map| {
            with_map(SEQ_ONE_BYTE_STRING_TYPE, |left_map| {
                with_string(|left, left_base| {
                    with_string(|right, _right_base| {
                        with_string(|cons, cons_base| {
                            // SAFETY: карты и строки внутри валидных буферов.
                            unsafe {
                                std::ptr::write(left_base as *mut usize, MapWord::from_map(left_map).ptr());
                                set_length(left, 2);
                                std::ptr::write(cons_base as *mut usize, MapWord::from_map(cons_map).ptr());
                                std::ptr::write(
                                    (cons_base + K_CONS_STRING_FIRST_OFFSET) as *mut usize,
                                    left.ptr(),
                                );
                                std::ptr::write(
                                    (cons_base + K_CONS_STRING_SECOND_OFFSET) as *mut usize,
                                    right.ptr(),
                                );
                                set_length(cons, 2);
                                set_length(right, 0);
                                assert_eq!(
                                    slow_get_flat_content_plan_of(cons),
                                    Some(FlatWindow { string: left, offset: 0, length: 2 })
                                );
                                set_length(right, 1);
                                assert_eq!(slow_get_flat_content_plan_of(cons), None);
                            }
                        })
                    })
                })
            })
        });
    }
}
