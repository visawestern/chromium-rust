//! `String::DoesNotContainEscapeCharacters` (string.cc) эталона R0:
//! проверка отсутствия символов, требующих экранирования.
//!
//! Вход: строка вызывающего слоя.
//! Выход: нет ли управляющих символов, кавычки, обратной косой черты
//! или суррогата.
//! Зависимости: [`super::string_character_stream`].
//! Побочные эффекты: паника для внешних строк (данные у вызывающего слоя).
//! Метод эталона не оптимизирован и предназначен для верификации.
//! Безопасности: функция unsafe требует валидную строку и части.


use super::string_character_stream::StringCharacterStream;
use super::tagged::{String, Tagged};

/// DoesNotContainEscapeCharacters эталона: поток обходится до первого
/// escapable символа (c < 0x20, '"', '\\' или суррогат).
///
/// Вход: `string`. Выход: нет ли escapable символов.
/// Зависимости: [`StringCharacterStream`].
/// Побочные эффекты: паника для внешних строк.
///
/// # Safety
/// Строка и достижимые части обязаны быть валидными String; требование
/// безопасности.
pub unsafe fn does_not_contain_escape_characters_of(string: Tagged<String>) -> bool {
    // SAFETY: контракт функции.
    unsafe {
        let mut requires_escape = false;
        let mut stream = StringCharacterStream::new();
        stream.reset(string, 0);
        while stream.has_more() && !requires_escape {
            let c = stream.get_next();
            requires_escape =
                c < 0x20 || c == 0x22 || c == 0x5c || (0xD800..=0xDFFF).contains(&c);
        }
        !requires_escape
    }
}

#[cfg(test)]
mod tests {
    use super::super::cons_string::{K_CONS_STRING_FIRST_OFFSET, K_CONS_STRING_SECOND_OFFSET};
    use super::super::instance_type::{CONS_TWO_BYTE_STRING_TYPE, SEQ_ONE_BYTE_STRING_TYPE, SEQ_TWO_BYTE_STRING_TYPE};
    use super::super::map::set_instance_type;
    use super::super::map_word::MapWord;
    use super::super::seq_one_byte_string::seq_set_chars;
    use super::super::seq_two_byte_string::seq_set;
    use super::super::string::set_length;
    use super::super::string_does_not_contain_escape::*;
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

    /// Проверяет однобайтную строку: обычные символы и каждый escapable.
    #[test]
    fn no_escape_one_byte() {
        with_map(SEQ_ONE_BYTE_STRING_TYPE, |map| {
            with_string(|string, base| {
                // SAFETY: карта и строка в валидных буферах.
                unsafe {
                    std::ptr::write(base as *mut usize, MapWord::from_map(map).ptr());
                    set_length(string, 3);
                    seq_set_chars(string.unchecked_cast(), 0, b"a b");
                    assert!(does_not_contain_escape_characters_of(string));
                    for bad in [b'"', b'\\', 0x1F] {
                        seq_set_chars(string.unchecked_cast(), 1, &[bad]);
                        assert!(!does_not_contain_escape_characters_of(string), "байт {bad:#x}");
                    }
                    // 0x7F не escapable по эталону.
                    seq_set_chars(string.unchecked_cast(), 1, &[0x7F]);
                    assert!(does_not_contain_escape_characters_of(string));
                }
            })
        });
    }

    /// Проверяет суррогат в двухбайтной строке и обход cons-дерева.
    #[test]
    fn no_escape_two_byte_and_cons() {
        with_map(CONS_TWO_BYTE_STRING_TYPE, |cons_map| {
            with_map(SEQ_TWO_BYTE_STRING_TYPE, |leaf_map| {
                with_string(|left, left_base| {
                    with_string(|right, right_base| {
                        with_string(|cons, cons_base| {
                            // SAFETY: карты и строки в валидных буферах.
                            unsafe {
                                std::ptr::write(left_base as *mut usize, MapWord::from_map(leaf_map).ptr());
                                set_length(left, 2);
                                seq_set(left.unchecked_cast(), 0, 0x4F60);
                                seq_set(left.unchecked_cast(), 1, 0x41);
                                std::ptr::write(right_base as *mut usize, MapWord::from_map(leaf_map).ptr());
                                set_length(right, 1);
                                seq_set(right.unchecked_cast(), 0, 0x0042);
                                std::ptr::write(cons_base as *mut usize, MapWord::from_map(cons_map).ptr());
                                set_length(cons, 3);
                                std::ptr::write(
                                    (cons_base + K_CONS_STRING_FIRST_OFFSET) as *mut usize,
                                    left.ptr(),
                                );
                                std::ptr::write(
                                    (cons_base + K_CONS_STRING_SECOND_OFFSET) as *mut usize,
                                    right.ptr(),
                                );
                                assert!(does_not_contain_escape_characters_of(cons));
                                seq_set(right.unchecked_cast(), 0, 0xD800);
                                assert!(!does_not_contain_escape_characters_of(cons));
                            }
                        })
                    })
                })
            })
        });
    }
}
