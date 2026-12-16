//! `StringTable::Data::Resize`/`DropOldData` и решение `EnsureCapacity`
//! (string-table.cc) эталона R0.
//!
//! Вход: записи текущей таблицы, новая ёмкость, счётчики элементов и
//! владение предыдущей таблицей.
//! Выход: план новой таблицы (записи, переносы, владение предыдущей),
//! отчёт об освобождении и решение о ресайзе.
//! Зависимости: [`super::string_table_rehash`],
//! [`super::string_table_capacity`], [`super::string_table_lookup`].
//! Побочные эффекты: сбрасывает владение предыдущей таблицей в
//! [`drop_old_data_of`]; аллокация остаётся слою кучи вызывающего.
//! Безопасности: unsafe нет.


use super::string_table_capacity::should_resize_to_add_of;
use super::string_table_lookup::StringTableSlot;
use super::string_table_rehash::{rehash_into_plan_of, RehashPlan};

/// План Data::Resize эталона.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ResizePlan {
    /// Записи новой таблицы после переноса.
    pub new_slots: Vec<StringTableSlot>,
    /// Переносы RehashInto.
    pub rehash: RehashPlan,
    /// previous_data_ новой таблицы указывает на старую (владение).
    pub retains_previous: bool,
}

/// Data::Resize эталона: новая таблица заданной ёмкости, RehashInto,
/// старая таблица становится previous_data_.
///
/// Вход: `slots` (старая таблица); `capacity` (степень двойки).
/// Выход: [`ResizePlan`]. Зависимости: [`rehash_into_plan_of`].
/// Побочные эффекты: нет (план записей для вызывающего).
pub fn resize_plan_of(slots: &[StringTableSlot], capacity: u32) -> ResizePlan {
    assert!(capacity.is_power_of_two(), "Data::Resize: ёмкость степень двойки");
    let mut new_slots = vec![StringTableSlot::Empty; capacity as usize];
    let rehash = rehash_into_plan_of(slots, &new_slots);
    for moved in &rehash.moves {
        new_slots[moved.to as usize] = slots[moved.from as usize];
    }
    ResizePlan {
        new_slots,
        rehash,
        retains_previous: true,
    }
}

/// DropOldData эталона: previous_data_.reset() освобождает владение.
///
/// Вход: `previous` (владение предыдущей таблицей).
/// Выход: была ли предыдущая таблица. Зависимости: нет.
/// Побочные эффекты: очищает `previous`.
pub fn drop_old_data_of(previous: &mut Option<Vec<StringTableSlot>>) -> bool {
    let had_previous = previous.is_some();
    *previous = None;
    had_previous
}

/// Решение EnsureCapacity эталона: ресайз или сохранение текущей таблицы.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum EnsureCapacityPlan {
    /// Места достаточно: data не меняется.
    Keep,
    /// Data::Resize с новой ёмкостью и release-store указателя.
    Resize {
        /// Новая ёмкость.
        capacity: i32,
    },
}

/// EnsureCapacity эталона под захваченным мьютексом: ShouldResizeToAdd
/// решает, нужен ли Resize.
///
/// Вход: `capacity`; `elements`; `deleted`; `additional`.
/// Выход: [`EnsureCapacityPlan`].
/// Зависимости: [`should_resize_to_add_of`].
/// Побочные эффекты: нет.
pub fn ensure_capacity_plan_of(
    capacity: i32,
    elements: i32,
    deleted: i32,
    additional: i32,
) -> EnsureCapacityPlan {
    let (resize, new_capacity) = should_resize_to_add_of(capacity, elements, deleted, additional);
    if resize {
        EnsureCapacityPlan::Resize {
            capacity: new_capacity,
        }
    } else {
        EnsureCapacityPlan::Keep
    }
}

#[cfg(test)]
mod tests {
    use super::super::string_table_data::*;
    use super::super::string_table_lookup::StringTableSlot;

    /// Ключ-строка в таблице для тестов.
    fn key(index: i32, hash_bits: u32, length: u32) -> StringTableSlot {
        StringTableSlot::Key {
            raw_hash_field: (hash_bits << 2) | 0b10,
            length,
            index,
        }
    }

    /// Таблица из 8 записей: данные в начале, остальное пусто.
    fn table(slots: &[StringTableSlot]) -> Vec<StringTableSlot> {
        let mut entries = slots.to_vec();
        entries.resize(8, StringTableSlot::Empty);
        entries
    }

    /// Проверяет Data::Resize: перенос ключей в новую таблицу и владение
    /// старой таблицей через previous_data_.
    #[test]
    fn resize_moves_and_retains_previous() {
        let source = table(&[
            StringTableSlot::Deleted,
            key(7, 0, 5),
            StringTableSlot::Empty,
            key(9, 0, 5),
        ]);
        let plan = resize_plan_of(&source, 8);
        assert!(plan.retains_previous);
        assert_eq!(plan.rehash.moves.len(), 2);
        assert_eq!(plan.new_slots[0], key(7, 0, 5));
        assert_eq!(plan.new_slots[1], key(9, 0, 5));
        assert_eq!(plan.new_slots[2], StringTableSlot::Empty);
    }

    /// Проверяет Resize пустой таблицы.
    #[test]
    fn resize_empty() {
        let plan = resize_plan_of(&table(&[]), 8);
        assert!(plan.retains_previous);
        assert!(plan.rehash.moves.is_empty());
        assert_eq!(plan.new_slots.len(), 8);
        assert!(plan.new_slots.iter().all(|s| *s == StringTableSlot::Empty));
    }

    /// Проверяет DropOldData: освобождение предыдущей таблицы и отчёт.
    #[test]
    fn drop_old_data() {
        let mut previous = Some(table(&[key(7, 0, 5)]));
        assert!(drop_old_data_of(&mut previous));
        assert!(previous.is_none());
        assert!(!drop_old_data_of(&mut previous));
    }

    /// Проверяет решения EnsureCapacity: без изменений или Resize с
    /// ёмкостью ShouldResizeToAdd.
    #[test]
    fn ensure_capacity_plans() {
        assert_eq!(ensure_capacity_plan_of(2048, 1000, 0, 1), EnsureCapacityPlan::Keep);
        assert_eq!(
            ensure_capacity_plan_of(8192, 1000, 0, 1),
            EnsureCapacityPlan::Resize { capacity: 2048 }
        );
        assert_eq!(
            ensure_capacity_plan_of(2048, 1900, 0, 1),
            EnsureCapacityPlan::Resize { capacity: 4096 }
        );
    }
}
