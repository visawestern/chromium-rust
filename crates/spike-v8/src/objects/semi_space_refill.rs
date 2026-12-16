//! `SemiSpaceNewSpaceAllocatorPolicy::EnsureAllocation` и
//! `FreeLinearAllocationAreaUnsynchronized` (main-allocator.cc) эталона R0
//! поверх арифметики LAB раундов 236-237.
//!
//! Вход: результат аллокации страницы (диапазон start..end), флаги цели и
//! расширения, состояние LAB и параметры ComputeLimit.
//! Выход: решение использовать диапазон или причина отказа; filler и
//! выровненный размер; предел LAB; действие освобождения.
//! Зависимости: [`super::lab_alloc`].
//! Побочные эффекты: нет; паника при DCHECK.
//! Безопасности: unsafe нет.


use super::lab_alloc::{get_fill_to_align_of, AllocationAlignment};

/// kLabSizeInGC: предельный размер LAB при сборке мусора.
pub const K_LAB_SIZE_IN_GC: usize = 32 * 1024;

/// Причина отказа пополнения LAB.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum RefillBailReason {
    /// Пространство не достигло целевой ёмкости.
    NotAtTargetCapacity,
    /// Расширение молодого поколения не разрешено.
    NoExpansion,
    /// Аллокация на новой странице сверх ёмкости не удалась.
    BeyondCapacityFailed,
}

/// Решение EnsureAllocation по диапазону.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum RefillDecision {
    /// Диапазон страницы для LAB.
    Use {
        /// Начало диапазона.
        start: usize,
        /// Конец диапазона.
        end: usize,
    },
    /// Отказ с причиной.
    Bail {
        /// Причина отказа.
        reason: RefillBailReason,
    },
}

/// EnsureAllocation: успешная аллокация используется; при отказе
/// недостигнутая ёмкость даёт ранний отказ, затем запрет расширения,
/// затем результат расширения сверх ёмкости или его отказ.
pub fn semi_space_refill_decision_of(
    allocation: Option<(usize, usize)>,
    reached_target_capacity: bool,
    should_expand_young_generation: bool,
    beyond_capacity_result: Option<(usize, usize)>,
) -> RefillDecision {
    if let Some((start, end)) = allocation {
        return RefillDecision::Use { start, end };
    }
    if !reached_target_capacity {
        return RefillDecision::Bail { reason: RefillBailReason::NotAtTargetCapacity };
    }
    if !should_expand_young_generation {
        return RefillDecision::Bail { reason: RefillBailReason::NoExpansion };
    }
    match beyond_capacity_result {
        Some((start, end)) => RefillDecision::Use { start, end },
        None => RefillDecision::Bail { reason: RefillBailReason::BeyondCapacityFailed },
    }
}

/// Filler и выровненный размер для аллокации в диапазоне с DCHECK_LE
/// (start + aligned не выше end) как assert.
pub fn aligned_allocation_of(start: usize, end: usize, size_in_bytes: u32, alignment: AllocationAlignment) -> (u32, u32) {
    let filler_size = get_fill_to_align_of(start, alignment);
    let aligned_size_in_bytes = size_in_bytes + filler_size;
    assert!(
        start + aligned_size_in_bytes as usize <= end,
        "EnsureAllocation: выровненный размер обязан влезать в диапазон страницы"
    );
    (filler_size, aligned_size_in_bytes)
}

/// Предел LAB: при GC минимум из конца диапазона и start + max(aligned, 32KB),
/// иначе ComputeLimit вызывающего; CHECK предела не выше конца как assert.
pub fn lab_limit_of(
    start: usize,
    end: usize,
    aligned_size_in_bytes: u32,
    in_gc: bool,
    compute_limit: &dyn Fn(usize, usize, usize) -> usize,
) -> usize {
    let limit = if in_gc {
        let used = (aligned_size_in_bytes as usize).max(K_LAB_SIZE_IN_GC);
        end.min(start + used)
    } else {
        compute_limit(start, end, aligned_size_in_bytes as usize)
    };
    assert!(limit <= end, "EnsureAllocation: предел LAB не выше конца диапазона");
    limit
}

/// Действие освобождения линейной области.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum FreeLabAction {
    /// LAB невалиден: ничего.
    Noop,
    /// Освободить диапазон от вершины до предела.
    Free {
        /// Вершина.
        top: usize,
        /// Предел.
        limit: usize,
    },
}

/// FreeLinearAllocationAreaUnsynchronized: невалидный LAB ничего не делает,
/// иначе освобождается top..limit.
pub const fn free_linear_allocation_area_action_of(lab_valid: bool, top: usize, limit: usize) -> FreeLabAction {
    if lab_valid {
        FreeLabAction::Free { top, limit }
    } else {
        FreeLabAction::Noop
    }
}

#[cfg(test)]
mod tests {
    use super::super::lab_alloc::AllocationAlignment;
    use super::super::semi_space_refill::*;

    /// Проверяет решение пополнения LAB по результатам аллокации.
    #[test]
    fn refill_decisions() {
        assert_eq!(
            semi_space_refill_decision_of(Some((0x1000, 0x2000)), false, false, None),
            RefillDecision::Use { start: 0x1000, end: 0x2000 }
        );
        // Аллокация не удалась, цель не достигнута: ранний отказ.
        assert_eq!(
            semi_space_refill_decision_of(None, false, true, Some((1, 2))),
            RefillDecision::Bail { reason: RefillBailReason::NotAtTargetCapacity }
        );
        // Цель достигнута, расширение не разрешено.
        assert_eq!(
            semi_space_refill_decision_of(None, true, false, Some((1, 2))),
            RefillDecision::Bail { reason: RefillBailReason::NoExpansion }
        );
        // Расширение сверх ёмкости удалось.
        assert_eq!(
            semi_space_refill_decision_of(None, true, true, Some((0x3000, 0x4000))),
            RefillDecision::Use { start: 0x3000, end: 0x4000 }
        );
        // Расширение сверх ёмкости не удалось.
        assert_eq!(
            semi_space_refill_decision_of(None, true, true, None),
            RefillDecision::Bail { reason: RefillBailReason::BeyondCapacityFailed }
        );
    }

    /// Проверяет вычисление filler-а и выровненного размера с DCHECK.
    #[test]
    fn aligned_allocation() {
        assert_eq!(aligned_allocation_of(0x1004, 0x1020, 8, AllocationAlignment::DoubleAligned), (8, 16));
        assert_eq!(aligned_allocation_of(0x1000, 0x1020, 8, AllocationAlignment::DoubleAligned), (0, 8));
    }

    /// Проверяет панику, когда выровненный размер не влезает в страницу (DCHECK_LE).
    #[test]
    #[should_panic]
    fn aligned_allocation_over_page_panics() {
        let _ = aligned_allocation_of(0x101C, 0x1020, 8, AllocationAlignment::DoubleAligned);
    }

    /// Проверяет предел LAB в GC и передачу ComputeLimit вне GC.
    #[test]
    fn lab_limits() {
        // В GC: min(end, start + max(aligned, 32KB)).
        assert_eq!(lab_limit_of(0x1000, 0x10000, 8, true, &|s, _e, _m| s), 0x9000);
        assert_eq!(lab_limit_of(0x1000, 0x1050, 8, true, &|s, _e, _m| s), 0x1050);
        assert_eq!(lab_limit_of(0x1000, 0x10000, 40000, true, &|s, _e, _m| s), 0x1000 + 40000);
        // Вне GC: ComputeLimit вызывающего.
        assert_eq!(lab_limit_of(0x1000, 0x2000, 64, false, &|s, _e, m| s + m), 0x1040);
        assert_eq!(K_LAB_SIZE_IN_GC, 32 * 1024);
    }

    /// Проверяет действие освобождения линейной области.
    #[test]
    fn free_linear_area_action() {
        assert_eq!(free_linear_allocation_area_action_of(false, 0x1000, 0x2000), FreeLabAction::Noop);
        assert_eq!(
            free_linear_allocation_area_action_of(true, 0x1000, 0x2000),
            FreeLabAction::Free { top: 0x1000, limit: 0x2000 }
        );
    }
}
