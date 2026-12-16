//! `String::PrefixForDebugPrint`/`SuffixForDebugPrint`/`PrintUC16`
//! (string.cc) эталона R0: отладочная печать строки с экранированием.
//!
//! Вход: строка и окно печати.
//! Выход: метка формы и байты экранированного текста.
//! Зависимости: [`super::string_shape`], [`super::string_representation`],
//! [`super::string_character_stream`], [`super::string`].
//! Побочные эффекты: паника для внешних строк.
//! Печать в ostream/StringStream остаётся вызывающему; AsUC16-вариант
//! для ostream не моделируется.
//! Безопасности: функции unsafe требуют валидную строку.


use super::string::length;
use super::string_character_stream::StringCharacterStream;
use super::string_representation::is_two_byte_representation;
use super::string_shape::StringShape;
use super::tagged::{String, Tagged};

/// std::isprint в C-локали: печатаемые ASCII.
fn is_printable(c: u16) -> bool {
    (0x20..=0x7E).contains(&c)
}

/// PrefixForDebugPrint эталона: метка формы и кодировки для отладочной печати.
///
/// # Safety
/// Строка обязана быть валидной String; требование безопасности.
pub unsafe fn prefix_for_debug_print_of(string: Tagged<String>) -> &'static str {
    // SAFETY: контракт функции.
    unsafe {
        let shape = StringShape::new_from_string(string);
        if is_two_byte_representation(string) {
            if shape.is_internalized() {
                "u#"
            } else if shape.is_cons() {
                "uc\""
            } else if shape.is_thin() {
                "u>\""
            } else if shape.is_external() {
                "ue\""
            } else {
                "u\""
            }
        } else if shape.is_internalized() {
            "#"
        } else if shape.is_cons() {
            "c\""
        } else if shape.is_thin() {
            ">\""
        } else if shape.is_external() {
            "e\""
        } else {
            "\""
        }
    }
}

/// SuffixForDebugPrint эталона: внутренние строки без кавычки, прочие с ней.
///
/// # Safety
/// Строка обязана быть валидной String; требование безопасности.
pub unsafe fn suffix_for_debug_print_of(string: Tagged<String>) -> &'static str {
    let shape = StringShape::new_from_string(string);
    if shape.is_internalized() {
        ""
    } else {
        "\""
    }
}

/// AsUC16: печатаемый символ как есть, иначе \xNN (до 0xFF) или
/// \uNNNN (PrintUC16 с предикатом IsPrint эталона).
pub fn uc16_display_of(c: u16) -> std::string::String {
    if (0x20..=0x7E).contains(&c) {
        ((c as u8) as char).to_string()
    } else if c <= 0xFF {
        format!("\\x{c:02x}")
    } else {
        format!("\\u{c:04x}")
    }
}

/// PrintUC16(std::ostream&) эталона через AsUC16: символы окна потока.
///
/// Вход: `string`; `start`; `end` (отрицательный означает длину).
/// Выход: текст печати.
/// Зависимости: [`length`], [`StringCharacterStream`], [`uc16_display_of`].
/// Побочные эффекты: паника для внешних строк.
///
/// # Safety
/// Строка и достижимые части обязаны быть валидными String; требование
/// безопасности.
pub unsafe fn print_uc16_display_of(string: Tagged<String>, start: u32, end: i32) -> std::string::String {
    // SAFETY: контракт функции.
    unsafe {
        let end = if end < 0 { length(string) as i32 } else { end };
        let mut out = std::string::String::new();
        let mut stream = StringCharacterStream::new();
        stream.reset(string, start);
        let mut i = start as i32;
        while i < end && stream.has_more() {
            out.push_str(&uc16_display_of(stream.get_next()));
            i += 1;
        }
        out
    }
}

/// PrintUC16 эталона в StringStream: экранирование \n, \r, \\, непечатаемых
/// (\x%02x) и печатаемых символов; end < 0 означает длину строки.
///
/// Вход: `string`; `start`; `end`.
/// Выход: байты для печати.
/// Зависимости: [`length`], [`StringCharacterStream`], [`is_printable`].
/// Побочные эффекты: паника для внешних строк.
///
/// # Safety
/// Строка и достижимые части обязаны быть валидными String; требование
/// безопасности.
pub unsafe fn print_uc16_escaped_of(string: Tagged<String>, start: u32, end: i32) -> Vec<u8> {
    // SAFETY: контракт функции.
    unsafe {
        let end = if end < 0 { length(string) as i32 } else { end };
        let mut out = Vec::new();
        let mut stream = StringCharacterStream::new();
        stream.reset(string, start);
        let mut i = start as i32;
        while i < end && stream.has_more() {
            let c = stream.get_next();
            if c == b'\n' as u16 {
                out.extend_from_slice(b"\\n");
            } else if c == b'\r' as u16 {
                out.extend_from_slice(b"\\r");
            } else if c == b'\\' as u16 {
                out.extend_from_slice(b"\\\\");
            } else if !is_printable(c) {
                out.extend_from_slice(format!("\\x{c:02x}").as_bytes());
            } else {
                out.push(c as u8);
            }
            i += 1;
        }
        out
    }
}

#[cfg(test)]
mod tests {
    use super::super::instance_type::{
        CONS_ONE_BYTE_STRING_TYPE, CONS_TWO_BYTE_STRING_TYPE, EXTERNAL_ONE_BYTE_STRING_TYPE,
        EXTERNAL_TWO_BYTE_STRING_TYPE, INTERNALIZED_ONE_BYTE_STRING_TYPE,
        INTERNALIZED_TWO_BYTE_STRING_TYPE, SEQ_ONE_BYTE_STRING_TYPE, SEQ_TWO_BYTE_STRING_TYPE,
        THIN_ONE_BYTE_STRING_TYPE, THIN_TWO_BYTE_STRING_TYPE,
    };
    use super::super::map::set_instance_type;
    use super::super::map_word::MapWord;
    use super::super::seq_one_byte_string::seq_set_chars;
    use super::super::seq_two_byte_string::seq_set;
    use super::super::string::set_length;
    use super::super::string_debug_print::*;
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

    /// Проверяет AsUC16-печать: печатаемые как есть, иначе \xNN или
    /// \uNNNN, и окно потока.
    #[test]
    fn print_uc16_display() {
        assert_eq!(uc16_display_of(0x41), "A");
        assert_eq!(uc16_display_of(0x7E), "~");
        assert_eq!(uc16_display_of(0x01), "\\x01");
        assert_eq!(uc16_display_of(0x7F), "\\x7f");
        assert_eq!(uc16_display_of(0x4F60), "\\u4f60");
        with_map(SEQ_ONE_BYTE_STRING_TYPE, |map| {
            with_string(|string, base| {
                // SAFETY: карта и строка в валидных буферах.
                unsafe {
                    std::ptr::write(base as *mut usize, MapWord::from_map(map).ptr());
                    set_length(string, 3);
                    seq_set_chars(string.unchecked_cast(), 0, b"a\x01b");
                    assert_eq!(print_uc16_display_of(string, 0, -1), "a\\x01b");
                    assert_eq!(print_uc16_display_of(string, 1, 2), "\\x01");
                }
            })
        });
    }

    /// Проверяет префикс/суффикс для всех форм однобайтной строки.
    #[test]
    fn prefixes_one_byte() {
        for (instance_type, expected) in [
            (SEQ_ONE_BYTE_STRING_TYPE, "\""),
            (INTERNALIZED_ONE_BYTE_STRING_TYPE, "#"),
            (CONS_ONE_BYTE_STRING_TYPE, "c\""),
            (THIN_ONE_BYTE_STRING_TYPE, ">\""),
            (EXTERNAL_ONE_BYTE_STRING_TYPE, "e\""),
        ] {
            with_map(instance_type, |map| {
                with_string(|string, base| {
                    // SAFETY: карта и строка в валидных буферах.
                    unsafe {
                        std::ptr::write(base as *mut usize, MapWord::from_map(map).ptr());
                        assert_eq!(prefix_for_debug_print_of(string), expected);
                    }
                })
            });
        }
    }

    /// Проверяет префикс/суффикс для двухбайтных форм: представление
    /// двухбайтное, даже у cons.
    #[test]
    fn prefixes_two_byte() {
        for (instance_type, expected) in [
            (SEQ_TWO_BYTE_STRING_TYPE, "u\""),
            (INTERNALIZED_TWO_BYTE_STRING_TYPE, "u#"),
            (CONS_TWO_BYTE_STRING_TYPE, "uc\""),
            (THIN_TWO_BYTE_STRING_TYPE, "u>\""),
            (EXTERNAL_TWO_BYTE_STRING_TYPE, "ue\""),
        ] {
            with_map(instance_type, |map| {
                with_string(|string, base| {
                    // SAFETY: карта и строка в валидных буферах.
                    unsafe {
                        std::ptr::write(base as *mut usize, MapWord::from_map(map).ptr());
                        assert_eq!(prefix_for_debug_print_of(string), expected);
                        let expected_suffix = if instance_type == INTERNALIZED_TWO_BYTE_STRING_TYPE {
                            ""
                        } else {
                            "\""
                        };
                        assert_eq!(suffix_for_debug_print_of(string), expected_suffix);
                    }
                })
            });
        }
        with_map(SEQ_ONE_BYTE_STRING_TYPE, |map| {
            with_string(|string, base| {
                // SAFETY: карта и строка в валидных буферах.
                unsafe {
                    std::ptr::write(base as *mut usize, MapWord::from_map(map).ptr());
                    assert_eq!(suffix_for_debug_print_of(string), "\"");
                }
            })
        });
    }

    /// Проверяет экранирование PrintUC16: \n, \r, \\, непечатаемые и печатаемые.
    #[test]
    fn print_uc16_escaped() {
        with_map(SEQ_ONE_BYTE_STRING_TYPE, |map| {
            with_string(|string, base| {
                // SAFETY: карта и строка в валидных буферах.
                unsafe {
                    std::ptr::write(base as *mut usize, MapWord::from_map(map).ptr());
                    set_length(string, 7);
                    seq_set_chars(string.unchecked_cast(), 0, b"a\n\r\\\x01b\t");
                    assert_eq!(
                        print_uc16_escaped_of(string, 0, -1),
                        b"a\\n\\r\\\\\\x01b\\x09".to_vec()
                    );
                    // Окно со смещением и конечным индексом.
                    assert_eq!(print_uc16_escaped_of(string, 1, 3), b"\\n\\r".to_vec());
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
                    seq_set(string.unchecked_cast(), 1, 0x41);
                    assert_eq!(print_uc16_escaped_of(string, 0, -1), b"\\x4f60A".to_vec());
                }
            })
        });
    }
}
