//! `SharedStringAccessGuardIfNeeded::IsNeeded` (string-inl.h) эталона R0:
//! нужен ли guard доступа к символам разделяемой строки.
//!
//! Вход: состояние кучи вызывающего слоя (есть ли LocalHeap, главный ли
//! поток, readonly ли пространство строки).
//! Выход: план доступа.
//! Зависимости: нет.
//! Побочные эффекты: нет.
//! Сам guard (мьютекс) и DCHECK состояния GC остаются слою кучи.
//! Безопасности: unsafe нет.


/// Нужен ли SharedStringAccessGuardIfNeeded.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum AccessGuardPlan {
    /// Доступ без guard (NotNeeded).
    NotNeeded,
    /// Нужен guard мьютекса строки.
    Needed,
}

/// Удерживаемый guard доступа к строке (модель
/// SharedStringAccessGuardIfNeeded): план доступа без самого мьютекса.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct AccessGuard {
    plan: AccessGuardPlan,
}

impl AccessGuard {
    /// Guard для Isolate/LocalIsolate: план по состоянию кучи.
    ///
    /// Вход: `has_local_heap`; `is_main_thread`; `in_readonly_space`.
    /// Выход: guard-модель. Зависимости: [`access_guard_plan_of`].
    /// Побочные эффекты: нет.
    pub const fn for_heap(
        has_local_heap: bool,
        is_main_thread: bool,
        in_readonly_space: bool,
    ) -> Self {
        Self {
            plan: access_guard_plan_of(has_local_heap, is_main_thread, in_readonly_space),
        }
    }

    /// NotNeeded-форма.
    ///
    /// Вход: нет. Выход: guard без доступа к мьютексу.
    /// Зависимости: нет. Побочные эффекты: нет.
    pub const fn not_needed() -> Self {
        Self {
            plan: AccessGuardPlan::NotNeeded,
        }
    }

    /// План доступа.
    ///
    /// Вход: guard. Выход: [`AccessGuardPlan`]. Зависимости: нет.
    /// Побочные эффекты: нет.
    pub const fn plan(&self) -> AccessGuardPlan {
        self.plan
    }
}

/// IsNeeded эталона: без LocalHeap (GC worker) guard не нужен; главный
/// поток не берёт мьютекс; строка в readonly-пространстве не требует
/// guard; иначе нужен.
///
/// Вход: `has_local_heap`; `is_main_thread`; `in_readonly_space`.
/// Выход: [`AccessGuardPlan`].
/// Зависимости: нет. Побочные эффекты: нет.
pub const fn access_guard_plan_of(
    has_local_heap: bool,
    is_main_thread: bool,
    in_readonly_space: bool,
) -> AccessGuardPlan {
    if has_local_heap && is_main_thread {
        return AccessGuardPlan::NotNeeded;
    }
    if in_readonly_space {
        return AccessGuardPlan::NotNeeded;
    }
    if !has_local_heap {
        return AccessGuardPlan::NotNeeded;
    }
    AccessGuardPlan::Needed
}

#[cfg(test)]
mod tests {
    use super::super::shared_string_access::*;

    /// Проверяет guard-модель: план из состояния кучи и NotNeeded.
    #[test]
    fn access_guard() {
        assert_eq!(AccessGuard::not_needed().plan(), AccessGuardPlan::NotNeeded);
        assert_eq!(
            AccessGuard::for_heap(true, false, false).plan(),
            AccessGuardPlan::Needed
        );
        assert_eq!(
            AccessGuard::for_heap(true, true, false).plan(),
            AccessGuardPlan::NotNeeded
        );
        assert_eq!(
            AccessGuard::for_heap(false, false, false).plan(),
            AccessGuardPlan::NotNeeded
        );
    }

    /// Проверяет решение IsNeeded: главный поток и readonly-пространство
    /// не требуют guard, фоновый поток вне readonly требует, отсутствие
    /// LocalHeap (GC worker) не требует.
    #[test]
    fn access_guard_plan() {
        assert_eq!(
            access_guard_plan_of(true, true, false),
            AccessGuardPlan::NotNeeded
        );
        assert_eq!(
            access_guard_plan_of(true, false, false),
            AccessGuardPlan::Needed
        );
        assert_eq!(
            access_guard_plan_of(true, false, true),
            AccessGuardPlan::NotNeeded
        );
        assert_eq!(
            access_guard_plan_of(false, false, false),
            AccessGuardPlan::NotNeeded
        );
    }
}
