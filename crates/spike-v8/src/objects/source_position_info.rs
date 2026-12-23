//! `SourcePositionInfo`, печать `SourcePosition` и JSON
//! (`source-position.h/.cc`) эталона R0.
//!
//! Вход: имя скрипта (если известно), строка и колонка либо сырая позиция.
//! Выход: строка «<имя:строка:колонка>», стек через « inlined at », JSON или
//! текстовое представление позиции.
//! Зависимости: [`super::source_position_offsets`].
//! Побочные эффекты: нет.
//! Handles скрипта/функции моделируются необязательным именем; индексы
//! строки/колонки печатаются с +1, как в эталоне.
//! Безопасности: unsafe нет.

use super::source_position_offsets::{
    source_position_external_file_id, source_position_external_line,
    source_position_inlining_id, source_position_is_external, source_position_is_inlined,
    source_position_script_offset,
};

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

/// JSON-представление позиции (SourcePosition::PrintJson эталона).
///
/// Вход: сырое значение. Выход: строка с line/fileId/inliningId для внешней
/// или scriptOffset/inliningId для JavaScript. Зависимости:
/// [`source_position_is_external`], [`source_position_external_line`],
/// [`source_position_external_file_id`], [`source_position_inlining_id`],
/// [`source_position_script_offset`]. Побочных эффектов нет.
pub fn source_position_print_json(raw: i64) -> String {
    if source_position_is_external(raw) {
        format!(
            "{{ \"line\" : {},   \"fileId\" : {},   \"inliningId\" : {}}}",
            source_position_external_line(raw),
            source_position_external_file_id(raw),
            source_position_inlining_id(raw)
        )
    } else {
        format!(
            "{{ \"scriptOffset\" : {},   \"inliningId\" : {}}}",
            source_position_script_offset(raw),
            source_position_inlining_id(raw)
        )
    }
}

/// Печать позиции (operator<< для SourcePosition эталона) как строка.
///
/// Вход: сырое значение. Выход: «<inlined(id):…>» или «<not inlined:…>» с
/// line/fileId либо scriptOffset. Зависимости: [`source_position_is_inlined`],
/// [`source_position_is_external`], декодеры полей. Побочных эффектов нет.
pub fn source_position_display(raw: i64) -> String {
    let prefix = if source_position_is_inlined(raw) {
        format!("<inlined({}):", source_position_inlining_id(raw))
    } else {
        String::from("<not inlined:")
    };
    if source_position_is_external(raw) {
        format!(
            "{}{}, {}>",
            prefix,
            source_position_external_line(raw),
            source_position_external_file_id(raw)
        )
    } else {
        format!("{}{}>", prefix, source_position_script_offset(raw))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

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
