//! Разбор GN-файлов эталона и граф модулей (этап v2.2.4).
//!
//! Части: [`lexer`] — знаки языка; [`parser`] — дерево записей; [`eval`] —
//! значения и условия; [`graph`] — обход дерева эталона и граф зависимостей.
//! Поддерживается документированное подмножество GN; всё вне его попадает в
//! отчёт неизвестных мест графа, а не теряется молча.

pub mod analyze;
pub mod defaults;
pub mod eval;
pub mod graph;
pub mod idl;
pub mod labels;
pub mod lexer;
pub mod mojom;
pub mod parser;
pub mod proto;
pub mod walk;
