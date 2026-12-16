//! `StringTable::Data::GetCurrentMemoryUsage` и
//! `OffHeapHashTableBase::GetSizeExcludingHeader` (string-table.cc,
//! off-heap-hash-table.h) эталона R0.
//!
//! Вход: ёмкость таблицы, размер тега слота, заголовок Data и цепочка
//! предыдущих таблиц.
//! Выход: размер слотов без заголовка и суммарный замер памяти цепочки.
//! Зависимости: нет.
//! Побочные эффекты: нет.
//! Безопасности: unsafe нет.


/// kEntrySize строковой таблицы (OffHeapStringHashSet).
pub const K_STRING_TABLE_ENTRY_SIZE: u32 = 1;

/// GetSizeExcludingHeader эталона: ёмкость слотов без первого слота,
/// который уже входит в заголовок.
///
/// Вход: `capacity` (не меньше 1); `tagged_size` (размер слота).
/// Выход: размер слотов без заголовка.
/// Зависимости: [`K_STRING_TABLE_ENTRY_SIZE`].
/// Побочные эффекты: паника при нулевой ёмкости.
pub fn get_size_excluding_header_of(capacity: u32, tagged_size: usize) -> usize {
    assert!(capacity >= 1, "GetSizeExcludingHeader: ёмкость не меньше одного слота");
    (capacity as usize * tagged_size * K_STRING_TABLE_ENTRY_SIZE as usize) - tagged_size
}

/// Модель Data для замера памяти: ёмкость и цепочка предыдущих таблиц.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct DataMemory {
    /// Ёмкость таблицы.
    pub capacity: u32,
    /// Предыдущая таблица, ещё не освобождённая DropOldData.
    pub previous: Option<Box<DataMemory>>,
}

/// GetCurrentMemoryUsage эталона: заголовок Data, слоты и рекурсивно
/// память previous_data_.
///
/// Вход: `header_size` (sizeof Data); `tagged_size`; `data`.
/// Выход: суммарный размер в байтах.
/// Зависимости: [`get_size_excluding_header_of`].
/// Побочные эффекты: нет.
pub fn current_memory_usage_of(header_size: usize, tagged_size: usize, data: &DataMemory) -> usize {
    let mut usage = header_size + get_size_excluding_header_of(data.capacity, tagged_size);
    if let Some(previous) = &data.previous {
        usage += current_memory_usage_of(header_size, tagged_size, previous);
    }
    usage
}

#[cfg(test)]
mod tests {
    use super::super::string_table_memory::*;

    /// Проверяет GetSizeExcludingHeader: ёмкость слотов минус первый слот.
    #[test]
    fn size_excluding_header() {
        assert_eq!(get_size_excluding_header_of(2048, 4), 2048 * 4 - 4);
        assert_eq!(get_size_excluding_header_of(1, 4), 0);
    }

    /// Проверяет панику DCHECK для нулевой ёмкости.
    #[test]
    #[should_panic]
    fn zero_capacity_panics() {
        let _ = get_size_excluding_header_of(0, 4);
    }

    /// Проверяет GetCurrentMemoryUsage одиночной таблицы: заголовок Data
    /// плюс размер слотов.
    #[test]
    fn memory_usage_single() {
        let data = DataMemory {
            capacity: 2048,
            previous: None,
        };
        assert_eq!(current_memory_usage_of(16, 4, &data), 16 + (2048 * 4 - 4));
    }

    /// Проверяет рекурсивный замер цепочки previous_data_.
    #[test]
    fn memory_usage_chain() {
        let data = DataMemory {
            capacity: 2048,
            previous: Some(Box::new(DataMemory {
                capacity: 8,
                previous: Some(Box::new(DataMemory {
                    capacity: 1,
                    previous: None,
                })),
            })),
        };
        let expected = (16 + (2048 * 4 - 4)) + (16 + (8 * 4 - 4)) + 16;
        assert_eq!(current_memory_usage_of(16, 4, &data), expected);
    }
}
