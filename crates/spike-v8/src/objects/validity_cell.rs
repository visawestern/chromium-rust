//! Держатель и решение validity cell прототипа из
//! `Map::TryGetValidityCellHolderMap`, `GetOrCreatePrototypeChainValidityCell`
//! (map-inl.h, map.cc), предикат `IsAnyObjectThatCanBeTrackedAsPrototype`
//! (object-predicates-inl.h) и запись цепного enum cache в PrototypeInfo
//! из `KeyAccumulator::GetKeys` (keys.cc) эталона R0.
//!
//! Вход: предикаты карты/прототипа вызывающего слоя, признаки существующей
//! ячейки и готовности кэша.
//! Выход: маршрут держателя, решение по ячейке и гейт записи кэша.
//! Зависимости: PrototypeInfo слоты существующего порта.
//! Побочные эффекты: нет.
//! Безопасности: unsafe нет.


/// kNoValidityCellSentinel эталона (Smi::zero, на x64 слово 0).
pub const K_NO_VALIDITY_CELL_SENTINEL: usize = 0;

/// Держатель validity cell TryGetValidityCellHolderMap эталона.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ValidityCellHolder {
    /// Prototype-карта использует свою ячейку.
    PrototypeMapItself,
    /// Карта прототипа корня цепочки.
    PrototypeMap,
    /// Прототип нельзя отслеживать: сентинел.
    NoHolder,
}

/// Держатель: prototype-карта сама; иначе карта прототипа при
/// отслеживаемости, иначе сентинел.
pub const fn validity_cell_holder_of(is_prototype_map: bool, prototype_can_be_tracked: bool) -> ValidityCellHolder {
    if is_prototype_map {
        ValidityCellHolder::PrototypeMapItself
    } else if prototype_can_be_tracked {
        ValidityCellHolder::PrototypeMap
    } else {
        ValidityCellHolder::NoHolder
    }
}

/// IsAnyObjectThatCanBeTrackedAsPrototype эталона: JSObject или
/// WasmObject и не в writable shared space.
pub const fn can_be_tracked_as_prototype_of(
    is_js_object: bool,
    is_wasm_object: bool,
    _is_heap_object: bool,
    in_writable_shared_space: bool,
) -> bool {
    (is_js_object || is_wasm_object) && !in_writable_shared_space
}

/// Решение GetOrCreatePrototypeChainValidityCell по существующей ячейке.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ValidityCellDecision {
    /// Держателя нет: вернуть сентинел.
    Sentinel,
    /// Существующая ячейка валидна: переиспользовать.
    ReuseExisting,
    /// Создать новую ячейку фабрикой вызывающего.
    CreateNew,
}

/// Решение по ячейке: без держателя сентинел; ячейка не сентинел и её
/// значение не инвалидировано цепочкой прототипов — переиспользование;
/// иначе новая ячейка.
pub const fn validity_cell_decision_of(
    holder: ValidityCellHolder,
    maybe_cell_is_sentinel: bool,
    cell_value_is_prototype_chain_invalid: bool,
) -> ValidityCellDecision {
    if matches!(holder, ValidityCellHolder::NoHolder) {
        return ValidityCellDecision::Sentinel;
    }
    if !maybe_cell_is_sentinel && !cell_value_is_prototype_chain_invalid {
        return ValidityCellDecision::ReuseExisting;
    }
    ValidityCellDecision::CreateNew
}

/// Запись цепного enum cache в PrototypeInfo (финал KeyAccumulator::GetKeys):
/// только при флаге попытки и непустой first prototype map; ячейка
/// валидности прототипа обязана быть валидной (DCHECK оригинала как assert).
pub fn prototype_chain_enum_cache_write_of(try_prototype_info_cache: bool, first_prototype_map_is_null: bool, validity_cell_valid: bool) -> bool {
    if !try_prototype_info_cache || first_prototype_map_is_null {
        return false;
    }
    assert!(validity_cell_valid, "GetKeys: ячейка валидности прототипа обязана быть валидной");
    true
}

#[cfg(test)]
mod tests {
    use super::super::validity_cell::*;

    /// Проверяет выбор держателя validity cell.
    #[test]
    fn holder_routing() {
        assert_eq!(validity_cell_holder_of(true, false), ValidityCellHolder::PrototypeMapItself);
        assert_eq!(validity_cell_holder_of(true, true), ValidityCellHolder::PrototypeMapItself);
        assert_eq!(validity_cell_holder_of(false, true), ValidityCellHolder::PrototypeMap);
        assert_eq!(validity_cell_holder_of(false, false), ValidityCellHolder::NoHolder);
    }

    /// Проверяет предикат отслеживаемого прототипа.
    #[test]
    fn trackable_prototype() {
        assert!(can_be_tracked_as_prototype_of(true, true, false, false));
        assert!(can_be_tracked_as_prototype_of(true, false, true, false));
        assert!(!can_be_tracked_as_prototype_of(false, false, true, false));
        assert!(!can_be_tracked_as_prototype_of(true, true, false, true));
        assert!(!can_be_tracked_as_prototype_of(false, false, false, false));
    }

    /// Проверяет решение переиспользования/создания ячейки.
    #[test]
    fn cell_decisions() {
        assert_eq!(
            validity_cell_decision_of(ValidityCellHolder::NoHolder, false, false),
            ValidityCellDecision::Sentinel
        );
        assert_eq!(
            validity_cell_decision_of(ValidityCellHolder::PrototypeMap, true, false),
            ValidityCellDecision::CreateNew
        );
        assert_eq!(
            validity_cell_decision_of(ValidityCellHolder::PrototypeMap, false, true),
            ValidityCellDecision::CreateNew
        );
        assert_eq!(
            validity_cell_decision_of(ValidityCellHolder::PrototypeMap, false, false),
            ValidityCellDecision::ReuseExisting
        );
    }

    /// Проверяет гейт записи цепного enum cache с DCHECK валидности.
    #[test]
    fn enum_cache_write_gate() {
        assert!(prototype_chain_enum_cache_write_of(true, false, true));
        assert!(!prototype_chain_enum_cache_write_of(false, false, true));
        assert!(!prototype_chain_enum_cache_write_of(true, true, true));
    }

    /// Проверяет панику записи при невалидной ячейке (DCHECK оригинала).
    #[test]
    #[should_panic]
    fn enum_cache_write_invalid_cell_panics() {
        let _ = prototype_chain_enum_cache_write_of(true, false, false);
    }

    /// Проверяет значение сентинела отсутствия ячейки.
    #[test]
    fn sentinel_is_smi_zero() {
        assert_eq!(K_NO_VALIDITY_CELL_SENTINEL, 0);
    }
}
