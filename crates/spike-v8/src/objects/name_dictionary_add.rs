//! Полное добавление записи в NameDictionary из
//! `BaseNameDictionary::Add`/`Dictionary::Add`/`SetEntry` (objects.cc)
//! эталона R0 поверх шагов раундов 196-200.
//!
//! Вход: слова текущей таблицы и таблицы роста вызывающего слоя,
//! ключ Name, слово значения, детали с индексом 0, sentinel-слова.
//! Выход: исход с записью, использованной таблицей и ёмкостью.
//! Зависимости: NextEnumerationIndex/CanSetIndex (PropertyDetails),
//! HasSufficientCapacityToAdd, EnsureCapacity-решение, ComputeCapacity,
//! инициализация заголовка, Rehash и пробы места вставки порта.
//! Побочные эффекты: записывает использованную таблицу (запись,
//! счётчик элементов, next enumeration index); паника при исчерпании
//! индекса перечисления (THROW RangeError оригинала).
//! Безопасности: unsafe функция требует валидные слова таблиц.


use super::hash_table::has_sufficient_capacity_to_add_of;
use super::name::hash_of;
use super::name_dictionary::find_insertion_entry_of;
use super::name_dictionary_growth::{dictionary_length_for_capacity_of, ensure_capacity_decision_of, init_dictionary_header_of, rehash_into_of, EnsureCapacityDecision};
use super::property_details::PropertyDetails;
use super::smi::{from_int, to_int};
use super::tagged::{Name, Object, Tagged};

/// Таблица, в которую записана новая запись.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum AddTable {
    /// Текущая таблица вызывающего (роста не было).
    Current,
    /// Таблица роста вызывающего (EnsureCapacity выполнил рост).
    Grown,
}

/// Исход добавления записи.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct AddOutcome {
    /// Индекс вставленной записи.
    pub entry: u32,
    /// Использованная таблица.
    pub table: AddTable,
    /// Ёмкость использованной таблицы.
    pub new_capacity: u32,
}

/// Add эталона без isolate: назначение индекса перечисления,
/// EnsureCapacity (при нехватке места таблица роста инициализируется
/// ComputeCapacity и заполняется Rehash), поиск места вставки,
/// SetEntry (ключ/значение/детали с индексом), ElementAdded и
/// set_next_enumeration_index(index + 1) в использованной таблице.
///
/// Вход: `words`; `growth_words` (нужна при росте); `key`; `value`;
/// `details` (индекс 0); `undefined_word`/`hole_word`.
/// Выход: исход добавления.
/// Зависимости: [`hash_of`], [`find_insertion_entry_of`], [`rehash_into_of`].
/// Побочные эффекты: записывает использованную таблицу; паника при
/// исчерпании индекса (RangeError оригинала) и переполнении роста.
///
/// # Safety
/// Слова обязаны быть валидными NameDictionary-таблицами вызывающего,
/// ключ — валидным Name; требование безопасности.
pub unsafe fn add_to_dictionary_of(
    words: &mut [usize],
    growth_words: &mut [usize],
    key: Tagged<Name>,
    value: usize,
    details: PropertyDetails,
    undefined_word: usize,
    hole_word: usize,
) -> AddOutcome {
    // SAFETY: контракт функции — валидные слова таблиц вызывающего.
    unsafe {
        assert_eq!(details.dictionary_index(), 0, "Add: детали обязаны иметь индекс 0");
        let index = to_int(Tagged::<Object>::from_raw(words[3]));
        assert!(PropertyDetails::is_valid_index(index), "Add: слишком много свойств (RangeError оригинала)");
        let capacity = to_int(Tagged::<Object>::from_raw(words[2])) as u32;
        let nof = to_int(Tagged::<Object>::from_raw(words[0]));
        let nod = to_int(Tagged::<Object>::from_raw(words[1]));
        let sufficient = has_sufficient_capacity_to_add_of(capacity as i32, nof, nod, 1);
        let (table, capacity) = if sufficient {
            (AddTable::Current, capacity)
        } else {
            match ensure_capacity_decision_of(false, capacity, nof, 1, false, true) {
                EnsureCapacityDecision::Grow { new_nof, .. } => {
                    let new_capacity = super::hash_table::compute_capacity_of(new_nof as u32);
                    assert_eq!(
                        growth_words.len() as u32,
                        dictionary_length_for_capacity_of(new_capacity),
                        "Add: буфер роста обязан соответствовать новой ёмкости"
                    );
                    init_dictionary_header_of(growth_words, new_capacity);
                    rehash_into_of(words, growth_words, capacity, undefined_word, hole_word);
                    (AddTable::Grown, new_capacity)
                }
                EnsureCapacityDecision::Keep => unreachable!("решение Keep при нехватке места"),
            }
        };
        let target: &mut [usize] = match table {
            AddTable::Current => words,
            AddTable::Grown => growth_words,
        };
        let hash = hash_of(key);
        let entry = {
            let key_at = |entry: u32| target[(6 + entry * 3) as usize];
            let is_key = |word: usize| word != undefined_word && word != hole_word;
            find_insertion_entry_of(capacity, hash, &key_at, &is_key)
        };
        let stored = details.set_index(index);
        let k = (6 + entry * 3) as usize;
        target[k] = key.ptr();
        target[k + 1] = value;
        target[k + 2] = stored.as_smi().ptr();
        let nof = to_int(Tagged::<Object>::from_raw(target[0]));
        target[0] = from_int(nof + 1).ptr();
        target[3] = from_int(index + 1).ptr();
        AddOutcome {
            entry,
            table,
            new_capacity: capacity,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::super::name::{create_hash_field_value, HashFieldType};
    use super::super::name_dictionary_add::*;
    use super::super::property_details::{PropertyDetails, PropertyKind, PropertyConstness, NONE};
    use super::super::smi::{from_int, to_int};
    use super::super::tagged::{Name, Object, Tagged};

    /// Буфер имени на 16 байт.
    #[repr(align(8))]
    struct NameBuffer([u8; 16]);

    /// Создаёт имя с заданным хешем.
    fn make_name(buf: &mut NameBuffer, hash: u32) -> Tagged<Name> {
        let field = create_hash_field_value(hash, HashFieldType::Hash);
        buf.0[8..12].copy_from_slice(&field.to_le_bytes());
        Tagged::<Name>::from_heap_address(std::ptr::addr_of!(buf.0) as usize)
    }

    /// Читает Smi-слово.
    fn smi(word: usize) -> i32 {
        to_int(Tagged::<Object>::from_raw(word))
    }

    /// Пустые слова таблицы ёмкости capacity.
    fn empty_table(capacity: u32, undefined_word: usize) -> Vec<usize> {
        let mut words = vec![undefined_word; (6 + capacity * 3) as usize];
        words[0] = from_int(0).ptr();
        words[1] = from_int(0).ptr();
        words[2] = from_int(capacity as i32).ptr();
        words
    }

    /// Проверяет вставку без роста и обновление next enumeration index.
    #[test]
    fn add_without_growth() {
        let mut k_buf = NameBuffer([0u8; 16]);
        let key = make_name(&mut k_buf, 5);
        let undefined_word = 0x4d01usize;
        let hole_word = 0x4d03usize;
        let mut words = empty_table(8, undefined_word);
        words[3] = from_int(1).ptr();
        let mut growth = vec![];
        let details = PropertyDetails::for_dictionary(PropertyKind::Data, NONE, PropertyConstness::Mutable, 0);
        // SAFETY: слова таблиц валидны как NameDictionary теста.
        let outcome = unsafe { add_to_dictionary_of(&mut words, &mut growth, key, 0x8101, details, undefined_word, hole_word) };
        assert_eq!(outcome.table, AddTable::Current);
        assert_eq!(outcome.entry, 5);
        assert_eq!(outcome.new_capacity, 8);
        assert_eq!(smi(words[0]), 1);
        assert_eq!(smi(words[3]), 2);
        assert_eq!(words[6 + 15], key.ptr());
        assert_eq!(words[6 + 16], 0x8101);
        assert_eq!(words[6 + 17], details.set_index(1).as_smi().ptr());
    }

    /// Проверяет рост: rehash в предоставленную таблицу и вставку там.
    #[test]
    fn add_with_growth() {
        let mut k0_buf = NameBuffer([0u8; 16]);
        let mut k1_buf = NameBuffer([0u8; 16]);
        let mut k2_buf = NameBuffer([0u8; 16]);
        let mut k_buf = NameBuffer([0u8; 16]);
        let k0 = make_name(&mut k0_buf, 0);
        let k1 = make_name(&mut k1_buf, 1);
        let k2 = make_name(&mut k2_buf, 2);
        let key = make_name(&mut k_buf, 20);
        let undefined_word = 0x4d01usize;
        let hole_word = 0x4d03usize;
        let mut words = empty_table(4, undefined_word);
        words[0] = from_int(3).ptr();
        words[3] = from_int(4).ptr();
        for (entry, k) in [k0, k1, k2].iter().enumerate() {
            let idx = 6 + entry * 3;
            words[idx] = k.ptr();
            words[idx + 1] = 0x9100 + entry;
            words[idx + 2] = from_int(1).ptr();
        }
        let mut growth = vec![undefined_word; 30];
        let details = PropertyDetails::for_dictionary(PropertyKind::Data, NONE, PropertyConstness::Const, 0);
        // SAFETY: слова таблиц валидны как NameDictionary теста.
        let outcome = unsafe { add_to_dictionary_of(&mut words, &mut growth, key, 0x8103, details, undefined_word, hole_word) };
        assert_eq!(outcome.table, AddTable::Grown);
        assert_eq!(outcome.new_capacity, 8);
        // Старая таблица не изменилась.
        assert_eq!(smi(words[0]), 3);
        // Новая: 4 элемента, next index 5, ключ по hash 20 → entry 4.
        assert_eq!(smi(growth[0]), 4);
        assert_eq!(smi(growth[1]), 0);
        assert_eq!(smi(growth[2]), 8);
        assert_eq!(smi(growth[3]), 5);
        assert_eq!(outcome.entry, 4);
        assert_eq!(growth[6 + 12], key.ptr());
        assert_eq!(growth[6 + 13], 0x8103);
        assert_eq!(growth[6 + 14], details.set_index(4).as_smi().ptr());
        // Перенесённые записи на местах.
        assert_eq!(growth[6], k0.ptr());
        assert_eq!(growth[6 + 3], k1.ptr());
        assert_eq!(growth[6 + 6], k2.ptr());
    }

    /// Проверяет перезапись hole-записи без роста.
    #[test]
    fn add_overwrites_hole() {
        let mut k_buf = NameBuffer([0u8; 16]);
        let key = make_name(&mut k_buf, 1);
        let undefined_word = 0x4d01usize;
        let hole_word = 0x4d03usize;
        let mut words = empty_table(4, undefined_word);
        words[1] = from_int(1).ptr();
        words[2] = from_int(4).ptr();
        words[6 + 3] = hole_word;
        let mut growth = vec![];
        let details = PropertyDetails::for_dictionary(PropertyKind::Data, NONE, PropertyConstness::Mutable, 0);
        // SAFETY: слова таблиц валидны как NameDictionary теста.
        let outcome = unsafe { add_to_dictionary_of(&mut words, &mut growth, key, 0x8105, details, undefined_word, hole_word) };
        assert_eq!(outcome.table, AddTable::Current);
        assert_eq!(outcome.entry, 1);
        assert_eq!(words[6 + 3], key.ptr());
        assert_eq!(words[6 + 4], 0x8105);
    }

    /// Проверяет панику при исчерпании индекса перечисления (THROW RangeError оригинала).
    #[test]
    #[should_panic]
    fn add_too_many_properties_panics() {
        let mut k_buf = NameBuffer([0u8; 16]);
        let key = make_name(&mut k_buf, 5);
        let undefined_word = 0x4d01usize;
        let hole_word = 0x4d03usize;
        let mut words = empty_table(8, undefined_word);
        words[3] = from_int(1 << 23).ptr();
        let mut growth = vec![];
        let details = PropertyDetails::for_dictionary(PropertyKind::Data, NONE, PropertyConstness::Mutable, 0);
        // SAFETY: слова валидны; паника ожидаема по ветке ошибки оригинала.
        unsafe {
            let _ = add_to_dictionary_of(&mut words, &mut growth, key, 0x8101, details, undefined_word, hole_word);
        }
    }
}
