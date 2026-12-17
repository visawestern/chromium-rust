//! Мелкие сущности `wasm-module.h` эталона R0: отладочные символы,
//! приоритет компиляции, цель вызова и имя функции.
//!
//! Вход: поля из декодера/метаданных.
//! Выход: структуры данных и равенство цели вызова.
//! Зависимости: [`super::wasm_module_primitives`].
//! Побочные эффекты: нет.
//! Печать имени функции реализована через Display (ostream эталона);
//! WasmName моделируется байтовым срезом, который должен быть UTF-8.
//! Безопасности: unsafe нет.

use super::wasm_module_primitives::WireBytesRef;

/// Вид отладочных символов (WasmDebugSymbols::Type эталона).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum DebugSymbolsType {
    /// Source map.
    SourceMap,
    /// Встроенный DWARF.
    EmbeddedDwarf,
    /// Внешний DWARF.
    ExternalDwarf,
    /// Нет символов.
    #[default]
    None,
}

/// Отладочные символы модуля (WasmDebugSymbols эталона).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct WasmDebugSymbols {
    /// Вид символов.
    pub type_of: DebugSymbolsType,
    /// Внешний URL символов.
    pub external_url: WireBytesRef,
}

impl WasmDebugSymbols {
    /// Число видов с None (kNumTypes эталона).
    pub const K_NUM_TYPES: i32 = 3;
}

/// Приоритет компиляции (CompilationPriority эталона).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct CompilationPriority {
    /// Приоритет компиляции.
    pub compilation_priority: u32,
    /// Приоритет оптимизации.
    pub optimization_priority: i32,
}

/// Цель вызова (CallTarget эталона).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct CallTarget {
    /// Индекс функции.
    pub function_index: u32,
    /// Частота вызова в процентах.
    pub call_frequency_percent: u32,
}

/// Имя функции для печати (WasmFunctionName эталона).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct WasmFunctionName<'a> {
    /// Индекс функции.
    pub func_index: i32,
    /// Байты имени (WasmName эталона).
    pub name: &'a [u8],
}

impl std::fmt::Display for WasmFunctionName<'_> {
    /// Печатает #индекс, затем :имя или ? при пустом имени (operator<<
    /// эталона). Имя обязано быть UTF-8 (требование wasm).
    fn fmt(&self, formatter: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(formatter, "#{}", self.func_index)?;
        if self.name.is_empty() {
            return write!(formatter, "?");
        }
        let name = std::str::from_utf8(self.name).expect("WasmFunctionName: имя UTF-8");
        write!(formatter, ":{name}")
    }
}

#[cfg(test)]
mod tests {
    use super::super::wasm_module_helpers::*;
    use super::super::wasm_module_primitives::WireBytesRef;

    /// Проверяет умолчания и варианты отладочных символов.
    #[test]
    fn debug_symbols() {
        let default_symbols = WasmDebugSymbols::default();
        assert_eq!(default_symbols.type_of, DebugSymbolsType::None);
        assert!(default_symbols.external_url.is_empty());
        assert_eq!(WasmDebugSymbols::K_NUM_TYPES, 3);
        let external = WasmDebugSymbols {
            type_of: DebugSymbolsType::ExternalDwarf,
            external_url: WireBytesRef::new(4, 8),
        };
        assert_eq!(external.type_of, DebugSymbolsType::ExternalDwarf);
        assert_eq!(external.external_url.end_offset(), 12);
    }

    /// Проверяет приоритет компиляции и равенство цели вызова.
    #[test]
    fn priorities_and_call_targets() {
        let priority = CompilationPriority {
            compilation_priority: 7,
            optimization_priority: -2,
        };
        assert_eq!(priority.compilation_priority, 7);
        assert_eq!(priority.optimization_priority, -2);
        let target = CallTarget {
            function_index: 3,
            call_frequency_percent: 80,
        };
        assert_eq!(
            target,
            CallTarget {
                function_index: 3,
                call_frequency_percent: 80
            }
        );
        assert_ne!(
            target,
            CallTarget {
                function_index: 4,
                call_frequency_percent: 80
            }
        );
    }

    /// Имя функции печатается как #индекс:байты или #индекс? без имени.
    #[test]
    fn function_name_display() {
        let named = WasmFunctionName {
            func_index: 2,
            name: b"foo",
        };
        assert_eq!(format!("{named}"), "#2:foo");
        let unnamed = WasmFunctionName {
            func_index: 7,
            name: b"",
        };
        assert_eq!(format!("{unnamed}"), "#7?");
    }

    /// Проверяет имя функции: индекс и байты имени.
    #[test]
    fn function_name() {
        let name = WasmFunctionName {
            func_index: 2,
            name: b"foo",
        };
        assert_eq!(name.func_index, 2);
        assert_eq!(name.name, b"foo");
    }
}
