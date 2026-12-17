//! `wasm::FunctionTypeFeedback` и `wasm::TypeFeedbackStorage`
//! (`wasm-module.h`) эталона R0: обратная связь типов функций и её оценка
//! памяти.
//!
//! Вход: векторы обратной связи/целей вызовов, карты по индексам функций.
//! Выход: содержимое и оценка памяти.
//! Зависимости: [`super::wasm_call_site_feedback`],
//! [`super::wasm_std_object_sizes`].
//! Побочные эффекты: нет.
//! Мьютекс и well_known_imports эталона остаются слою платформы/модуля;
//! UPDATE_WHEN_CLASS_CHANGES и трассировка не моделируются.
//! Безопасности: unsafe нет.


use std::collections::HashMap;

use super::wasm_call_site_feedback::CallSiteFeedback;
use super::wasm_std_object_sizes::hash_map_content_size_of;

/// Обратная связь типов функции (FunctionTypeFeedback эталона).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct FunctionTypeFeedback {
    /// Вектор обратной связи мест вызова.
    pub feedback_vector: Vec<CallSiteFeedback>,
    /// Цели вызовов (по одной на call/call_indirect/call_ref).
    pub call_targets: Vec<u32>,
    /// Число вызовов функции.
    pub num_invocations: i32,
    /// Приоритет поднятия уровня.
    pub tierup_priority: i32,
    /// Размер кадра Liftoff (31 бит) или неинициализированный маркер.
    pub liftoff_frame_size: u32,
    /// Нужна ли переработка обратной связи после деоптимизации.
    pub needs_reprocessing_after_deopt: bool,
}

impl Default for FunctionTypeFeedback {
    /// Поля эталона по умолчанию: кадр Liftoff неинициализирован.
    fn default() -> Self {
        Self {
            feedback_vector: Vec::new(),
            call_targets: Vec::new(),
            num_invocations: 0,
            tierup_priority: 0,
            liftoff_frame_size: Self::K_UNINITIALIZED_LIFTOFF_FRAME_SIZE,
            needs_reprocessing_after_deopt: false,
        }
    }
}

impl FunctionTypeFeedback {
    /// K_UNINITIALIZED_LIFTOFF_FRAME_SIZE.
    pub const K_UNINITIALIZED_LIFTOFF_FRAME_SIZE: u32 = 1;
    /// K_CALL_REF.
    pub const K_CALL_REF: u32 = 0xFFFF_FFFF;
    /// K_CALL_INDIRECT.
    pub const K_CALL_INDIRECT: u32 = Self::K_CALL_REF - 1;

    /// Содержимое: вектор обратной связи и цели вызовов (OwnedVector
    /// считается по размеру, не по ёмкости).
    pub fn content_size(&self) -> usize {
        self.feedback_vector.len() * std::mem::size_of::<CallSiteFeedback>()
            + self.call_targets.len() * std::mem::size_of::<u32>()
    }
}

/// Хранилище обратной связи типов (TypeFeedbackStorage эталона; мьютекс и
/// well_known_imports остаются слою платформы/модуля).
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct TypeFeedbackStorage {
    /// Обратная связь по индексу функции.
    pub feedback_for_function: HashMap<u32, FunctionTypeFeedback>,
    /// Счётчик деоптимизаций по индексу функции.
    pub deopt_count_for_function: HashMap<u32, u32>,
}

impl TypeFeedbackStorage {
    /// EstimateCurrentMemoryConsumption эталона: хеш-карта обратной связи,
    /// содержимое каждой записи и хеш-карта deopt-счётчиков.
    pub fn estimate_current_memory_consumption_of(&self) -> usize {
        let mut result = hash_map_content_size_of(&self.feedback_for_function);
        for feedback in self.feedback_for_function.values() {
            result += feedback.content_size();
        }
        result += hash_map_content_size_of(&self.deopt_count_for_function);
        result
    }
}

#[cfg(test)]
mod tests {
    use super::super::wasm_call_site_feedback::{CallSiteFeedback, PolymorphicCase};
    use super::super::wasm_limits::K_V8_MAX_WASM_TOTAL_FUNCTIONS;
    use super::super::wasm_std_object_sizes::hash_map_content_size_of;
    use super::super::wasm_type_feedback_storage::*;

    /// Обратная связь функции: умолчания и sentinel-константы.
    #[test]
    fn function_feedback_defaults() {
        let feedback = FunctionTypeFeedback::default();
        assert_eq!(
            feedback.liftoff_frame_size,
            FunctionTypeFeedback::K_UNINITIALIZED_LIFTOFF_FRAME_SIZE
        );
        assert!(!feedback.needs_reprocessing_after_deopt);
        assert_eq!(feedback.num_invocations, 0);
        assert_eq!(feedback.tierup_priority, 0);
        assert_eq!(FunctionTypeFeedback::K_CALL_REF, u32::MAX);
        assert_eq!(
            FunctionTypeFeedback::K_CALL_INDIRECT,
            FunctionTypeFeedback::K_CALL_REF - 1
        );
        assert!(K_V8_MAX_WASM_TOTAL_FUNCTIONS < FunctionTypeFeedback::K_CALL_INDIRECT as usize);
    }

    /// Содержимое: вектор обратной связи и цели вызовов считаются по size.
    #[test]
    fn function_feedback_content_size() {
        let feedback = FunctionTypeFeedback {
            feedback_vector: vec![
                CallSiteFeedback::monomorphic(1, 2),
                CallSiteFeedback::polymorphic(vec![
                    PolymorphicCase {
                        function_index: 3,
                        absolute_call_frequency: 4,
                    },
                    PolymorphicCase {
                        function_index: 5,
                        absolute_call_frequency: 6,
                    },
                ]),
            ],
            call_targets: vec![7, 8, 9],
            ..FunctionTypeFeedback::default()
        };
        assert_eq!(
            feedback.content_size(),
            2 * std::mem::size_of::<CallSiteFeedback>() + 3 * std::mem::size_of::<u32>()
        );
    }

    /// Оценка памяти хранилища: карты и содержимое обратной связи.
    #[test]
    fn storage_memory() {
        let empty = TypeFeedbackStorage::default();
        assert_eq!(empty.estimate_current_memory_consumption_of(), 0);
        let feedback = FunctionTypeFeedback {
            feedback_vector: vec![CallSiteFeedback::monomorphic(1, 2)],
            call_targets: vec![3, 4],
            ..FunctionTypeFeedback::default()
        };
        let mut storage = TypeFeedbackStorage::default();
        storage.feedback_for_function.insert(5, feedback.clone());
        storage.deopt_count_for_function.insert(5, 1);
        let expected = hash_map_content_size_of(&storage.feedback_for_function)
            + feedback.content_size()
            + hash_map_content_size_of(&storage.deopt_count_for_function);
        assert_eq!(storage.estimate_current_memory_consumption_of(), expected);
        assert!(expected > 0);
    }
}
