//! Порт `CodeKind` и предикатов видов кода из `code-kind.h` эталона R0.
//!
//! Порядок списка CODE_KIND_LIST значим: INTERPRETED_FUNCTION ..
//! TURBOFAN_JS — смежные диапазоны tiers JS-функций (проверки
//! предикатов строятся на значениях). CodeKindCanDeoptimize в эталоне
//! дополнительно учитывает runtime-флаг wasm_deopt для WASM_FUNCTION;
//! здесь активна только часть optimized-кода, флаг WASM — слой
//! конфигурации флагов выполнения.


use crate::base::bit_field::BitFieldValue;

/// Число видов кода (`kCodeKindCount` в эталоне).
pub const K_CODE_KIND_COUNT: u32 = 15;
/// Маска видов JS-функций (`kJSFunctionCodeKindsMask` в эталоне).
pub const K_JS_FUNCTION_CODE_KINDS_MASK: u32 = (1 << 10) | (1 << 11) | (1 << 12) | (1 << 13);
/// Маска оптимизированных видов JS (`kOptimizedJSFunctionCodeKindsMask` в эталоне).
pub const K_OPTIMIZED_JS_FUNCTION_CODE_KINDS_MASK: u32 = (1 << 12) | (1 << 13);

/// Вид объекта кода (CodeKind в эталоне, порядок CODE_KIND_LIST).
#[repr(u8)]
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum CodeKind {
    /// Обработчик байткода.
    BytecodeHandler = 0,
    /// Тестовый код.
    ForTesting = 1,
    /// Тестовая JS-функция.
    ForTestingJs = 2,
    /// Встроенная функция (builtin).
    Builtin = 3,
    /// Регулярное выражение.
    RegExp = 4,
    /// Wasm-функция.
    WasmFunction = 5,
    /// Wasm-to-CAPI переход.
    WasmToCapiFunction = 6,
    /// Wasm-to-JS переход.
    WasmToJsFunction = 7,
    /// JS-to-Wasm переход.
    JsToWasmFunction = 8,
    /// C-to-Wasm вход.
    CWasmEntry = 9,
    /// Интерпретируемая JS-функция.
    InterpretedFunction = 10,
    /// Baseline-компиляция JS-функции.
    Baseline = 11,
    /// Maglev-оптимизация JS-функции.
    Maglev = 12,
    /// TurboFan-оптимизация JS-функции.
    TurbofanJs = 13,
    /// Точка входа стека Wasm.
    WasmStackEntry = 14,
}

impl CodeKind {
    /// Числовое значение вида.
    pub const fn value(self) -> u32 {
        self as u32
    }
}

/// Преобразует биты в вид кода; значения вне списка паникуют
/// (строже DCHECK эталона на валидность поля).
///
/// Вход: `bits`. Выход: вид кода. Зависимости: нет. Побочные эффекты: паника вне диапазона.
pub fn code_kind_from_bits(bits: u32) -> CodeKind {
    match bits {
        0 => CodeKind::BytecodeHandler,
        1 => CodeKind::ForTesting,
        2 => CodeKind::ForTestingJs,
        3 => CodeKind::Builtin,
        4 => CodeKind::RegExp,
        5 => CodeKind::WasmFunction,
        6 => CodeKind::WasmToCapiFunction,
        7 => CodeKind::WasmToJsFunction,
        8 => CodeKind::JsToWasmFunction,
        9 => CodeKind::CWasmEntry,
        10 => CodeKind::InterpretedFunction,
        11 => CodeKind::Baseline,
        12 => CodeKind::Maglev,
        13 => CodeKind::TurbofanJs,
        14 => CodeKind::WasmStackEntry,
        _ => panic!("недопустимый CodeKind из битового поля: {bits}"),
    }
}

impl BitFieldValue<u32> for CodeKind {
    /// Преобразует вид в базовое слово.
    fn to_base(self) -> u32 {
        self.value()
    }

    /// Преобразует слово обратно в вид; недопустимые паникуют.
    fn from_base(value: u32) -> Self {
        code_kind_from_bits(value)
    }
}

/// Интерпретируемая ли JS-функция (CodeKindIsInterpretedJSFunction эталона).
///
/// Вход: `kind`. Выход: признак вида. Зависимости: нет. Побочные эффекты: нет.
pub const fn is_interpreted_js_function(kind: CodeKind) -> bool {
    matches!(kind, CodeKind::InterpretedFunction)
}

/// Baseline ли JS-функция (CodeKindIsBaselinedJSFunction эталона).
///
/// Вход: `kind`. Выход: признак вида. Зависимости: нет. Побочные эффекты: нет.
pub const fn is_baselined_js_function(kind: CodeKind) -> bool {
    matches!(kind, CodeKind::Baseline)
}

/// Неоптимизированная JS-функция: диапазон Interpreted..Baseline эталона.
///
/// Вход: `kind`. Выход: признак диапазона. Зависимости: нет. Побочные эффекты: нет.
pub const fn is_unoptimized_js_function(kind: CodeKind) -> bool {
    matches!(kind, CodeKind::InterpretedFunction | CodeKind::Baseline)
}

/// Оптимизированная JS-функция: диапазон Maglev..TurbofanJs эталона.
///
/// Вход: `kind`. Выход: признак диапазона. Зависимости: нет. Побочные эффекты: нет.
pub const fn is_optimized_js_function(kind: CodeKind) -> bool {
    matches!(kind, CodeKind::Maglev | CodeKind::TurbofanJs)
}

/// JS-функция любого tier: диапазон Interpreted..TurbofanJs эталона.
///
/// Вход: `kind`. Выход: признак диапазона. Зависимости: нет. Побочные эффекты: нет.
pub const fn is_js_function_kind(kind: CodeKind) -> bool {
    matches!(
        kind,
        CodeKind::InterpretedFunction | CodeKind::Baseline | CodeKind::Maglev | CodeKind::TurbofanJs
    )
}

/// Builtin или JS-функция (CodeKindIsBuiltinOrJSFunction эталона).
///
/// Вход: `kind`. Выход: признак. Зависимости: [`is_js_function_kind`]. Побочные эффекты: нет.
pub const fn is_builtin_or_js_function_kind(kind: CodeKind) -> bool {
    matches!(kind, CodeKind::Builtin) || is_js_function_kind(kind)
}

/// Может ли код деоптимизироваться: optimized JS в эталоне (ветка Wasm
/// зависит от runtime-флага wasm_deopt и сюда не перенесена).
///
/// Вход: `kind`. Выход: признак. Зависимости: [`is_optimized_js_function`]. Побочные эффекты: нет.
pub const fn code_kind_can_deoptimize(kind: CodeKind) -> bool {
    is_optimized_js_function(kind)
}

/// Может ли код сделать OSR: Maglev или TurboFan эталона.
///
/// Вход: `kind`. Выход: признак. Зависимости: нет. Побочные эффекты: нет.
pub const fn code_kind_can_osr(kind: CodeKind) -> bool {
    matches!(kind, CodeKind::Maglev | CodeKind::TurbofanJs)
}

/// Может ли код выполнить tier-up: неоптимизированный JS или Maglev эталона.
///
/// Вход: `kind`. Выход: признак. Зависимости: [`is_unoptimized_js_function`]. Побочные эффекты: нет.
pub const fn code_kind_can_tier_up(kind: CodeKind) -> bool {
    is_unoptimized_js_function(kind) || matches!(kind, CodeKind::Maglev)
}

/// Хранится ли код в кэше оптимизированного кода (Maglev/TurboFan эталона).
///
/// Вход: `kind`. Выход: признак. Зависимости: нет. Побочные эффекты: нет.
pub const fn code_kind_is_stored_in_optimized_code_cache(kind: CodeKind) -> bool {
    matches!(kind, CodeKind::Maglev | CodeKind::TurbofanJs)
}

/// Использует ли вид bytecode/interpreter data: только Baseline эталона.
///
/// Вход: `kind`. Выход: признак. Зависимости: [`is_baselined_js_function`]. Побочные эффекты: нет.
pub const fn code_kind_uses_bytecode_or_interpreter_data(kind: CodeKind) -> bool {
    is_baselined_js_function(kind)
}

/// Использует ли вид deoptimization data (= может деоптимизироваться) эталона.
///
/// Вход: `kind`. Выход: признак. Зависимости: [`code_kind_can_deoptimize`]. Побочные эффекты: нет.
pub const fn code_kind_uses_deoptimization_data(kind: CodeKind) -> bool {
    code_kind_can_deoptimize(kind)
}

/// Использует ли вид таблицу смещений байткода: только Baseline эталона.
///
/// Вход: `kind`. Выход: признак. Зависимости: [`is_baselined_js_function`]. Побочные эффекты: нет.
pub const fn code_kind_uses_bytecode_offset_table(kind: CodeKind) -> bool {
    is_baselined_js_function(kind)
}

/// Может ли виду не хватать таблицы исходных позиций эталона:
/// bytecode offset table, Builtin, BytecodeHandler или ForTesting.
///
/// Вход: `kind`. Выход: признак. Зависимости: [`code_kind_uses_bytecode_offset_table`]. Побочные эффекты: нет.
pub const fn code_kind_may_lack_source_position_table(kind: CodeKind) -> bool {
    code_kind_uses_bytecode_offset_table(kind)
        || matches!(kind, CodeKind::Builtin | CodeKind::BytecodeHandler | CodeKind::ForTesting)
}

/// Бит вида в CodeKinds-множестве (`1 << kind` эталона CodeKindFlag).
///
/// Вход: `kind`. Выход: битовый флаг вида. Зависимости: нет. Побочные эффекты: нет.
pub const fn code_kind_flag_bit(kind: CodeKind) -> u32 {
    1u32 << kind.value()
}

#[cfg(test)]
mod tests {
    use super::super::code_kind::*;

    /// Проверяет значения CodeKind, предикаты диапазонов и битовые флаги.
    #[test]
    fn code_kind_values_and_predicates() {
        assert_eq!(CodeKind::BytecodeHandler.value(), 0);
        assert_eq!(CodeKind::Builtin.value(), 3);
        assert_eq!(CodeKind::WasmFunction.value(), 5);
        assert_eq!(CodeKind::InterpretedFunction.value(), 10);
        assert_eq!(CodeKind::Baseline.value(), 11);
        assert_eq!(CodeKind::Maglev.value(), 12);
        assert_eq!(CodeKind::TurbofanJs.value(), 13);
        assert_eq!(CodeKind::WasmStackEntry.value(), 14);
        assert_eq!(K_CODE_KIND_COUNT, 15);
        for bits in 0..15u32 {
            assert_eq!(code_kind_from_bits(bits).value(), bits);
        }
        assert!(is_interpreted_js_function(CodeKind::InterpretedFunction));
        assert!(!is_interpreted_js_function(CodeKind::Baseline));
        assert!(is_baselined_js_function(CodeKind::Baseline));
        assert!(is_unoptimized_js_function(CodeKind::InterpretedFunction));
        assert!(is_unoptimized_js_function(CodeKind::Baseline));
        assert!(!is_unoptimized_js_function(CodeKind::Maglev));
        assert!(is_optimized_js_function(CodeKind::Maglev));
        assert!(is_optimized_js_function(CodeKind::TurbofanJs));
        assert!(!is_optimized_js_function(CodeKind::Baseline));
        assert!(is_js_function_kind(CodeKind::Baseline));
        assert!(!is_js_function_kind(CodeKind::Builtin));
        assert!(is_builtin_or_js_function_kind(CodeKind::Builtin));
        assert!(is_builtin_or_js_function_kind(CodeKind::Maglev));
        assert!(!is_builtin_or_js_function_kind(CodeKind::RegExp));
        assert!(code_kind_can_deoptimize(CodeKind::Maglev));
        assert!(!code_kind_can_deoptimize(CodeKind::Baseline));
        assert!(!code_kind_can_deoptimize(CodeKind::WasmFunction));
        assert!(code_kind_can_osr(CodeKind::TurbofanJs));
        assert!(code_kind_can_osr(CodeKind::Maglev));
        assert!(!code_kind_can_osr(CodeKind::Baseline));
        assert!(code_kind_can_tier_up(CodeKind::Baseline));
        assert!(code_kind_can_tier_up(CodeKind::Maglev));
        assert!(!code_kind_can_tier_up(CodeKind::TurbofanJs));
        assert!(code_kind_is_stored_in_optimized_code_cache(CodeKind::TurbofanJs));
        assert!(!code_kind_is_stored_in_optimized_code_cache(CodeKind::Baseline));
        assert!(code_kind_uses_bytecode_or_interpreter_data(CodeKind::Baseline));
        assert!(!code_kind_uses_bytecode_or_interpreter_data(CodeKind::Maglev));
        assert!(code_kind_uses_deoptimization_data(CodeKind::TurbofanJs));
        assert!(!code_kind_uses_deoptimization_data(CodeKind::WasmFunction));
        assert!(code_kind_uses_bytecode_offset_table(CodeKind::Baseline));
        assert!(!code_kind_uses_bytecode_offset_table(CodeKind::InterpretedFunction));
        assert!(code_kind_may_lack_source_position_table(CodeKind::Builtin));
        assert!(code_kind_may_lack_source_position_table(CodeKind::Baseline));
        assert!(code_kind_may_lack_source_position_table(CodeKind::BytecodeHandler));
        assert!(!code_kind_may_lack_source_position_table(CodeKind::Maglev));
        assert_eq!(code_kind_flag_bit(CodeKind::Baseline), 1 << 11);
        assert_eq!(
            K_JS_FUNCTION_CODE_KINDS_MASK,
            (1 << 10) | (1 << 11) | (1 << 12) | (1 << 13)
        );
        assert_eq!(K_OPTIMIZED_JS_FUNCTION_CODE_KINDS_MASK, (1 << 12) | (1 << 13));
    }

    /// Проверяет панику from_bits вне списка видов кода.
    #[test]
    #[should_panic]
    fn code_kind_from_bits_out_of_range_panics() {
        let _ = code_kind_from_bits(15);
    }
}
