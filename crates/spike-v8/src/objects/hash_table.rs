//! База хэш-таблиц и форма NameDictionary из `hash-table.h`,
//! `hash-table-inl.h`, `objects.cc` и `dictionary.h` эталона R0.
//!
//! Вход: числа ёмкости/элементов/удалённых и слова записей
//! предоставленной таблицы вызывающего слоя.
//! Выход: индексы заголовка и записей, ёмкость, проверки места,
//! пробы и найденная запись.
//! Зависимости: `round_up_to_power_of_two32`/`round_down_to_power_of_two32`
//! базы порта и kMaxLength FixedArray.
//! Побочные эффекты: нет (чистая арифметика); паника при DCHECK.
//! Безопасности: unsafe нет, все функции над значениями.


use super::fixed_array_new::K_FIXED_ARRAY_MAX_LENGTH;
use crate::base::bits::{round_down_to_power_of_two32, round_up_to_power_of_two32};

/// Индекс числа элементов в заголовке HashTableBase.
pub const K_NUMBER_OF_ELEMENTS_INDEX: i32 = 0;
/// Индекс числа удалённых элементов.
pub const K_NUMBER_OF_DELETED_ELEMENTS_INDEX: i32 = 1;
/// Индекс ёмкости.
pub const K_CAPACITY_INDEX: i32 = 2;
/// Индекс начала prefix-полей (первое поле после заголовка).
pub const K_PREFIX_START_INDEX: i32 = 3;
/// Минимальная ёмкость новой таблицы.
pub const K_MIN_CAPACITY: u32 = 4;

/// kPrefixSize формы NameDictionaryShape.
pub const NAME_DICTIONARY_PREFIX_SIZE: i32 = 3;
/// kEntrySize формы NameDictionaryShape.
pub const NAME_DICTIONARY_ENTRY_SIZE: i32 = 3;
/// kEntryValueIndex BaseNameDictionaryShape.
pub const NAME_DICTIONARY_ENTRY_VALUE_INDEX: i32 = 1;
/// kElementsStartIndex = kPrefixStartIndex + kPrefixSize.
pub const NAME_DICTIONARY_ELEMENTS_START_INDEX: i32 = K_PREFIX_START_INDEX + NAME_DICTIONARY_PREFIX_SIZE;
/// kNextEnumerationIndexIndex BaseNameDictionary.
pub const K_NEXT_ENUMERATION_INDEX_INDEX: i32 = K_PREFIX_START_INDEX;
/// kObjectHashIndex BaseNameDictionary.
pub const K_OBJECT_HASH_INDEX: i32 = K_NEXT_ENUMERATION_INDEX_INDEX + 1;
/// kMaxCapacity NameDictionary: RoundDownToPowerOfTwo32(
/// (FixedArray::kMaxLength − elements start) / entry size);
/// статический assert эталона становится проверкой теста.
pub fn name_dictionary_max_capacity() -> u32 {
    round_down_to_power_of_two32((K_FIXED_ARRAY_MAX_LENGTH - NAME_DICTIONARY_ELEMENTS_START_INDEX as u32) / NAME_DICTIONARY_ENTRY_SIZE as u32)
}

/// EntryToIndex эталона: entry * entry size + elements start.
pub const fn name_dictionary_entry_to_index(entry: u32) -> i32 {
    (entry as i32 * NAME_DICTIONARY_ENTRY_SIZE) + NAME_DICTIONARY_ELEMENTS_START_INDEX
}

/// IndexToEntry эталона: (index − elements start) / entry size.
pub const fn name_dictionary_index_to_entry(index: i32) -> u32 {
    ((index - NAME_DICTIONARY_ELEMENTS_START_INDEX) / NAME_DICTIONARY_ENTRY_SIZE) as u32
}

/// ComputeCapacity эталона: полтора запаса, округление вверх до степени
/// двойки и не меньше минимальной ёмкости.
pub fn compute_capacity_of(at_least_space_for: u32) -> u32 {
    let raw = at_least_space_for + (at_least_space_for >> 1);
    let capacity = round_up_to_power_of_two32(raw);
    if capacity > K_MIN_CAPACITY {
        capacity
    } else {
        K_MIN_CAPACITY
    }
}

/// HasSufficientCapacityToAdd эталона: после добавления заполнение
/// меньше ёмкости, не больше половины свободного места занято
/// удалёнными и ещё половина от числа элементов остаётся свободной.
pub const fn has_sufficient_capacity_to_add_of(
    capacity: i32,
    number_of_elements: i32,
    number_of_deleted_elements: i32,
    number_of_additional_elements: i32,
) -> bool {
    let nof = number_of_elements + number_of_additional_elements;
    if nof < capacity && number_of_deleted_elements <= (capacity - nof) / 2 {
        let needed_free = nof / 2;
        if nof + needed_free <= capacity {
            return true;
        }
    }
    false
}

/// NextProbe эталона: (last + number) по маске размера.
pub const fn next_probe(last: u32, number: u32, size: u32) -> u32 {
    (last + number) & (size - 1)
}

/// FirstProbe эталона: простая маска или распределение при большом
/// размере относительно hash_bits формы.
pub const fn first_probe_of(hash: u32, size: u32, do_hash_spreading: bool, hash_bits: u32) -> u32 {
    if !do_hash_spreading || size <= (1u32 << hash_bits) {
        return hash & (size - 1);
    }
    assert!(hash_bits >= 1 && hash_bits <= 32, "FirstProbe: hash_bits в 1..=32");
    let coefficient = size >> hash_bits;
    assert!(coefficient >= 2, "FirstProbe: коэффициент распределения не меньше 2");
    hash.wrapping_mul(coefficient) & (size - 1)
}

/// FindEntry эталона как чистая функция доступа к записям таблицы:
/// пробы FirstProbe/NextProbe до пустой (undefined) записи, hole
/// пропускается при hole-check формы, совпадение определяет key.
pub fn find_entry_of<K: Copy, A, U, H, M>(
    capacity: u32,
    hash: u32,
    match_needs_hole_check: bool,
    key_at: &A,
    is_undefined: &U,
    is_the_hole: &H,
    is_match: &M,
) -> Option<u32>
where
    A: Fn(u32) -> K,
    U: Fn(K) -> bool,
    H: Fn(K) -> bool,
    M: Fn(K) -> bool,
{
    let mut entry = first_probe_of(hash, capacity, false, 0);
    let mut count = 1u32;
    loop {
        let element = key_at(entry);
        if is_undefined(element) {
            return None;
        }
        if match_needs_hole_check && is_the_hole(element) {
            entry = next_probe(entry, count, capacity);
            count += 1;
            continue;
        }
        if is_match(element) {
            return Some(entry);
        }
        entry = next_probe(entry, count, capacity);
        count += 1;
    }
}

#[cfg(test)]
mod tests {
    use super::super::hash_table::*;

    /// Проверяет индексы заголовка HashTableBase и форму NameDictionary.
    #[test]
    fn shape_constants() {
        assert_eq!(K_NUMBER_OF_ELEMENTS_INDEX, 0);
        assert_eq!(K_NUMBER_OF_DELETED_ELEMENTS_INDEX, 1);
        assert_eq!(K_CAPACITY_INDEX, 2);
        assert_eq!(K_PREFIX_START_INDEX, 3);
        assert_eq!(K_MIN_CAPACITY, 4);
        assert_eq!(NAME_DICTIONARY_PREFIX_SIZE, 3);
        assert_eq!(NAME_DICTIONARY_ENTRY_SIZE, 3);
        assert_eq!(NAME_DICTIONARY_ENTRY_VALUE_INDEX, 1);
        assert_eq!(NAME_DICTIONARY_ELEMENTS_START_INDEX, 6);
        assert_eq!(K_NEXT_ENUMERATION_INDEX_INDEX, 3);
        assert_eq!(K_OBJECT_HASH_INDEX, 4);
        assert_eq!(name_dictionary_max_capacity(), 33_554_432);
    }

    /// Проверяет EntryToIndex и IndexToEntry.
    #[test]
    fn entry_index_math() {
        assert_eq!(name_dictionary_entry_to_index(0), 6);
        assert_eq!(name_dictionary_entry_to_index(1), 9);
        assert_eq!(name_dictionary_entry_to_index(5), 21);
        assert_eq!(name_dictionary_index_to_entry(6), 0);
        assert_eq!(name_dictionary_index_to_entry(21), 5);
    }

    /// Проверяет ComputeCapacity.
    #[test]
    fn compute_capacity() {
        assert_eq!(compute_capacity_of(0), 4);
        assert_eq!(compute_capacity_of(1), 4);
        assert_eq!(compute_capacity_of(3), 4);
        assert_eq!(compute_capacity_of(5), 8);
        assert_eq!(compute_capacity_of(100), 256);
        assert_eq!(compute_capacity_of(1000), 2048);
    }

    /// Проверяет HasSufficientCapacityToAdd.
    #[test]
    fn sufficient_capacity() {
        assert!(has_sufficient_capacity_to_add_of(4, 0, 0, 1));
        assert!(has_sufficient_capacity_to_add_of(4, 2, 0, 1));
        assert!(!has_sufficient_capacity_to_add_of(4, 3, 0, 1));
        assert!(!has_sufficient_capacity_to_add_of(4, 2, 2, 1));
        assert!(has_sufficient_capacity_to_add_of(8, 3, 1, 1));
        assert!(!has_sufficient_capacity_to_add_of(8, 5, 0, 1));
    }

    /// Проверяет NextProbe по маске размера.
    #[test]
    fn probes() {
        assert_eq!(next_probe(3, 1, 8), 4);
        assert_eq!(next_probe(7, 2, 8), 1);
        assert_eq!(next_probe(0, 1, 4), 1);
        assert_eq!(first_probe_of(0b1010, 8, false, 0), 2);
        assert_eq!(first_probe_of(0b1010, 8, true, 2), 4);
        assert_eq!(first_probe_of(0b1010, 64, true, 2), 32);
    }

    /// Проверяет панику FirstProbe при коэффициенте меньше двух (DCHECK оригинала).
    #[test]
    #[should_panic]
    fn first_probe_small_coefficient_panics() {
        let _ = first_probe_of(7, 12, true, 3);
    }

    /// Проверяет поиск записи пробами с hole-пропуском.
    #[test]
    fn find_entry_probing() {
        // Таблица: 0 undefined, 1 hole, 3 ключ-совпадение.
        let key_at = |entry: u32| match entry {
            0 => 0u32,
            1 => 1,
            3 => 42,
            _ => 2,
        };
        let is_undefined = |word: u32| word == 0;
        let is_the_hole = |word: u32| word == 1;
        let is_match = |word: u32| word == 42;
        assert_eq!(find_entry_of(8, 3, false, &key_at, &is_undefined, &is_the_hole, &is_match), Some(3));
        // Старт с hole при hole-check: пропуск, далее совпадение.
        let key_at_hole_first = |entry: u32| match entry {
            4 => 1u32,
            6 => 42,
            _ => 2,
        };
        assert_eq!(find_entry_of(8, 4, true, &key_at_hole_first, &is_undefined, &is_the_hole, &is_match), Some(6));
        // Без hole-check hole не матчится предикатом и поиск идёт дальше до совпадения.
        assert_eq!(find_entry_of(8, 4, false, &key_at_hole_first, &is_undefined, &is_the_hole, &is_match), Some(6));
        // Пустая запись останавливает поиск.
        let key_at_empty = |entry: u32| if entry == 5 { 0u32 } else { 2 };
        assert_eq!(find_entry_of(8, 5, false, &key_at_empty, &is_undefined, &is_the_hole, &is_match), None);
    }
}
