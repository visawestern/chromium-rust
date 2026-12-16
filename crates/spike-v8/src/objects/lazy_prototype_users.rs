//! Обход цепочки `JSObject::LazyRegisterPrototypeUser` (js-objects.cc)
//! эталона R0 поверх механики слотов PrototypeUsers раунда 225 и
//! registry_slot/PrototypeInfo слоёв порта.
//!
//! Вход: модель цепочки прототипов вызывающего слоя (отслеживаемость,
//! состояние реестра пользователей, собственный registry_slot) и слот
//! исходного пользователя.
//! Выход: шаги регистрации (индекс цепочки, назначенный слот, смена
//! массива реестра).
//! Зависимости: [`super::prototype_users`].
//! Побочные эффекты: нет (модель чистых решений).
//! Безопасности: unsafe нет.


use super::prototype_users::{add_slot_outcome_of, AddSlotOutcome, K_NO_EMPTY_SLOTS_MARKER, K_UNREGISTERED};

/// Модель реестра пользователей одного прототипа (WeakArrayList с цепочкой).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RegistryModel {
    /// Длина массива.
    pub length: u32,
    /// Ёмкость массива.
    pub capacity: u32,
    /// Голова цепочки пустых слотов (Smi слота 0).
    pub empty_slot_index: i32,
    /// Очищенные слоты по возрастанию для пересканирования.
    pub cleared_slot_indices: Vec<i32>,
    /// Значения цепочки по слотам.
    pub slot_chain: Vec<i32>,
}

/// Узел цепочки прототипов: отслеживаемость, реестр его пользователей и
/// собственный registry_slot (как пользователя следующего прототипа).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ChainNode {
    /// IsAnyObjectThatCanBeTrackedAsPrototype.
    pub can_be_tracked: bool,
    /// Реестр пользователей этого прототипа.
    pub registry: RegistryModel,
    /// registry_slot этого прототипа как пользователя.
    pub registry_slot: i32,
}

/// Шаг регистрации обхода.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct RegistrationStep {
    /// Индекс узла цепочки, в реестр которого записан пользователь.
    pub chain_index: usize,
    /// Назначенный слот.
    pub assigned_slot: i32,
    /// Изменился ли массив реестра (нужна запись prototype_users).
    pub registry_array_changed: bool,
}

/// Меняет ли Add массив реестра: инициализация и рост аллоцируют новый,
/// переиспользование пустого слота и добавление в конец пишут на месте.
pub const fn registry_array_changed_of(outcome: AddSlotOutcome) -> bool {
    matches!(outcome, AddSlotOutcome::Initialized { .. } | AddSlotOutcome::Grow { .. })
}

/// Обход LazyRegisterPrototypeUser: пока registry_slot текущего пользователя
/// UNREGISTERED, неотслеживаемые прототипы пропускаются, у отслеживаемых
/// пользователь добавляется в реестр, а текущим становится прототип с его
/// слотом.
pub fn lazy_register_prototype_user_walk_of(chain: &[ChainNode], user_registry_slot: i32) -> Vec<RegistrationStep> {
    let mut steps = Vec::new();
    let mut current_registry_slot = user_registry_slot;
    for (index, node) in chain.iter().enumerate() {
        if current_registry_slot != K_UNREGISTERED {
            break;
        }
        if !node.can_be_tracked {
            continue;
        }
        let chain_value = |slot: i32| node.registry.slot_chain.get(slot as usize).copied().unwrap_or(K_NO_EMPTY_SLOTS_MARKER);
        let outcome = add_slot_outcome_of(
            node.registry.length,
            node.registry.capacity,
            node.registry.empty_slot_index,
            &node.registry.cleared_slot_indices,
            &chain_value,
        );
        let assigned_slot = match outcome {
            AddSlotOutcome::Initialized { assigned_index }
            | AddSlotOutcome::Appended { assigned_index }
            | AddSlotOutcome::ReusedEmpty { assigned_index, .. }
            | AddSlotOutcome::Grow { assigned_index } => assigned_index,
        };
        steps.push(RegistrationStep {
            chain_index: index,
            assigned_slot,
            registry_array_changed: registry_array_changed_of(outcome),
        });
        current_registry_slot = node.registry_slot;
    }
    steps
}

#[cfg(test)]
mod tests {
    use super::super::lazy_prototype_users::*;
    use super::super::prototype_users::K_UNREGISTERED;

    /// Реестр с местом в конце.
    fn registry_with_space() -> RegistryModel {
        RegistryModel { length: 3, capacity: 8, empty_slot_index: 0, cleared_slot_indices: Vec::new(), slot_chain: vec![0; 8] }
    }

    /// Проверяет обход цепочки: пропуск неотслеживаемых, регистрация, остановка.
    #[test]
    fn walk_steps() {
        let chain = vec![
            ChainNode { can_be_tracked: false, registry: registry_with_space(), registry_slot: K_UNREGISTERED },
            ChainNode { can_be_tracked: true, registry: registry_with_space(), registry_slot: K_UNREGISTERED },
            ChainNode {
                can_be_tracked: true,
                registry: RegistryModel { length: 0, capacity: 0, empty_slot_index: 0, cleared_slot_indices: Vec::new(), slot_chain: Vec::new() },
                registry_slot: 5,
            },
            ChainNode { can_be_tracked: true, registry: registry_with_space(), registry_slot: K_UNREGISTERED },
        ];
        let steps = lazy_register_prototype_user_walk_of(&chain, K_UNREGISTERED);
        assert_eq!(
            steps,
            vec![
                RegistrationStep { chain_index: 1, assigned_slot: 3, registry_array_changed: false },
                RegistrationStep { chain_index: 2, assigned_slot: 1, registry_array_changed: true },
            ]
        );
    }

    /// Проверяет ранний выход уже зарегистрированного пользователя.
    #[test]
    fn walk_stops_when_already_registered() {
        let chain = vec![ChainNode { can_be_tracked: true, registry: registry_with_space(), registry_slot: K_UNREGISTERED }];
        assert!(lazy_register_prototype_user_walk_of(&chain, 4).is_empty());
    }

    /// Проверка смены массива: инициализация и рост создают новый массив,
    /// переиспользование и добавление в конец не меняют.
    #[test]
    fn registry_change_flags() {
        use super::super::prototype_users::AddSlotOutcome;
        assert!(registry_array_changed_of(AddSlotOutcome::Initialized { assigned_index: 1 }));
        assert!(registry_array_changed_of(AddSlotOutcome::Grow { assigned_index: 8 }));
        assert!(!registry_array_changed_of(AddSlotOutcome::Appended { assigned_index: 3 }));
        assert!(!registry_array_changed_of(AddSlotOutcome::ReusedEmpty { assigned_index: 2, next_empty_slot: 0 }));
    }
}
