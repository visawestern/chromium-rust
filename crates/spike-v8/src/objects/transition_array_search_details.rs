//! Поиск по деталям свойств в `TransitionArray` и accessor-уровневый
//! SearchTransition из `transitions.cc` эталона R0 (вынесено из
//! transition_array_sort.rs по пределу 600 строк; реэкспорт оттуда).

use super::property_details::PropertyKind;
use super::tagged::{Map, Name, Tagged, TransitionArray};
use super::transition_array::{get_key_of, get_raw_target_of, number_of_transitions_of, K_TA_NOT_FOUND};
use super::transition_array_search::search_name_of;
use super::transition_array_sort::{compare_details_of, is_matching_map_of, target_details_of};
use super::transitions_accessor::{get_target_from_raw, Encoding, TransitionsAccessor};

/// Ищет запись с деталями внутри группы одного ключа
/// (SearchDetails эталона; возвращает индекс и вставку).
///
/// Вход: `array`; `transition` — первый индекс ключа; `kind`; `attributes`.
/// Выход: (индекс или kNotFound, вставка).
/// Зависимости: [`target_details_of`], [`compare_details_of`]. Побочные эффекты: паника вне счётчика.
///
/// # Safety
/// Объект обязан быть валидным TransitionArray; требование безопасности.
pub unsafe fn search_details_of(
    array: Tagged<TransitionArray>,
    transition: i32,
    kind: PropertyKind,
    attributes: u32,
) -> (i32, i32) {
    // SAFETY: контракт функции — валидный TransitionArray.
    unsafe {
        let nof = number_of_transitions_of(array);
        assert!(transition >= 0 && transition < nof, "старт поиска деталей вне счётчика");
        let key = get_key_of(array, transition as u32);
        let mut i = transition;
        while i < nof && get_key_of(array, i as u32) == key {
            let target = get_target_from_raw(get_raw_target_of(array, i as u32));
            let target_details = target_details_of(key, target);
            let cmp = compare_details_of(kind, attributes, target_details.kind(), target_details.attributes());
            if cmp == 0 {
                return (i, i);
            } else if cmp < 0 {
                break;
            }
            i += 1;
        }
        (K_TA_NOT_FOUND, i)
    }
}

/// Ищет и возвращает цель с деталями внутри группы ключа
/// (SearchDetailsAndGetTarget эталона).
///
/// Вход: `array`; `transition`; `kind`; `attributes`. Выход: целевая Map или None.
/// Зависимости: [`target_details_of`], [`compare_details_of`]. Побочные эффекты: паника вне счётчика.
///
/// # Safety
/// Объект обязан быть валидным TransitionArray; требование безопасности.
pub unsafe fn search_details_and_get_target_of(
    array: Tagged<TransitionArray>,
    transition: i32,
    kind: PropertyKind,
    attributes: u32,
) -> Option<Tagged<Map>> {
    // SAFETY: контракт функции — валидный TransitionArray.
    unsafe {
        let nof = number_of_transitions_of(array);
        assert!(transition >= 0 && transition < nof, "старт поиска деталей вне счётчика");
        let key = get_key_of(array, transition as u32);
        let mut i = transition;
        while i < nof && get_key_of(array, i as u32) == key {
            let target = get_target_from_raw(get_raw_target_of(array, i as u32));
            let target_details = target_details_of(key, target);
            let cmp = compare_details_of(kind, attributes, target_details.kind(), target_details.attributes());
            if cmp == 0 {
                return Some(target);
            } else if cmp < 0 {
                break;
            }
            i += 1;
        }
        None
    }
}

/// Поиск перехода по имени и деталям (Search эталона).
///
/// Вход: `array`; `kind`; `name`; `attributes`. Выход: (индекс или kNotFound, вставка).
/// Зависимости: [`search_name_of`], [`search_details_of`]. Побочные эффекты: нет.
///
/// # Safety
/// Объект обязан быть валидным TransitionArray; требование безопасности.
pub unsafe fn search_of(
    array: Tagged<TransitionArray>,
    kind: PropertyKind,
    name: Tagged<Name>,
    attributes: u32,
) -> (i32, i32) {
    // SAFETY: контракт функции — валидный TransitionArray.
    unsafe {
        let (transition, insertion) = search_name_of(array, name, false);
        if transition == K_TA_NOT_FOUND {
            return (K_TA_NOT_FOUND, insertion);
        }
        search_details_of(array, transition, kind, attributes)
    }
}

/// Поиск и возврат цели по имени и деталям (SearchAndGetTarget эталона).
///
/// Вход: `array`; `kind`; `name`; `attributes`. Выход: целевая Map или None.
/// Зависимости: [`search_name_of`], [`search_details_and_get_target_of`]. Побочные эффекты: нет.
///
/// # Safety
/// Объект обязан быть валидным TransitionArray; требование безопасности.
pub unsafe fn search_and_get_target_of(
    array: Tagged<TransitionArray>,
    kind: PropertyKind,
    name: Tagged<Name>,
    attributes: u32,
) -> Option<Tagged<Map>> {
    // SAFETY: контракт функции — валидный TransitionArray.
    unsafe {
        let (transition, _) = search_name_of(array, name, false);
        if transition == K_TA_NOT_FOUND {
            return None;
        }
        search_details_and_get_target_of(array, transition, kind, attributes)
    }
}

impl TransitionsAccessor {
    /// Поиск перехода accessor-уровня (SearchTransition эталона):
    /// WeakRef — simple-переход с IsMatchingMap, Full — поиск с деталями,
    /// остальные encoding дают пустой результат.
    ///
    /// Вход: `name`; `kind`; `attributes`. Выход: целевая Map или default-null.
    /// Зависимости: [`is_matching_map_of`], [`search_and_get_target_of`], [`get_target_from_raw`].
    /// Побочные эффекты: нет.
    ///
    /// # Safety
    /// Хранимое значение accessor-а обязано быть валидным; требование безопасности.
    pub unsafe fn search_transition_of(&self, name: Tagged<Name>, kind: PropertyKind, attributes: u32) -> Tagged<Map> {
        // SAFETY: контракт метода — валидное хранимое значение accessor-а.
        unsafe {
            match self.encoding() {
                Encoding::WeakRef => {
                    let target = get_target_from_raw(self.raw_transitions());
                    if is_matching_map_of(target, name, kind, attributes) {
                        target
                    } else {
                        Tagged::default()
                    }
                }
                Encoding::FullTransitionArray => {
                    search_and_get_target_of(self.transitions(), kind, name, attributes).unwrap_or_default()
                }
                _ => Tagged::default(),
            }
        }
    }
}

