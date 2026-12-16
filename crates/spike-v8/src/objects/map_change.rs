//! `JSObject::NotifyMapChange` и `UpdatePrototypeUserRegistration`
//! (js-objects.cc) эталона R0 поверх раундов 227-228.
//!
//! Вход: prototype-признаки старой/новой карты, исход отмены регистрации
//! (раунд 227) и наличие PrototypeInfo у новой карты после переноса.
//! Выход: план переноса PrototypeInfo, сброса слота и повторной регистрации.
//! Зависимости: [`super::unregister_prototype`].
//! Побочные эффекты: нет.
//! Безопасности: unsafe нет.


use super::unregister_prototype::UnregisterOutcome;

/// План NotifyMapChange: ранний выход или обновление регистрации.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum MapChangePlan {
    /// Старая карта не prototype-карта: ничего.
    Noop,
    /// Инвалидация цепей уже выполнена; перенос PrototypeInfo old→new
    /// (старый слот в ноль) с опциональными сбросом слота и регистрацией.
    Update {
        /// Перенести PrototypeInfo.
        move_prototype_info: bool,
        /// Сбросить registry_slot перенесённого PrototypeInfo в UNREGISTERED.
        reset_registry_slot: bool,
        /// Выполнить LazyRegisterPrototypeUser новой карты.
        lazy_register: bool,
    },
}

/// Возврат UnregisterPrototypeUser как bool: true для пометки слота и для
/// неотслеживаемого прототипа с существующим WeakArrayList пользователей.
pub const fn was_registered_of(outcome: UnregisterOutcome) -> bool {
    matches!(
        outcome,
        UnregisterOutcome::UsersExpectRegistration { has_users: true } | UnregisterOutcome::MarkedEmpty { .. }
    )
}

/// NotifyMapChange/UpdatePrototypeUserRegistration решения: не-prototype
/// старая карта ничего не делает; иначе PrototypeInfo переносится, при
/// «был зарегистрирован» слот сбрасывается при наличии PrototypeInfo
/// у новой карты и выполняется ленивая регистрация. DCHECK prototype-
/// признака обеих карт как assert.
pub fn map_change_plan_of(
    old_is_prototype_map: bool,
    new_is_prototype_map: bool,
    was_registered: bool,
    new_map_has_prototype_info: bool,
) -> MapChangePlan {
    if !old_is_prototype_map {
        return MapChangePlan::Noop;
    }
    assert!(new_is_prototype_map, "UpdatePrototypeUserRegistration: новая карта обязана быть prototype-картой");
    if was_registered {
        MapChangePlan::Update {
            move_prototype_info: true,
            reset_registry_slot: new_map_has_prototype_info,
            lazy_register: true,
        }
    } else {
        MapChangePlan::Update {
            move_prototype_info: true,
            reset_registry_slot: false,
            lazy_register: false,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::super::map_change::*;
    use super::super::unregister_prototype::UnregisterOutcome;

    /// Проверяет трактовку исхода отмены как «был зарегистрирован».
    #[test]
    fn was_registered_matrix() {
        assert!(!was_registered_of(UnregisterOutcome::NotRegistered));
        assert!(was_registered_of(UnregisterOutcome::UsersExpectRegistration { has_users: true }));
        assert!(!was_registered_of(UnregisterOutcome::UsersExpectRegistration { has_users: false }));
        assert!(!was_registered_of(UnregisterOutcome::UnregisteredSlot));
        assert!(was_registered_of(UnregisterOutcome::MarkedEmpty { slot: 3 }));
    }

    /// Проверяет ранний выход при не-prototype старой карте.
    #[test]
    fn non_prototype_old_map_noop() {
        assert_eq!(map_change_plan_of(false, false, true, true), MapChangePlan::Noop);
    }

    /// Проверяет план переноса PrototypeInfo и повторной регистрации.
    #[test]
    fn update_plan_variants() {
        assert_eq!(
            map_change_plan_of(true, true, true, true),
            MapChangePlan::Update { move_prototype_info: true, reset_registry_slot: true, lazy_register: true }
        );
        assert_eq!(
            map_change_plan_of(true, true, true, false),
            MapChangePlan::Update { move_prototype_info: true, reset_registry_slot: false, lazy_register: true }
        );
        assert_eq!(
            map_change_plan_of(true, true, false, true),
            MapChangePlan::Update { move_prototype_info: true, reset_registry_slot: false, lazy_register: false }
        );
    }

    /// Проверяет панику при не-prototype новой карте (DCHECK оригинала).
    #[test]
    #[should_panic]
    fn new_map_must_be_prototype() {
        let _ = map_change_plan_of(true, false, false, false);
    }
}
