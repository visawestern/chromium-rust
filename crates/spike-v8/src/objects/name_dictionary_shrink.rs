//! Уменьшение NameDictionary из `HashTable::ComputeCapacityWithShrink`
//! и `HashTable::Shrink` (objects.cc) эталона R0 поверх базы раунда 196.
//!
//! Вход: текущая ёмкость, число элементов, дополнительная ёмкость,
//! минимум уменьшения формы и признак молодого поколения.
//! Выход: пересчитанная ёмкость и решение Keep/Shrink с pretenure.
//! Зависимости: [`super::hash_table::compute_capacity_of`] раунда 196 и
//! [`super::name_dictionary_growth::dictionary_length_for_capacity_of`]
//! раунда 199.
//! Побочные эффекты: нет (чистые решения).
//! Безопасности: unsafe нет.


use super::hash_table::compute_capacity_of;
use super::name_dictionary_growth::{dictionary_length_for_capacity_of, K_MIN_CAPACITY_FOR_PRETENURE};

/// kMinShrinkCapacity HashTable эталона.
pub const K_MIN_SHRINK_CAPACITY: u32 = 16;
/// kMinCapacityForPretenure для Shrink (та же константа базы).
pub const K_MIN_CAPACITY_FOR_PRETENURE_SHRINK: i32 = K_MIN_CAPACITY_FOR_PRETENURE;

/// ComputeCapacityWithShrink эталона: уменьшать только при заполнении
/// не более четверти, не ниже минимума уменьшения формы.
///
/// Вход: `current_capacity`; `at_least_room_for`; `min_shrink_capacity`.
/// Выход: ёмкость (текущая или пересчитанная).
/// Зависимости: [`compute_capacity_of`]. Побочные эффекты: нет.
pub fn compute_capacity_with_shrink_of(current_capacity: u32, at_least_room_for: u32, min_shrink_capacity: u32) -> u32 {
    if at_least_room_for > current_capacity / 4 {
        return current_capacity;
    }
    let new_capacity = compute_capacity_of(at_least_room_for);
    assert!(new_capacity >= at_least_room_for, "Shrink: пересчитанная ёмкость меньше запрошенной");
    if new_capacity < min_shrink_capacity {
        return current_capacity;
    }
    new_capacity
}

/// Решение Shrink эталона.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ShrinkDecision {
    /// Новая ёмкость совпала с текущей — таблица остаётся.
    Keep,
    /// Новая таблица уменьшенной ёмкости с выбором поколения.
    Shrink {
        /// Ёмкость новой таблицы.
        new_capacity: u32,
        /// Аллокация в старом поколении.
        pretenure: bool,
    },
}

/// Shrink эталона как решение: пересчёт с текущей ёмкостью и
/// числом элементов плюс дополнительная, pretenure при ёмкости
/// сверх порога вне молодого поколения.
///
/// Вход: `current_capacity`; `number_of_elements`; `additional_capacity`;
/// `min_shrink_capacity`; `in_young_generation`. Выход: решение.
/// Зависимости: [`compute_capacity_with_shrink_of`]. Побочные эффекты: нет.
pub fn shrink_decision_of(
    current_capacity: u32,
    number_of_elements: i32,
    additional_capacity: i32,
    min_shrink_capacity: u32,
    in_young_generation: bool,
) -> ShrinkDecision {
    let room = (number_of_elements + additional_capacity) as u32;
    let new_capacity = compute_capacity_with_shrink_of(current_capacity, room, min_shrink_capacity);
    if new_capacity == current_capacity {
        return ShrinkDecision::Keep;
    }
    assert!(new_capacity >= min_shrink_capacity, "Shrink: новая ёмкость ниже минимума");
    let pretenure = new_capacity as i32 > K_MIN_CAPACITY_FOR_PRETENURE_SHRINK && !in_young_generation;
    ShrinkDecision::Shrink { new_capacity, pretenure }
}

/// Длина FixedArray новой таблицы после уменьшения
/// (USE_CUSTOM_MINIMUM_CAPACITY: ёмкость берётся как есть).
pub fn shrink_table_length_of(new_capacity: u32) -> u32 {
    dictionary_length_for_capacity_of(new_capacity)
}

#[cfg(test)]
mod tests {
    use super::super::name_dictionary_shrink::*;

    /// Проверяет порядок значений порогов уменьшения.
    #[test]
    fn shrink_constants() {
        assert_eq!(K_MIN_SHRINK_CAPACITY, 16);
        assert_eq!(K_MIN_CAPACITY_FOR_PRETENURE_SHRINK, 256);
    }

    /// Проверяет ComputeCapacityWithShrink по веткам эталона.
    #[test]
    fn compute_capacity_with_shrink() {
        // Заполнено больше четверти — ёмкость сохраняется.
        assert_eq!(compute_capacity_with_shrink_of(64, 17, 16), 64);
        // Четверть и меньше: пересчёт, но не ниже минимума уменьшения.
        assert_eq!(compute_capacity_with_shrink_of(64, 16, 16), 32);
        assert_eq!(compute_capacity_with_shrink_of(64, 1, 16), 64);
        // Минимум уменьшения как параметр формы.
        assert_eq!(compute_capacity_with_shrink_of(64, 16, 8), 32);
        // Большая таблица уменьшается к ComputeCapacity.
        assert_eq!(compute_capacity_with_shrink_of(1024, 200, 16), 512);
    }

    /// Проверяет решение Shrink: сохранение, уменьшение и pretenure.
    #[test]
    fn shrink_decisions() {
        // new_capacity == current (минимум уменьшения удержал 16).
        assert_eq!(shrink_decision_of(16, 4, 0, 16, true), ShrinkDecision::Keep);
        // Обычное уменьшение в молодом поколении.
        assert_eq!(
            shrink_decision_of(64, 16, 0, 16, true),
            ShrinkDecision::Shrink { new_capacity: 32, pretenure: false }
        );
        // Сверх порога и вне молодого поколения — pretenure.
        assert_eq!(
            shrink_decision_of(1024, 200, 0, 16, false),
            ShrinkDecision::Shrink { new_capacity: 512, pretenure: true }
        );
        // Дополнительная ёмкость входит в room.
        assert_eq!(
            shrink_decision_of(64, 8, 8, 16, true),
            ShrinkDecision::Shrink { new_capacity: 32, pretenure: false }
        );
        // Больше четверти с дополнительной ёмкостью — сохранение.
        assert_eq!(shrink_decision_of(64, 8, 9, 16, true), ShrinkDecision::Keep);
    }

    /// Проверяет длину новой таблицы после уменьшения.
    #[test]
    fn shrink_table_length() {
        assert_eq!(shrink_table_length_of(32), 102);
    }
}
