//! `String::GetCharVector<Char>` (string-inl.h) эталона R0: вектор
//! символов плоского содержимого с DCHECK кодировки.
//!
//! Вход: строка вызывающего слоя.
//! Выход: однобайтный или двухбайтный срез содержимого.
//! Зависимости: [`super::string_get_flat_content`].
//! Побочные эффекты: паника при несоответствии кодировки и для внешних
//! строк (данные у вызывающего слоя).
//! Безопасности: функции unsafe требуют валидную строку и части.


use super::string_get_flat_content::{get_flat_content_of, FlatContentOutcome};
use super::tagged::{String, Tagged};

/// GetCharVector<uint8_t>: плоское содержимое, DCHECK однобайтности.
///
/// Вход: `string`. Выход: однобайтный срез.
/// Зависимости: [`get_flat_content_of`].
/// Побочные эффекты: паника неверной кодировки или внешней строки.
///
/// # Safety
/// Строка и достижимые части обязаны быть валидными String; требование
/// безопасности.
pub unsafe fn get_char_vector_u8_of(string: Tagged<String>) -> &'static [u8] {
    // SAFETY: контракт функции.
    match unsafe { get_flat_content_of(string) } {
        FlatContentOutcome::Content(content) => {
            assert!(content.is_one_byte(), "GetCharVector: однобайтное содержимое");
            // SAFETY: FlatContent указывает на валидные символы строки.
            unsafe { content.to_one_byte_vector() }
        }
        FlatContentOutcome::External { .. } => {
            panic!("GetCharVector: данные внешней строки у вызывающего слоя")
        }
    }
}

/// GetCharVector<uc16>: плоское содержимое, DCHECK двухбайтности.
///
/// Вход: `string`. Выход: двухбайтный срез.
/// Зависимости: [`get_flat_content_of`].
/// Побочные эффекты: паника неверной кодировки или внешней строки.
///
/// # Safety
/// Строка и достижимые части обязаны быть валидными String; требование
/// безопасности.
pub unsafe fn get_char_vector_u16_of(string: Tagged<String>) -> &'static [u16] {
    // SAFETY: контракт функции.
    match unsafe { get_flat_content_of(string) } {
        FlatContentOutcome::Content(content) => {
            assert!(content.is_two_byte(), "GetCharVector: двухбайтное содержимое");
            // SAFETY: FlatContent указывает на валидные символы строки.
            unsafe { content.to_uc16_vector() }
        }
        FlatContentOutcome::External { .. } => {
            panic!("GetCharVector: данные внешней строки у вызывающего слоя")
        }
    }
}

#[cfg(test)]
mod tests {
    use super::super::instance_type::{SEQ_ONE_BYTE_STRING_TYPE, SEQ_TWO_BYTE_STRING_TYPE, SLICED_ONE_BYTE_STRING_TYPE};
    use super::super::map::set_instance_type;
    use super::super::map_word::MapWord;
    use super::super::seq_one_byte_string::seq_set_chars;
    use super::super::seq_two_byte_string::seq_set;
    use super::super::sliced_string::{set_offset, K_SLICED_STRING_PARENT_OFFSET};
    use super::super::string::set_length;
    use super::super::string_get_char_vector::*;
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

    /// Проверяет однобайтный вектор: полная последовательная строка и
    /// окно нарезки.
    #[test]
    fn one_byte_vector() {
        with_map(SEQ_ONE_BYTE_STRING_TYPE, |map| {
            with_string(|string, base| {
                // SAFETY: карта и строка в валидных буферах.
                unsafe {
                    std::ptr::write(base as *mut usize, MapWord::from_map(map).ptr());
                    set_length(string, 6);
                    seq_set_chars(string.unchecked_cast(), 0, b"abcdef");
                    assert_eq!(get_char_vector_u8_of(string), b"abcdef");
                }
            })
        });
        with_map(SLICED_ONE_BYTE_STRING_TYPE, |slice_map| {
            with_map(SEQ_ONE_BYTE_STRING_TYPE, |parent_map| {
                with_string(|parent, parent_base| {
                    with_string(|slice, slice_base| {
                        // SAFETY: карты и строки в валидных буферах.
                        unsafe {
                            std::ptr::write(parent_base as *mut usize, MapWord::from_map(parent_map).ptr());
                            set_length(parent, 6);
                            seq_set_chars(parent.unchecked_cast(), 0, b"abcdef");
                            std::ptr::write(slice_base as *mut usize, MapWord::from_map(slice_map).ptr());
                            set_length(slice, 3);
                            std::ptr::write(
                                (slice_base + K_SLICED_STRING_PARENT_OFFSET) as *mut usize,
                                parent.ptr(),
                            );
                            set_offset(slice.unchecked_cast(), 2);
                            assert_eq!(get_char_vector_u8_of(slice), b"cde");
                        }
                    })
                })
            })
        });
    }

    /// Проверяет двухбайтный вектор.
    #[test]
    fn two_byte_vector() {
        with_map(SEQ_TWO_BYTE_STRING_TYPE, |map| {
            with_string(|string, base| {
                // SAFETY: карта и строка в валидных буферах.
                unsafe {
                    std::ptr::write(base as *mut usize, MapWord::from_map(map).ptr());
                    set_length(string, 2);
                    seq_set(string.unchecked_cast(), 0, 0x4F60);
                    seq_set(string.unchecked_cast(), 1, 0x597D);
                    assert_eq!(get_char_vector_u16_of(string), &[0x4F60, 0x597D]);
                }
            })
        });
    }

    /// Проверяет DCHECK кодировки: однобайтная строка в двухбайтном
    /// доступе паникует.
    #[test]
    #[should_panic]
    fn wrong_encoding_panics() {
        with_map(SEQ_ONE_BYTE_STRING_TYPE, |map| {
            with_string(|string, base| {
                // SAFETY: карта и строка в валидных буферах.
                unsafe {
                    std::ptr::write(base as *mut usize, MapWord::from_map(map).ptr());
                    set_length(string, 1);
                    let _ = get_char_vector_u16_of(string);
                }
            })
        });
    }
}
