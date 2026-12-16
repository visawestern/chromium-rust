//! Шаги миграции быстрых свойств в NameDictionary из
//! `MigrateFastToSlow` (js-objects.cc), `FieldIndex::ForDetails`
//! (field-index-inl.h) и базы хэш-таблиц эталона R0.
//!
//! Вход: детали дескриптора, карта вызывающего слоя, слова записей
//! предоставленной таблицы.
//! Выход: число свойств словаря, словарные детали, план хранилища
//! поля, место вставки и счётчики элементов.
//! Зависимости: [`super::hash_table`] (пробы), PropertyDetails и
//! `offset_of_element_at` PropertyArray существующего порта.
//! Побочные эффекты: нет; паника при отсутствии заголовка таблицы.
//! Безопасности: unsafe только чтение карты; см. SAFETY.


use super::hash_table::{first_probe_of, next_probe};
use super::map::{get_in_object_properties, inobject_properties_start_or_constructor_function_index};
use super::property_details::{PropertyConstness, PropertyDetails};
use super::representation::Representation;
use super::tagged::{Map, Tagged};

/// kInitialCapacity PropertyDictionary эталона.
pub const K_DICTIONARY_INITIAL_CAPACITY: i32 = 2;
/// OFFSET_OF_DATA_START(PropertyArray): смещение первого элемента
/// (заголовок map + length, согласовано с offset_of_element_at(0)=16).
pub const K_PROPERTY_ARRAY_DATA_START: usize = 16;

/// Число свойств нового словаря при миграции: реальные плюс
/// ожидаемые дополнительные, иначе запас на два свойства.
///
/// Вход: `real_size`; `expected_additional_properties`. Выход: число.
/// Зависимости: нет. Побочные эффекты: нет.
pub const fn property_count_for_migration_of(real_size: i32, expected_additional_properties: i32) -> i32 {
    if expected_additional_properties > 0 {
        real_size + expected_additional_properties
    } else {
        real_size + K_DICTIONARY_INITIAL_CAPACITY
    }
}

/// Словарные детали мигрируемого дескриптора: kind/attributes и
/// constness при трекинге (иначе Mutable), индекс словаря 0.
///
/// Вход: `details`; `const_tracking`. Выход: детали для словаря.
/// Зависимости: [`PropertyDetails::for_dictionary`]. Побочные эффекты: нет.
pub fn dictionary_details_for_migration_of(details: PropertyDetails, const_tracking: bool) -> PropertyDetails {
    let constness = if const_tracking { details.constness() } else { PropertyConstness::Mutable };
    PropertyDetails::for_dictionary(details.kind(), details.attributes(), constness, 0)
}

/// План хранилища поля по FieldIndex::ForDetails эталона: смещение
/// поля в словах, in-object признак, double-кодировка, начало данных
/// хранилища (in-object старт карты или PropertyArray).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct FieldStoragePlan {
    /// Смещение поля от начала хранилища в словах.
    pub offset_in_words: i32,
    /// Поле в объекте (иначе в PropertyArray).
    pub is_in_object: bool,
    /// Кодировка double представления.
    pub is_double: bool,
    /// Число in-object свойств карты.
    pub inobject_property_count: i32,
    /// Смещение первого поля хранилища в байтах.
    pub first_field_offset_in_storage: usize,
    /// Итоговое смещение поля в байтах.
    pub storage_offset_bytes: usize,
}

/// План FieldIndex::ForDetails эталона: кодировка и смещение
/// first_field_offset_in_storage по in-object ветке.
///
/// Вход: `map`; `details`. Выход: план.
/// Зависимости: [`get_in_object_properties`], [`inobject_properties_start_or_constructor_function_index`].
/// Побочные эффекты: нет.
///
/// # Safety
/// Карта обязана быть валидным Map; требование безопасности.
pub unsafe fn field_storage_of(map: Tagged<Map>, details: PropertyDetails) -> FieldStoragePlan {
    // SAFETY: контракт функции — валидная карта.
    unsafe {
        let is_in_object = details.is_in_object();
        let first = if is_in_object {
            (inobject_properties_start_or_constructor_function_index(map) as usize) * 8
        } else {
            K_PROPERTY_ARRAY_DATA_START
        };
        let offset_in_words = details.field_offset() as i32;
        FieldStoragePlan {
            offset_in_words,
            is_in_object,
            is_double: details.representation() == Representation::double(),
            inobject_property_count: get_in_object_properties(map),
            first_field_offset_in_storage: first,
            storage_offset_bytes: first + offset_in_words as usize * 8,
        }
    }
}

/// FindInsertionEntry эталона: пробы до записи, не являющейся ключом
/// (hole или undefined), при гарантии неполной таблицы.
///
/// Вход: `capacity`; `hash`; `key_at`; `is_key`. Выход: запись.
/// Зависимости: [`first_probe_of`], [`next_probe`]. Побочные эффекты: нет.
pub fn find_insertion_entry_of<K: Copy, A: Fn(u32) -> K, I: Fn(K) -> bool>(
    capacity: u32,
    hash: u32,
    key_at: &A,
    is_key: &I,
) -> u32 {
    let mut entry = first_probe_of(hash, capacity, false, 0);
    let mut count = 1u32;
    loop {
        if !is_key(key_at(entry)) {
            return entry;
        }
        entry = next_probe(entry, count, capacity);
        count += 1;
    }
}

/// ElementAdded эталона: число элементов плюс один.
pub const fn element_added_of(number_of_elements: i32) -> i32 {
    number_of_elements + 1
}

/// ElementRemoved эталона: элементов минус один, удалённых плюс один.
pub const fn element_removed_of(number_of_elements: i32, number_of_deleted: i32) -> (i32, i32) {
    (number_of_elements - 1, number_of_deleted + 1)
}

/// ElementsRemoved(n) эталона: элементов минус n, удалённых плюс n.
pub const fn elements_removed_of(number_of_elements: i32, number_of_deleted: i32, n: i32) -> (i32, i32) {
    (number_of_elements - n, number_of_deleted + n)
}

#[cfg(test)]
mod tests {
    use super::super::map::{set_instance_size_in_words, set_inobject_properties_start_or_constructor_function_index};
    use super::super::name_dictionary::*;
    use super::super::property_details::{PropertyConstness, PropertyDetails, PropertyKind, PropertyLocation};
    use super::super::representation::Representation;
    use super::super::tagged::{Map, Tagged};

    /// Буфер карты на 72 байта.
    #[repr(align(8))]
    struct MapBuffer([u8; 72]);

    /// Проверяет начальную ёмкость словаря.
    #[test]
    fn initial_capacity() {
        assert_eq!(K_DICTIONARY_INITIAL_CAPACITY, 2);
    }

    /// Проверяет расчёт числа свойств при миграции.
    #[test]
    fn property_count_for_migration() {
        assert_eq!(property_count_for_migration_of(3, 5), 8);
        assert_eq!(property_count_for_migration_of(3, 0), 5);
        assert_eq!(property_count_for_migration_of(3, -1), 5);
        assert_eq!(property_count_for_migration_of(0, 0), 2);
    }

    /// Проверяет словарные детали миграции с трекингом constness.
    #[test]
    fn dictionary_details_for_migration() {
        let fast = PropertyDetails::for_fast_without_index(
            PropertyKind::Data,
            7,
            PropertyLocation::Field,
            PropertyConstness::Const,
            Representation::tagged(),
        );
        let tracked = dictionary_details_for_migration_of(fast, true);
        assert_eq!(tracked.kind(), PropertyKind::Data);
        assert_eq!(tracked.attributes(), 7);
        assert_eq!(tracked.constness(), PropertyConstness::Const);
        assert_eq!(tracked.location(), PropertyLocation::Field);
        assert_eq!(tracked.dictionary_index(), 0);
        let untracked = dictionary_details_for_migration_of(fast, false);
        assert_eq!(untracked.constness(), PropertyConstness::Mutable);
    }

    /// Проверяет план хранилища поля по деталям и карте.
    #[test]
    fn field_storage_plan() {
        let mut buf = MapBuffer([0u8; 72]);
        // SAFETY: карта внутри валидного буфера.
        unsafe {
            let map = Tagged::<Map>::from_heap_address(std::ptr::addr_of_mut!(buf.0) as usize);
            set_instance_size_in_words(map, 12);
            set_inobject_properties_start_or_constructor_function_index(map, 8);
            let in_object = PropertyDetails::for_fast(
                PropertyKind::Data,
                0,
                PropertyLocation::Field,
                PropertyConstness::Mutable,
                Representation::double(),
                3 * 8,
                true,
            );
            let plan = field_storage_of(map, in_object);
            assert!(plan.is_in_object);
            assert!(plan.is_double);
            assert_eq!(plan.offset_in_words, 3);
            assert_eq!(plan.inobject_property_count, 4);
            assert_eq!(plan.first_field_offset_in_storage, 64);
            assert_eq!(plan.storage_offset_bytes, 64 + 24);
            let out_object = PropertyDetails::for_fast(
                PropertyKind::Data,
                0,
                PropertyLocation::Field,
                PropertyConstness::Mutable,
                Representation::tagged(),
                2 * 8,
                false,
            );
            let plan = field_storage_of(map, out_object);
            assert!(!plan.is_in_object);
            assert!(!plan.is_double);
            assert_eq!(plan.first_field_offset_in_storage, K_PROPERTY_ARRAY_DATA_START);
            assert_eq!(plan.storage_offset_bytes, K_PROPERTY_ARRAY_DATA_START + 16);
        }
    }

    /// Проверяет поиск места вставки пробами до не-ключа.
    #[test]
    fn insertion_entry_probing() {
        let entries = [0u32, 1, 42, 7];
        let key_at = |entry: u32| entries[entry as usize];
        let is_key = |word: u32| word != 0 && word != 1;
        // hash 2: entry 2 занят, entry 3 занят, entry 1 hole → 1.
        assert_eq!(find_insertion_entry_of(4, 2, &key_at, &is_key), 1);
        // hash 0: entry 0 undefined → 0.
        assert_eq!(find_insertion_entry_of(4, 0, &key_at, &is_key), 0);
        // hash 1: entry 1 hole сразу.
        assert_eq!(find_insertion_entry_of(4, 1, &key_at, &is_key), 1);
    }

    /// Проверяет счётчики элементов заголовка.
    #[test]
    fn element_counters() {
        assert_eq!(element_added_of(2), 3);
        assert_eq!(element_removed_of(2, 1), (1, 2));
        assert_eq!(elements_removed_of(5, 1, 3), (2, 4));
    }
}
