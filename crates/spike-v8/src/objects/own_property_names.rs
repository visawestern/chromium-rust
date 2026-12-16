//! Сбор собственных имён свойств из `CollectOwnElementIndices`,
//! `CollectOwnPropertyNames` и `CollectOwnPropertyNamesInternal`
//! (keys.cc) эталона R0 поверх слоёв ключей раундов 205-212.
//!
//! Вход: фильтр, режим, диапазон дескрипторов и колбэки вызывающего
//! слоя (детали, ключ, символ, фильтр ключа, accumulator).
//! Выход: ранний выход элементов, необходимость shadowing, источник
//! ключей и первая пропущенная запись.
//! Зависимости: PropertyDetails и PropertyFilter порта.
//! Побочные эффекты: колбэки accumulator; None при исключении AddKey.
//! Безопасности: unsafe нет.


use super::property_details::PropertyDetails;
use super::property_filter::SKIP_STRINGS;

/// Ранний выход CollectOwnElementIndices: пропуск строк или индексов.
pub const fn collect_own_element_indices_early_of(filter: u32, skip_indices: bool) -> bool {
    filter & SKIP_STRINGS != 0 || skip_indices
}

/// Нужен ли shadowing dont-enum ключей при неполном enum кэше и не-null прототипе.
pub const fn enum_keys_need_shadowing_of(enum_keys_length: u32, nof_descriptors: u32, prototype_is_null: bool) -> bool {
    enum_keys_length != nof_descriptors && !prototype_is_null
}

/// Источник ключей CollectOwnPropertyNames.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PropertyNamesSource {
    /// Быстрые свойства: GetOwnEnumPropertyKeys.
    Fast,
    /// Глобальный объект: global dictionary.
    GlobalDictionary,
    /// Иначе: property dictionary.
    PropertyDictionary,
}

/// Маршрут источника ключей: быстрые свойства приоритетнее, затем
/// глобальный объект, затем словарь свойств (не-Swiss конфигурация R0).
pub const fn property_names_route_of(has_fast_properties: bool, is_js_global_object: bool) -> PropertyNamesSource {
    if has_fast_properties {
        PropertyNamesSource::Fast
    } else if is_js_global_object {
        PropertyNamesSource::GlobalDictionary
    } else {
        PropertyNamesSource::PropertyDictionary
    }
}

/// CollectOwnPropertyNamesInternal эталона: обход диапазона дескрипторов
/// с учётом атрибутов фильтра (shadowing в include prototypes),
/// пропуском символов по флагу, фильтром ключа и добавлением
/// в accumulator; возвращает первую пропущенную запись или None
/// при исключении AddKey.
///
/// Вход: `skip_symbols`; `filter`; `include_prototypes`; `start_index`;
/// `limit`; колбэки `details_at`/`key_at`/`is_symbol`/`filter_key`/
/// `add_shadowing_key`/`add_key`. Выход: Option первой пропущенной.
/// Зависимости: PropertyDetails. Побочные эффекты: колбэки accumulator.
#[allow(clippy::too_many_arguments)]
pub fn collect_own_property_names_internal_of<
    D: Fn(i32) -> PropertyDetails,
    K: Fn(i32) -> usize,
    S: Fn(usize) -> bool,
    F: Fn(usize, u32) -> bool,
    A: FnMut(usize),
    B: FnMut(usize) -> bool,
>(
    skip_symbols: bool,
    filter: u32,
    include_prototypes: bool,
    start_index: i32,
    limit: i32,
    details_at: &D,
    key_at: &K,
    is_symbol: &S,
    filter_key: &F,
    add_shadowing_key: &mut A,
    add_key: &mut B,
) -> Option<i32> {
    let mut first_skipped = -1;
    for i in start_index..limit {
        let mut is_shadowing_key = false;
        let details = details_at(i);
        if details.attributes() & filter != 0 {
            if include_prototypes {
                is_shadowing_key = true;
            } else {
                continue;
            }
        }
        let key = key_at(i);
        if skip_symbols == is_symbol(key) {
            if first_skipped == -1 {
                first_skipped = i;
            }
            continue;
        }
        if filter_key(key, filter) {
            continue;
        }
        if is_shadowing_key {
            add_shadowing_key(key);
        } else if !add_key(key) {
            return None;
        }
    }
    Some(first_skipped)
}

#[cfg(test)]
mod tests {
    use super::super::own_property_names::*;
    use super::super::property_details::{PropertyDetails, PropertyKind, PropertyConstness, DONT_ENUM, NONE};
    use super::super::property_filter::{ALL_PROPERTIES, SKIP_STRINGS};
    use std::cell::RefCell;

    /// Детали с атрибутами.
    fn details(attributes: u32) -> PropertyDetails {
        PropertyDetails::for_fast_without_index(PropertyKind::Data, attributes, super::super::property_details::PropertyLocation::Field, PropertyConstness::Mutable, super::super::representation::Representation::tagged())
    }

    /// Проверяет ранний выход сборщика элементов.
    #[test]
    fn element_indices_early() {
        assert!(collect_own_element_indices_early_of(SKIP_STRINGS, false));
        assert!(collect_own_element_indices_early_of(ALL_PROPERTIES, true));
        assert!(!collect_own_element_indices_early_of(ALL_PROPERTIES, false));
    }

    /// Проверяет необходимость shadowing dont-enum ключей.
    #[test]
    fn shadowing_need() {
        assert!(!enum_keys_need_shadowing_of(3, 3, true));
        assert!(!enum_keys_need_shadowing_of(3, 3, false));
        assert!(!enum_keys_need_shadowing_of(2, 3, true));
        assert!(enum_keys_need_shadowing_of(2, 3, false));
    }

    /// Проверяет маршрут источника ключей CollectOwnPropertyNames.
    #[test]
    fn property_names_route() {
        assert_eq!(property_names_route_of(true, true), PropertyNamesSource::Fast);
        assert_eq!(property_names_route_of(false, true), PropertyNamesSource::GlobalDictionary);
        assert_eq!(property_names_route_of(false, false), PropertyNamesSource::PropertyDictionary);
    }

    /// Проверяет цикл CollectOwnPropertyNamesInternal: пропуск символов,
    /// фильтр ключа, shadowing и первая пропущенная запись.
    #[test]
    fn internal_loop_semantics() {
        let keys = [0xA1usize, 0xA2, 0xA3, 0xA4];
        let is_symbol = |word: usize| word == 0xA2 || word == 0xA4;
        let attrs = [NONE, NONE, DONT_ENUM, NONE];
        let details_at = |i: i32| details(attrs[i as usize]);
        let key_at = |i: i32| keys[i as usize];
        let filter_key = |_word: usize, _filter: u32| false;
        let shadow: RefCell<Vec<usize>> = RefCell::new(Vec::new());
        let added: RefCell<Vec<usize>> = RefCell::new(Vec::new());
        let mut add_shadowing = |word: usize| shadow.borrow_mut().push(word);
        let mut add_key = |word: usize| {
            added.borrow_mut().push(word);
            true
        };
        let first = collect_own_property_names_internal_of(
            true,
            ALL_PROPERTIES,
            false,
            0,
            4,
            &details_at,
            &key_at,
            &is_symbol,
            &filter_key,
            &mut add_shadowing,
            &mut add_key,
        );
        assert_eq!(first, Some(1));
        assert_eq!(*added.borrow(), vec![0xA1, 0xA3]);
        assert!(shadow.borrow().is_empty());
        // Include prototypes: dont-enum уходит в shadowing, as usual.
        shadow.borrow_mut().clear();
        added.borrow_mut().clear();
        let first = collect_own_property_names_internal_of(
            true,
            2,
            true,
            0,
            4,
            &details_at,
            &key_at,
            &is_symbol,
            &filter_key,
            &mut add_shadowing,
            &mut add_key,
        );
        assert_eq!(first, Some(1));
        assert_eq!(*shadow.borrow(), vec![0xA3]);
        // Фильтр ключа пропускает слово.
        let filter_string = |word: usize, _filter: u32| word == 0xA1;
        added.borrow_mut().clear();
        let _ = collect_own_property_names_internal_of(
            true,
            ALL_PROPERTIES,
            false,
            0,
            4,
            &details_at,
            &key_at,
            &is_symbol,
            &filter_string,
            &mut add_shadowing,
            &mut add_key,
        );
        assert_eq!(*added.borrow(), vec![0xA3]);
        // Ошибка AddKey возвращает None (исключение).
        let mut add_key_fail = |_word: usize| false;
        let result = collect_own_property_names_internal_of(
            true,
            ALL_PROPERTIES,
            false,
            0,
            4,
            &details_at,
            &key_at,
            &is_symbol,
            &filter_key,
            &mut add_shadowing,
            &mut add_key_fail,
        );
        assert_eq!(result, None);
        // Диапазон start..limit ограничивает обход.
        let first = collect_own_property_names_internal_of(
            false,
            ALL_PROPERTIES,
            false,
            2,
            4,
            &details_at,
            &key_at,
            &is_symbol,
            &filter_key,
            &mut add_shadowing,
            &mut add_key,
        );
        assert_eq!(first, Some(2));
    }
}
