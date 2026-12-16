//! Комбинации фильтров KeyAccumulator из `FastKeyAccumulator::GetKeys`,
//! `MayHaveSymbols` (keys.cc) и выбора фильтра
//! `Runtime_ObjectGetOwnPropertyNamesTryFast` (runtime-object.cc) эталона R0.
//!
//! Вход: слово фильтра PropertyFilter раунда 210, предикаты карты
//! вызывающего слоя и длины enum cache.
//! Выход: путь сбора ключей, признак возможных символов и выбранный
//! фильтр быстрого runtime-пути.
//! Зависимости: константы [`super::property_filter`].
//! Побочные эффекты: нет.
//! Безопасности: unsafe нет.


use super::property_filter::{ENUMERABLE_STRINGS, SKIP_STRINGS, SKIP_SYMBOLS};

/// Путь сбора ключей FastKeyAccumulator::GetKeys эталона.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum KeysFilterPath {
    /// Перечислимые строки: попытка быстрого пути.
    TryFast,
    /// Пропуск строк без символов: канонический пустой массив.
    EmptyFixedArray,
    /// Медленный путь или кэш prototype info.
    SlowOrPrototypeCache {
        /// Использовать кэш prototype info вместо медленного пути.
        prototype_info_cache: bool,
    },
}

/// Выбор пути GetKeys: только ENUMERABLE_STRINGS пробует быстрый путь;
/// SKIP_STRINGS без символов сразу даёт пустой массив; иначе медленный
/// путь или кэш prototype info по флагу вызывающего.
///
/// Вход: `filter`; `may_have_symbols`; `try_prototype_info_cache`.
/// Выход: путь. Зависимости: нет. Побочные эффекты: нет.
pub const fn keys_filter_path_of(filter: u32, may_have_symbols: bool, try_prototype_info_cache: bool) -> KeysFilterPath {
    if filter == ENUMERABLE_STRINGS {
        return KeysFilterPath::TryFast;
    }
    if filter == SKIP_STRINGS && !may_have_symbols {
        return KeysFilterPath::EmptyFixedArray;
    }
    KeysFilterPath::SlowOrPrototypeCache { prototype_info_cache: try_prototype_info_cache }
}

/// MayHaveSymbols эталона: вне own-only/custom/dictionary и при валидной
/// enum length символы возможны только при расхождении длины с числом
/// собственных дескрипторов; ноль дескрипторов исключает их.
///
/// Вход: `has_empty_prototype`; `own_only_mode`; `is_custom_elements_receiver_map`;
/// `is_dictionary_map`; `number_of_own_descriptors`; `enum_length`; `sentinel`.
/// Выход: признак возможных символов.
/// Зависимости: нет. Побочные эффекты: нет.
pub const fn may_have_symbols_of(
    has_empty_prototype: bool,
    own_only_mode: bool,
    is_custom_elements_receiver_map: bool,
    is_dictionary_map: bool,
    number_of_own_descriptors: i32,
    enum_length: i32,
    sentinel: i32,
) -> bool {
    let own_only = has_empty_prototype || own_only_mode;
    if !own_only || is_custom_elements_receiver_map {
        return true;
    }
    if is_dictionary_map {
        return true;
    }
    let num = number_of_own_descriptors;
    if num == 0 {
        return false;
    }
    if enum_length != sentinel {
        return enum_length != num;
    }
    true
}

/// Выбор фильтра Runtime_ObjectGetOwnPropertyNamesTryFast эталона:
/// все собственные свойства перечислимы — ENUMERABLE_STRINGS,
/// иначе SKIP_SYMBOLS.
///
/// Вход: `number_of_own_descriptors`; `number_of_enumerable_properties`.
/// Выход: слово фильтра. Зависимости: нет. Побочные эффекты: нет.
pub const fn try_fast_filter_of(number_of_own_descriptors: i32, number_of_enumerable_properties: i32) -> u32 {
    if number_of_own_descriptors != 0 && number_of_enumerable_properties == number_of_own_descriptors {
        ENUMERABLE_STRINGS
    } else {
        SKIP_SYMBOLS
    }
}

#[cfg(test)]
mod tests {
    use super::super::keys_filter::*;
    use super::super::property_details::K_INVALID_ENUM_CACHE_SENTINEL;
    use super::super::property_filter::{ENUMERABLE_STRINGS, SKIP_STRINGS, SKIP_SYMBOLS};

    /// Проверяет MayHaveSymbols по веткам эталона.
    #[test]
    fn may_have_symbols_branches() {
        let sentinel = K_INVALID_ENUM_CACHE_SENTINEL;
        // Не own-only: возможно всё.
        assert!(may_have_symbols_of(false, false, false, false, 3, 3, sentinel));
        // Custom elements: возможно.
        assert!(may_have_symbols_of(true, false, true, false, 3, 3, sentinel));
        // Dictionary карта: возможно.
        assert!(may_have_symbols_of(true, false, false, true, 3, 3, sentinel));
        // Ноль дескрипторов: нет.
        assert!(!may_have_symbols_of(true, false, false, false, 0, 0, sentinel));
        // Валидная enum length: символы только при расхождении с числом.
        assert!(!may_have_symbols_of(true, false, false, false, 3, 3, sentinel));
        assert!(may_have_symbols_of(true, false, false, false, 3, 2, sentinel));
        // Сентинел: возможно.
        assert!(may_have_symbols_of(true, false, false, false, 3, sentinel, sentinel));
    }

    /// Проверяет выбор пути GetKeys по фильтру.
    #[test]
    fn filter_path_selection() {
        assert_eq!(keys_filter_path_of(ENUMERABLE_STRINGS, true, false), KeysFilterPath::TryFast);
        assert_eq!(
            keys_filter_path_of(SKIP_STRINGS, false, false),
            KeysFilterPath::EmptyFixedArray
        );
        assert_eq!(
            keys_filter_path_of(SKIP_STRINGS, true, false),
            KeysFilterPath::SlowOrPrototypeCache { prototype_info_cache: false }
        );
        assert_eq!(
            keys_filter_path_of(SKIP_SYMBOLS, false, true),
            KeysFilterPath::SlowOrPrototypeCache { prototype_info_cache: true }
        );
        assert_eq!(
            keys_filter_path_of(0, false, false),
            KeysFilterPath::SlowOrPrototypeCache { prototype_info_cache: false }
        );
    }

    /// Проверяет выбор фильтра Runtime_ObjectGetOwnPropertyNamesTryFast.
    #[test]
    fn try_fast_filter_selection() {
        assert_eq!(try_fast_filter_of(3, 3), ENUMERABLE_STRINGS);
        assert_eq!(try_fast_filter_of(3, 2), SKIP_SYMBOLS);
        assert_eq!(try_fast_filter_of(0, 0), SKIP_SYMBOLS);
        assert_eq!(try_fast_filter_of(1, 1), ENUMERABLE_STRINGS);
    }
}
