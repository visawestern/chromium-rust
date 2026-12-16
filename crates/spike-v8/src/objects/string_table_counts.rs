//! Счётчики `OffHeapHashTableBase` (off-heap-hash-table.h/-inl.h) эталона
//! R0: `AddAt`, `OverwriteDeletedAt`, `ElementsRemoved` для таблицы строк.
//!
//! Вход: ёмкость, текущие счётчики элементов/удалённых и состояние записи.
//! Выход: новые счётчики.
//! Зависимости: [`super::hash_table::has_sufficient_capacity_to_add_of`].
//! Побочные эффекты: нет; запись слота остаётся вызывающему.
//! Безопасности: unsafe нет.


use super::hash_table::has_sufficient_capacity_to_add_of;

/// Счётчики таблицы: число элементов и удалённых записей.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct TableCounts {
    /// number_of_elements_.
    pub elements: i32,
    /// number_of_deleted_elements_.
    pub deleted: i32,
}

/// AddAt эталона: запись пустая, элементов меньше ёмкости и места
/// достаточно; элемент добавляется.
///
/// Вход: `capacity`; `counts`; `entry_is_empty`.
/// Выход: новые счётчики.
/// Зависимости: [`has_sufficient_capacity_to_add_of`].
/// Побочные эффекты: паника при нарушении DCHECK.
pub fn add_at_counts_of(capacity: i32, counts: TableCounts, entry_is_empty: bool) -> TableCounts {
    assert!(entry_is_empty, "AddAt: запись пустая");
    assert!(
        counts.elements + 1 < capacity,
        "AddAt: элементов меньше ёмкости"
    );
    assert!(
        has_sufficient_capacity_to_add_of(capacity, counts.elements, counts.deleted, 1),
        "AddAt: места достаточно"
    );
    TableCounts {
        elements: counts.elements + 1,
        deleted: counts.deleted,
    }
}

/// OverwriteDeletedAt эталона: запись удалённая, элементов меньше
/// ёмкости и места достаточно с учётом освобождаемой удалённой записи;
/// элемент добавляется, удалённая запись расходуется.
///
/// Вход: `capacity`; `counts`; `entry_is_deleted`.
/// Выход: новые счётчики.
/// Зависимости: [`has_sufficient_capacity_to_add_of`].
/// Побочные эффекты: паника при нарушении DCHECK.
pub fn overwrite_deleted_at_counts_of(
    capacity: i32,
    counts: TableCounts,
    entry_is_deleted: bool,
) -> TableCounts {
    assert!(entry_is_deleted, "OverwriteDeletedAt: запись удалённая");
    assert!(
        counts.elements + 1 < capacity,
        "OverwriteDeletedAt: элементов меньше ёмкости"
    );
    assert!(
        has_sufficient_capacity_to_add_of(
            capacity,
            counts.elements,
            counts.deleted - 1,
            1
        ),
        "OverwriteDeletedAt: места достаточно"
    );
    TableCounts {
        elements: counts.elements + 1,
        deleted: counts.deleted - 1,
    }
}

/// ElementsRemoved эталона: удаляется не больше элементов, чем есть;
/// элементы становятся удалёнными записями.
///
/// Вход: `counts`; `count`.
/// Выход: новые счётчики.
/// Зависимости: нет. Побочные эффекты: паника при нарушении DCHECK.
pub fn elements_removed_counts_of(counts: TableCounts, count: i32) -> TableCounts {
    assert!(count <= counts.elements, "ElementsRemoved: удаляется не больше элементов");
    TableCounts {
        elements: counts.elements - count,
        deleted: counts.deleted + count,
    }
}

#[cfg(test)]
mod tests {
    use super::super::string_table_counts::*;

    /// Проверяет переходы счётчиков при вставке в пустую и перезаписи
    /// удалённой записи, а также при удалении элементов.
    #[test]
    fn count_transitions() {
        let counts = TableCounts { elements: 2, deleted: 1 };
        assert_eq!(
            add_at_counts_of(8, counts, true),
            TableCounts { elements: 3, deleted: 1 }
        );
        assert_eq!(
            overwrite_deleted_at_counts_of(8, counts, true),
            TableCounts { elements: 3, deleted: 0 }
        );
        assert_eq!(
            elements_removed_counts_of(counts, 2),
            TableCounts { elements: 0, deleted: 3 }
        );
    }

    /// Проверяет DCHECK пустой записи AddAt.
    #[test]
    #[should_panic]
    fn add_at_non_empty_panics() {
        let _ = add_at_counts_of(8, TableCounts { elements: 0, deleted: 0 }, false);
    }

    /// Проверяет DCHECK вместимости AddAt (таблица почти полна).
    #[test]
    #[should_panic]
    fn add_at_insufficient_panics() {
        let _ = add_at_counts_of(4, TableCounts { elements: 3, deleted: 0 }, true);
    }

    /// Проверяет DCHECK удалённой записи OverwriteDeletedAt.
    #[test]
    #[should_panic]
    fn overwrite_non_deleted_panics() {
        let _ = overwrite_deleted_at_counts_of(8, TableCounts { elements: 0, deleted: 1 }, false);
    }

    /// Проверяет DCHECK числа удаляемых элементов.
    #[test]
    #[should_panic]
    fn remove_too_many_panics() {
        let _ = elements_removed_counts_of(TableCounts { elements: 1, deleted: 0 }, 2);
    }
}
