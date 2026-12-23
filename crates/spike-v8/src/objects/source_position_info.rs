//! `SourcePositionInfo` и его печать (`source-position.h/.cc`) эталона R0.
//!
//! Вход: имя скрипта (если известно), строка и колонка.
//! Выход: строка «<имя:строка:колонка>» или стек через « inlined at ».
//! Зависимости: нет.
//! Побочные эффекты: нет.
//! Handles скрипта/функции моделируются необязательным именем; индексы
//! строки/колонки печатаются с +1, как в эталоне.
//! Безопасности: unsafe нет.

/// Информация о позиции исходника (SourcePositionInfo эталона).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct SourcePositionInfo<'a> {
    /// Имя скрипта; None печатается как unknown.
    pub script_name: Option<&'a str>,
    /// Строка (0-based, печатается +1).
    pub line: i32,
    /// Колонка (0-based, печатается +1).
    pub column: i32,
}

impl std::fmt::Display for SourcePositionInfo<'_> {
    /// Печатает «<имя:строка:колонка>» (operator<< эталона).
    fn fmt(&self, formatter: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(
            formatter,
            "<{}:{}:{}>",
            self.script_name.unwrap_or("unknown"),
            self.line + 1,
            self.column + 1
        )
    }
}

/// Печатает стек позиций через « inlined at » (operator<< для вектора
/// SourcePositionInfo эталона).
///
/// Вход: стек позиций. Выход: строка. Зависимости: [`SourcePositionInfo`].
/// Побочных эффектов нет.
pub fn source_position_info_stack_display(stack: &[SourcePositionInfo<'_>]) -> String {
    let mut result = String::new();
    let mut first = true;
    for position in stack {
        if !first {
            result.push_str(" inlined at ");
        }
        result.push_str(&position.to_string());
        first = false;
    }
    result
}

#[cfg(test)]
mod tests {
    use super::super::source_position_info::*;

    /// Одна позиция: известное и неизвестное имя, индексы +1.
    #[test]
    fn displays_info() {
        let info = SourcePositionInfo {
            script_name: Some("foo"),
            line: 0,
            column: 2,
        };
        assert_eq!(info.to_string(), "<foo:1:3>");
        let unknown = SourcePositionInfo {
            script_name: None,
            line: 1,
            column: 0,
        };
        assert_eq!(unknown.to_string(), "<unknown:2:1>");
    }

    /// Стек позиций соединяется « inlined at ».
    #[test]
    fn displays_stack() {
        let first = SourcePositionInfo {
            script_name: Some("foo"),
            line: 0,
            column: 2,
        };
        let second = SourcePositionInfo {
            script_name: None,
            line: 1,
            column: 0,
        };
        assert_eq!(
            source_position_info_stack_display(&[first, second]),
            "<foo:1:3> inlined at <unknown:2:1>"
        );
        assert_eq!(source_position_info_stack_display(&[]), "");
    }
}
