//! `OffHeapHashTableBase::RehashInto` (off-heap-hash-table-inl.h) эталона
//! R0 для таблицы строк StringTable.
//!
//! Вход: записи старой таблицы и начальные записи новой (обычно пустой).
//! Выход: план переноса ключей (откуда, куда, индекс объекта) и счётчик
//! элементов новой таблицы.
//! Зависимости: [`super::string_table_lookup`], [`super::name`].
//! Побочные эффекты: нет; заполнение новой таблицы остаётся слою
//! вызывающего (план задаёт записи).
//! Безопасности: unsafe нет.


use super::name::hash_bits_decode;
use super::string_table_lookup::{find_insertion_entry_in, StringTableSlot};

/// Один перенос ключа при ресайзе таблицы строк.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct RehashMove {
    /// Запись старой таблицы.
    pub from: u32,
    /// Запись новой таблицы.
    pub to: u32,
    /// Индекс объекта-строки.
    pub index: i32,
}

/// План RehashInto эталона.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RehashPlan {
    /// Переносы ключей в порядке обхода старой таблицы.
    pub moves: Vec<RehashMove>,
    /// number_of_elements новой таблицы (число ключей источника).
    pub new_number_of_elements: i32,
}

/// RehashInto эталона: обход записей старой таблицы, пропуск sentinel-ов,
/// хеш ключа, FindInsertionEntry в новой таблице, установка ключа.
/// CopyEntryExcludingKeyInto для строковой таблицы (kEntrySize = 1)
/// ничего не копирует, поэтому план хранит только ключ.
///
/// Вход: `slots` (старая таблица); `new_slots` (начальные записи новой).
/// Выход: [`RehashPlan`]. Зависимости: [`find_insertion_entry_in`],
/// [`hash_bits_decode`]. Побочные эффекты: нет.
pub fn rehash_into_plan_of(slots: &[StringTableSlot], new_slots: &[StringTableSlot]) -> RehashPlan {
    let mut target = new_slots.to_vec();
    let mut moves = Vec::new();
    let mut new_number_of_elements = 0;
    for (from, slot) in slots.iter().enumerate() {
        let StringTableSlot::Key {
            raw_hash_field,
            length,
            index,
        } = *slot
        else {
            continue;
        };
        let to = find_insertion_entry_in(&target, hash_bits_decode(raw_hash_field));
        target[to as usize] = StringTableSlot::Key {
            raw_hash_field,
            length,
            index,
        };
        moves.push(RehashMove {
            from: from as u32,
            to,
            index,
        });
        new_number_of_elements += 1;
    }
    RehashPlan {
        moves,
        new_number_of_elements,
    }
}

#[cfg(test)]
mod tests {
    use super::super::string_table_lookup::StringTableSlot;
    use super::super::string_table_rehash::*;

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

    /// Проверяет перенос ключей в новую таблицу с квадратичными пробами
    /// при совпадении хешей и пропуском удалённых/пустых записей.
    #[test]
    fn rehash_moves_keys() {
        let source = table(&[
            StringTableSlot::Deleted,
            key(7, 0, 5),
            StringTableSlot::Empty,
            key(9, 0, 5),
        ]);
        let plan = rehash_into_plan_of(&source, &table(&[]));
        assert_eq!(
            plan.moves,
            vec![
                RehashMove { from: 1, to: 0, index: 7 },
                RehashMove { from: 3, to: 1, index: 9 },
            ]
        );
        assert_eq!(plan.new_number_of_elements, 2);
    }

    /// Проверяет пустую таблицу: переносов нет, счётчик нулевой.
    #[test]
    fn rehash_empty() {
        let plan = rehash_into_plan_of(&table(&[]), &table(&[]));
        assert!(plan.moves.is_empty());
        assert_eq!(plan.new_number_of_elements, 0);
    }

    /// Проверяет, что счётчик новой таблицы равен числу ключей источника,
    /// а не числу записей.
    #[test]
    fn rehash_counts_only_keys() {
        let source = table(&[
            StringTableSlot::Deleted,
            key(1, 3, 2),
            StringTableSlot::Deleted,
            key(2, 4, 2),
            key(3, 5, 2),
        ]);
        let plan = rehash_into_plan_of(&source, &table(&[]));
        assert_eq!(plan.moves.len(), 3);
        assert_eq!(plan.new_number_of_elements, 3);
    }
}
