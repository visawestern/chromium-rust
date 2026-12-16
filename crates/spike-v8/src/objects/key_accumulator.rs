//! Медленный путь ключей из `KeyAccumulator::GetOwnEnumPropertyKeys`,
//! `GetOwnEnumPropertyDictionaryKeys` и `Dictionary::NumberOfEnumerableProperties`
//! (keys.cc, objects.cc) эталона R0 поверх базы словаря раундов 196-208.
//!
//! Вход: предикаты быстрых свойств/глобального объекта, счётчики
//! словаря, слова записи и предикат символа вызывающего слоя.
//! Выход: маршрут источника ключей, исход хранилища и число
//! перечислимых свойств словаря.
//! Зависимости: [`super::enum_cache_copy`] для согласованности.
//! Побочные эффекты: нет.
//! Безопасности: unsafe функция чтения словаря требует валидные слова.


use super::property_details::PropertyDetails;
use super::tagged::{Smi, Tagged};

/// Маршрут KeyAccumulator::GetOwnEnumPropertyKeys эталона
/// (не-Swiss конфигурация R0).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum OwnEnumPropertyKeysRoute {
    /// Быстрые свойства: GetFastEnumPropertyKeys.
    FastEnumPropertyKeys,
    /// Глобальный объект: global dictionary.
    GlobalDictionary,
    /// Иначе: property dictionary объекта.
    PropertyDictionary,
}

/// Маршрут GetOwnEnumPropertyKeys: быстрые свойства приоритетнее,
/// затем глобальный объект, затем словарь свойств.
pub const fn own_enum_property_keys_route_of(has_fast_properties: bool, is_js_global_object: bool) -> OwnEnumPropertyKeysRoute {
    if has_fast_properties {
        OwnEnumPropertyKeysRoute::FastEnumPropertyKeys
    } else if is_js_global_object {
        OwnEnumPropertyKeysRoute::GlobalDictionary
    } else {
        OwnEnumPropertyKeysRoute::PropertyDictionary
    }
}

/// Исход GetOwnEnumPropertyDictionaryKeys эталона.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum OwnEnumDictionaryKeysOutcome {
    /// Словарь пуст: канонический пустой массив.
    EmptyFixedArray,
    /// Хранилище под length ключей с последующим CopyEnumKeysTo.
    Collect {
        /// Длина хранилища.
        length: i32,
    },
}

/// Исход словарных ключей: пустой массив при нуле элементов,
/// иначе хранилище под число перечислимых свойств.
pub const fn own_enum_dictionary_keys_outcome_of(number_of_elements: i32, number_of_enumerable_properties: i32) -> OwnEnumDictionaryKeysOutcome {
    if number_of_elements == 0 {
        OwnEnumDictionaryKeysOutcome::EmptyFixedArray
    } else {
        OwnEnumDictionaryKeysOutcome::Collect {
            length: number_of_enumerable_properties,
        }
    }
}

/// Dictionary::NumberOfEnumerableProperties эталона: число записей-ключей
/// (ToKey: не undefined/hole) без символов (FilterKey ENUMERABLE_STRINGS)
/// с нулевыми битами ONLY_ENUMERABLE (DONT_ENUM) атрибутов.
///
/// Вход: `words`; `capacity`; `undefined_word`; `hole_word`; `is_symbol`.
/// Выход: счётчик.
/// Зависимости: PropertyDetails::from_smi. Побочные эффекты: нет.
pub fn number_of_enumerable_properties_of_dictionary<S: Fn(usize) -> bool>(
    words: &[usize],
    capacity: u32,
    undefined_word: usize,
    hole_word: usize,
    is_symbol: &S,
) -> i32 {
    let mut result = 0;
    for entry in 0..capacity {
        let k = (6 + entry * 3) as usize;
        let key = words[k];
        if key == undefined_word || key == hole_word {
            continue;
        }
        if is_symbol(key) {
            continue;
        }
        let details = PropertyDetails::from_smi(Tagged::<Smi>::from_raw(words[k + 2]));
        if !details.is_dont_enum() {
            result += 1;
        }
    }
    result
}

#[cfg(test)]
mod tests {
    use super::super::enum_cache_copy::copy_enum_keys_to_of;
    use super::super::key_accumulator::*;
    use super::super::property_details::{PropertyDetails, PropertyKind, PropertyConstness, DONT_ENUM, NONE};

    /// Таблица ёмкости capacity с unspecified-словами и заголовком.
    fn empty_table(capacity: u32, undefined_word: usize) -> Vec<usize> {
        let mut words = vec![undefined_word; (6 + capacity * 3) as usize];
        words[0] = super::super::smi::from_int(0).ptr();
        words[1] = super::super::smi::from_int(0).ptr();
        words[2] = super::super::smi::from_int(capacity as i32).ptr();
        words
    }

    /// Детали с атрибутами.
    fn details(attributes: u32) -> PropertyDetails {
        PropertyDetails::for_dictionary(PropertyKind::Data, attributes, PropertyConstness::Mutable, 1)
    }

    /// Проверяет маршрут GetOwnEnumPropertyKeys.
    #[test]
    fn own_enum_property_keys_route() {
        assert_eq!(
            own_enum_property_keys_route_of(true, true),
            OwnEnumPropertyKeysRoute::FastEnumPropertyKeys
        );
        assert_eq!(
            own_enum_property_keys_route_of(false, true),
            OwnEnumPropertyKeysRoute::GlobalDictionary
        );
        assert_eq!(
            own_enum_property_keys_route_of(false, false),
            OwnEnumPropertyKeysRoute::PropertyDictionary
        );
    }

    /// Проверяет исход GetOwnEnumPropertyDictionaryKeys.
    #[test]
    fn own_enum_dictionary_outcome() {
        assert_eq!(
            own_enum_dictionary_keys_outcome_of(0, 0),
            OwnEnumDictionaryKeysOutcome::EmptyFixedArray
        );
        assert_eq!(
            own_enum_dictionary_keys_outcome_of(3, 2),
            OwnEnumDictionaryKeysOutcome::Collect { length: 2 }
        );
    }

    /// Проверяет число перечислимых свойств словаря и его согласованность с CopyEnumKeysTo.
    #[test]
    fn enumerable_dictionary_properties_integration() {
        let undefined_word = 0x4d01usize;
        let hole_word = 0x4d03usize;
        let mut words = empty_table(8, undefined_word);
        words[0] = super::super::smi::from_int(4).ptr();
        for (entry, attrs) in [(0u32, NONE), (1, DONT_ENUM), (2, NONE), (4, NONE)] {
            let k = (6 + entry * 3) as usize;
            words[k] = 0xA000 + entry as usize;
            words[k + 1] = 0xB000 + entry as usize;
            words[k + 2] = details(attrs).as_smi().ptr();
        }
        // Записи: 0 enum string, 1 dont-enum, 2 символ, 4 enum string, hole 3.
        let is_symbol = |word: usize| word == 0xA002;
        let count = number_of_enumerable_properties_of_dictionary(&words, 8, undefined_word, hole_word, &is_symbol);
        assert_eq!(count, 2);
        // CopyEnumKeysTo вмещает ровно count и заполняет хранилище.
        let mut storage = vec![0usize; count as usize];
        let mut no_shadow = |_key: usize| {};
        copy_enum_keys_to_of(&words, 8, &mut storage, false, &is_symbol, &mut no_shadow, undefined_word, hole_word);
        assert_eq!(storage.len(), 2);
    }
}
