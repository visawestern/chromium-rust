//! `String::GetFlatContent` (string-inl.h) эталона R0: связывание
//! прямого содержимого и плана SlowGetFlatContent.
//!
//! Вход: строка вызывающего слоя.
//! Выход: исход с [`FlatContent`] либо маркером внешней строки.
//! Зависимости: [`super::string_flat_content`], [`super::string`].
//! Побочные эффекты: нет; паника при нарушении DCHECK.
//! Адрес данных внешней строки (external pointer) остаётся слою кучи,
//! поэтому внешняя строка возвращается маркером.
//! Безопасности: функция unsafe требует валидную строку и части.

use super::string::length;
use super::string_flat_content::{
    slow_get_flat_content_plan_of, try_get_flat_content_from_direct_string_of, DirectFlatContent,
    FlatContent,
};
use super::tagged::{String, Tagged};

/// Исход GetFlatContent: готовое содержимое или маркер внешней строки.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum FlatContentOutcome {
    /// Содержимое прямой или развёрнутой строки.
    Content(FlatContent),
    /// Внешняя строка: вид кодировки и длина; адрес данных у вызывающего.
    External {
        /// Однобайтная ли кодировка.
        one_byte: bool,
        /// Длина в символах.
        length: u32,
    },
}

/// Переводит содержимое прямой строки в исход.
///
/// Вход: `content`; `length`. Выход: [`FlatContentOutcome`].
/// Зависимости: [`FlatContent`]. Побочные эффекты: нет.
fn outcome_of(content: DirectFlatContent, length: u32) -> FlatContentOutcome {
    match content {
        DirectFlatContent::OneByte(chars) => FlatContentOutcome::Content(FlatContent::one_byte(
            chars.as_ptr() as usize,
            chars.len() as u32,
        )),
        DirectFlatContent::TwoByte(chars) => FlatContentOutcome::Content(FlatContent::two_byte(
            chars.as_ptr() as usize,
            chars.len() as u32,
        )),
        DirectFlatContent::ExternalOneByte => FlatContentOutcome::External {
            one_byte: true,
            length,
        },
        DirectFlatContent::ExternalTwoByte => FlatContentOutcome::External {
            one_byte: false,
            length,
        },
    }
}

/// GetFlatContent эталона: сначала прямое содержимое; иначе
/// SlowGetFlatContent (пустое для неплоской cons), затем содержимое
/// подлежащей прямой строки с окном плана.
///
/// Вход: `string`. Выход: [`FlatContentOutcome`].
/// Зависимости: [`try_get_flat_content_from_direct_string_of`],
/// [`slow_get_flat_content_plan_of`], [`length`].
/// Побочные эффекты: нет; паника при нарушении DCHECK.
///
/// # Safety
/// Строка и достижимые части обязаны быть валидными String; требование
/// безопасности.
pub unsafe fn get_flat_content_of(string: Tagged<String>) -> FlatContentOutcome {
    // SAFETY: контракт функции — валидная строка и части.
    unsafe {
        let string_length = length(string);
        match try_get_flat_content_from_direct_string_of(string, 0, string_length) {
            Some(content) => outcome_of(content, string_length),
            None => match slow_get_flat_content_plan_of(string) {
                None => FlatContentOutcome::Content(FlatContent::non_flat()),
                Some(window) => {
                    let content = try_get_flat_content_from_direct_string_of(
                        window.string,
                        window.offset,
                        window.length,
                    );
                    assert!(
                        content.is_some(),
                        "GetFlatContent: SlowGetFlatContent даёт прямую строку"
                    );
                    outcome_of(content.unwrap(), window.length)
                }
            },
        }
    }
}

#[cfg(test)]
mod tests {
    use super::super::cons_string::{K_CONS_STRING_FIRST_OFFSET, K_CONS_STRING_SECOND_OFFSET};
    use super::super::instance_type::{
        CONS_TWO_BYTE_STRING_TYPE, EXTERNAL_ONE_BYTE_STRING_TYPE, SEQ_ONE_BYTE_STRING_TYPE,
        SEQ_TWO_BYTE_STRING_TYPE, SLICED_ONE_BYTE_STRING_TYPE, THIN_TWO_BYTE_STRING_TYPE,
    };
    use super::super::map::set_instance_type;
    use super::super::map_word::MapWord;
    use super::super::seq_one_byte_string::{chars_address, seq_set_chars};
    use super::super::seq_two_byte_string::seq_set;
    use super::super::sliced_string::{set_offset, K_SLICED_STRING_PARENT_OFFSET};
    use super::super::string::set_length;
    use super::super::string_flat_content::FlatContent;
    use super::super::string_get_flat_content::*;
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

    /// Проверяет прямое последовательное содержимое обеих кодировок.
    #[test]
    fn get_flat_content_direct() {
        with_map(SEQ_ONE_BYTE_STRING_TYPE, |map| {
            with_string(|string, base| {
                // SAFETY: карта и строка внутри валидных буферов.
                unsafe {
                    std::ptr::write(base as *mut usize, MapWord::from_map(map).ptr());
                    set_length(string, 6);
                    seq_set_chars(string.unchecked_cast(), 0, b"abcdef");
                    match get_flat_content_of(string) {
                        FlatContentOutcome::Content(FlatContent::OneByte { start, length }) => {
                            assert_eq!(start, chars_address(string.unchecked_cast()));
                            assert_eq!(length, 6);
                        }
                        other => panic!("ожидалось однобайтное содержимое: {other:?}"),
                    }
                }
            })
        });
        with_map(SEQ_TWO_BYTE_STRING_TYPE, |map| {
            with_string(|string, base| {
                // SAFETY: карта и строка внутри валидных буферов.
                unsafe {
                    std::ptr::write(base as *mut usize, MapWord::from_map(map).ptr());
                    set_length(string, 2);
                    seq_set(string.unchecked_cast(), 0, 0x4f60);
                    seq_set(string.unchecked_cast(), 1, 0x597d);
                    match get_flat_content_of(string) {
                        FlatContentOutcome::Content(content) => {
                            assert_eq!(content.to_uc16_vector(), &[0x4f60, 0x597d]);
                        }
                        other => panic!("ожидалось двухбайтное содержимое: {other:?}"),
                    }
                }
            })
        });
    }

    /// Проверяет развёртку нарезанной строки: окно родителя со смещением.
    #[test]
    fn get_flat_content_sliced() {
        with_map(SLICED_ONE_BYTE_STRING_TYPE, |slice_map| {
            with_map(SEQ_ONE_BYTE_STRING_TYPE, |parent_map| {
                with_string(|parent, parent_base| {
                    with_string(|slice, slice_base| {
                        // SAFETY: карты и строки внутри валидных буферов.
                        unsafe {
                            std::ptr::write(parent_base as *mut usize, MapWord::from_map(parent_map).ptr());
                            set_length(parent, 6);
                            seq_set_chars(parent.unchecked_cast(), 0, b"abcdef");
                            std::ptr::write(slice_base as *mut usize, MapWord::from_map(slice_map).ptr());
                            std::ptr::write(
                                (slice_base + K_SLICED_STRING_PARENT_OFFSET) as *mut usize,
                                parent.ptr(),
                            );
                            set_offset(slice.unchecked_cast(), 2);
                            set_length(slice, 3);
                            match get_flat_content_of(slice) {
                                FlatContentOutcome::Content(content) => {
                                    assert_eq!(content.length(), 3);
                                    assert_eq!(content.to_one_byte_vector(), b"cde");
                                }
                                other => panic!("ожидалось содержимое: {other:?}"),
                            }
                        }
                    })
                })
            })
        });
    }

    /// Проверяет развёртку тонкой строки до actual.
    #[test]
    fn get_flat_content_thin() {
        with_map(THIN_TWO_BYTE_STRING_TYPE, |thin_map| {
            with_map(SEQ_TWO_BYTE_STRING_TYPE, |actual_map| {
                with_string(|actual, actual_base| {
                    with_string(|thin, thin_base| {
                        // SAFETY: карты и строки внутри валидных буферов.
                        unsafe {
                            std::ptr::write(actual_base as *mut usize, MapWord::from_map(actual_map).ptr());
                            set_length(actual, 2);
                            seq_set(actual.unchecked_cast(), 0, 0x0041);
                            seq_set(actual.unchecked_cast(), 1, 0x0042);
                            std::ptr::write(thin_base as *mut usize, MapWord::from_map(thin_map).ptr());
                            std::ptr::write(
                                (thin_base + K_THIN_STRING_ACTUAL_OFFSET) as *mut usize,
                                actual.ptr(),
                            );
                            set_length(thin, 2);
                            match get_flat_content_of(thin) {
                                FlatContentOutcome::Content(content) => {
                                    assert_eq!(content.to_uc16_vector(), &[0x0041, 0x0042]);
                                }
                                other => panic!("ожидалось содержимое: {other:?}"),
                            }
                        }
                    })
                })
            })
        });
    }

    /// Проверяет cons: плоская даёт первую часть, неплоская — пустое
    /// содержимое.
    #[test]
    fn get_flat_content_cons() {
        with_map(CONS_TWO_BYTE_STRING_TYPE, |cons_map| {
            with_map(SEQ_ONE_BYTE_STRING_TYPE, |left_map| {
                with_string(|left, left_base| {
                    with_string(|right, _right_base| {
                        with_string(|cons, cons_base| {
                            // SAFETY: карты и строки внутри валидных буферов.
                            unsafe {
                                std::ptr::write(left_base as *mut usize, MapWord::from_map(left_map).ptr());
                                set_length(left, 2);
                                seq_set_chars(left.unchecked_cast(), 0, b"ab");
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
                                match get_flat_content_of(cons) {
                                    FlatContentOutcome::Content(content) => {
                                        assert_eq!(content.to_one_byte_vector(), b"ab");
                                    }
                                    other => panic!("ожидалось содержимое: {other:?}"),
                                }
                                set_length(right, 1);
                                assert_eq!(
                                    get_flat_content_of(cons),
                                    FlatContentOutcome::Content(FlatContent::non_flat())
                                );
                            }
                        })
                    })
                })
            })
        });
    }

    /// Проверяет внешнюю строку: данные не читаются, исход помечает вид.
    #[test]
    fn get_flat_content_external() {
        with_map(EXTERNAL_ONE_BYTE_STRING_TYPE, |map| {
            with_string(|string, base| {
                // SAFETY: карта и строка внутри валидных буферов.
                unsafe {
                    std::ptr::write(base as *mut usize, MapWord::from_map(map).ptr());
                    set_length(string, 4);
                    assert_eq!(
                        get_flat_content_of(string),
                        FlatContentOutcome::External {
                            one_byte: true,
                            length: 4
                        }
                    );
                }
            })
        });
    }
}
