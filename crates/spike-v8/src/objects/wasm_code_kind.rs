//! `WasmCode::Kind` и `GetWasmCodeKindAsString` (`wasm-code-manager.h/.cc`)
//! эталона R0: вид скомпилированного wasm-кода и его имя.
//!
//! Вход: вид кода.
//! Выход: строковое имя.
//! Зависимости: нет.
//! Побочные эффекты: нет.
//! Вариант InterpreterEntry в эталоне существует только при DrumBrake;
//! здесь он включён всегда, а сборка моделируется вызывающей конфигурацией.
//! Безопасности: unsafe нет.

/// Вид скомпилированного wasm-кода (WasmCode::Kind эталона).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum WasmCodeKind {
    /// Обычная wasm-функция.
    WasmFunction,
    /// Обёртка wasm → C API.
    WasmToCapiWrapper,
    /// Обёртка wasm → JS.
    WasmToJsWrapper,
    /// Обёртка входа стека wasm.
    WasmStackEntryWrapper,
    /// Вход интерпретатора (DrumBrake).
    InterpreterEntry,
    /// Таблица переходов.
    JumpTable,
}

/// Имя вида кода (GetWasmCodeKindAsString эталона).
///
/// Вход: вид. Выход: строковое имя. Зависимости: [`WasmCodeKind`].
/// Побочных эффектов нет.
pub fn wasm_code_kind_as_string(kind: WasmCodeKind) -> &'static str {
    match kind {
        WasmCodeKind::WasmFunction => "wasm function",
        WasmCodeKind::WasmToCapiWrapper => "wasm-to-capi",
        WasmCodeKind::WasmToJsWrapper => "wasm-to-js",
        WasmCodeKind::WasmStackEntryWrapper => "wasm-stack-entry",
        WasmCodeKind::InterpreterEntry => "interpreter entry",
        WasmCodeKind::JumpTable => "jump table",
    }
}

#[cfg(test)]
mod tests {
    use super::super::wasm_code_kind::*;

    /// Каждый вариант имеет своё имя.
    #[test]
    fn kind_strings() {
        let cases = [
            (WasmCodeKind::WasmFunction, "wasm function"),
            (WasmCodeKind::WasmToCapiWrapper, "wasm-to-capi"),
            (WasmCodeKind::WasmToJsWrapper, "wasm-to-js"),
            (WasmCodeKind::WasmStackEntryWrapper, "wasm-stack-entry"),
            (WasmCodeKind::InterpreterEntry, "interpreter entry"),
            (WasmCodeKind::JumpTable, "jump table"),
        ];
        for (kind, expected) in cases {
            assert_eq!(wasm_code_kind_as_string(kind), expected);
        }
    }
}
