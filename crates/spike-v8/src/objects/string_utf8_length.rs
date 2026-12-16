//! `String::Utf8Length` (string-inl.h) эталона R0 без simdutf:
//! длина UTF-8 плоского содержимого.
//!
//! Вход: строка вызывающего слоя.
//! Выход: число байт UTF-8.
//! Зависимости: [`super::string_get_flat_content`],
//! [`super::string_flat_content`], [`crate::base::unicode`].
//! Побочные эффекты: паника для внешних строк (данные у вызывающего слоя).
//! Эталон оптимизирует подсчёт через simdutf (utf8_length_from_latin1/
//! utf16) и падает в цикл unibrow на невалидном UTF-16; здесь реализован
//! эквивалентный по результату подсчёт: точная сумма для Latin1 и цикл
//! unibrow для UTF-16 (для валидного UTF-16 совпадает с simdutf, для
//! невалидного это и есть путь эталона).
//! Безопасности: функция unsafe требует валидную строку и части.


use crate::base::unicode::{utf8_length_of, utf8_length_one_byte_of, K_UTF16_NO_PREVIOUS_CHARACTER};
use super::string_get_flat_content::{get_flat_content_of, FlatContentOutcome};
use super::tagged::{String, Tagged};

/// Utf8Length эталона: длина UTF-8 плоского содержимого строки.
///
/// Вход: `string`. Выход: число байт UTF-8.
/// Зависимости: [`get_flat_content_of`], [`utf8_length_of`],
/// [`utf8_length_one_byte_of`].
/// Побочные эффекты: паника для внешних строк.
///
/// # Safety
/// Строка и достижимые части обязаны быть валидными String; требование
/// безопасности.
pub unsafe fn utf8_length_of_string(string: Tagged<String>) -> usize {
    // SAFETY: контракт функции.
    match unsafe { get_flat_content_of(string) } {
        FlatContentOutcome::Content(content) => {
            if content.is_one_byte() {
                // SAFETY: содержимое однобайтное.
                let chars = unsafe { content.to_one_byte_vector() };
                chars
                    .iter()
                    .map(|c| utf8_length_one_byte_of(*c) as usize)
                    .sum()
            } else {
                // SAFETY: содержимое двухбайтное.
                let chars = unsafe { content.to_uc16_vector() };
                let mut utf8_length = 0;
                let mut last_character = K_UTF16_NO_PREVIOUS_CHARACTER;
                for c in chars {
                    utf8_length += utf8_length_of(u32::from(*c), last_character) as usize;
                    last_character = i32::from(*c);
                }
                utf8_length
            }
        }
        FlatContentOutcome::External { .. } => {
            panic!("Utf8Length: данные внешней строки у вызывающего слоя")
        }
    }
}

#[cfg(test)]
mod tests {
    use super::super::instance_type::{
        EXTERNAL_ONE_BYTE_STRING_TYPE, SEQ_ONE_BYTE_STRING_TYPE, SEQ_TWO_BYTE_STRING_TYPE,
        SLICED_ONE_BYTE_STRING_TYPE,
    };
    use super::super::map::set_instance_type;
    use super::super::map_word::MapWord;
    use super::super::seq_one_byte_string::seq_set_chars;
    use super::super::seq_two_byte_string::seq_set;
    use super::super::sliced_string::{set_offset, K_SLICED_STRING_PARENT_OFFSET};
    use super::super::string::set_length;
    use super::super::string_utf8_length::*;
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

    /// Проверяет Latin1: ASCII один байт, старшие коды два, пустая строка.
    #[test]
    fn utf8_length_one_byte() {
        with_map(SEQ_ONE_BYTE_STRING_TYPE, |map| {
            with_string(|string, base| {
                // SAFETY: карта и строка в валидных буферах.
                unsafe {
                    std::ptr::write(base as *mut usize, MapWord::from_map(map).ptr());
                    set_length(string, 3);
                    seq_set_chars(string.unchecked_cast(), 0, &[b'a', 0x80, b'b']);
                    assert_eq!(utf8_length_of_string(string), 1 + 2 + 1);
                    set_length(string, 0);
                    assert_eq!(utf8_length_of_string(string), 0);
                }
            })
        });
    }

    /// Проверяет UTF-16: трёхбайтный символ, пара суррогатов и одиночный
    /// хвостовой суррогат.
    #[test]
    fn utf8_length_two_byte() {
        with_map(SEQ_TWO_BYTE_STRING_TYPE, |map| {
            with_string(|string, base| {
                // SAFETY: карта и строка в валидных буферах.
                unsafe {
                    std::ptr::write(base as *mut usize, MapWord::from_map(map).ptr());
                    set_length(string, 3);
                    seq_set(string.unchecked_cast(), 0, 0x4F60);
                    seq_set(string.unchecked_cast(), 1, 0xD83D);
                    seq_set(string.unchecked_cast(), 2, 0xDE00);
                    assert_eq!(utf8_length_of_string(string), 3 + 3 + 1);
                    seq_set(string.unchecked_cast(), 0, 0xDE00);
                    set_length(string, 1);
                    assert_eq!(utf8_length_of_string(string), 3);
                }
            })
        });
    }

    /// Проверяет окно нарезки: считаются только символы окна.
    #[test]
    fn utf8_length_sliced_window() {
        with_map(SLICED_ONE_BYTE_STRING_TYPE, |slice_map| {
            with_map(SEQ_ONE_BYTE_STRING_TYPE, |parent_map| {
                with_string(|parent, parent_base| {
                    with_string(|slice, slice_base| {
                        // SAFETY: карты и строки в валидных буферах.
                        unsafe {
                            std::ptr::write(parent_base as *mut usize, MapWord::from_map(parent_map).ptr());
                            set_length(parent, 3);
                            seq_set_chars(parent.unchecked_cast(), 0, &[b'a', 0x80, b'b']);
                            std::ptr::write(slice_base as *mut usize, MapWord::from_map(slice_map).ptr());
                            set_length(slice, 2);
                            std::ptr::write(
                                (slice_base + K_SLICED_STRING_PARENT_OFFSET) as *mut usize,
                                parent.ptr(),
                            );
                            set_offset(slice.unchecked_cast(), 1);
                            assert_eq!(utf8_length_of_string(slice), 2 + 1);
                        }
                    })
                })
            })
        });
    }

    /// Проверяет внешнюю строку: данные у вызывающего слоя.
    #[test]
    #[should_panic]
    fn utf8_length_external_panics() {
        with_map(EXTERNAL_ONE_BYTE_STRING_TYPE, |map| {
            with_string(|string, base| {
                // SAFETY: карта и строка в валидных буферах.
                unsafe {
                    std::ptr::write(base as *mut usize, MapWord::from_map(map).ptr());
                    set_length(string, 2);
                    let _ = utf8_length_of_string(string);
                }
            })
        });
    }
}
