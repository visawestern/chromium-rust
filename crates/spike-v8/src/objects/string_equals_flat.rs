//! `String::SlowEquals(Isolate*, DirectHandle, DirectHandle)`
//! (string.cc) эталона R0 после Flatten: плоское сравнение содержимого.
//!
//! Вход: две плоские строки вызывающего слоя.
//! Выход: равны ли строки.
//! Зависимости: [`super::string`], [`super::string_get_flat_content`],
//! [`super::string_flat_content`], [`super::name`], [`super::thin_string`],
//! [`super::map`], [`super::heap_object`], [`super::instance_type`].
//! Побочные эффекты: паника для внешних строк (данные у вызывающего слоя).
//! Flatten (мутирующая операция кучи) остаётся вызывающему: строки должны
//! быть уже плоскими. Пролог (длина, thin, хеши) повторяет эталонную
//! отдельную функцию для handle-формы.
//! Безопасности: функция unsafe требует валидные строки и части.


use super::heap_object::map_word_relaxed;
use super::instance_type::is_thin_string;
use super::map::instance_type;
use super::name::try_get_hash;
use super::string::length;
use super::string_get_flat_content::{get_flat_content_of, FlatContentOutcome};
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

/// CompareCharsEqual: поэлементное сравнение с расширением до u16.
fn compare_chars_equal<A: Copy + Into<u16>, B: Copy + Into<u16>>(
    a: &[A],
    b: &[B],
    length: u32,
) -> bool {
    assert!(
        a.len() >= length as usize && b.len() >= length as usize,
        "CompareCharsEqual: длины покрывают окно"
    );
    for index in 0..length as usize {
        if a[index].into() != b[index].into() {
            return false;
        }
    }
    true
}

/// SlowEquals(Isolate*, handles) эталона после Flatten: строки обязаны
/// быть плоскими (Flatten остаётся слою кучи вызывающего).
///
/// Вход: `one`; `two`. Выход: равны ли.
/// Зависимости: [`length`], [`is_thin`], [`thin_actual_of`],
/// [`try_get_hash`], [`get_flat_content_of`], [`compare_chars_equal`].
/// Побочные эффекты: паника для внешних строк.
///
/// # Safety
/// Обе строки и достижимые части обязаны быть валидными плоскими String;
/// требование безопасности.
pub unsafe fn slow_equals_flat_of(one: Tagged<String>, two: Tagged<String>) -> bool {
    // SAFETY: контракт функции.
    unsafe {
        let one_length = length(one);
        if one_length != length(two) {
            return false;
        }
        if one_length == 0 {
            return true;
        }
        if is_thin(one) || is_thin(two) {
            let one = if is_thin(one) { thin_actual_of(one) } else { one };
            let two = if is_thin(two) { thin_actual_of(two) } else { two };
            return slow_equals_flat_of(one, two);
        }
        if let (Some(one_hash), Some(two_hash)) = (
            try_get_hash(one.unchecked_cast()),
            try_get_hash(two.unchecked_cast()),
        ) {
            if one_hash != two_hash {
                return false;
            }
        }
        let flat1 = get_flat_content_of(one);
        let flat2 = get_flat_content_of(two);
        let (FlatContentOutcome::Content(content1), FlatContentOutcome::Content(content2)) =
            (flat1, flat2)
        else {
            panic!("SlowEquals: данные внешней строки у вызывающего слоя");
        };
        if content1.is_one_byte() && content2.is_one_byte() {
            compare_chars_equal(
                content1.to_one_byte_vector(),
                content2.to_one_byte_vector(),
                one_length,
            )
        } else if content1.is_two_byte() && content2.is_two_byte() {
            compare_chars_equal(
                content1.to_uc16_vector(),
                content2.to_uc16_vector(),
                one_length,
            )
        } else if content1.is_one_byte() && content2.is_two_byte() {
            compare_chars_equal(
                content1.to_one_byte_vector(),
                content2.to_uc16_vector(),
                one_length,
            )
        } else if content1.is_two_byte() && content2.is_one_byte() {
            compare_chars_equal(
                content1.to_uc16_vector(),
                content2.to_one_byte_vector(),
                one_length,
            )
        } else {
            panic!("SlowEquals: UNREACHABLE")
        }
    }
}

#[cfg(test)]
mod tests {
    use super::super::instance_type::{
        EXTERNAL_ONE_BYTE_STRING_TYPE, SEQ_ONE_BYTE_STRING_TYPE, SEQ_TWO_BYTE_STRING_TYPE,
        THIN_TWO_BYTE_STRING_TYPE,
    };
    use super::super::map::set_instance_type;
    use super::super::map_word::MapWord;
    use super::super::name::{create_hash_field_value, set_raw_hash_field, HashFieldType};
    use super::super::seq_one_byte_string::seq_set_chars;
    use super::super::seq_two_byte_string::seq_set;
    use super::super::string::set_length;
    use super::super::string_equals_flat::*;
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

    /// Проверяет плоское сравнение последовательных строк одной и разных
    /// кодировок.
    #[test]
    fn equals_flat_sequential() {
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
                            assert!(slow_equals_flat_of(one, two));
                            seq_set(two.unchecked_cast(), 1, 0x43);
                            assert!(!slow_equals_flat_of(one, two));
                        }
                    })
                })
            })
        });
    }

    /// Проверяет разыменование тонкой строки до плоского сравнения.
    #[test]
    fn equals_flat_thin() {
        with_map(THIN_TWO_BYTE_STRING_TYPE, |thin_map| {
            with_map(SEQ_TWO_BYTE_STRING_TYPE, |actual_map| {
                with_string(|actual, actual_base| {
                    with_string(|thin, thin_base| {
                        with_string(|other, other_base| {
                            // SAFETY: карты и строки в валидных буферах.
                            unsafe {
                                std::ptr::write(actual_base as *mut usize, MapWord::from_map(actual_map).ptr());
                                set_length(actual, 1);
                                seq_set(actual.unchecked_cast(), 0, 0x4F60);
                                std::ptr::write(thin_base as *mut usize, MapWord::from_map(thin_map).ptr());
                                set_length(thin, 1);
                                std::ptr::write(
                                    (thin_base + K_THIN_STRING_ACTUAL_OFFSET) as *mut usize,
                                    actual.ptr(),
                                );
                                std::ptr::write(other_base as *mut usize, MapWord::from_map(actual_map).ptr());
                                set_length(other, 1);
                                seq_set(other.unchecked_cast(), 0, 0x4F60);
                                assert!(slow_equals_flat_of(thin, other));
                            }
                        })
                    })
                })
            })
        });
    }

    /// Проверяет быстрый отрицательный ответ по вычисленным хешам.
    #[test]
    fn equals_flat_hash_fast_negative() {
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
                        assert!(!slow_equals_flat_of(one, two));
                    }
                })
            })
        });
    }

    /// Проверяет внешнюю строку: данные у вызывающего слоя.
    #[test]
    #[should_panic]
    fn equals_flat_external_panics() {
        with_map(EXTERNAL_ONE_BYTE_STRING_TYPE, |external_map| {
            with_map(SEQ_ONE_BYTE_STRING_TYPE, |leaf_map| {
                with_string(|external, external_base| {
                    with_string(|flat, flat_base| {
                        // SAFETY: карты и строки в валидных буферах.
                        unsafe {
                            std::ptr::write(external_base as *mut usize, MapWord::from_map(external_map).ptr());
                            set_length(external, 1);
                            std::ptr::write(flat_base as *mut usize, MapWord::from_map(leaf_map).ptr());
                            set_length(flat, 1);
                            let _ = slow_equals_flat_of(external, flat);
                        }
                    })
                })
            })
        });
    }
}
