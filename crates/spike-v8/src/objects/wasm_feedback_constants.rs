//! `FeedbackConstants` и `NumFeedbackSlots` (`wasm-objects.h`,
//! `wasm-module.cc`) эталона R0: число слотов обратной связи функции.
//!
//! Вход: модуль и индекс функции.
//! Выход: число слотов обратной связи.
//! Зависимости: [`super::wasm_module`],
//! [`super::wasm_type_feedback_storage`], [`super::wasm_limits`].
//! Побочные эффекты: нет.
//! Мьютекс `type_feedback` эталона остаётся слою платформы.
//! Безопасности: unsafe нет.

use super::wasm_limits::K_V8_MAX_WASM_FUNCTION_SIZE;
use super::wasm_module::WasmModule;

/// Слот заголовка (первый слот зарезервирован под число вызовов функции).
pub const K_HEADER_SLOTS: i32 = 1;
/// Слотов на инструкцию обратной связи.
pub const K_SLOTS_PER_INSTRUCTION: i32 = 2;

// static_assert эталона: максимум функции по слотам помещается в int.
const _: () = assert!(
    (K_V8_MAX_WASM_FUNCTION_SIZE as i64 * K_SLOTS_PER_INSTRUCTION as i64
        + K_HEADER_SLOTS as i64)
        < i32::MAX as i64
);

/// Число слотов обратной связи функции (NumFeedbackSlots эталона).
///
/// Вход: модуль и индекс функции. Выход: слоты заголовка плюс по два на
/// каждую цель вызова; для неизвестной функции только заголовок.
/// Зависимости: [`WasmModule`], [`super::wasm_type_feedback_storage`].
/// Побочных эффектов нет (мьютекс эталона остаётся слою платформы).
pub fn num_feedback_slots(module: &WasmModule, func_index: u32) -> i32 {
    match module.type_feedback.feedback_for_function.get(&func_index) {
        None => K_HEADER_SLOTS,
        Some(feedback) => {
            K_SLOTS_PER_INSTRUCTION * feedback.call_targets.len() as i32 + K_HEADER_SLOTS
        }
    }
}

#[cfg(test)]
mod tests {
    use super::super::wasm_feedback_constants::*;
    use super::super::wasm_module::WasmModule;
    use super::super::wasm_type_feedback_storage::FunctionTypeFeedback;

    /// Модуль с обратной связью функции 5 и заданным числом целей вызовов.
    fn module_with_targets(count: usize) -> WasmModule {
        let mut module = WasmModule::new();
        let feedback = FunctionTypeFeedback {
            call_targets: vec![0; count],
            ..FunctionTypeFeedback::default()
        };
        module.type_feedback.feedback_for_function.insert(5, feedback);
        module
    }

    /// Константы и формула: заголовок без записи, иначе 2 на цель + 1.
    #[test]
    fn feedback_slots() {
        assert_eq!(K_HEADER_SLOTS, 1);
        assert_eq!(K_SLOTS_PER_INSTRUCTION, 2);
        let empty = WasmModule::new();
        assert_eq!(num_feedback_slots(&empty, 5), 1);
        let module = module_with_targets(3);
        assert_eq!(num_feedback_slots(&module, 5), 7);
        assert_eq!(num_feedback_slots(&module, 6), 1);
    }
}
