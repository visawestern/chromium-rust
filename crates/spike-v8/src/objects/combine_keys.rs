//! `ContainsOnlyValidKeys`, `AddKey` (дедупликация по дескрипторам)
//! и `CombineKeys` из анонимного пространства keys.cc эталона R0.
//!
//! Вход: слова массивов ключей вызывающего слоя, число дескрипторов и
//! чтение ключа дескриптора; предикаты Name/Number.
//! Выход: проверка массива, результат дедупликации и собранные ключи.
//! Зависимости: нет.
//! Побочные эффекты: колбэк копирования в тестируемой форме.
//! Безопасности: unsafe нет.


/// ContainsOnlyValidKeys эталона: каждый элемент массива Name или Number.
///
/// Вход: `elements`; `is_name`; `is_number`. Выход: признак.
/// Зависимости: нет. Побочные эффекты: нет.
pub fn contains_only_valid_keys_of<N: Fn(usize) -> bool, U: Fn(usize) -> bool>(
    elements: &[usize],
    is_name: &N,
    is_number: &U,
) -> bool {
    elements.iter().all(|element| is_name(*element) || is_number(*element))
}

/// AddKey эталона: добавочный ключ записывается в combined по target,
/// если он ещё не встречается среди ключей дескрипторов.
///
/// Вход: `key`; `combined`; `target`; `descs_key_at`; `nof_descriptors`.
/// Выход: 1 при записи, 0 при наличии.
/// Зависимости: нет. Побочные эффекты: записывает combined[target].
pub fn add_key_unique_of<D: Fn(i32) -> usize>(
    key: usize,
    combined: &mut [usize],
    target: usize,
    descs_key_at: &D,
    nof_descriptors: i32,
) -> i32 {
    for i in 0..nof_descriptors {
        if descs_key_at(i) == key {
            return 0;
        }
    }
    combined[target] = key;
    1
}

/// Исход CombineKeys эталона.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum CombineOutcome {
    /// Цепочка прототипов пуста: собственные ключи как есть.
    OwnKeysUnchanged,
    /// Дескрипторов и элементов нет: прототипные ключи как есть.
    PrototypeKeys,
    /// Собственные плюс уникальные прототипные ключи (усечённый массив).
    Combined {
        /// Собранные ключи в порядке.
        keys: Vec<usize>,
    },
}

/// CombineKeys эталона без фабрики: копия собственных ключей, затем
/// уникальные прототипные, усечение до фактической длины
/// (RightTrimOrEmpty остаётся слоем кучи).
///
/// Вход: `own_keys` (None для null handle); `prototype_chain_keys`;
/// `nof_descriptors`; `may_have_elements`; `descs_key_at`.
/// Выход: исход сборки.
/// Зависимости: [`add_key_unique_of`]. Побочные эффекты: нет.
pub fn combine_keys_of<D: Fn(i32) -> usize>(
    own_keys: Option<&[usize]>,
    prototype_chain_keys: &[usize],
    nof_descriptors: i32,
    may_have_elements: bool,
    descs_key_at: &D,
) -> CombineOutcome {
    let mut no_copy = |_dst: usize, _src: usize| {};
    combine_keys_of_with_copy(own_keys, prototype_chain_keys, nof_descriptors, may_have_elements, descs_key_at, &mut no_copy)
}

/// CombineKeys с наблюдаемым копированием собственных ключей
/// (CopyElements эталона как колбэк индексов).
///
/// Вход: как [`combine_keys_of`] плюс `copy_own`.
/// Выход: исход сборки.
/// Зависимости: [`add_key_unique_of`]. Побочные эффекты: вызывает колбэк копии.
pub fn combine_keys_of_with_copy<D: Fn(i32) -> usize, C: FnMut(usize, usize)>(
    own_keys: Option<&[usize]>,
    prototype_chain_keys: &[usize],
    nof_descriptors: i32,
    may_have_elements: bool,
    descs_key_at: &D,
    copy_own: &mut C,
) -> CombineOutcome {
    if prototype_chain_keys.is_empty() {
        return CombineOutcome::OwnKeysUnchanged;
    }
    if nof_descriptors == 0 && !may_have_elements {
        return CombineOutcome::PrototypeKeys;
    }
    let own = own_keys.unwrap_or(&[]);
    let mut combined = vec![0usize; own.len() + prototype_chain_keys.len()];
    for (i, key) in own.iter().enumerate() {
        copy_own(i, i);
        combined[i] = *key;
    }
    let mut target = own.len();
    for key in prototype_chain_keys {
        target += add_key_unique_of(*key, &mut combined, target, descs_key_at, nof_descriptors) as usize;
    }
    combined.truncate(target);
    CombineOutcome::Combined { keys: combined }
}

#[cfg(test)]
mod tests {
    use super::super::combine_keys::*;
    use std::cell::RefCell;

    /// Проверяет проверку итогового массива ключей.
    #[test]
    fn valid_keys_check() {
        let is_name = |word: usize| word.is_multiple_of(2);
        let is_number = |word: usize| !word.is_multiple_of(2);
        assert!(contains_only_valid_keys_of(&[], &is_name, &is_number));
        assert!(contains_only_valid_keys_of(&[2, 3, 4], &is_name, &is_number));
        let neither = |_word: usize| false;
        assert!(!contains_only_valid_keys_of(&[2, 5], &is_name, &neither));
    }

    /// Проверяет дедупликацию добавочного ключа по дескрипторам.
    #[test]
    fn add_key_unique() {
        let descs = [10usize, 20];
        let descs_key_at = |i: i32| descs[i as usize];
        let mut combined = [0usize; 4];
        assert_eq!(add_key_unique_of(20, &mut combined, 1, &descs_key_at, 2), 0);
        assert_eq!(combined[1], 0);
        assert_eq!(add_key_unique_of(30, &mut combined, 1, &descs_key_at, 2), 1);
        assert_eq!(combined[1], 30);
    }

    /// Проверяет ранние исходы и сборку CombineKeys.
    #[test]
    fn combine_keys_flows() {
        let descs = [2usize];
        let descs_key_at = |i: i32| descs[i as usize];
        // Пустая цепочка прототипов: собственные ключи как есть.
        assert_eq!(
            combine_keys_of(Some(&[1, 2]), &[], 1, false, &descs_key_at),
            CombineOutcome::OwnKeysUnchanged
        );
        // Нет дескрипторов и элементов: прототипные ключи как есть.
        assert_eq!(
            combine_keys_of(None, &[5, 6], 0, false, &descs_key_at),
            CombineOutcome::PrototypeKeys
        );
        // own отсутствует, но есть элементы: собираем.
        assert_eq!(
            combine_keys_of(None, &[5], 0, true, &descs_key_at),
            CombineOutcome::Combined { keys: vec![5] }
        );
        // own [1,2], proto [3, 2]: 2 есть среди дескрипторов → пропуск.
        assert_eq!(
            combine_keys_of(Some(&[1, 2]), &[3, 2], 1, false, &descs_key_at),
            CombineOutcome::Combined { keys: vec![1, 2, 3] }
        );
    }

    /// Проверяет, что собственные ключи копируются до добавочных.
    #[test]
    fn combine_copies_own_first() {
        let log: RefCell<Vec<(usize, usize)>> = RefCell::new(Vec::new());
        let descs_key_at = |_i: i32| 0usize;
        let mut copy = |dst: usize, src: usize| log.borrow_mut().push((dst, src));
        let outcome = combine_keys_of_with_copy(Some(&[7, 8]), &[9], 0, true, &descs_key_at, &mut copy);
        assert_eq!(outcome, CombineOutcome::Combined { keys: vec![7, 8, 9] });
        assert_eq!(*log.borrow(), vec![(0, 0), (1, 1)]);
    }
}
