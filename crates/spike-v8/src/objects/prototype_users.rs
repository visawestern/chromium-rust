//! Механика слотов `PrototypeUsers` из prototype-info.h/-inl.h и
//! objects.cc эталона R0: выделение слота Add, пометка пустых слотов,
//! пересканирование и длина после Compact.
//!
//! Вход: состояние реестра (длина, ёмкость, голова цепочки пустых
//! слотов, очищенные индексы) и чтение цепочного значения слота.
//! Выход: исход выделения слота и новые значения цепочки/длины.
//! Зависимости: нет.
//! Побочные эффекты: нет.
//! Безопасности: unsafe нет.


/// Индекс служебного слота цепочки пустых (kEmptySlotIndex).
pub const K_EMPTY_SLOT_INDEX: i32 = 0;
/// Первый пользовательский слот (kFirstIndex).
pub const K_FIRST_INDEX: i32 = 1;
/// Маркер отсутствия пустых слотов (kNoEmptySlotsMarker).
pub const K_NO_EMPTY_SLOTS_MARKER: i32 = 0;
/// Значение registry_slot незарегистрированного пользователя (UNREGISTERED).
pub const K_UNREGISTERED: i32 = -1;

/// Исход PrototypeUsers::Add.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum AddSlotOutcome {
    /// Пустой массив инициализирован: маркер и первый слот.
    Initialized {
        /// Назначенный слот.
        assigned_index: i32,
    },
    /// Использовано место в конце.
    Appended {
        /// Назначенный слот.
        assigned_index: i32,
    },
    /// Использован пустой слот из цепочки.
    ReusedEmpty {
        /// Назначенный слот.
        assigned_index: i32,
        /// Новая голова цепочки (значение слота).
        next_empty_slot: i32,
    },
    /// Массив полон без пустых слотов: рост.
    Grow {
        /// Назначенный слот после роста.
        assigned_index: i32,
    },
}

/// Голова цепочки после ScanForEmptySlots: слоты помечаются по возрастанию,
/// поэтому голова — последний очищенный индекс (или маркер).
pub fn rescan_empty_slot_head_of(cleared_slot_indices: &[i32]) -> i32 {
    cleared_slot_indices.last().copied().unwrap_or(K_NO_EMPTY_SLOTS_MARKER)
}

/// Add эталона порядком оригинала: инициализация, место в конце,
/// цепочка пустых (с пересканированием при маркере), рост.
pub fn add_slot_outcome_of<C: Fn(i32) -> i32>(
    length: u32,
    capacity: u32,
    empty_slot_index: i32,
    cleared_slot_indices: &[i32],
    slot_chain_value: &C,
) -> AddSlotOutcome {
    if length == 0 {
        return AddSlotOutcome::Initialized {
            assigned_index: K_FIRST_INDEX,
        };
    }
    if length < capacity {
        return AddSlotOutcome::Appended {
            assigned_index: length as i32,
        };
    }
    let mut empty_slot = empty_slot_index;
    if empty_slot == K_NO_EMPTY_SLOTS_MARKER {
        empty_slot = rescan_empty_slot_head_of(cleared_slot_indices);
    }
    if empty_slot != K_NO_EMPTY_SLOTS_MARKER {
        assert!(empty_slot >= K_FIRST_INDEX, "Add: пустой слот не меньше первого индекса");
        assert!((empty_slot as u32) < length, "Add: пустой слот меньше длины массива");
        return AddSlotOutcome::ReusedEmpty {
            assigned_index: empty_slot,
            next_empty_slot: slot_chain_value(empty_slot),
        };
    }
    AddSlotOutcome::Grow {
        assigned_index: length as i32,
    }
}

/// MarkSlotEmpty эталона: слот получает текущую голову, голова становится слотом;
/// DCHECK ненулевого слота в пределах длины как assert.
pub fn mark_slot_empty_of(chain_head: i32, index: i32) -> (i32, i32) {
    assert!(index > 0, "MarkSlotEmpty: индекс больше нуля");
    (chain_head, index)
}

/// Длина после Compact: без слотов ноль, иначе первый индекс плюс живые
/// слабые ссылки.
pub const fn compact_new_length_of(length: u32, live_weak_references: u32) -> u32 {
    if length == 0 {
        0
    } else {
        K_FIRST_INDEX as u32 + live_weak_references
    }
}

#[cfg(test)]
mod tests {
    use super::super::prototype_users::*;

    /// Проверяет значения индексов реестра.
    #[test]
    fn registry_constants() {
        assert_eq!(K_EMPTY_SLOT_INDEX, 0);
        assert_eq!(K_FIRST_INDEX, 1);
        assert_eq!(K_NO_EMPTY_SLOTS_MARKER, 0);
        assert_eq!(K_UNREGISTERED, -1);
    }

    /// Проверяет порядок веток выделения слота Add.
    #[test]
    fn add_slot_outcomes() {
        let chain = |_slot: i32| 0;
        // Пустой массив: инициализация.
        assert_eq!(
            add_slot_outcome_of(0, 8, K_NO_EMPTY_SLOTS_MARKER, &[], &chain),
            AddSlotOutcome::Initialized { assigned_index: 1 }
        );
        // Есть место в конце.
        assert_eq!(
            add_slot_outcome_of(3, 8, K_NO_EMPTY_SLOTS_MARKER, &[], &chain),
            AddSlotOutcome::Appended { assigned_index: 3 }
        );
        // Полный массив с готовой цепочкой пустых слотов.
        let chain_from_2 = |slot: i32| if slot == 2 { 5 } else { 0 };
        assert_eq!(
            add_slot_outcome_of(8, 8, 2, &[], &chain_from_2),
            AddSlotOutcome::ReusedEmpty { assigned_index: 2, next_empty_slot: 5 }
        );
        // Маркер пустоты: пересканирование очищенных слотов (голова — последний).
        let chain_from_6 = |slot: i32| if slot == 6 { 3 } else { 0 };
        assert_eq!(
            add_slot_outcome_of(8, 8, K_NO_EMPTY_SLOTS_MARKER, &[3, 6], &chain_from_6),
            AddSlotOutcome::ReusedEmpty { assigned_index: 6, next_empty_slot: 3 }
        );
        // Нет пустых слотов: рост.
        assert_eq!(
            add_slot_outcome_of(8, 8, K_NO_EMPTY_SLOTS_MARKER, &[], &chain),
            AddSlotOutcome::Grow { assigned_index: 8 }
        );
    }

    /// Проверяет голову пересканирования и пометку слота пустым.
    #[test]
    fn rescan_and_mark_empty() {
        assert_eq!(rescan_empty_slot_head_of(&[]), K_NO_EMPTY_SLOTS_MARKER);
        assert_eq!(rescan_empty_slot_head_of(&[2, 5, 7]), 7);
        assert_eq!(mark_slot_empty_of(4, 7), (4, 7));
    }

    /// Проверяет панику пометки нулевого слота (DCHECK оригинала).
    #[test]
    #[should_panic]
    fn mark_zero_slot_panics() {
        let _ = mark_slot_empty_of(4, 0);
    }

    /// Проверяет длину после Compact.
    #[test]
    fn compact_lengths() {
        assert_eq!(compact_new_length_of(0, 0), 0);
        assert_eq!(compact_new_length_of(5, 3), 4);
        assert_eq!(compact_new_length_of(5, 4), 5);
    }
}
