//! Обёртки `Name::IsArrayIndex`/`AsArrayIndex`/`AsIntegerIndex`
//! (string-inl.h) эталона R0: индекс только для Name, являющегося String.
//!
//! Вход: Name и замыкание EnsureRawHash вызывающего слоя.
//! Выход: значение индекса или его отсутствие.
//! Зависимости: [`super::string_array_index`], [`super::instance_type`],
//! [`super::map`], [`super::heap_object`].
//! Побочные эффекты: нет; паника для внешних строк в медленном пути.
//! Безопасности: функции unsafe требуют валидный Name.


use super::heap_object::map_word_relaxed;
use super::instance_type::is_string;
use super::map::instance_type;
use super::string_array_index::{as_array_index_of, as_integer_index_of};
use super::tagged::{Name, Tagged};

/// InstanceType имени через карту.
///
/// # Safety
/// Объект обязан быть валидным Name; требование безопасности.
unsafe fn instance_type_of(name: Tagged<Name>) -> u16 {
    // SAFETY: контракт функции.
    let map = unsafe { map_word_relaxed(name.unchecked_cast()) }.to_map();
    // SAFETY: карта валидного Name.
    unsafe { instance_type(map) }
}

/// Name::IsArrayIndex: результат AsArrayIndex по имени.
///
/// Вход: `name`; `ensure_raw_hash`. Выход: является ли индексом.
/// Зависимости: [`name_as_array_index_of`].
/// Побочные эффекты: см. [`name_as_array_index_of`].
///
/// # Safety
/// Name обязан быть валидным, а при строке — валидной String с частями.
/// Требование безопасности.
pub unsafe fn name_is_array_index_of(
    name: Tagged<Name>,
    ensure_raw_hash: &impl Fn() -> u32,
) -> bool {
    // SAFETY: контракт функции.
    unsafe { name_as_array_index_of(name, ensure_raw_hash) }.is_some()
}

/// Name::AsArrayIndex: только для String, иначе None.
///
/// Вход: `name`; `ensure_raw_hash`. Выход: значение индекса.
/// Зависимости: [`instance_type_of`], [`is_string`], [`as_array_index_of`].
/// Побочные эффекты: вызывает `ensure_raw_hash` в медленном пути.
///
/// # Safety
/// Name обязан быть валидным, а при строке — валидной String с частями.
/// Требование безопасности.
pub unsafe fn name_as_array_index_of(
    name: Tagged<Name>,
    ensure_raw_hash: &impl Fn() -> u32,
) -> Option<u32> {
    // SAFETY: контракт функции.
    if !is_string(unsafe { instance_type_of(name) }) {
        return None;
    }
    // SAFETY: тип строки, контракт функции.
    unsafe { as_array_index_of(name.unchecked_cast(), ensure_raw_hash) }
}

/// Name::AsIntegerIndex: только для String, иначе None.
///
/// Вход: `name`; `ensure_raw_hash`. Выход: значение индекса u64.
/// Зависимости: [`instance_type_of`], [`is_string`], [`as_integer_index_of`].
/// Побочные эффекты: вызывает `ensure_raw_hash` в медленном пути.
///
/// # Safety
/// Name обязан быть валидным, а при строке — валидной String с частями.
/// Требование безопасности.
pub unsafe fn name_as_integer_index_of(
    name: Tagged<Name>,
    ensure_raw_hash: &impl Fn() -> u32,
) -> Option<u64> {
    // SAFETY: контракт функции.
    if !is_string(unsafe { instance_type_of(name) }) {
        return None;
    }
    // SAFETY: тип строки, контракт функции.
    unsafe { as_integer_index_of(name.unchecked_cast(), ensure_raw_hash) }
}

#[cfg(test)]
mod tests {
    use super::super::instance_type::SEQ_ONE_BYTE_STRING_TYPE;
    use super::super::map::set_instance_type;
    use super::super::map_word::MapWord;
    use super::super::name::{set_raw_hash_field, K_EMPTY_HASH_FIELD};
    use super::super::name_array_index::*;
    use super::super::seq_one_byte_string::seq_set_chars;
    use super::super::string::set_length;
    use super::super::string_hasher::make_array_index_hash;
    use super::super::tagged::{Map, Name, String, Tagged};

    /// Выровненный буфер строки на 48 байт.
    #[repr(align(8))]
    struct StringBuffer([u8; 48]);

    /// Выровненный буфер карты на 72 байта.
    #[repr(align(8))]
    struct MapBytes([u8; 72]);

    /// Создаёт Name с заданным instance type, хеш-полем и символами.
    fn with_name<R>(
        instance_type: u16,
        raw_hash_field: u32,
        chars: &[u8],
        f: impl FnOnce(Tagged<Name>) -> R,
    ) -> R {
        let mut map_buf = MapBytes([0u8; 72]);
        let map = Tagged::<Map>::from_heap_address(std::ptr::addr_of_mut!(map_buf.0) as usize);
        let mut buf = StringBuffer([0u8; 48]);
        let base = std::ptr::addr_of_mut!(buf.0) as usize;
        let string = Tagged::<String>::from_heap_address(base);
        // SAFETY: карта и строка внутри валидных выровненных буферов.
        unsafe {
            set_instance_type(map, instance_type);
            std::ptr::write(base as *mut usize, MapWord::from_map(map).ptr());
            set_length(string, chars.len() as u32);
            seq_set_chars(string.unchecked_cast(), 0, chars);
            set_raw_hash_field(string.unchecked_cast(), raw_hash_field);
        }
        f(string.unchecked_cast())
    }

    /// Проверяет Name-обёртки для строки: IsArrayIndex, AsArrayIndex и
    /// AsIntegerIndex по кешированному полю.
    #[test]
    fn name_string_indexes() {
        with_name(SEQ_ONE_BYTE_STRING_TYPE, make_array_index_hash(42, 2), b"42", |name| {
            // SAFETY: Name внутри валидного буфера.
            unsafe {
                assert!(name_is_array_index_of(name, &|| panic!("EnsureRawHash не нужен")));
                assert_eq!(
                    name_as_array_index_of(name, &|| panic!("EnsureRawHash не нужен")),
                    Some(42)
                );
                assert_eq!(
                    name_as_integer_index_of(name, &|| panic!("EnsureRawHash не нужен")),
                    Some(42)
                );
            }
        });
    }

    /// Проверяет медленный путь Name для короткой строки с пустым полем.
    #[test]
    fn name_slow_indexes() {
        with_name(SEQ_ONE_BYTE_STRING_TYPE, K_EMPTY_HASH_FIELD, b"123", |name| {
            // SAFETY: Name внутри валидного буфера.
            unsafe {
                assert_eq!(
                    name_as_array_index_of(name, &|| make_array_index_hash(123, 3)),
                    Some(123)
                );
                assert_eq!(
                    name_as_integer_index_of(name, &|| make_array_index_hash(123, 3)),
                    Some(123)
                );
            }
        });
    }

    /// Проверяет не-строку: предикат Is<String> ложно, поля не читаются.
    #[test]
    fn name_non_string() {
        with_name(0x8000, 0, b"", |name| {
            // SAFETY: Name внутри валидного буфера.
            unsafe {
                assert!(!name_is_array_index_of(name, &|| panic!("не строка")));
                assert_eq!(name_as_array_index_of(name, &|| panic!("не строка")), None);
                assert_eq!(name_as_integer_index_of(name, &|| panic!("не строка")), None);
            }
        });
    }
}
