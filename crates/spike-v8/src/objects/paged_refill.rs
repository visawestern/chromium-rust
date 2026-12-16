//! `PagedSpaceAllocatorPolicy::EnsureAllocation`/`RefillLab`
//! (main-allocator.cc) эталона R0 поверх арифметики LAB раундов 236-240.
//!
//! Вход: вершина/предел LAB, размер и выравнивание, исходы веток
//! пополнения (расширение LAB, свободный список, sweeping, кража
//! страницы, расширение старого поколения) вызывающего слоя кучи.
//! Выход: нужен ли RefillLab, подготовительные действия, успех пополнения.
//! Зависимости: [`super::lab_alloc`], [`super::allocator_slow`].
//! Побочные эффекты: нет.
//! Безопасности: unsafe нет.


use super::allocator_slow::get_maximum_fill_to_align_of;
use super::lab_alloc::{can_increment_top_of, AllocationAlignment};

/// EnsureAllocation: размер с максимальным filler-ом не влезает в остаток LAB.
pub const fn ensure_allocation_needs_refill_of(
    top: usize,
    limit: usize,
    size_in_bytes: usize,
    alignment: AllocationAlignment,
) -> bool {
    let size = size_in_bytes + get_maximum_fill_to_align_of(alignment) as usize;
    !can_increment_top_of(top, limit, size)
}

/// Подготовительные действия EnsureAllocation: (запуск minor MS,
/// запуск инкрементальной маркировки). Minor MS только для нового
/// пространства; маркировка только вне GC и не для нового пространства.
pub const fn ensure_allocation_pre_actions_of(identity_is_new_space: bool, in_gc: bool) -> (bool, bool) {
    if identity_is_new_space {
        (true, false)
    } else if !in_gc {
        (false, true)
    } else {
        (false, false)
    }
}

/// Исходы веток RefillLab, предоставляемые слоем кучи вызывающего.
pub struct RefillOutcomes {
    /// TryExtendLAB успешен.
    pub try_extend_lab: bool,
    /// Первая TryAllocationFromFreeList успешна.
    pub free_list_initial: bool,
    /// Клиентский isolate аллоцирует в общем пространстве.
    pub running_from_client_isolate_and_allocating_in_shared_space: bool,
    /// force_oom включён.
    pub force_oom: bool,
    /// TryExpandAndAllocate в общей ветке успешен.
    pub try_expand_and_allocate_shared: bool,
    /// Идёт sweeping.
    pub sweeping_in_progress: bool,
    /// Sweeper требует пополнения списка для пространства.
    pub should_refill_freelist: bool,
    /// TryAllocationFromFreeList после пополнения успешна.
    pub free_list_after_refill: bool,
    /// ContributeToSweeping(1) сработал.
    pub contribute_to_sweeping_limited: bool,
    /// TryAllocationFromFreeList после ограниченного вклада успешна.
    pub free_list_after_limited_sweep: bool,
    /// Идущая major-маркировка с чёрными страницами.
    pub incremental_marking_with_black_allocated_pages_is_running: bool,
    /// Пространство является compaction space.
    pub is_compaction_space: bool,
    /// RemovePageSafe вернул страницу.
    pub page_removed: bool,
    /// TryAllocationFromFreeList после кражи страницы успешна.
    pub free_list_after_steal: bool,
    /// ShouldExpandOldGenerationOnSlowAllocation.
    pub should_expand_old_generation: bool,
    /// CanExpandOldGeneration(area).
    pub can_expand_old_generation: bool,
    /// TryExpandAndAllocate старого поколения успешен.
    pub try_expand_and_allocate_old: bool,
    /// ContributeToSweeping() полный сработал.
    pub contribute_to_sweeping_all: bool,
    /// TryAllocationFromFreeList после полного вклада успешна.
    pub free_list_after_full_sweep: bool,
}

/// RefillLab эталона порядком веток: расширение LAB, свободный список,
/// клиентская общая ветка (OOM запрещает расширение), пополнение списка
/// при sweeping, ограниченный вклад, кража страницы из основного
/// пространства (если маркировка с чёрными страницами не идёт),
/// расширение старого поколения, полный вклад в sweeping.
pub fn refill_lab_decision_of(outcomes: &RefillOutcomes) -> bool {
    if outcomes.try_extend_lab {
        return true;
    }
    if outcomes.free_list_initial {
        return true;
    }
    if outcomes.running_from_client_isolate_and_allocating_in_shared_space {
        if !outcomes.force_oom && outcomes.try_expand_and_allocate_shared {
            return true;
        }
        return false;
    }
    if outcomes.sweeping_in_progress {
        if outcomes.should_refill_freelist && outcomes.free_list_after_refill {
            return true;
        }
        if outcomes.contribute_to_sweeping_limited && outcomes.free_list_after_limited_sweep {
            return true;
        }
    }
    if !outcomes.incremental_marking_with_black_allocated_pages_is_running
        && outcomes.is_compaction_space
        && outcomes.page_removed
        && outcomes.free_list_after_steal
    {
        return true;
    }
    if outcomes.should_expand_old_generation && outcomes.can_expand_old_generation && outcomes.try_expand_and_allocate_old {
        return true;
    }
    if outcomes.contribute_to_sweeping_all && outcomes.free_list_after_full_sweep {
        return true;
    }
    false
}

#[cfg(test)]
mod tests {
    use super::super::lab_alloc::AllocationAlignment;
    use super::super::paged_refill::*;

    /// Все исходы ложны/недоступны по умолчанию.
    fn base() -> RefillOutcomes {
        RefillOutcomes {
            try_extend_lab: false,
            free_list_initial: false,
            running_from_client_isolate_and_allocating_in_shared_space: false,
            force_oom: false,
            try_expand_and_allocate_shared: false,
            sweeping_in_progress: false,
            should_refill_freelist: false,
            free_list_after_refill: false,
            contribute_to_sweeping_limited: false,
            free_list_after_limited_sweep: false,
            incremental_marking_with_black_allocated_pages_is_running: false,
            is_compaction_space: false,
            page_removed: false,
            free_list_after_steal: false,
            should_expand_old_generation: false,
            can_expand_old_generation: false,
            try_expand_and_allocate_old: false,
            contribute_to_sweeping_all: false,
            free_list_after_full_sweep: false,
        }
    }

    /// Проверка EnsureAllocation решает, нужен ли RefillLab.
    #[test]
    fn ensure_allocation_needs_refill() {
        // top 100, limit 120, size 8, tagged: 108 <= 120 → без пополнения.
        assert!(!ensure_allocation_needs_refill_of(100, 120, 8, AllocationAlignment::TaggedAligned));
        // double: 100 + 8 + 8 = 116 <= 120 → без пополнения.
        assert!(!ensure_allocation_needs_refill_of(100, 120, 8, AllocationAlignment::DoubleAligned));
        // top 110, limit 120, double: 126 > 120 → пополнение.
        assert!(ensure_allocation_needs_refill_of(110, 120, 8, AllocationAlignment::DoubleAligned));
    }

    /// Проверяет подготовительные действия EnsureAllocation.
    #[test]
    fn pre_actions() {
        assert_eq!(ensure_allocation_pre_actions_of(true, false), (true, false));
        assert_eq!(ensure_allocation_pre_actions_of(false, false), (false, true));
        assert_eq!(ensure_allocation_pre_actions_of(false, true), (false, false));
    }

    /// Проверяет порядок веток RefillLab.
    #[test]
    fn refill_routes() {
        // Расширение LAB.
        assert!(refill_lab_decision_of(&RefillOutcomes { try_extend_lab: true, ..base() }));
        // Свободный список сразу.
        assert!(refill_lab_decision_of(&RefillOutcomes { free_list_initial: true, ..base() }));
        // Клиент общего пространства: OOM запрещает расширение.
        assert!(!refill_lab_decision_of(&RefillOutcomes {
            running_from_client_isolate_and_allocating_in_shared_space: true,
            force_oom: true,
            try_expand_and_allocate_shared: true,
            ..base()
        }));
        assert!(refill_lab_decision_of(&RefillOutcomes {
            running_from_client_isolate_and_allocating_in_shared_space: true,
            try_expand_and_allocate_shared: true,
            ..base()
        }));
        // Sweeping: пополнение списка и повторная попытка.
        assert!(refill_lab_decision_of(&RefillOutcomes {
            sweeping_in_progress: true,
            should_refill_freelist: true,
            free_list_after_refill: true,
            ..base()
        }));
        // Sweeping: ограниченный вклад и попытка.
        assert!(refill_lab_decision_of(&RefillOutcomes {
            sweeping_in_progress: true,
            contribute_to_sweeping_limited: true,
            free_list_after_limited_sweep: true,
            ..base()
        }));
        // Кража страницы из основного пространства.
        assert!(refill_lab_decision_of(&RefillOutcomes {
            is_compaction_space: true,
            page_removed: true,
            free_list_after_steal: true,
            ..base()
        }));
        // Идущая маркировка с чёрными страницами запрещает кражу.
        assert!(!refill_lab_decision_of(&RefillOutcomes {
            is_compaction_space: true,
            page_removed: true,
            free_list_after_steal: true,
            incremental_marking_with_black_allocated_pages_is_running: true,
            contribute_to_sweeping_all: false,
            ..base()
        }));
        // Расширение старого поколения.
        assert!(refill_lab_decision_of(&RefillOutcomes {
            should_expand_old_generation: true,
            can_expand_old_generation: true,
            try_expand_and_allocate_old: true,
            ..base()
        }));
        // Полный вклад в sweeping в конце.
        assert!(refill_lab_decision_of(&RefillOutcomes {
            contribute_to_sweeping_all: true,
            free_list_after_full_sweep: true,
            ..base()
        }));
        // Ничего не сработало.
        assert!(!refill_lab_decision_of(&base()));
    }
}
