//! `StringTableKey` и lookup-слой `StringTable::OffHeapStringHashSet`
//! (string-table.h/-inl.h, off-heap-hash-table-inl.h) эталона R0:
//! hash() ключа, KeyIsMatch, пробы FindEntry/FindInsertionEntry/
//! FindEntryOrInsertionEntry и решения TryLookupKey/LookupKey.
//!
//! Вход: модель таблицы как среза записей (пустая/удалённая/ключ с полями
//! хеша, длины и индексом объекта), хеш и предикат совпадения подтипа.
//! Выход: записи проб, найденный индекс и вид исхода LookupKey.
//! Зависимости: [`super::hash_table`] (пробы и формула ёмкости),
//! [`super::name`] (HashBits).
//! Побочные эффекты: нет; записи таблицы и вставка остаются слою кучи
//! вызывающего.
//! Безопасности: unsafe нет.


use super::hash_table::{
    first_probe_of, has_sufficient_capacity_to_add_of, next_probe,
};
use super::name::hash_bits_decode;

/// Ключ lookup-а строковой таблицы (StringTableKey эталона): сырое поле
/// хеша и длина.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct StringTableKey {
    raw_hash_field: u32,
    length: u32,
}

impl StringTableKey {
    /// Конструктор ключа.
    ///
    /// Вход: `raw_hash_field`; `length`. Выход: ключ.
    /// Зависимости: нет. Побочные эффекты: нет.
    pub const fn new(raw_hash_field: u32, length: u32) -> Self {
        Self {
            raw_hash_field,
            length,
        }
    }

    /// Сырое поле хеша (DCHECK_NE(0) оригинала).
    ///
    /// Вход: ключ. Выход: поле. Зависимости: нет. Побочные эффекты: нет.
    pub fn raw_hash_field(&self) -> u32 {
        assert_ne!(self.raw_hash_field, 0, "StringTableKey: поле хеша не ноль");
        self.raw_hash_field
    }

    /// Установка сырого поля хеша.
    ///
    /// Вход: ключ; `raw_hash_field`. Выход: нет.
    /// Зависимости: нет. Побочные эффекты: меняет поле ключа.
    pub fn set_raw_hash_field(&mut self, raw_hash_field: u32) {
        self.raw_hash_field = raw_hash_field;
    }

    /// Длина ключа.
    ///
    /// Вход: ключ. Выход: длина. Зависимости: нет. Побочные эффекты: нет.
    pub const fn length(&self) -> u32 {
        self.length
    }

    /// Хеш ключа: HashBits::decode сырого поля.
    ///
    /// Вход: ключ. Выход: хеш. Зависимости: [`hash_bits_decode`].
    /// Побочные эффекты: нет.
    pub fn hash(&self) -> u32 {
        hash_bits_decode(self.raw_hash_field)
    }
}

/// Хеш ключа из сырого поля (StringTableKey::hash).
///
/// Вход: `raw_hash_field`. Выход: декодированный хеш.
/// Зависимости: [`hash_bits_decode`]. Побочные эффекты: нет.
pub fn string_table_key_hash_of(raw_hash_field: u32) -> u32 {
    hash_bits_decode(raw_hash_field)
}

/// Запись таблицы строк в модели без кучи: sentinel-ы empty/deleted или
/// ключ с полями строки и индексом объекта.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum StringTableSlot {
    /// empty_element (Smi 0).
    Empty,
    /// deleted_element (Smi 1).
    Deleted,
    /// Ключ-строка: сырое поле хеша, длина и индекс объекта.
    Key {
        /// Сырое поле хеша строки.
        raw_hash_field: u32,
        /// Длина строки.
        length: u32,
        /// Индекс объекта-строки вызывающего слоя.
        index: i32,
    },
}

impl StringTableSlot {
    /// Является ли запись ключом (IsKey эталона).
    ///
    /// Вход: запись. Выход: не sentinel. Зависимости: нет.
    /// Побочные эффекты: нет.
    pub const fn is_key(self) -> bool {
        matches!(self, StringTableSlot::Key { .. })
    }
}

/// Проверяет степень двойки ёмкости (маска проб эталона).
///
/// Вход: `capacity`. Выход: размер. Зависимости: нет.
/// Побочные эффекты: паника при не-степени двойки.
fn checked_size_of(capacity: usize) -> u32 {
    assert!(
        capacity.is_power_of_two(),
        "ёмкость таблицы обязана быть степенью двойки"
    );
    capacity as u32
}

/// Считает элементы таблицы для формулы достаточной ёмкости.
///
/// Вход: `slots`. Выход: (ключи, удалённые).
/// Зависимости: нет. Побочные эффекты: нет.
fn counts_of(slots: &[StringTableSlot]) -> (i32, i32) {
    let mut elements = 0;
    let mut deleted = 0;
    for slot in slots {
        match slot {
            StringTableSlot::Key { .. } => elements += 1,
            StringTableSlot::Deleted => deleted += 1,
            StringTableSlot::Empty => {}
        }
    }
    (elements, deleted)
}

/// DCHECK(HasSufficientCapacityToAdd(1)) для вставки.
///
/// Вход: `slots`. Выход: нет. Зависимости: [`counts_of`],
/// [`has_sufficient_capacity_to_add_of`]. Побочные эффекты: паника при
/// недостаточной ёмкости.
fn assert_can_add_one(slots: &[StringTableSlot]) {
    let (elements, deleted) = counts_of(slots);
    assert!(
        has_sufficient_capacity_to_add_of(slots.len() as i32, elements, deleted, 1),
        "таблица строк обязана иметь место для вставки"
    );
}

/// KeyIsMatch эталона: равенство хешей, длин и предикат подтипа IsMatch.
///
/// Вход: `key_hash`; `key_length`; `slot` (обязан быть ключом);
/// `is_match` (предикат подтипа по записи).
/// Выход: совпадение. Зависимости: [`hash_bits_decode`].
/// Побочные эффекты: паника, если запись не ключ.
pub fn key_is_match_of(
    key_hash: u32,
    key_length: u32,
    slot: StringTableSlot,
    is_match: &impl Fn(StringTableSlot) -> bool,
) -> bool {
    let StringTableSlot::Key {
        raw_hash_field,
        length,
        ..
    } = slot
    else {
        panic!("KeyIsMatch: запись обязана быть ключом");
    };
    if hash_bits_decode(raw_hash_field) != key_hash {
        return false;
    }
    if length != key_length {
        return false;
    }
    is_match(slot)
}

/// FindEntry эталона: квадратичные пробы до пустой записи; удалённые
/// пропускаются; совпадение возвращает запись.
///
/// Вход: `slots`; `hash`; `is_match` (предикат по записи).
/// Выход: индекс записи или None (не найдено).
/// Зависимости: [`checked_size_of`], [`first_probe_of`], [`next_probe`].
/// Побочные эффекты: паника при нарушении инварианта «есть пустая запись».
pub fn find_entry_in(
    slots: &[StringTableSlot],
    hash: u32,
    is_match: &impl Fn(StringTableSlot) -> bool,
) -> Option<u32> {
    let size = checked_size_of(slots.len());
    let mut entry = first_probe_of(hash, size, false, 0);
    for count in 1..=size {
        match slots[entry as usize] {
            StringTableSlot::Empty => return None,
            StringTableSlot::Deleted => {}
            slot @ StringTableSlot::Key { .. } => {
                if is_match(slot) {
                    return Some(entry);
                }
            }
        }
        entry = next_probe(entry, count, size);
    }
    panic!("FindEntry: таблица полна без пустой записи");
}

/// FindInsertionEntry эталона: первая не-ключевая запись.
///
/// Вход: `slots`; `hash`. Выход: индекс записи.
/// Зависимости: [`assert_can_add_one`], [`checked_size_of`],
/// [`first_probe_of`], [`next_probe`].
/// Побочные эффекты: паника при полной таблице.
pub fn find_insertion_entry_in(slots: &[StringTableSlot], hash: u32) -> u32 {
    assert_can_add_one(slots);
    let size = checked_size_of(slots.len());
    let mut entry = first_probe_of(hash, size, false, 0);
    for count in 1..=size {
        if !slots[entry as usize].is_key() {
            return entry;
        }
        entry = next_probe(entry, count, size);
    }
    panic!("FindInsertionEntry: таблица полна");
}

/// FindEntryOrInsertionEntry эталона: совпадение важнее удалённой записи;
/// иначе первая удалённая, встреченная по пути, становится кандидатом.
///
/// Вход: `slots`; `hash`; `is_match`.
/// Выход: индекс совпавшей, удалённой или пустой записи.
/// Зависимости: [`assert_can_add_one`], [`checked_size_of`],
/// [`first_probe_of`], [`next_probe`].
/// Побочные эффекты: паника при полной таблице.
pub fn find_entry_or_insertion_entry_in(
    slots: &[StringTableSlot],
    hash: u32,
    is_match: &impl Fn(StringTableSlot) -> bool,
) -> u32 {
    assert_can_add_one(slots);
    let size = checked_size_of(slots.len());
    let mut insertion_entry: Option<u32> = None;
    let mut entry = first_probe_of(hash, size, false, 0);
    for count in 1..=size {
        match slots[entry as usize] {
            StringTableSlot::Empty => return insertion_entry.unwrap_or(entry),
            StringTableSlot::Deleted => {
                if insertion_entry.is_none() {
                    insertion_entry = Some(entry);
                }
            }
            slot @ StringTableSlot::Key { .. } => {
                if is_match(slot) {
                    return entry;
                }
            }
        }
        entry = next_probe(entry, count, size);
    }
    panic!("FindEntryOrInsertionEntry: таблица полна");
}

/// TryLookupKey эталона: найденная запись даёт индекс ключа, иначе None.
///
/// Вход: `slots`; `hash`; `is_match`. Выход: индекс или None.
/// Зависимости: [`find_entry_in`]. Побочные эффекты: нет.
pub fn try_lookup_key_in(
    slots: &[StringTableSlot],
    hash: u32,
    is_match: &impl Fn(StringTableSlot) -> bool,
) -> Option<i32> {
    let entry = find_entry_in(slots, hash, is_match)?;
    match slots[entry as usize] {
        StringTableSlot::Key { index, .. } => Some(index),
        _ => unreachable!("FindEntry вернул только ключевую запись"),
    }
}

/// Исход LookupKey после оптимистичного поиска и захвата мьютекса.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum LookupKeyOutcome {
    /// Хит (в т.ч. разыменование ThinString после аллокации).
    Hit {
        /// Индекс интернированной строки.
        index: i32,
    },
    /// Вставка нового ключа в пустую запись (AddAt).
    InsertEmpty {
        /// Запись.
        entry: u32,
    },
    /// Перезапись удалённой записи (OverwriteDeletedAt).
    OverwriteDeleted {
        /// Запись.
        entry: u32,
    },
    /// Гонка: ключ уже вставили, возвращается существующая строка.
    HitAfterInsertion {
        /// Запись.
        entry: u32,
        /// Индекс строки.
        index: i32,
    },
}

/// Решения LookupKey после PrepareForInsertion/EnsureCapacity:
/// оптимистичный хит, разыменование ThinString, затем
/// FindEntryOrInsertionEntry и классификация записи (пустая/удалённая/
/// существующий ключ). Запись полей и мьютекс остаются слою вызывающего.
///
/// Вход: `initial_lookup` (результат TryLookupKey до блокировки);
/// `thin_unwrap` (результат key->UnwrapThinString, если ключ стал
/// ThinString); `slots` (таблица после EnsureCapacity); `hash`;
/// `is_match`. Выход: [`LookupKeyOutcome`].
/// Зависимости: [`find_entry_or_insertion_entry_in`].
/// Побочные эффекты: нет.
pub fn lookup_key_outcome_of(
    initial_lookup: Option<i32>,
    thin_unwrap: Option<i32>,
    slots: &[StringTableSlot],
    hash: u32,
    is_match: &impl Fn(StringTableSlot) -> bool,
) -> LookupKeyOutcome {
    if let Some(index) = initial_lookup {
        return LookupKeyOutcome::Hit { index };
    }
    if let Some(index) = thin_unwrap {
        return LookupKeyOutcome::Hit { index };
    }
    let entry = find_entry_or_insertion_entry_in(slots, hash, is_match);
    match slots[entry as usize] {
        StringTableSlot::Empty => LookupKeyOutcome::InsertEmpty { entry },
        StringTableSlot::Deleted => LookupKeyOutcome::OverwriteDeleted { entry },
        StringTableSlot::Key { index, .. } => LookupKeyOutcome::HitAfterInsertion { entry, index },
    }
}

#[cfg(test)]
mod tests {
    use super::super::string_table_lookup::*;

    /// Ключ-строка в таблице для тестов.
    fn key(index: i32, hash_bits: u32, length: u32) -> StringTableSlot {
        StringTableSlot::Key {
            raw_hash_field: (hash_bits << 2) | 0b10,
            length,
            index,
        }
    }

    /// Проверяет декодирование хеша ключа и панику нулевого поля.
    #[test]
    fn key_hash() {
        assert_eq!(string_table_key_hash_of(0b10_1010), 0b1010);
        let mut k = StringTableKey::new(0b10_1010, 5);
        assert_eq!(k.hash(), 0b1010);
        assert_eq!(k.length(), 5);
        k.set_raw_hash_field(0b11_0010);
        assert_eq!(k.raw_hash_field(), 0b11_0010);
        assert_eq!(k.hash(), 0b1100);
    }

    /// Проверяет DCHECK_NE(0, raw_hash_field_) доступа к полю.
    #[test]
    #[should_panic]
    fn zero_raw_hash_field_panics() {
        let _ = StringTableKey::new(0, 0).raw_hash_field();
    }

    /// Проверяет KeyIsMatch: хеш, длина и предикат подтипа.
    #[test]
    fn key_match() {
        let slot = key(7, 3, 4);
        let yes = |_: StringTableSlot| true;
        assert!(key_is_match_of(3, 4, slot, &yes));
        assert!(!key_is_match_of(5, 4, slot, &yes));
        assert!(!key_is_match_of(3, 6, slot, &yes));
        assert!(!key_is_match_of(3, 4, slot, &|_| false));
    }

    /// Таблица из 8 записей: данные в начале, остальное пусто.
    fn table(slots: &[StringTableSlot]) -> Vec<StringTableSlot> {
        let mut entries = slots.to_vec();
        entries.resize(8, StringTableSlot::Empty);
        entries
    }

    /// Проверяет обход проб FindEntry: удалённые пропускаются, пустая
    /// завершает поиск, совпадение возвращает запись.
    #[test]
    fn find_entry_probes() {
        let slots = table(&[StringTableSlot::Deleted, key(7, 3, 4)]);
        let match_seven = |s: StringTableSlot| matches!(s, StringTableSlot::Key { index: 7, .. });
        assert_eq!(find_entry_in(&slots, 0, &match_seven), Some(1));
        assert_eq!(find_entry_in(&slots, 0, &|_| false), None);
        // Нет пустой записи — нарушение инварианта «таблица никогда не полна».
        assert_eq!(find_entry_in(&[StringTableSlot::Deleted, key(7, 3, 4)], 0, &match_seven), Some(1));
    }

    /// Проверяет поиск места вставки: первая не-ключевая запись.
    #[test]
    fn find_insertion_entry() {
        let slots = table(&[key(1, 3, 4), StringTableSlot::Deleted, key(2, 3, 4)]);
        assert_eq!(find_insertion_entry_in(&slots, 0), 1);
    }

    /// Проверяет панику DCHECK HasSufficientCapacityToAdd для полной таблицы.
    #[test]
    #[should_panic]
    fn full_table_insertion_panics() {
        let slots = [key(1, 3, 4), key(2, 3, 4)];
        let _ = find_insertion_entry_in(&slots, 0);
    }

    /// Проверяет FindEntryOrInsertionEntry: совпадение важнее удалённой
    /// записи, иначе возвращается первая удалённая как кандидат вставки.
    #[test]
    fn find_entry_or_insertion_prefers_match() {
        let match_seven = |s: StringTableSlot| matches!(s, StringTableSlot::Key { index: 7, .. });
        let with_match = table(&[StringTableSlot::Deleted, key(7, 3, 4)]);
        assert_eq!(find_entry_or_insertion_entry_in(&with_match, 0, &match_seven), 1);
        let without_match = table(&[StringTableSlot::Deleted, key(8, 3, 4)]);
        assert_eq!(find_entry_or_insertion_entry_in(&without_match, 0, &match_seven), 0);
    }

    /// Проверяет TryLookupKey: найденный ключ даёт индекс, иначе None.
    #[test]
    fn try_lookup_key() {
        let slots = table(&[StringTableSlot::Deleted, key(7, 3, 4)]);
        let match_seven = |s: StringTableSlot| matches!(s, StringTableSlot::Key { index: 7, .. });
        assert_eq!(try_lookup_key_in(&slots, 0, &match_seven), Some(7));
        assert_eq!(try_lookup_key_in(&slots, 0, &|_| false), None);
    }

    /// Проверяет решения LookupKey после записи: ранний хит, разыменование
    /// ThinString, вставка в пустую, перезапись удалённой и гонка.
    #[test]
    fn lookup_key_outcomes() {
        let match_seven = |s: StringTableSlot| matches!(s, StringTableSlot::Key { index: 7, .. });
        assert_eq!(
            lookup_key_outcome_of(Some(5), None, &table(&[]), 0, &match_seven),
            LookupKeyOutcome::Hit { index: 5 }
        );
        assert_eq!(
            lookup_key_outcome_of(None, Some(9), &table(&[]), 0, &match_seven),
            LookupKeyOutcome::Hit { index: 9 }
        );
        assert_eq!(
            lookup_key_outcome_of(None, None, &table(&[]), 0, &match_seven),
            LookupKeyOutcome::InsertEmpty { entry: 0 }
        );
        assert_eq!(
            lookup_key_outcome_of(None, None, &table(&[StringTableSlot::Deleted]), 0, &match_seven),
            LookupKeyOutcome::OverwriteDeleted { entry: 0 }
        );
        assert_eq!(
            lookup_key_outcome_of(None, None, &table(&[key(7, 3, 4)]), 0, &match_seven),
            LookupKeyOutcome::HitAfterInsertion { entry: 0, index: 7 }
        );
    }
}
