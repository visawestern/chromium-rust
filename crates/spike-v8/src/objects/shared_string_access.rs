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
