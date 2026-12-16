//! `FilterProxyKeys` и гейт `AddKeysFromJSProxy` из keys.cc эталона R0.
//!
//! Вход: массив ключей proxy вызывающего слоя, фильтр, флаг индексов и
//! колбэки (фильтр ключа раунда 210, array index строки, дескриптор
//! собственного свойства, shadowing accumulator).
//! Выход: ранний исход ALL_PROPERTIES или усечённая длина после
//! уплотнения на месте.
//! Зависимости: [`super::property_filter`].
//! Побочные эффекты: переписывает массив ключей и вызывает колбэки.
//! Безопасности: unsafe нет.


use super::property_filter::{filter_key_of, ONLY_ENUMERABLE, ALL_PROPERTIES};

/// Дескриптор собственного свойства proxy из вызывающего слоя.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct ProxyDescriptor {
    /// Перечислимо ли свойство.
    pub enumerable: bool,
}

/// Исход FilterProxyKeys эталона.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ProxyFilterOutcome {
    /// ALL_PROPERTIES: массив возвращается как есть.
    UnchangedAllProperties,
    /// Уплотнённый массив усекается до length (RightTrimOrEmpty слоя кучи).
    Filtered {
        /// Фактическая длина после уплотнения.
        length: u32,
    },
}

/// FilterProxyKeys эталона без isolate: ALL_PROPERTIES без изменений;
/// иначе уплотнение на месте с пропуском по FilterKey, array index
/// при skip_indices и ONLY_ENUMERABLE (нет дескриптора — пропуск,
/// не перечислимый — shadowing-колбэк и пропуск).
///
/// Вход: `keys`; `filter`; `skip_indices`; `filter_key`; `as_array_index`;
/// `get_own_descriptor`; `add_shadowing_key`.
/// Выход: исход фильтрации.
/// Зависимости: [`filter_key_of`] в комбинации фильтра вызывающего.
/// Побочные эффекты: переписывает keys и вызывает accumulator-колбэк.
#[allow(clippy::too_many_arguments)]
pub fn filter_proxy_keys_of<F: Fn(usize, u32) -> bool, A: Fn(usize) -> Option<u32>, G: Fn(usize) -> Option<ProxyDescriptor>, S: FnMut(usize)>(
    keys: &mut [usize],
    filter: u32,
    skip_indices: bool,
    filter_key: &F,
    as_array_index: &A,
    get_own_descriptor: &G,
    add_shadowing_key: &mut S,
) -> ProxyFilterOutcome {
    if filter == ALL_PROPERTIES {
        return ProxyFilterOutcome::UnchangedAllProperties;
    }
    let mut store_position = 0u32;
    let keys_len = keys.len() as u32;
    for i in 0..keys_len {
        let key = keys[i as usize];
        if filter_key(key, filter) {
            continue;
        }
        if skip_indices && as_array_index(key).is_some() {
            continue;
        }
        if filter & ONLY_ENUMERABLE != 0 {
            match get_own_descriptor(key) {
                None => continue,
                Some(desc) => {
                    if !desc.enumerable {
                        add_shadowing_key(key);
                        continue;
                    }
                }
            }
        }
        if store_position != i {
            keys[store_position as usize] = key;
        }
        store_position += 1;
    }
    ProxyFilterOutcome::Filtered { length: store_position }
}

/// AddKeysFromJSProxy эталона: фильтрация откладывается для for-in
/// (проверка перечислимости переносится в ForInFilter).
pub const fn add_keys_from_proxy_filters_of(is_for_in: bool) -> bool {
    !is_for_in
}

/// Реэкспорт решения FilterKey для вызывающих proxy-слоя.
pub const fn proxy_filter_key_of(filter: u32, is_symbol: bool, is_any_private: bool, is_any_private_name: bool) -> bool {
    filter_key_of(filter, is_symbol, is_any_private, is_any_private_name)
}

#[cfg(test)]
mod tests {
    use super::super::property_filter::{ALL_PROPERTIES, ONLY_ENUMERABLE};
    use super::super::proxy_keys::*;
    use std::cell::RefCell;

    /// Проверяет ранний исход ALL_PROPERTIES без изменений массива.
    #[test]
    fn all_properties_unchanged() {
        let mut keys = [0xA1usize, 0xA3];
        let filter_key = |_word: usize, _filter: u32| false;
        let as_index = |_word: usize| None::<u32>;
        let descriptor = |_word: usize| Some(ProxyDescriptor { enumerable: true });
        let mut shadow = |_key: usize| {};
        let outcome = filter_proxy_keys_of(&mut keys, ALL_PROPERTIES, true, &filter_key, &as_index, &descriptor, &mut shadow);
        assert_eq!(outcome, ProxyFilterOutcome::UnchangedAllProperties);
        assert_eq!(keys, [0xA1, 0xA3]);
    }

    /// Проверяет уплотнение с пропуском отфильтрованных и индексных ключей.
    #[test]
    fn compaction_skips_filtered_and_indices() {
        let mut keys = [0xA1usize, 0xA2, 0xA3, 0xA4];
        let is_symbol = |word: usize| word == 0xA2;
        let filter_key = move |word: usize, filter: u32| super::super::property_filter::filter_key_of(filter, is_symbol(word), false, false);
        let as_index = |word: usize| if word == 0xA3 { Some(7u32) } else { None };
        let descriptor = |_word: usize| Some(ProxyDescriptor { enumerable: true });
        let mut shadow = |_key: usize| {};
        // Пропуск строки-символа фильтром и индекса при skip_indices.
        let outcome = filter_proxy_keys_of(&mut keys, 18, true, &filter_key, &as_index, &descriptor, &mut shadow);
        assert_eq!(outcome, ProxyFilterOutcome::Filtered { length: 2 });
        assert_eq!(&keys[..2], &[0xA1, 0xA4]);
    }

    /// Проверяет ONLY_ENUMERABLE ветки: отсутствующий дескриптор и shadowing.
    #[test]
    fn enumerable_checks() {
        let mut keys = [0xB1usize, 0xB3, 0xB5];
        let filter_key = |_word: usize, _filter: u32| false;
        let as_index = |_word: usize| None::<u32>;
        let descriptor = |word: usize| match word {
            0xB1 => Some(ProxyDescriptor { enumerable: true }),
            0xB3 => Some(ProxyDescriptor { enumerable: false }),
            _ => None,
        };
        let shadow: RefCell<Vec<usize>> = RefCell::new(Vec::new());
        let mut add_shadow = |key: usize| shadow.borrow_mut().push(key);
        let outcome = filter_proxy_keys_of(&mut keys, ONLY_ENUMERABLE, false, &filter_key, &as_index, &descriptor, &mut add_shadow);
        assert_eq!(outcome, ProxyFilterOutcome::Filtered { length: 1 });
        assert_eq!(keys[0], 0xB1);
        assert_eq!(*shadow.borrow(), vec![0xB3]);
    }

    /// Проверяет гейт фильтрации в AddKeysFromJSProxy.
    #[test]
    fn add_keys_from_proxy_gate() {
        assert!(!add_keys_from_proxy_filters_of(true));
        assert!(add_keys_from_proxy_filters_of(false));
    }
}
