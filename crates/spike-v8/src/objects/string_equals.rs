//! `String::SlowEquals`/`SlowEqualsNonThinSameLength` (string.cc)
//! эталона R0: равенство строк по длине, хешу и содержимому.
//!
//! Вход: две строки вызывающего слоя.
//! Выход: равны ли строки.
//! Зависимости: [`super::name`], [`super::string`], [`super::string_shape`],
//! [`super::string_character_stream`], [`super::seq_one_byte_string`],
//! [`super::thin_string`], [`super::map`], [`super::heap_object`],
//! [`super::instance_type`].
//! Побочные эффекты: паника для внешних строк (данные у вызывающего слоя).
//! Разыменование thin выполняется до неподвижной точки (эквивалентно
//! перезапуску Equals эталона).
//! Безопасности: функции unsafe требуют валидные строки и части.


use super::heap_object::map_word_relaxed;
use super::instance_type::{is_seq_one_byte_string, is_thin_string};
use super::map::instance_type;
use super::name::try_get_hash;
use super::seq_one_byte_string::chars_slice;
use super::string::{get_char_at, length};
use super::string_character_stream::StringCharacterStream;
use super::tagged::{String, Tagged};
use super::thin_string::actual as thin_actual;

/// InstanceType строки через карту.
///
/// # Safety
/// Строка обязана быть валидной String; требование безопасности.
unsafe fn instance_type_of(string: Tagged<String>) -> u16 {
    // SAFETY: контракт функции.
    let map = unsafe { map_word_relaxed(string.unchecked_cast()) }.to_map();
    // SAFETY: карта валидной строки.
    unsafe { instance_type(map) }
}

/// Тонкая ли строка.
///
/// # Safety
/// Строка обязана быть валидной String; требование безопасности.
unsafe fn is_thin(string: Tagged<String>) -> bool {
    // SAFETY: контракт функции.
    is_thin_string(unsafe { instance_type_of(string) })
}

/// Строка actual тонкой строки.
///
/// # Safety
/// Строка обязана быть валидной ThinString; требование безопасности.
unsafe fn thin_actual_of(string: Tagged<String>) -> Tagged<String> {
    // SAFETY: контракт функции.
    unsafe { thin_actual(string.unchecked_cast()) }.unchecked_cast()
}

/// SlowEquals эталона: быстрые проверки длины, thin и вычисленных хешей,
/// затем сравнение содержимого.
///
/// Вход: `one`; `two`. Выход: равны ли.
/// Зависимости: [`length`], [`is_thin`], [`thin_actual_of`],
/// [`try_get_hash`], [`slow_equals_non_thin_same_length_of`].
/// Побочные эффекты: паника для внешних строк.
///
/// # Safety
/// Обе строки и достижимые части обязаны быть валидными String;
/// требование безопасности.
pub unsafe fn slow_equals_of(one: Tagged<String>, two: Tagged<String>) -> bool {
    // SAFETY: контракт функции.
    unsafe {
        let len = length(one);
        if len != length(two) {
            return false;
        }
        if len == 0 {
            return true;
        }
        if is_thin(one) || is_thin(two) {
            let one = if is_thin(one) { thin_actual_of(one) } else { one };
            let two = if is_thin(two) { thin_actual_of(two) } else { two };
            return slow_equals_of(one, two);
        }
        if let (Some(one_hash), Some(two_hash)) = (
            try_get_hash(one.unchecked_cast()),
            try_get_hash(two.unchecked_cast()),
        ) {
            if one_hash != two_hash {
                return false;
            }
        }
        slow_equals_non_thin_same_length_of(len, one, two)
    }
}

/// SlowEqualsNonThinSameLength эталона: первая проверка символа, быстрый
/// путь двух однобайтных последовательных строк, иначе посимвольное
/// сравнение двумя StringCharacterStream (StringComparator).
///
/// Вход: `len` (не ноль); `one`; `two` (без thin, длины len).
/// Выход: равны ли.
/// Зависимости: [`get_char_at`], [`instance_type_of`],
/// [`is_seq_one_byte_string`], [`chars_slice`], [`StringCharacterStream`].
/// Побочные эффекты: паника для внешних строк.
///
/// # Safety
/// Обе строки и достижимые части обязаны быть валидными String;
/// требование безопасности.
pub unsafe fn slow_equals_non_thin_same_length_of(
    len: u32,
    one: Tagged<String>,
    two: Tagged<String>,
) -> bool {
    // SAFETY: контракт функции.
    unsafe {
        assert_ne!(len, 0, "SlowEqualsNonThinSameLength: длина не ноль");
        assert_eq!(len, length(one), "SlowEqualsNonThinSameLength: длина one");
        assert_eq!(len, length(two), "SlowEqualsNonThinSameLength: длина two");
        if get_char_at(one, 0) != get_char_at(two, 0) {
            return false;
        }
        if is_seq_one_byte_string(instance_type_of(one))
            && is_seq_one_byte_string(instance_type_of(two))
        {
            return chars_slice(one.unchecked_cast()) == chars_slice(two.unchecked_cast());
        }
        let mut first = StringCharacterStream::new();
        first.reset(one, 0);
        let mut second = StringCharacterStream::new();
        second.reset(two, 0);
        while first.has_more() {
            if first.get_next() != second.get_next() {
                return false;
            }
        }
        true
    }
}

#[cfg(test)]
mod tests {
    use super::super::cons_string::{K_CONS_STRING_FIRST_OFFSET, K_CONS_STRING_SECOND_OFFSET};
    use super::super::instance_type::{
        CONS_TWO_BYTE_STRING_TYPE, SEQ_ONE_BYTE_STRING_TYPE, SEQ_TWO_BYTE_STRING_TYPE,
        THIN_TWO_BYTE_STRING_TYPE,
    };
    use super::super::map::set_instance_type;
    use super::super::map_word::MapWord;
    use super::super::name::set_raw_hash_field;
    use super::super::seq_one_byte_string::seq_set_chars;
    use super::super::seq_two_byte_string::seq_set;
    use super::super::string::set_length;
    use super::super::string_equals::*;
    use super::super::name::{create_hash_field_value, HashFieldType};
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

    /// Проверяет равенство пустых строк и несовпадение длин.
    #[test]
    fn equals_lengths() {
        with_map(SEQ_ONE_BYTE_STRING_TYPE, |map| {
            with_string(|one, one_base| {
                with_string(|two, two_base| {
                    // SAFETY: карты и строки в валидных буферах.
                    unsafe {
                        for (string, base) in [(one, one_base), (two, two_base)] {
                            std::ptr::write(base as *mut usize, MapWord::from_map(map).ptr());
                            set_length(string, 0);
                        }
                        assert!(slow_equals_of(one, two));
                        set_length(two, 1);
                        assert!(!slow_equals_of(one, two));
                    }
                })
            })
        });
    }

    /// Проверяет последовательные строки: равенство, различие и
    /// смешанные кодировки с одинаковыми символами.
    #[test]
    fn equals_sequential() {
        with_map(SEQ_ONE_BYTE_STRING_TYPE, |one_map| {
            with_map(SEQ_TWO_BYTE_STRING_TYPE, |two_map| {
                with_string(|one, one_base| {
                    with_string(|two, two_base| {
                        // SAFETY: карты и строки в валидных буферах.
                        unsafe {
                            std::ptr::write(one_base as *mut usize, MapWord::from_map(one_map).ptr());
                            set_length(one, 2);
                            seq_set_chars(one.unchecked_cast(), 0, b"AB");
                            std::ptr::write(two_base as *mut usize, MapWord::from_map(two_map).ptr());
                            set_length(two, 2);
                            seq_set(two.unchecked_cast(), 0, 0x41);
                            seq_set(two.unchecked_cast(), 1, 0x42);
                            assert!(slow_equals_of(one, two));
                            seq_set(two.unchecked_cast(), 1, 0x43);
                            assert!(!slow_equals_of(one, two));
                        }
                    })
                })
            })
        });
    }

    /// Проверяет разыменование тонких строк.
    #[test]
    fn equals_thin() {
        with_map(THIN_TWO_BYTE_STRING_TYPE, |thin_map| {
            with_map(SEQ_TWO_BYTE_STRING_TYPE, |actual_map| {
                with_string(|actual, actual_base| {
                    with_string(|thin, thin_base| {
                        with_string(|other, other_base| {
                            // SAFETY: карты и строки в валидных буферах.
                            unsafe {
                                std::ptr::write(actual_base as *mut usize, MapWord::from_map(actual_map).ptr());
                                set_length(actual, 2);
                                seq_set(actual.unchecked_cast(), 0, 0x4F60);
                                seq_set(actual.unchecked_cast(), 1, 0x597D);
                                std::ptr::write(thin_base as *mut usize, MapWord::from_map(thin_map).ptr());
                                set_length(thin, 2);
                                std::ptr::write(
                                    (thin_base + K_THIN_STRING_ACTUAL_OFFSET) as *mut usize,
                                    actual.ptr(),
                                );
                                std::ptr::write(other_base as *mut usize, MapWord::from_map(actual_map).ptr());
                                set_length(other, 2);
                                seq_set(other.unchecked_cast(), 0, 0x4F60);
                                seq_set(other.unchecked_cast(), 1, 0x597D);
                                assert!(slow_equals_of(thin, other));
                                seq_set(other.unchecked_cast(), 1, 0x0041);
                                assert!(!slow_equals_of(thin, other));
                            }
                        })
                    })
                })
            })
        });
    }

    /// Проверяет cons против плоской строки через потоки символов.
    #[test]
    fn equals_cons() {
        with_map(CONS_TWO_BYTE_STRING_TYPE, |cons_map| {
            with_map(SEQ_ONE_BYTE_STRING_TYPE, |leaf_map| {
                with_string(|left, left_base| {
                    with_string(|right, right_base| {
                        with_string(|cons, cons_base| {
                            with_string(|flat, flat_base| {
                                // SAFETY: карты и строки в валидных буферах.
                                unsafe {
                                    std::ptr::write(left_base as *mut usize, MapWord::from_map(leaf_map).ptr());
                                    set_length(left, 2);
                                    seq_set_chars(left.unchecked_cast(), 0, b"ab");
                                    std::ptr::write(right_base as *mut usize, MapWord::from_map(leaf_map).ptr());
                                    set_length(right, 2);
                                    seq_set_chars(right.unchecked_cast(), 0, b"cd");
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
                                    std::ptr::write(flat_base as *mut usize, MapWord::from_map(leaf_map).ptr());
                                    set_length(flat, 4);
                                    seq_set_chars(flat.unchecked_cast(), 0, b"abcd");
                                    assert!(slow_equals_of(cons, flat));
                                    seq_set_chars(flat.unchecked_cast(), 3, b"e");
                                    assert!(!slow_equals_of(cons, flat));
                                }
                            })
                        })
                    })
                })
            })
        });
    }

    /// Проверяет быстрый отрицательный ответ по вычисленным хешам.
    #[test]
    fn equals_hash_fast_negative() {
        with_map(SEQ_ONE_BYTE_STRING_TYPE, |map| {
            with_string(|one, one_base| {
                with_string(|two, two_base| {
                    // SAFETY: карты и строки в валидных буферах.
                    unsafe {
                        std::ptr::write(one_base as *mut usize, MapWord::from_map(map).ptr());
                        set_length(one, 2);
                        seq_set_chars(one.unchecked_cast(), 0, b"ab");
                        set_raw_hash_field(one.unchecked_cast(), create_hash_field_value(11, HashFieldType::Hash));
                        std::ptr::write(two_base as *mut usize, MapWord::from_map(map).ptr());
                        set_length(two, 2);
                        seq_set_chars(two.unchecked_cast(), 0, b"cd");
                        set_raw_hash_field(two.unchecked_cast(), create_hash_field_value(22, HashFieldType::Hash));
                        assert!(!slow_equals_of(one, two));
                    }
                })
            })
        });
    }
}
