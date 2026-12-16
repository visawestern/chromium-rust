//! План `JSObject::OptimizeAsPrototype`, предикат
//! `PrototypeBenefitsFromNormalization` и `ReoptimizeIfPrototype`
//! (js-objects.cc) эталона R0 поверх решений раундов 222-223.
//!
//! Вход: предикаты объекта/карты вызывающего слоя и флаги конфигурации.
//! Выход: список действий в порядке оригинала и признак реоптимизации.
//! Зависимости: PropertyNormalizationMode раунда 194.
//! Побочные эффекты: нет.
//! Безопасности: unsafe нет.


use super::map_normalize::PropertyNormalizationMode;

/// Параметры плана OptimizeAsPrototype.
pub struct OptimizeParams {
    /// Объект — глобальный.
    pub is_js_global_object: bool,
    /// Карта объекта — prototype-карта.
    pub is_prototype_map: bool,
    /// Режим настройки прототипа.
    pub enable_setup_mode: bool,
    /// PrototypeBenefitsFromNormalization.
    pub benefits_from_normalization: bool,
    /// У объекта быстрые свойства.
    pub has_fast_properties: bool,
    /// Карта помечена should_be_fast_prototype_map.
    pub should_be_fast_prototype_map: bool,
    /// Трекинг constness словарных свойств скомпилирован.
    pub dict_const_tracking: bool,
    /// Конструктор карты — JSFunction.
    pub constructor_is_js_function: bool,
    /// Конструктор — API-функция.
    pub constructor_is_api_function: bool,
    /// У карты есть closure info.
    pub closure_info_present: bool,
    /// У карты есть PrototypeInfo.
    pub prototype_info_present: bool,
    /// Включена ленивая оптимизация функций.
    pub lazy_func_opt_enabled: bool,
}

/// Действие плана в порядке оригинала.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum OptimizeAction {
    /// Немедленный выход для глобального объекта.
    ReturnGlobalObject,
    /// NormalizeProperties(KEEP_INOBJECT, кэш).
    NormalizeKeepUseCache,
    /// Миграция медленных свойств в быстрые.
    MigrateSlowToFast,
    /// NormalizeProperties(KEEP_INOBJECT, без кэша) перед копией.
    NormalizeAndCopyNoCache,
    /// Map::Copy обычная.
    CopyMap,
    /// Установка prototype-бита новой карты.
    SetIsPrototypeMap,
    /// Замена конструктора на Object-функцию контекста.
    ReplaceConstructorWithObjectFunction,
    /// JSObject::MigrateToMap.
    MigrateToMap,
    /// Пометка словарных записей const.
    MakeDictionaryEntriesConst,
    /// Запись closure info в PrototypeInfo.
    WriteClosureInfo,
}

/// PrototypeBenefitsFromNormalization эталона: только при быстрых свойствах,
/// не глобальном proxy, не в bootstrapper; при трекинге constness всегда,
/// иначе пока карта не быстрая prototype-карта.
pub const fn prototype_benefits_from_normalization_of(
    has_fast_properties: bool,
    is_js_global_proxy: bool,
    bootstrapper_active: bool,
    dict_const_tracking: bool,
    is_prototype_map: bool,
    should_be_fast_prototype_map: bool,
) -> bool {
    if !has_fast_properties {
        return false;
    }
    if is_js_global_proxy {
        return false;
    }
    if bootstrapper_active {
        return false;
    }
    if dict_const_tracking {
        return true;
    }
    !is_prototype_map || !should_be_fast_prototype_map
}

/// План OptimizeAsPrototype: глобальный выход; prototype-карта нормализуется
/// при setup-выгоде и мигрирует при отключённом трекинге; иначе копия или
/// нормализация, prototype-бит, замена конструктора, миграция и пометка
/// const; финальная запись closure info.
pub fn optimize_as_prototype_actions_of(params: &OptimizeParams) -> Vec<OptimizeAction> {
    let mut actions = Vec::new();
    if params.is_js_global_object {
        actions.push(OptimizeAction::ReturnGlobalObject);
        return actions;
    }
    if params.is_prototype_map {
        if params.enable_setup_mode && params.benefits_from_normalization {
            actions.push(OptimizeAction::NormalizeKeepUseCache);
        }
        if !params.dict_const_tracking && params.should_be_fast_prototype_map && !params.has_fast_properties {
            actions.push(OptimizeAction::MigrateSlowToFast);
        }
    } else {
        if params.enable_setup_mode && params.benefits_from_normalization {
            actions.push(OptimizeAction::NormalizeAndCopyNoCache);
        } else {
            actions.push(OptimizeAction::CopyMap);
        }
        actions.push(OptimizeAction::SetIsPrototypeMap);
        if params.constructor_is_js_function && !params.constructor_is_api_function {
            actions.push(OptimizeAction::ReplaceConstructorWithObjectFunction);
        }
        actions.push(OptimizeAction::MigrateToMap);
        if params.dict_const_tracking && !params.has_fast_properties {
            actions.push(OptimizeAction::MakeDictionaryEntriesConst);
        }
    }
    if params.lazy_func_opt_enabled && params.closure_info_present && params.prototype_info_present {
        actions.push(OptimizeAction::WriteClosureInfo);
    }
    actions
}

/// ReoptimizeIfPrototype эталона: реоптимизация нужна только prototype-карте
/// с should_be_fast_prototype_map.
pub const fn reoptimize_needed_of(is_prototype_map: bool, should_be_fast_prototype_map: bool) -> bool {
    is_prototype_map && should_be_fast_prototype_map
}

/// Режим нормализации prototype-объекта в плане (KEEP в обеих ветках).
pub const fn optimize_normalization_mode() -> PropertyNormalizationMode {
    PropertyNormalizationMode::KeepInobjectProperties
}

#[cfg(test)]
mod tests {
    use super::super::optimize_prototype::*;

    /// Параметры по умолчанию: быстрые свойства, prototype-карта, без setup.
    fn base() -> OptimizeParams {
        OptimizeParams {
            is_js_global_object: false,
            is_prototype_map: true,
            enable_setup_mode: false,
            benefits_from_normalization: false,
            has_fast_properties: true,
            should_be_fast_prototype_map: false,
            dict_const_tracking: true,
            constructor_is_js_function: true,
            constructor_is_api_function: false,
            closure_info_present: false,
            prototype_info_present: false,
            lazy_func_opt_enabled: true,
        }
    }

    /// Проверяет выгоду нормализации по веткам эталона.
    #[test]
    fn benefits_from_normalization() {
        assert!(!prototype_benefits_from_normalization_of(false, false, false, true, true, true));
        assert!(!prototype_benefits_from_normalization_of(true, true, false, true, true, true));
        assert!(!prototype_benefits_from_normalization_of(true, false, true, true, true, true));
        assert!(prototype_benefits_from_normalization_of(true, false, false, true, true, true));
        assert!(!prototype_benefits_from_normalization_of(true, false, false, false, true, true));
        assert!(prototype_benefits_from_normalization_of(true, false, false, false, false, true));
        assert!(prototype_benefits_from_normalization_of(true, false, false, false, false, false));
    }

    /// Проверяет ранний выход глобального объекта.
    #[test]
    fn global_object_returns() {
        let actions = optimize_as_prototype_actions_of(&OptimizeParams { is_js_global_object: true, ..base() });
        assert_eq!(actions, vec![OptimizeAction::ReturnGlobalObject]);
    }

    /// Проверяет нормализацию prototype-карты с кэшем и миграцией.
    #[test]
    fn prototype_map_actions() {
        let actions = optimize_as_prototype_actions_of(&OptimizeParams {
            enable_setup_mode: true,
            benefits_from_normalization: true,
            ..base()
        });
        assert_eq!(actions, vec![OptimizeAction::NormalizeKeepUseCache]);
        let actions = optimize_as_prototype_actions_of(&OptimizeParams {
            has_fast_properties: false,
            should_be_fast_prototype_map: true,
            dict_const_tracking: false,
            ..base()
        });
        assert_eq!(actions, vec![OptimizeAction::MigrateSlowToFast]);
    }

    /// Проверяет копию карты: нормализацию без кэша или Map::Copy.
    #[test]
    fn non_prototype_map_actions() {
        let actions = optimize_as_prototype_actions_of(&OptimizeParams {
            is_prototype_map: false,
            enable_setup_mode: true,
            benefits_from_normalization: true,
            ..base()
        });
        assert_eq!(
            actions,
            vec![
                OptimizeAction::NormalizeAndCopyNoCache,
                OptimizeAction::SetIsPrototypeMap,
                OptimizeAction::ReplaceConstructorWithObjectFunction,
                OptimizeAction::MigrateToMap,
            ]
        );
        let actions = optimize_as_prototype_actions_of(&OptimizeParams {
            is_prototype_map: false,
            has_fast_properties: false,
            ..base()
        });
        assert_eq!(
            actions,
            vec![
                OptimizeAction::CopyMap,
                OptimizeAction::SetIsPrototypeMap,
                OptimizeAction::ReplaceConstructorWithObjectFunction,
                OptimizeAction::MigrateToMap,
                OptimizeAction::MakeDictionaryEntriesConst,
            ]
        );
        // API-функция-конструктор не заменяется.
        let actions = optimize_as_prototype_actions_of(&OptimizeParams {
            is_prototype_map: false,
            constructor_is_api_function: true,
            ..base()
        });
        assert_eq!(actions, vec![OptimizeAction::CopyMap, OptimizeAction::SetIsPrototypeMap, OptimizeAction::MigrateToMap]);
    }

    /// Проверяет финальную запись closure info при наличии PrototypeInfo.
    #[test]
    fn closure_info_write() {
        let actions = optimize_as_prototype_actions_of(&OptimizeParams {
            closure_info_present: true,
            prototype_info_present: true,
            ..base()
        });
        assert_eq!(actions.last(), Some(&OptimizeAction::WriteClosureInfo));
        let actions = optimize_as_prototype_actions_of(&OptimizeParams {
            closure_info_present: true,
            prototype_info_present: false,
            ..base()
        });
        assert!(!actions.contains(&OptimizeAction::WriteClosureInfo));
        let actions = optimize_as_prototype_actions_of(&OptimizeParams {
            closure_info_present: true,
            prototype_info_present: true,
            lazy_func_opt_enabled: false,
            ..base()
        });
        assert!(!actions.contains(&OptimizeAction::WriteClosureInfo));
    }

    /// Проверяет решение ReoptimizeIfPrototype.
    #[test]
    fn reoptimize_decision() {
        assert!(!reoptimize_needed_of(false, true));
        assert!(!reoptimize_needed_of(true, false));
        assert!(reoptimize_needed_of(true, true));
    }
}
