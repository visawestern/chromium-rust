//! Проверки согласованности результата ownKeys-ловушки proxy из
//! `KeyAccumulator::CollectOwnJSProxyKeys` (keys.cc) эталона R0:
//! повторы trap результата, классификация целевых ключей,
//! обязательное присутствие неконфигурируемых и конфигурируемых
//! ключей, остаток у не-extensible цели.
//!
//! Вход: массивы trap/target-ключей вызывающего слоя и дескрипторы
//! собственных свойств цели.
//! Выход: исход проверки (возврат trap результата или вид TypeError).
//! Зависимости: нет.
//! Побочные эффекты: записывает зазумленные записи target-массива.
//! Безопасности: unsafe нет.


/// Зазумленная запись target-ключей (Smi::zero слова на x64 равен 0).
pub const ZAPPED_TARGET_KEY: usize = 0;

/// Дескриптор собственного свойства цели: интересна configurable.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct TargetKeyDescriptor {
    /// Конфигурируемо ли свойство.
    pub configurable: bool,
}

/// Исход проверок согласованности CollectOwnJSProxyKeys эталона.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ProxyKeysCheckOutcome {
    /// Возврат trap результата (шаги 17a/20/23).
    ReturnTrapResult,
    /// TypeError повторившихся записей trap результата.
    DuplicateEntries,
    /// TypeError отсутствующего ключа (шаги 19a/21a).
    MissingKey {
        /// Отсутствующий ключ.
        key: usize,
    },
    /// TypeError непустого остатка у не-extensible цели (шаг 22).
    NonExtensibleLeftover {
        /// Оставшееся число ключей.
        remaining: i32,
    },
}

/// Первая повторяющаяся запись trap результата (порядок вставки хэш-множества
/// эталона эквивалентен первому повтору при обходе).
pub fn first_duplicate_key_of(keys: &[usize]) -> Option<usize> {
    let mut seen: Vec<usize> = Vec::with_capacity(keys.len());
    for key in keys {
        if seen.contains(key) {
            return Some(*key);
        }
        seen.push(*key);
    }
    None
}

/// Классификация target-ключей эталона: неконфигурируемые существующие
/// свойства переносятся в список и зазумливаются в исходном массиве.
pub fn classify_target_keys_of<D: Fn(usize) -> Option<TargetKeyDescriptor>>(
    target_keys: &mut [usize],
    descriptor_of: &D,
) -> Vec<usize> {
    let mut nonconfigurable = Vec::new();
    for key in target_keys.iter_mut() {
        if let Some(desc) = descriptor_of(*key) {
            if !desc.configurable {
                nonconfigurable.push(*key);
                *key = ZAPPED_TARGET_KEY;
            }
        }
    }
    nonconfigurable
}

/// Удаляет ключ из множества неотмеченных; false если его нет.
fn take_key(unchecked: &mut Vec<usize>, key: usize) -> bool {
    if let Some(position) = unchecked.iter().position(|candidate| *candidate == key) {
        unchecked.remove(position);
        true
    } else {
        false
    }
}

/// CollectOwnJSProxyKeys эталона без isolate: повторы trap, классификация
/// цели, ранние возвраты, проверки неконфигурируемых и конфигурируемых
/// ключей и остатка. Тип сообщения соответствует kind TypeError.
pub fn proxy_keys_consistency_check_of<D: Fn(usize) -> Option<TargetKeyDescriptor>>(
    trap_result: &[usize],
    target_keys: &mut [usize],
    extensible_target: bool,
    descriptor_of: &D,
) -> ProxyKeysCheckOutcome {
    if first_duplicate_key_of(trap_result).is_some() {
        return ProxyKeysCheckOutcome::DuplicateEntries;
    }
    let nonconfigurable = classify_target_keys_of(target_keys, descriptor_of);
    if extensible_target && nonconfigurable.is_empty() {
        return ProxyKeysCheckOutcome::ReturnTrapResult;
    }
    let mut unchecked: Vec<usize> = trap_result.to_vec();
    for key in &nonconfigurable {
        if !take_key(&mut unchecked, *key) {
            return ProxyKeysCheckOutcome::MissingKey { key: *key };
        }
    }
    if extensible_target {
        return ProxyKeysCheckOutcome::ReturnTrapResult;
    }
    for key in target_keys.iter() {
        if *key == ZAPPED_TARGET_KEY {
            continue;
        }
        if !take_key(&mut unchecked, *key) {
            return ProxyKeysCheckOutcome::MissingKey { key: *key };
        }
    }
    if !unchecked.is_empty() {
        return ProxyKeysCheckOutcome::NonExtensibleLeftover {
            remaining: unchecked.len() as i32,
        };
    }
    ProxyKeysCheckOutcome::ReturnTrapResult
}

#[cfg(test)]
mod tests {
    use super::super::proxy_keys_check::*;

    /// Дескриптор собственного свойства цели: интересна только configurable.
    fn desc(configurable: bool) -> Option<TargetKeyDescriptor> {
        Some(TargetKeyDescriptor { configurable })
    }

    /// Проверяет поиск первой повторяющейся записи.
    #[test]
    fn duplicate_detection() {
        assert_eq!(first_duplicate_key_of(&[]), None);
        assert_eq!(first_duplicate_key_of(&[1, 2, 3]), None);
        assert_eq!(first_duplicate_key_of(&[1, 2, 1]), Some(1));
        assert_eq!(first_duplicate_key_of(&[5, 5, 7]), Some(5));
    }

    /// Проверяет зaпping неконфигурируемых ключей цели.
    #[test]
    fn classify_target_keys() {
        let mut target = [10usize, 20, 30, 40];
        let descriptor = |word: usize| match word {
            10 => desc(true),
            20 => desc(false),
            30 => None,
            40 => desc(false),
            _ => panic!("неожиданный ключ"),
        };
        let nonconfig = classify_target_keys_of(&mut target, &descriptor);
        assert_eq!(nonconfig, vec![20, 40]);
        assert_eq!(target, [10, ZAPPED_TARGET_KEY, 30, ZAPPED_TARGET_KEY]);
    }

    /// Проверяет ранний возврат при extensible цели без неконфигурируемых ключей.
    #[test]
    fn extensible_without_nonconfigurable_returns() {
        let mut target = [10usize];
        let descriptor = |_word: usize| desc(true);
        let outcome = proxy_keys_consistency_check_of(&[10], &mut target, true, &descriptor);
        assert_eq!(outcome, ProxyKeysCheckOutcome::ReturnTrapResult);
    }

    /// Проверяет полный успешный обход не-extensible цели.
    #[test]
    fn non_extensible_success() {
        let mut target = [10usize, 20];
        let descriptor = |_word: usize| desc(false);
        let outcome = proxy_keys_consistency_check_of(&[10, 20], &mut target, false, &descriptor);
        assert_eq!(outcome, ProxyKeysCheckOutcome::ReturnTrapResult);
    }

    /// Проверяет TypeError отсутствующего ключа в trap результате.
    #[test]
    fn missing_key_error() {
        let mut target = [10usize];
        let descriptor = |_word: usize| desc(false);
        let outcome = proxy_keys_consistency_check_of(&[], &mut target, false, &descriptor);
        assert_eq!(outcome, ProxyKeysCheckOutcome::MissingKey { key: 10 });
    }

    /// Проверяет TypeError повторов и остатка ключей.
    #[test]
    fn duplicates_and_leftover_errors() {
        let mut target = [10usize];
        let descriptor = |_word: usize| desc(true);
        assert_eq!(
            proxy_keys_consistency_check_of(&[7, 7], &mut target, true, &descriptor),
            ProxyKeysCheckOutcome::DuplicateEntries
        );
        // Цель не extensible, trap-ключ 7 не входит в target-ключи: после
        // неконфигурируемых (нет) и конфигурируемых (10 отсутствует в trap) обход 21
        // даёт MissingKey для 10 раньше остатка.
        assert_eq!(
            proxy_keys_consistency_check_of(&[7], &mut target, false, &descriptor),
            ProxyKeysCheckOutcome::MissingKey { key: 10 }
        );
        // Остаток: target-ключей нет, trap-ключ 7 лишний.
        let mut empty_target: [usize; 0] = [];
        let outcome = proxy_keys_consistency_check_of(&[7], &mut empty_target, false, &descriptor);
        assert_eq!(outcome, ProxyKeysCheckOutcome::NonExtensibleLeftover { remaining: 1 });
    }
}
