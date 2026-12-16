//! `OffHeapHashTableBase::ComputeCapacity`/`ComputeCapacityWithShrink`/
//! `ShouldResizeToAdd` (off-heap-hash-table-inl.h) эталона R0 для таблицы
//! строк StringTable.
//!
//! Вход: требуемое число элементов, текущая ёмкость и счётчики
//! элементов/удалённых дополнительных.
//! Выход: ёмкость или решение о ресайзе с новой ёмкостью.
//! Зависимости: [`crate::base::bits`] и
//! [`super::hash_table::has_sufficient_capacity_to_add_of`].
//! Побочные эффекты: нет; паника при нарушении DCHECK.
//! Безопасности: unsafe нет.


use super::hash_table::has_sufficient_capacity_to_add_of;
use crate::base::bits::round_up_to_power_of_two32;

/// Минимальная ёмкость таблицы строк (kMinCapacity эталона).
pub const K_STRING_TABLE_MIN_CAPACITY: u32 = 2048;
/// Фактор пустоты для сжатия (kMaxEmptyFactor эталона).
pub const K_STRING_TABLE_MAX_EMPTY_FACTOR: u32 = 4;

/// ComputeCapacity эталона: 50% запаса, округление вверх до степени
/// двойки и не меньше минимальной ёмкости.
///
/// Вход: `at_least_space_for`. Выход: ёмкость не меньше требуемой.
/// Зависимости: [`round_up_to_power_of_two32`].
/// Побочные эффекты: нет.
pub fn compute_capacity_of(at_least_space_for: u32) -> u32 {
    let raw_capacity = at_least_space_for + (at_least_space_for >> 1);
    let capacity = round_up_to_power_of_two32(raw_capacity);
    if capacity > K_STRING_TABLE_MIN_CAPACITY {
        capacity
    } else {
        K_STRING_TABLE_MIN_CAPACITY
    }
}

/// ComputeCapacityWithShrink эталона: сжимает только очень пустую
/// таблицу, не ниже минимальной ёмкости.
///
/// Вход: `current_capacity`; `at_least_space_for`.
/// Выход: текущая или меньшая ёмкость.
/// Зависимости: [`compute_capacity_of`].
/// Побочные эффекты: паника при текущей ёмкости ниже минимальной.
pub fn compute_capacity_with_shrink_of(current_capacity: u32, at_least_space_for: u32) -> u32 {
    assert!(
        current_capacity >= K_STRING_TABLE_MIN_CAPACITY,
        "ComputeCapacityWithShrink: текущая ёмкость не ниже минимальной"
    );
    if at_least_space_for > (current_capacity / K_STRING_TABLE_MAX_EMPTY_FACTOR) {
        return current_capacity;
    }
    let new_capacity = compute_capacity_of(at_least_space_for);
    assert!(
        new_capacity >= at_least_space_for,
        "ComputeCapacityWithShrink: ёмкость покрывает требуемое"
    );
    if new_capacity < K_STRING_TABLE_MIN_CAPACITY {
        return current_capacity;
    }
    new_capacity
}

/// ShouldResizeToAdd эталона: сначала пробует сжатие, иначе растит
/// таблицу при недостатке места.
///
/// Вход: `capacity`; `number_of_elements`; `number_of_deleted_elements`;
/// `additional_elements`. Выход: (нужен ли ресайз; новая ёмкость или −1,
/// если менять не нужно). Зависимости: [`compute_capacity_with_shrink_of`],
/// [`compute_capacity_of`], [`has_sufficient_capacity_to_add_of`].
/// Побочные эффекты: нет.
pub fn should_resize_to_add_of(
    capacity: i32,
    number_of_elements: i32,
    number_of_deleted_elements: i32,
    additional_elements: i32,
) -> (bool, i32) {
    let capacity_after_shrinking = compute_capacity_with_shrink_of(
        capacity as u32,
        (number_of_elements + additional_elements) as u32,
    ) as i32;
    if capacity_after_shrinking < capacity {
        assert!(
            has_sufficient_capacity_to_add_of(capacity_after_shrinking, number_of_elements, 0, additional_elements),
            "ShouldResizeToAdd: после сжатия места достаточно"
        );
        (true, capacity_after_shrinking)
    } else if !has_sufficient_capacity_to_add_of(
        capacity,
        number_of_elements,
        number_of_deleted_elements,
        additional_elements,
    ) {
        (
            true,
            compute_capacity_of((number_of_elements + additional_elements) as u32) as i32,
        )
    } else {
        (false, -1)
    }
}

#[cfg(test)]
mod tests {
    use super::super::string_table_capacity::*;

    /// Проверяет ComputeCapacity: полуторный запас, округление вверх до
    /// степени двойки и нижнюю границу kMinCapacity таблицы строк.
    #[test]
    fn compute_capacity() {
        assert_eq!(compute_capacity_of(10), K_STRING_TABLE_MIN_CAPACITY);
        assert_eq!(compute_capacity_of(1365), 2048);
        assert_eq!(compute_capacity_of(1366), 4096);
        assert_eq!(compute_capacity_of(4096), 8192);
        for at_least in [0, 1, 100, 2048, 3000] {
            assert!(compute_capacity_of(at_least) >= at_least.max(K_STRING_TABLE_MIN_CAPACITY));
        }
    }

    /// Проверяет ComputeCapacityWithShrink: сжатие только при большой
    /// пустоте (строго больше четверти ёмкости нужно), иначе сохранение.
    #[test]
    fn compute_capacity_with_shrink() {
        assert_eq!(compute_capacity_with_shrink_of(8192, 1000), 2048);
        assert_eq!(compute_capacity_with_shrink_of(8192, 2048), 4096);
        assert_eq!(compute_capacity_with_shrink_of(8192, 2049), 8192);
        assert_eq!(compute_capacity_with_shrink_of(2048, 100), 2048);
    }

    /// Проверяет панику DCHECK_GE текущей ёмкости минимальной.
    #[test]
    #[should_panic]
    fn shrink_below_min_panics() {
        let _ = compute_capacity_with_shrink_of(1024, 10);
    }

    /// Проверяет решения ShouldResizeToAdd: сжатие, рост и отсутствие
    /// изменения (−1).
    #[test]
    fn should_resize_to_add() {
        assert_eq!(should_resize_to_add_of(8192, 1000, 0, 1), (true, 2048));
        assert_eq!(should_resize_to_add_of(2048, 1000, 0, 1), (false, -1));
        assert_eq!(should_resize_to_add_of(2048, 1900, 0, 1), (true, 4096));
        // Удалённые элементы не дают места: свободного меньше половины.
        assert_eq!(should_resize_to_add_of(2048, 1500, 400, 1), (true, 4096));
    }
}
