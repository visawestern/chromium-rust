//! `JSObject::UnregisterPrototypeUser` и
//! `InvalidateOnePrototypeValidityCellInternal` (js-objects.cc) эталона R0
//! поверх PrototypeUsers раундов 225-226 и validity cell раунда 221.
//!
//! Вход: предикаты PrototypeInfo/отслеживаемости WeakArrayList пользователей
//! и состояния ячейки валидности вызывающего слоя.
//! Выход: исход отмены регистрации и решения инвалидации/очистки кэшей.
//! Зависимости: нет.
//! Побочные эффекты: нет.
//! Безопасности: unsafe нет.


use super::prototype_users::K_UNREGISTERED;

/// Исход UnregisterPrototypeUser эталона.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum UnregisterOutcome {
    /// Нет PrototypeInfo: никогда не регистрировался (false).
    NotRegistered,
    /// Прототип не отслеживается: вернуть, есть ли WeakArrayList пользователей.
    UsersExpectRegistration {
        /// Пользователи представлены WeakArrayList.
        has_users: bool,
    },
    /// registry_slot равен UNREGISTERED (false).
    UnregisteredSlot,
    /// Слот помечается пустым (MarkSlotEmpty) с DCHECK равенства записи.
    MarkedEmpty {
        /// Освобождаемый слот.
        slot: i32,
    },
}

/// UnregisterPrototypeUser порядком оригинала: без PrototypeInfo false;
/// неотслеживаемый прототип возвращает наличие пользователей; слот
/// UNREGISTERED false; иначе пометка слота пустым (DCHECK неотрицательного
/// слота и равенства записи MakeWeak(user) как assert контракта).
pub const fn unregister_outcome_of(
    has_prototype_info: bool,
    prototype_can_be_tracked: bool,
    registry_slot: i32,
    prototype_users_is_weak_array: bool,
) -> UnregisterOutcome {
    if !has_prototype_info {
        return UnregisterOutcome::NotRegistered;
    }
    if !prototype_can_be_tracked {
        return UnregisterOutcome::UsersExpectRegistration {
            has_users: prototype_users_is_weak_array,
        };
    }
    if registry_slot == K_UNREGISTERED {
        return UnregisterOutcome::UnregisteredSlot;
    }
    assert!(registry_slot >= 0, "UnregisterPrototypeUser: слот неотрицателен");
    UnregisterOutcome::MarkedEmpty {
        slot: registry_slot,
    }
}

/// Инвалидация ячейки валидности: ячейка-сентинел не трогается, уже
/// инвалидированная не переписывается.
pub const fn validity_cell_invalidation_of(maybe_cell_is_sentinel: bool, cell_value_is_invalid: bool) -> bool {
    !maybe_cell_is_sentinel && !cell_value_is_invalid
}

/// Очистка кэшей PrototypeInfo: цепной enum cache в ноль и все cached
/// handler-ы; None без PrototypeInfo.
pub const fn prototype_info_cache_clearing_of(has_prototype_info: bool, cached_handler_count: i32) -> Option<i32> {
    if has_prototype_info {
        Some(cached_handler_count)
    } else {
        None
    }
}

#[cfg(test)]
mod tests {
    use super::super::unregister_prototype::*;

    /// Проверяет исход UnregisterPrototypeUser по веткам эталона.
    #[test]
    fn unregister_outcomes() {
        // Нет PrototypeInfo — никогда не регистрировался.
        assert_eq!(unregister_outcome_of(false, true, 3, true), UnregisterOutcome::NotRegistered);
        // Прототип не отслеживается: true только при WeakArrayList пользователей.
        assert_eq!(
            unregister_outcome_of(true, false, 3, true),
            UnregisterOutcome::UsersExpectRegistration { has_users: true }
        );
        assert_eq!(
            unregister_outcome_of(true, false, 3, false),
            UnregisterOutcome::UsersExpectRegistration { has_users: false }
        );
        // Слот UNREGISTERED: выход false.
        assert_eq!(unregister_outcome_of(true, true, -1, true), UnregisterOutcome::UnregisteredSlot);
        // Нормальный слот: пометка пустой.
        assert_eq!(unregister_outcome_of(true, true, 3, true), UnregisterOutcome::MarkedEmpty { slot: 3 });
    }

    /// Проверяет панику отрицательного слота после UNREGISTERED-проверки (DCHECK_GE оригинала).
    #[test]
    #[should_panic]
    fn negative_slot_panics() {
        let _ = unregister_outcome_of(true, true, -2, true);
    }

    /// Проверяет решение инвалидации ячейки валидности.
    #[test]
    fn validity_cell_invalidation() {
        assert!(!validity_cell_invalidation_of(true, false));
        assert!(validity_cell_invalidation_of(false, false));
        assert!(!validity_cell_invalidation_of(false, true));
    }

    /// Проверяет очистку кэшей PrototypeInfo.
    #[test]
    fn prototype_info_cache_clearing() {
        assert_eq!(prototype_info_cache_clearing_of(false, 3), None);
        assert_eq!(prototype_info_cache_clearing_of(true, 3), Some(3));
        assert_eq!(prototype_info_cache_clearing_of(true, 0), Some(0));
    }
}
