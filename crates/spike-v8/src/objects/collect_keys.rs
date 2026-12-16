//! Маршрутизация обхода прототипов из `KeyAccumulator::CollectKeys`
//! и `CollectOwnKeys` (keys.cc) эталона R0 поверх слоёв ключей
//! раундов 205-211.
//!
//! Вход: предикаты получателя/прототипа вызывающего слоя (proxy,
//! Wasm, access check, interceptor, приватный фильтр, модуль,
//! элементы) и флаги обхода.
//! Выход: маршрут собственных ключей, шаг итерации и конечные условия.
//! Зависимости: нет.
//! Побочные эффекты: нет.
//! Безопасности: unsafe нет.


/// Маршрут CollectOwnKeys эталона.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum CollectOwnKeysRoute {
    /// Include prototypes без доступа: остановить обход.
    Stop,
    /// Own-only без доступа: белый список access check interceptor.
    AccessCheckInterceptorKeys,
    /// Фильтр приватных имён: CollectPrivateNames.
    PrivateNames,
    /// Deferred module namespace не оценён: EvaluateModuleSync.
    EvaluateModule,
    /// Собрать элементы и имена свойств.
    ElementsAndNames,
    /// Собрать только имена свойств.
    NamesOnly,
}

/// Маршрут CollectOwnKeys: access check (include prototypes → Stop,
/// own-only → interceptor или Stop), приватный фильтр, оценка модуля,
/// элементы при may_have_elements, имена.
///
/// Вход: предикаты и флаги вызывающего. Выход: маршрут.
/// Зависимости: нет. Побочные эффекты: нет.
#[allow(clippy::too_many_arguments)]
pub const fn collect_own_keys_route_of(
    is_access_check_needed: bool,
    may_access: bool,
    include_prototypes: bool,
    has_named_interceptor: bool,
    filter_private_names_only: bool,
    is_js_deferred_module_namespace: bool,
    module_evaluated: bool,
    may_have_elements: bool,
) -> CollectOwnKeysRoute {
    if is_access_check_needed && !may_access {
        if include_prototypes {
            return CollectOwnKeysRoute::Stop;
        }
        if has_named_interceptor {
            return CollectOwnKeysRoute::AccessCheckInterceptorKeys;
        }
        return CollectOwnKeysRoute::Stop;
    }
    if filter_private_names_only {
        return CollectOwnKeysRoute::PrivateNames;
    }
    if is_js_deferred_module_namespace && !module_evaluated {
        return CollectOwnKeysRoute::EvaluateModule;
    }
    if may_have_elements {
        CollectOwnKeysRoute::ElementsAndNames
    } else {
        CollectOwnKeysRoute::NamesOnly
    }
}

/// Шаг итерации по цепочке прототипов.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PrototypeIterationStep {
    /// Proxy: ключи собирает вызывающий (CollectOwnJSProxyKeys).
    ProxyKeys,
    /// Продолжить обход.
    Continue,
    /// Остановить обход (result false).
    Stop,
}

/// Шаг итерации: proxy отдаётся вызывающему; Wasm объект продолжает
/// только в режиме include prototypes; обычный объект продолжает по
/// результату CollectOwnKeys.
///
/// Вход: `mode_include_prototypes`; `current_is_js_proxy`;
/// `current_is_wasm_object`; `collect_own_keys_result`.
/// Выход: шаг. Зависимости: нет. Побочные эффекты: нет.
pub const fn prototype_iteration_step_of(
    mode_include_prototypes: bool,
    current_is_js_proxy: bool,
    current_is_wasm_object: bool,
    collect_own_keys_result: bool,
) -> PrototypeIterationStep {
    if current_is_js_proxy {
        PrototypeIterationStep::ProxyKeys
    } else if current_is_wasm_object {
        if mode_include_prototypes {
            PrototypeIterationStep::Continue
        } else {
            PrototypeIterationStep::Stop
        }
    } else if collect_own_keys_result {
        PrototypeIterationStep::Continue
    } else {
        PrototypeIterationStep::Stop
    }
}

/// Конец обхода на null прототипе? Own-only ограничивается END_AT_NON_HIDDEN,
/// иначе END_AT_NULL.
pub const fn prototype_walk_end_is_null_of(own_only_mode: bool) -> bool {
    !own_only_mode
}

/// Пропуск shadow-check: после появления shadowing-ключей флаг сбрасывается.
pub const fn shadow_check_skipped_of(has_shadowing_keys: bool, current_skip_flag: bool) -> bool {
    if has_shadowing_keys {
        false
    } else {
        current_skip_flag
    }
}

/// Останов после текущего прототипа: задан last non-empty prototype и он равен текущему.
pub const fn stop_at_last_non_empty_prototype_of(last_non_empty_prototype_is_null: bool, equals_current: bool) -> bool {
    !last_non_empty_prototype_is_null && equals_current
}

#[cfg(test)]
mod tests {
    use super::super::collect_keys::*;

    /// Проверяет маршрут CollectOwnKeys по веткам эталона.
    #[test]
    fn collect_own_keys_routing() {
        // Без access check: приватные имена приоритетнее элементов.
        assert_eq!(
            collect_own_keys_route_of(false, true, false, false, true, false, false, true),
            CollectOwnKeysRoute::PrivateNames
        );
        assert_eq!(
            collect_own_keys_route_of(false, true, false, false, false, false, false, true),
            CollectOwnKeysRoute::ElementsAndNames
        );
        assert_eq!(
            collect_own_keys_route_of(false, true, false, false, false, false, false, false),
            CollectOwnKeysRoute::NamesOnly
        );
        // Access check включён и доступа нет: include prototypes останавливает.
        assert_eq!(
            collect_own_keys_route_of(true, false, true, true, false, false, false, true),
            CollectOwnKeysRoute::Stop
        );
        // Own-only с interceptor: белый список.
        assert_eq!(
            collect_own_keys_route_of(true, false, false, true, false, false, false, true),
            CollectOwnKeysRoute::AccessCheckInterceptorKeys
        );
        // Own-only без interceptor: остановка.
        assert_eq!(
            collect_own_keys_route_of(true, false, false, false, false, false, false, true),
            CollectOwnKeysRoute::Stop
        );
        // Доступ есть: deferred module namespace требует оценки до сбора.
        assert_eq!(
            collect_own_keys_route_of(false, true, false, false, false, true, false, true),
            CollectOwnKeysRoute::EvaluateModule
        );
        assert_eq!(
            collect_own_keys_route_of(false, true, false, false, false, true, true, true),
            CollectOwnKeysRoute::ElementsAndNames
        );
    }

    /// Проверяет шаг итерации по прототипам.
    #[test]
    fn prototype_iteration_steps() {
        assert_eq!(
            prototype_iteration_step_of(false, true, false, false),
            PrototypeIterationStep::ProxyKeys
        );
        assert_eq!(
            prototype_iteration_step_of(true, false, true, false),
            PrototypeIterationStep::Continue
        );
        assert_eq!(
            prototype_iteration_step_of(false, false, true, false),
            PrototypeIterationStep::Stop
        );
        assert_eq!(
            prototype_iteration_step_of(false, false, false, true),
            PrototypeIterationStep::Continue
        );
        assert_eq!(
            prototype_iteration_step_of(false, false, false, false),
            PrototypeIterationStep::Stop
        );
    }

    /// Проверяет конечные условия обхода и режим конца.
    #[test]
    fn walk_end_conditions() {
        assert!(!prototype_walk_end_is_null_of(true));
        assert!(prototype_walk_end_is_null_of(false));
        assert!(!shadow_check_skipped_of(true, true));
        assert!(shadow_check_skipped_of(false, true));
        assert!(!shadow_check_skipped_of(false, false));
        assert!(stop_at_last_non_empty_prototype_of(false, true));
        assert!(!stop_at_last_non_empty_prototype_of(false, false));
        assert!(!stop_at_last_non_empty_prototype_of(true, true));
    }
}
