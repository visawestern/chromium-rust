//! Медленный путь аллокатора из `MainAllocator::AllocateRawSlow`,
//! `EnsureAllocation`, `ComputeLimit` и `InvokeAllocationObservers`
//! (main-allocator.cc) эталона R0 поверх арифметики раунда 236.
//!
//! Вход: размеры, вид выравнивания, адреса области LAB и состояние
//! наблюдателей аллокации вызывающего слоя.
//! Выход: проверка размера, максимальный filler, предел LAB,
//! признак вызова наблюдателей и максимальный выровненный размер.
//! Зависимости: [`super::lab_alloc`].
//! Побочные эффекты: нет; паника при CHECK/DCHECK оригинала.
//! Безопасности: unsafe нет.


use super::lab_alloc::{AllocationAlignment, K_OBJECT_ALIGNMENT};

/// kRegularPageSize целевой платформы (1 << kPageSizeBits, биты страницы 18).
pub const K_REGULAR_PAGE_SIZE: u32 = 1 << 18;

/// EnsureAllocation: размер строго меньше обычной страницы (CHECK_LT как assert).
pub fn ensure_allocation_check_of(size_in_bytes: u32) {
    assert!(size_in_bytes < K_REGULAR_PAGE_SIZE, "EnsureAllocation: размер меньше обычной страницы");
}

/// GetMaximumFillToAlign: double-виды дают kDoubleSize, иначе ноль
/// (ветка 8GB-сжатия указателей в конфигурации порта отсутствует).
pub const fn get_maximum_fill_to_align_of(alignment: AllocationAlignment) -> u32 {
    match alignment {
        AllocationAlignment::TaggedAligned => 0,
        AllocationAlignment::DoubleAligned | AllocationAlignment::DoubleUnaligned => 8,
    }
}

/// Максимальный выровненный размер AllocateRawSlow: размер плюс
/// максимальный filler вида.
pub const fn max_aligned_size_of(size_in_bytes: u32, alignment: AllocationAlignment) -> u32 {
    size_in_bytes + get_maximum_fill_to_align_of(alignment)
}

/// Параметры ComputeLimit.
pub struct ComputeLimitParams {
    /// Начало доступной области.
    pub start: usize,
    /// Конец доступной области.
    pub end: usize,
    /// Минимальный размер под запрос.
    pub min_size: usize,
    /// Аллокатор поддерживает наблюдателей.
    pub supports_allocation_observer: bool,
    /// Inline-аллокация включена.
    pub inline_allocation_enabled: bool,
    /// Активен наблюдатель аллокации.
    pub observer_active: bool,
    /// Байт до следующего шага наблюдателя.
    pub next_bytes: usize,
    /// Включён stress marking.
    pub stress_marking: bool,
}

/// ComputeLimit эталона: без наблюдателей весь конец области; при
/// выключенной inline-аллокации точный размер; иначе шаг до области,
/// урезаемый следующим шагом наблюдателя (вниз к кратному выравниванию)
/// и stress marking (64), но не меньше минимума.
pub fn compute_limit_of(params: &ComputeLimitParams) -> usize {
    assert!(
        params.end - params.start >= params.min_size,
        "ComputeLimit: конец области не меньше минимума от начала"
    );
    if !params.supports_allocation_observer {
        return params.end;
    }
    if !params.inline_allocation_enabled {
        return params.start + params.min_size;
    }
    let mut step_size = params.end - params.start;
    if params.observer_active {
        assert!(params.next_bytes != 0, "ComputeLimit: следующий шаг наблюдателя не ноль");
        let rounded_step = (params.next_bytes - 1) & !(K_OBJECT_ALIGNMENT as usize - 1);
        step_size = step_size.min(rounded_step);
    }
    if params.stress_marking {
        step_size = step_size.min(64);
    }
    assert!(params.start + step_size <= params.end, "ComputeLimit: шаг в пределах области");
    params.start + step_size.max(params.min_size)
}

/// InvokeAllocationObservers входит в ветку вызова: наблюдатели
/// поддерживаются и активны, а размер аллокации не меньше следующего шага.
pub const fn should_invoke_allocation_observers_of(
    supports_allocation_observer: bool,
    observer_active: bool,
    allocation_size: usize,
    next_bytes: usize,
) -> bool {
    supports_allocation_observer && observer_active && allocation_size >= next_bytes
}

#[cfg(test)]
mod tests {
    use super::super::allocator_slow::*;
    use super::super::lab_alloc::AllocationAlignment;

    /// Проверяет предел размера EnsureAllocation.
    #[test]
    fn ensure_allocation_check() {
        ensure_allocation_check_of(100);
        ensure_allocation_check_of(K_REGULAR_PAGE_SIZE - 1);
        assert_eq!(K_REGULAR_PAGE_SIZE, 1 << 18);
    }

    /// Проверяет панику размера не меньше страницы (CHECK_LT оригинала).
    #[test]
    #[should_panic]
    fn ensure_allocation_page_size_panics() {
        ensure_allocation_check_of(K_REGULAR_PAGE_SIZE);
    }

    /// Проверяет максимальный filler по виду выравнивания.
    #[test]
    fn maximum_fill() {
        assert_eq!(get_maximum_fill_to_align_of(AllocationAlignment::TaggedAligned), 0);
        assert_eq!(get_maximum_fill_to_align_of(AllocationAlignment::DoubleAligned), 8);
        assert_eq!(get_maximum_fill_to_align_of(AllocationAlignment::DoubleUnaligned), 8);
    }

    /// Проверяет ComputeLimit по веткам эталона.
    #[test]
    fn compute_limit() {
        let base = ComputeLimitParams {
            start: 0x1000,
            end: 0x2000,
            min_size: 64,
            supports_allocation_observer: true,
            inline_allocation_enabled: true,
            observer_active: false,
            next_bytes: 0,
            stress_marking: false,
        };
        // Без наблюдателей используется весь LAB.
        assert_eq!(compute_limit_of(&ComputeLimitParams { supports_allocation_observer: false, ..base }), 0x2000);
        // Inline-аллокация выключена: точный размер.
        assert_eq!(compute_limit_of(&ComputeLimitParams { inline_allocation_enabled: false, ..base }), 0x1040);
        // Активный наблюдатель: шаг вниз к кратному и не меньше минимума.
        assert_eq!(compute_limit_of(&ComputeLimitParams { observer_active: true, next_bytes: 100, ..base }), 0x1060);
        assert_eq!(compute_limit_of(&ComputeLimitParams { observer_active: true, next_bytes: 40, ..base }), 0x1040);
        // Stress marking ограничивает шаг 64.
        assert_eq!(compute_limit_of(&ComputeLimitParams { stress_marking: true, ..base }), 0x1040);
    }

    /// Проверяет панику минимума больше конца области (DCHECK_GE).
    #[test]
    #[should_panic]
    fn compute_limit_too_small_area_panics() {
        let params = ComputeLimitParams {
            start: 0x1000,
            end: 0x1010,
            min_size: 64,
            supports_allocation_observer: true,
            inline_allocation_enabled: true,
            observer_active: false,
            next_bytes: 0,
            stress_marking: false,
        };
        let _ = compute_limit_of(&params);
    }

    /// Проверяет решение вызова наблюдателей.
    #[test]
    fn observer_invocation() {
        assert!(should_invoke_allocation_observers_of(true, true, 100, 100));
        assert!(!should_invoke_allocation_observers_of(true, true, 99, 100));
        assert!(!should_invoke_allocation_observers_of(true, false, 100, 100));
        assert!(!should_invoke_allocation_observers_of(false, true, 100, 100));
    }

    /// Проверяет максимальный выровненный размер AllocateRawSlow.
    #[test]
    fn max_aligned_size() {
        assert_eq!(max_aligned_size_of(10, AllocationAlignment::TaggedAligned), 10);
        assert_eq!(max_aligned_size_of(10, AllocationAlignment::DoubleAligned), 18);
    }
}
