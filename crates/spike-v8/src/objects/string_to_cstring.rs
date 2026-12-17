//! `String::ToCString` (string.cc) эталона R0: UTF-8-представление строки
//! с завершающим нулём через StringCharacterStream.
//!
//! Вход: строка и окно (offset, length) вызывающего слоя.
//! Выход: байты UTF-8 вместе с завершающим нулём.
//! Зависимости: [`super::string_character_stream`], [`super::string`].
//! Побочные эффекты: паника для внешних строк и при неверном окне.
//! Безопасности: функции unsafe требуют валидную строку и части.


use super::string::length as string_length;
use super::string_character_stream::StringCharacterStream;
use super::string_get_flat_content::{get_flat_content_of, FlatContentOutcome};
use crate::base::utf8_encoding::{utf8_encode_one_byte_of, utf8_encode_two_byte_of};
use super::tagged::{String, Tagged};

/// Флаг завершающего нуля (Utf8EncodingFlag::kNullTerminate).
pub const K_UTF8_ENCODING_NULL_TERMINATE: u32 = 1 << 0;
/// Флаг замены невалидного (Utf8EncodingFlag::kReplaceInvalid).
pub const K_UTF8_ENCODING_REPLACE_INVALID: u32 = 1 << 1;

/// WriteUtf8 эталона: плоское содержимое строки кодируется в UTF-8 с
/// флагами; возвращает (записанные байты, обработанные символы).
///
/// Вход: `string`; `buffer`; `capacity`; `flags`.
/// Выход: пара (байты, символы).
/// Зависимости: [`get_flat_content_of`], [`utf8_encode_one_byte_of`],
/// [`utf8_encode_two_byte_of`].
/// Побочные эффекты: пишет в буфер; паника для внешних строк.
/// Flatten остаётся вызывающему: строка должна быть уже плоской.
///
/// # Safety
/// Строка и части обязаны быть валидными плоскими String, буфер не
/// короче ёмкости; требование безопасности.
pub unsafe fn write_utf8_of(
    string: Tagged<String>,
    buffer: &mut [u8],
    capacity: usize,
    flags: u32,
) -> (usize, usize) {
    // SAFETY: контракт функции.
    unsafe {
        assert!(
            flags & K_UTF8_ENCODING_NULL_TERMINATE == 0 || capacity > 0,
            "WriteUtf8: при завершающем нуле ёмкость больше нуля"
        );
        assert!(
            capacity == 0 || !buffer.is_empty(),
            "WriteUtf8: при ёмкости буфер задан"
        );
        let write_null = flags & K_UTF8_ENCODING_NULL_TERMINATE != 0;
        let replace_invalid = flags & K_UTF8_ENCODING_REPLACE_INVALID != 0;
        match get_flat_content_of(string) {
            FlatContentOutcome::Content(content) => {
                assert!(content.is_flat(), "WriteUtf8: плоское содержимое");
                let result = if content.is_one_byte() {
                    utf8_encode_one_byte_of(
                        content.to_one_byte_vector(),
                        buffer,
                        capacity,
                        write_null,
                        replace_invalid,
                    )
                } else {
                    utf8_encode_two_byte_of(
                        content.to_uc16_vector(),
                        buffer,
                        capacity,
                        write_null,
                        replace_invalid,
                    )
                };
                (result.bytes_written, result.characters_processed)
            }
            FlatContentOutcome::External { .. } => {
                panic!("WriteUtf8: данные внешней строки у вызывающего слоя")
            }
        }
    }
}

/// ToCString(offset, length) эталона: подсчёт нужного размера
/// (CountUtf8Bytes), буфер с завершающим нулём и запись UTF-8
/// (WriteUtf8Bytes) с проверкой места под ноль.
///
/// Вход: `string`; `offset`; `length`.
/// Выход: байты UTF-8 и завершающий ноль (длина на единицу больше
/// записанного).
/// Зависимости: [`StringCharacterStream`], [`string_length`].
/// Побочные эффекты: паника при неверном окне или внешней строке.
///
/// # Safety
/// Строка и части обязаны быть валидными String; требование безопасности.
pub unsafe fn to_cstring_of(string: Tagged<String>, offset: u32, length: u32) -> Vec<u8> {
    // SAFETY: контракт функции.
    unsafe {
        let total = string_length(string);
        assert!(length <= total, "ToCString: длина не больше строки");
        assert!(offset <= total - length, "ToCString: смещение в пределах");
        let mut stream = StringCharacterStream::new();
        stream.reset(string, offset);
        let utf8_bytes = stream.count_utf8_bytes(length);
        let mut result = vec![0u8; utf8_bytes + 1];
        stream.reset(string, offset);
        let pos = stream.write_utf8_bytes(length, &mut result[..utf8_bytes]) as usize;
        assert!(pos < result.len(), "ToCString: место под завершающий ноль");
        result[pos] = 0;
        result
    }
}

/// ToCString(length_return) эталона для всей строки; length_return равен
/// длине результата минус ноль.
///
/// Вход: `string`. Выход: байты UTF-8 с нулём.
/// Зависимости: [`to_cstring_of`], [`string_length`].
/// Побочные эффекты: см. [`to_cstring_of`].
///
/// # Safety
/// Строка и части обязаны быть валидными String; требование безопасности.
pub unsafe fn to_cstring_whole_of(string: Tagged<String>) -> Vec<u8> {
    // SAFETY: контракт функции.
    let total = unsafe { string_length(string) };
    // SAFETY: контракт функции.
    unsafe { to_cstring_of(string, 0, total) }
}

/// ToStdString эталона: UTF-8 без завершающего нуля; размер считается
/// CountUtf8Bytes, затем повторный Reset и WriteUtf8Bytes.
///
/// Вход: `string`. Выход: байты UTF-8.
/// Зависимости: [`StringCharacterStream`], [`string_length`].
/// Побочные эффекты: паника для внешних строк.
///
/// # Safety
/// Строка и части обязаны быть валидными String; требование безопасности.
pub unsafe fn to_std_string_of(string: Tagged<String>) -> Vec<u8> {
    // SAFETY: контракт функции.
    unsafe {
        let total = string_length(string);
        let mut stream = StringCharacterStream::new();
        stream.reset(string, 0);
        let utf8_bytes = stream.count_utf8_bytes(total);
        let mut result = vec![0u8; utf8_bytes];
        stream.reset(string, 0);
        stream.write_utf8_bytes(total, &mut result);
        result
    }
}

#[cfg(test)]
mod tests {
    use super::super::cons_string::{K_CONS_STRING_FIRST_OFFSET, K_CONS_STRING_SECOND_OFFSET};
    use super::super::instance_type::{CONS_TWO_BYTE_STRING_TYPE, EXTERNAL_ONE_BYTE_STRING_TYPE, SEQ_ONE_BYTE_STRING_TYPE, SEQ_TWO_BYTE_STRING_TYPE};
    use super::super::map::set_instance_type;
    use super::super::map_word::MapWord;
    use super::super::seq_one_byte_string::seq_set_chars;
    use super::super::seq_two_byte_string::seq_set;
    use super::super::string::set_length;
    use super::super::string_to_cstring::*;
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

    /// Проверяет ToCString целого дерева и окна: UTF-8 с завершающим нулём.
    #[test]
    fn to_cstring_tree_and_window() {
        with_map(CONS_TWO_BYTE_STRING_TYPE, |cons_map| {
            with_map(SEQ_ONE_BYTE_STRING_TYPE, |one_map| {
                with_map(SEQ_TWO_BYTE_STRING_TYPE, |two_map| {
                    with_string(|left, left_base| {
                        with_string(|right, right_base| {
                            with_string(|root, root_base| {
                                // SAFETY: все узлы в валидных буферах.
                                unsafe {
                                    std::ptr::write(left_base as *mut usize, MapWord::from_map(one_map).ptr());
                                    set_length(left, 2);
                                    seq_set_chars(left.unchecked_cast(), 0, b"ab");
                                    std::ptr::write(right_base as *mut usize, MapWord::from_map(two_map).ptr());
                                    set_length(right, 1);
                                    seq_set(right.unchecked_cast(), 0, 0x4F60);
                                    std::ptr::write(root_base as *mut usize, MapWord::from_map(cons_map).ptr());
                                    set_length(root, 3);
                                    std::ptr::write(
                                        (root_base + K_CONS_STRING_FIRST_OFFSET) as *mut usize,
                                        left.ptr(),
                                    );
                                    std::ptr::write(
                                        (root_base + K_CONS_STRING_SECOND_OFFSET) as *mut usize,
                                        right.ptr(),
                                    );
                                    assert_eq!(
                                        to_cstring_of(root, 0, 3),
                                        b"ab\xE4\xBD\xA0\0".to_vec()
                                    );
                                    assert_eq!(
                                        to_cstring_of(root, 1, 2),
                                        b"b\xE4\xBD\xA0\0".to_vec()
                                    );
                                    assert_eq!(
                                        to_cstring_whole_of(root),
                                        b"ab\xE4\xBD\xA0\0".to_vec()
                                    );
                                    assert_eq!(to_std_string_of(root), b"ab\xE4\xBD\xA0".to_vec());
                                }
                            })
                        })
                    })
                })
            })
        });
    }

    /// Проверяет WriteUtf8: однобайтный и двухбайтный источники,
    /// завершающий ноль и флаг замены невалидного.
    #[test]
    fn write_utf8_strings() {
        with_map(SEQ_ONE_BYTE_STRING_TYPE, |map| {
            with_string(|string, base| {
                // SAFETY: карта и строка в валидных буферах.
                unsafe {
                    std::ptr::write(base as *mut usize, MapWord::from_map(map).ptr());
                    set_length(string, 3);
                    seq_set_chars(string.unchecked_cast(), 0, b"abc");
                    let mut buffer = [0u8; 3];
                    assert_eq!(write_utf8_of(string, &mut buffer, 3, 0), (3, 3));
                    assert_eq!(&buffer, b"abc");
                    let mut buffer = [0u8; 4];
                    assert_eq!(
                        write_utf8_of(string, &mut buffer, 4, K_UTF8_ENCODING_NULL_TERMINATE),
                        (4, 3)
                    );
                    assert_eq!(&buffer, b"abc\0");
                }
            })
        });
        with_map(SEQ_TWO_BYTE_STRING_TYPE, |map| {
            with_string(|string, base| {
                // SAFETY: карта и строка в валидных буферах.
                unsafe {
                    std::ptr::write(base as *mut usize, MapWord::from_map(map).ptr());
                    set_length(string, 1);
                    seq_set(string.unchecked_cast(), 0, 0x4F60);
                    let mut buffer = [0u8; 3];
                    assert_eq!(write_utf8_of(string, &mut buffer, 3, 0), (3, 1));
                    assert_eq!(&buffer, &[0xE4, 0xBD, 0xA0]);
                    seq_set(string.unchecked_cast(), 0, 0xDE00);
                    let mut buffer = [0u8; 3];
                    assert_eq!(
                        write_utf8_of(string, &mut buffer, 3, K_UTF8_ENCODING_REPLACE_INVALID),
                        (3, 1)
                    );
                    assert_eq!(&buffer, &[0xEF, 0xBF, 0xBD]);
                }
            })
        });
    }

    /// Проверяет DCHECK ёмкости при завершающем нуле.
    #[test]
    #[should_panic]
    fn write_utf8_null_terminate_zero_capacity_panics() {
        with_map(SEQ_ONE_BYTE_STRING_TYPE, |map| {
            with_string(|string, base| {
                // SAFETY: карта и строка в валидных буферах.
                unsafe {
                    std::ptr::write(base as *mut usize, MapWord::from_map(map).ptr());
                    set_length(string, 0);
                    let mut buffer = [0u8; 1];
                    let _ = write_utf8_of(string, &mut buffer, 0, K_UTF8_ENCODING_NULL_TERMINATE);
                }
            })
        });
    }

    /// Проверяет внешнюю строку: данные у вызывающего слоя.
    #[test]
    #[should_panic]
    fn write_utf8_external_panics() {
        with_map(EXTERNAL_ONE_BYTE_STRING_TYPE, |map| {
            with_string(|string, base| {
                // SAFETY: карта и строка в валидных буферах.
                unsafe {
                    std::ptr::write(base as *mut usize, MapWord::from_map(map).ptr());
                    set_length(string, 1);
                    let mut buffer = [0u8; 1];
                    let _ = write_utf8_of(string, &mut buffer, 1, 0);
                }
            })
        });
    }

    /// Проверяет DCHECK длины и смещения.
    #[test]
    #[should_panic]
    fn to_cstring_bad_window_panics() {
        with_map(SEQ_ONE_BYTE_STRING_TYPE, |map| {
            with_string(|string, base| {
                // SAFETY: карта и строка в валидных буферах.
                unsafe {
                    std::ptr::write(base as *mut usize, MapWord::from_map(map).ptr());
                    set_length(string, 3);
                    let _ = to_cstring_of(string, 0, 4);
                }
            })
        });
    }
}
