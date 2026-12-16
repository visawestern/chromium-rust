//! `String::ToArrayIndex` (string.cc) эталона R0: AsArrayIndex с
//! ограничением i32.
//!
//! Вход: строка и замыкание EnsureRawHash вызывающего слоя.
//! Выход: индекс i32 или −1.
//! Зависимости: [`super::string_array_index`].
//! Побочные эффекты: см. AsArrayIndex.
//! Безопасности: функция unsafe требует валидную строку и части.


use super::string_array_index::as_array_index_of;
use super::tagged::{String, Tagged};

/// ToArrayIndex эталона: AsArrayIndex, только значения не больше
/// i32::MAX, иначе −1. Через 24-битное поле индекса большие значения
/// недостижимы, проверка сохранена как в эталоне.
///
/// Вход: `string`; `ensure_raw_hash`.
/// Выход: индекс или −1.
/// Зависимости: [`as_array_index_of`].
/// Побочные эффекты: см. [`as_array_index_of`].
///
/// # Safety
/// Строка и достижимые части обязаны быть валидными String; требование
/// безопасности.
pub unsafe fn to_array_index_of(
    string: Tagged<String>,
    ensure_raw_hash: &impl Fn() -> u32,
) -> i32 {
    // SAFETY: контракт функции.
    let Some(index) = (unsafe { as_array_index_of(string, ensure_raw_hash) }) else {
        return -1;
    };
    if index <= i32::MAX as u32 {
        index as i32
    } else {
        -1
    }
}

#[cfg(test)]
mod tests {
    use super::super::instance_type::SEQ_ONE_BYTE_STRING_TYPE;
    use super::super::map::set_instance_type;
    use super::super::map_word::MapWord;
    use super::super::name::{create_hash_field_value, set_raw_hash_field, HashFieldType, K_EMPTY_HASH_FIELD};
    use super::super::seq_one_byte_string::seq_set_chars;
    use super::super::string::set_length;
    use super::super::string_hasher::make_array_index_hash;
    use super::super::string_to_array_index::*;
    use super::super::tagged::{Map, String, Tagged};

    /// Выровненный буфер строки на 48 байт.
    #[repr(align(8))]
    struct StringBuffer([u8; 48]);

    /// Выровненный буфер карты на 72 байта.
    #[repr(align(8))]
    struct MapBytes([u8; 72]);

    /// Создаёт строку с заданным хеш-полем и символами.
    fn with_string<R>(raw_hash_field: u32, chars: &[u8], f: impl FnOnce(Tagged<String>) -> R) -> R {
        let mut map_buf = MapBytes([0u8; 72]);
        let map = Tagged::<Map>::from_heap_address(std::ptr::addr_of_mut!(map_buf.0) as usize);
        let mut buf = StringBuffer([0u8; 48]);
        let base = std::ptr::addr_of_mut!(buf.0) as usize;
        let string = Tagged::<String>::from_heap_address(base);
        // SAFETY: карта и строка внутри валидных выровненных буферов.
        unsafe {
            set_instance_type(map, SEQ_ONE_BYTE_STRING_TYPE);
            std::ptr::write(base as *mut usize, MapWord::from_map(map).ptr());
            set_length(string, chars.len() as u32);
            seq_set_chars(string.unchecked_cast(), 0, chars);
            set_raw_hash_field(string.unchecked_cast(), raw_hash_field);
        }
        f(string)
    }

    /// Проверяет кешированный индекс, отказ для вычисленного не-индекса и
    /// разбор медленного пути.
    #[test]
    fn to_array_index() {
        with_string(make_array_index_hash(42, 2), b"42", |string| {
            // SAFETY: строка в валидном буфере.
            unsafe {
                assert_eq!(to_array_index_of(string, &|| panic!("EnsureRawHash не нужен")), 42);
            }
        });
        with_string(create_hash_field_value(0x1234, HashFieldType::Hash), b"ab", |string| {
            // SAFETY: строка в валидном буфере.
            unsafe {
                assert_eq!(to_array_index_of(string, &|| panic!("EnsureRawHash не нужен")), -1);
            }
        });
        with_string(K_EMPTY_HASH_FIELD, b"123", |string| {
            // SAFETY: строка в валидном буфере.
            unsafe {
                assert_eq!(to_array_index_of(string, &|| make_array_index_hash(123, 3)), 123);
            }
        });
        with_string(K_EMPTY_HASH_FIELD, b"abc", |string| {
            // SAFETY: строка в валидном буфере.
            unsafe {
                assert_eq!(to_array_index_of(string, &|| create_hash_field_value(0x1234, HashFieldType::Hash)), -1);
            }
        });
    }
}
