//! `MayHaveElements`, `TryPrototypeInfoCache` и решения
//! `GetKeysWithPrototypeInfoCache` (keys.cc) эталона R0.
//!
//! Вход: предикаты получателя/карты/прототипа вызывающего слоя и
//! признаки готовности кэша PrototypeInfo (объект портирован раундом
//! ~157).
//! Выход: возможные элементы, готовность попытки кэша и источники
//! собственных/прототипных ключей, необходимость копии.
//! Зависимости: нет.
//! Побочные эффекты: нет.
//! Безопасности: unsafe нет.


/// MayHaveElements эталона: не-JSObject получатель может иметь элементы,
/// кроме Wasm; JSObject имеет при перечислимых элементах или indexed
/// interceptor-е.
pub const fn may_have_elements_of(
    is_js_object: bool,
    is_wasm_object: bool,
    has_enumerable_elements: bool,
    has_indexed_interceptor: bool,
) -> bool {
    if !is_js_object {
        return !is_wasm_object;
    }
    has_enumerable_elements || has_indexed_interceptor
}

/// Параметры ранних проверок TryPrototypeInfoCache.
pub struct PrototypeCacheParams {
    /// У получателя могут быть элементы.
    pub may_have_elements: bool,
    /// Только собственные имеют простые элементы.
    pub only_own_has_simple_elements: bool,
    /// Получатель — Wasm объект.
    pub is_wasm_object: bool,
    /// У объекта быстрые свойства.
    pub has_fast_properties: bool,
    /// У объекта named interceptor.
    pub has_named_interceptor: bool,
    /// Требуется access check.
    pub access_check_needed: bool,
    /// Доступ разрешён.
    pub may_access: bool,
    /// Прототип карты null.
    pub prototype_is_null: bool,
    /// Карта прототипа является prototype-картой.
    pub proto_map_is_prototype_map: bool,
    /// У карты прототипа есть PrototypeInfo.
    pub has_prototype_info: bool,
    /// Валидна ли ячейка валидности прототипа.
    pub validity_cell_valid: bool,
    /// Цепной enum cache является FixedArray.
    pub chain_enum_cache_is_fixed_array: bool,
}

/// Исход TryPrototypeInfoCache.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PrototypeInfoCacheGate {
    /// Не пытаться использовать кэш.
    Skip,
    /// Попытка; признак готового цепного кэша.
    Proceed {
        /// Кэш цепи прототипов готов к чтению.
        has_prototype_info_cache: bool,
    },
}

/// TryPrototypeInfoCache эталона порядком оригинала: ранние отказы по
/// элементам, Wasm, быстрым свойствам, interceptor-у, access check,
/// null-прототипу, prototype-карте и наличию PrototypeInfo; готовность
/// кэша по валидности ячейки и FixedArray цепного кэша.
pub const fn try_prototype_info_cache_gate_of(params: &PrototypeCacheParams) -> PrototypeInfoCacheGate {
    if params.may_have_elements && !params.only_own_has_simple_elements {
        return PrototypeInfoCacheGate::Skip;
    }
    if params.is_wasm_object {
        return PrototypeInfoCacheGate::Skip;
    }
    if !params.has_fast_properties {
        return PrototypeInfoCacheGate::Skip;
    }
    if params.has_named_interceptor {
        return PrototypeInfoCacheGate::Skip;
    }
    if params.access_check_needed && !params.may_access {
        return PrototypeInfoCacheGate::Skip;
    }
    if params.prototype_is_null {
        return PrototypeInfoCacheGate::Skip;
    }
    if !params.proto_map_is_prototype_map {
        return PrototypeInfoCacheGate::Skip;
    }
    if !params.has_prototype_info {
        return PrototypeInfoCacheGate::Skip;
    }
    PrototypeInfoCacheGate::Proceed {
        has_prototype_info_cache: params.validity_cell_valid && params.chain_enum_cache_is_fixed_array,
    }
}

/// Источник собственных ключей GetKeysWithPrototypeInfoCache.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum OwnKeysSource {
    /// GetOwnKeysWithElements<false> dictionary карты.
    WithElementsDictionary,
    /// GetOwnKeysWithElements<true>.
    WithElementsFast,
    /// GetOwnEnumPropertyKeys без элементов.
    OwnEnumPropertyKeys,
}

/// Источник собственных ключей: при возможных элементах dictionary/быстрый,
/// иначе перечислимые имена свойств.
pub const fn own_keys_source_of(may_have_elements: bool, is_dictionary_map: bool) -> OwnKeysSource {
    if may_have_elements {
        if is_dictionary_map {
            OwnKeysSource::WithElementsDictionary
        } else {
            OwnKeysSource::WithElementsFast
        }
    } else {
        OwnKeysSource::OwnEnumPropertyKeys
    }
}

/// Источник прототипных ключей.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PrototypeChainKeysSource {
    /// Цепной кэш PrototypeInfo.
    Cached,
    /// Сбор KeyAccumulator-ом по first_prototype.
    Collect,
}

/// Источник прототипных ключей по готовности кэша.
pub const fn prototype_chain_keys_source_of(has_prototype_info_cache: bool) -> PrototypeChainKeysSource {
    if has_prototype_info_cache {
        PrototypeChainKeysSource::Cached
    } else {
        PrototypeChainKeysSource::Collect
    }
}

/// Нужна ли копия результата: for-in с результатом, идентичным собственным
/// ключам, копирует массив, чтобы не утечь обрезанный enum cache без
/// получателя.
pub const fn needs_copy_to_avoid_leak_of(is_for_in: bool, own_keys_identical_result: bool) -> bool {
    is_for_in && own_keys_identical_result
}

#[cfg(test)]
mod tests {
    use super::super::prototype_info_cache::*;

    /// Проверяет MayHaveElements по веткам эталона.
    #[test]
    fn may_have_elements_branches() {
        assert!(may_have_elements_of(false, false, false, false));
        assert!(!may_have_elements_of(false, true, true, true));
        assert!(may_have_elements_of(true, false, true, false));
        assert!(may_have_elements_of(true, false, false, true));
        assert!(!may_have_elements_of(true, false, false, false));
    }

    /// Проверяет ранние отказы TryPrototypeInfoCache.
    #[test]
    fn prototype_cache_gate_skips() {
        let base = PrototypeCacheParams {
            may_have_elements: false,
            only_own_has_simple_elements: true,
            is_wasm_object: false,
            has_fast_properties: true,
            has_named_interceptor: false,
            access_check_needed: false,
            may_access: true,
            prototype_is_null: false,
            proto_map_is_prototype_map: true,
            has_prototype_info: true,
            validity_cell_valid: true,
            chain_enum_cache_is_fixed_array: true,
        };
        assert_eq!(try_prototype_info_cache_gate_of(&base), PrototypeInfoCacheGate::Proceed { has_prototype_info_cache: true });
        assert_eq!(
            try_prototype_info_cache_gate_of(&PrototypeCacheParams { may_have_elements: true, only_own_has_simple_elements: false, ..base }),
            PrototypeInfoCacheGate::Skip
        );
        assert_eq!(
            try_prototype_info_cache_gate_of(&PrototypeCacheParams { is_wasm_object: true, ..base }),
            PrototypeInfoCacheGate::Skip
        );
        assert_eq!(
            try_prototype_info_cache_gate_of(&PrototypeCacheParams { has_fast_properties: false, ..base }),
            PrototypeInfoCacheGate::Skip
        );
        assert_eq!(
            try_prototype_info_cache_gate_of(&PrototypeCacheParams { has_named_interceptor: true, ..base }),
            PrototypeInfoCacheGate::Skip
        );
        assert_eq!(
            try_prototype_info_cache_gate_of(&PrototypeCacheParams { access_check_needed: true, may_access: false, ..base }),
            PrototypeInfoCacheGate::Skip
        );
        assert_eq!(
            try_prototype_info_cache_gate_of(&PrototypeCacheParams { prototype_is_null: true, ..base }),
            PrototypeInfoCacheGate::Skip
        );
        assert_eq!(
            try_prototype_info_cache_gate_of(&PrototypeCacheParams { proto_map_is_prototype_map: false, ..base }),
            PrototypeInfoCacheGate::Skip
        );
        assert_eq!(
            try_prototype_info_cache_gate_of(&PrototypeCacheParams { has_prototype_info: false, ..base }),
            PrototypeInfoCacheGate::Skip
        );
        // Кэш не готов: кэш-валидность или тип не FixedArray.
        assert_eq!(
            try_prototype_info_cache_gate_of(&PrototypeCacheParams { validity_cell_valid: false, ..base }),
            PrototypeInfoCacheGate::Proceed { has_prototype_info_cache: false }
        );
        assert_eq!(
            try_prototype_info_cache_gate_of(&PrototypeCacheParams { chain_enum_cache_is_fixed_array: false, ..base }),
            PrototypeInfoCacheGate::Proceed { has_prototype_info_cache: false }
        );
    }

    /// Проверяет выбор источников собственных и прототипных ключей.
    #[test]
    fn key_sources() {
        assert_eq!(own_keys_source_of(true, true), OwnKeysSource::WithElementsDictionary);
        assert_eq!(own_keys_source_of(true, false), OwnKeysSource::WithElementsFast);
        assert_eq!(own_keys_source_of(false, true), OwnKeysSource::OwnEnumPropertyKeys);
        assert_eq!(prototype_chain_keys_source_of(true), PrototypeChainKeysSource::Cached);
        assert_eq!(prototype_chain_keys_source_of(false), PrototypeChainKeysSource::Collect);
    }

    /// Проверяет копию для избежания утечки enum cache без получателя.
    #[test]
    fn leak_avoidance_copy() {
        assert!(needs_copy_to_avoid_leak_of(true, true));
        assert!(!needs_copy_to_avoid_leak_of(true, false));
        assert!(!needs_copy_to_avoid_leak_of(false, true));
    }
}
