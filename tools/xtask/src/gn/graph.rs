//! Построение графа модулей из дерева GN эталона.
//!
//! Обход начинается с файлов `BUILD.gn` основного хранилища R0; каталоги
//! вложенных хранилищ пропускаются (у них собственный мир GN). Каждая
//! объявленная цель получает постоянную метку `//путь:имя`; рёбра берутся из
//! списков `deps` и `public_deps` после вычисления условий с настройками
//! целевой сборки. Для каждого ребра сохраняется условие-страж, при котором
//! оно возникло, поэтому общие и платформенные зависимости различаются по
//! записи, а не на глаз.
//!
//! Что разворачивается: `template` с последующим вызовом, `foreach`,
//! `import` файлов GNI, `if`/`else` при известных значениях настроек.
//!
//! Что не разворачивается и записывается в отчёт неизвестных мест: вызов
//! шаблона до его объявления, функции вычисления значений, неизвестные
//! переменные в условиях, вызовы `action`-подобных целей без явного списка
//! зависимостей.

use std::collections::{BTreeMap, BTreeSet};
use std::path::Path;

use crate::gn::eval::Env;

/// Ребро графа зависимостей.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Edge {
    /// Метка цели-источника.
    pub from: String,
    /// Метка цели-получателя.
    pub to: String,
    /// Условие-страж, при котором возникло ребро; пусто для безусловного.
    pub guard: String,
    /// Цель-получатель объявлена в разобранном дереве.
    pub declared: bool,
    /// Вид зависимости: `deps`, `public_deps` или `data_deps`.
    pub kind: String,
}

/// Неизвестное место, требующее ручного решения.
#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord)]
pub struct Unresolved {
    /// Файл эталона, где встретилось.
    pub file: String,
    /// Условие-страж в этот момент.
    pub guard: String,
    /// Что именно не развёрнуто.
    pub what: String,
}

/// Итог построения графа.
#[derive(Debug, Default)]
pub struct Graph {
    /// Все объявленные цели.
    pub targets: BTreeSet<String>,
    /// Достижимые от корневой цели.
    pub reachable: BTreeSet<String>,
    /// Все рёбра.
    pub edges: Vec<Edge>,
    /// Не развёрнутые места и число повторов каждого.
    pub unresolved: BTreeMap<Unresolved, usize>,
    /// Разобранных файлов GN и GNI.
    pub files_parsed: usize,
    /// Попаданий в кэш импортов.
    pub import_hits: usize,
    /// Промахов кэша импортов.
    pub import_misses: usize,
    /// Импортов без кэша из-за большого контекста.
    pub import_uncached: usize,
    /// Вид каждой объявленной цели по метке.
    pub target_kinds: BTreeMap<String, String>,
}

impl Graph {
    /// Записывает рёбра: `<источник>\t<страж>\t<получатель>\t<вид>`.
    pub fn edges_tsv(&self) -> String {
        let mut out = String::new();
        for e in &self.edges {
            out.push_str(&format!("{}\t{}\t{}\t{}\n", e.from, e.guard, e.to, e.kind));
        }
        out
    }

    /// Записывает неизвестные места: `<повторов>\t<файл>\t<страж>\t<что>`.
    pub fn unresolved_tsv(&self) -> String {
        let mut out = String::new();
        for (u, count) in &self.unresolved {
            out.push_str(&format!("{count}\t{}\t{}\t{}\n", u.file, u.guard, u.what));
        }
        out
    }
}

/// Итоги графа по условиям-стражам рёбер.
#[derive(Debug, Default, Clone, PartialEq, Eq)]
pub struct EdgeSummary {
    /// Всего рёбер.
    pub total: usize,
    /// Рёбер без условия: общие для всех платформ.
    pub common: usize,
    /// Рёбер под платформенными условиями по имени условия.
    pub platform: BTreeMap<String, usize>,
    /// Рёбер в цели, не объявленные в разобранном дереве.
    pub undeclared: usize,
}

/// Имена платформенных условий GN.
const PLATFORM_MARKERS: &[&str] = &[
    "is_mac",
    "is_apple",
    "is_win",
    "is_linux",
    "is_android",
    "is_ios",
    "is_chromeos",
    "is_fuchsia",
    "is_posix",
    "target_os",
    "host_os",
    "is_castos",
];

/// Разбирает запись рёбер обратно из текста [`Graph::edges_tsv`].
///
/// Вход: `text` — строки `<источник>\t<страж>\t<получатель>`.
/// Выход: рёбра.
/// Ошибки: строка с неверным числом полей.
/// Побочные эффекты: нет.
pub fn parse_edges(text: &str) -> Result<Vec<Edge>, String> {
    let mut out = Vec::new();
    for (n, line) in text.lines().enumerate() {
        if line.trim().is_empty() {
            continue;
        }
        let fields: Vec<&str> = line.split('\t').collect();
        if fields.len() != 3 && fields.len() != 4 {
            return Err(format!("строка {}: неверное число полей", n + 1));
        }
        out.push(Edge {
            from: fields[0].to_string(),
            guard: fields[1].to_string(),
            to: fields[2].to_string(),
            declared: true,
            kind: fields.get(3).unwrap_or(&"deps").to_string(),
        });
    }
    Ok(out)
}

/// Делит рёбра на общие и платформенные по условию-стражу.
///
/// Вход: `edges` — рёбра графа.
/// Выход: итоги.
/// Зависимости: [`PLATFORM_MARKERS`]. Побочные эффекты: нет.
pub fn summarize_edges(edges: &[Edge]) -> EdgeSummary {
    let mut summary = EdgeSummary { total: edges.len(), ..EdgeSummary::default() };
    for e in edges {
        if !e.declared {
            summary.undeclared += 1;
        }
        if e.guard.is_empty() {
            summary.common += 1;
            continue;
        }
        match PLATFORM_MARKERS.iter().find(|m| e.guard.contains(**m)) {
            Some(marker) => *summary.platform.entry((*marker).to_string()).or_insert(0) += 1,
            None => summary.common += 1,
        }
    }
    summary
}

/// Собирает граф зависимостей по дереву эталона.
///
/// Как и настоящий GN, загружаются только файлы, достижимые от корневой
/// цели: `//chrome:chrome` для первой целевой сборки. Прочие файлы дерева
/// (например, оболочки чужих систем) не исполняются и в граф не попадают.
///
/// Вход: `root` — корень основного хранилища R0; `args` — значения настроек
/// целевой сборки (например, `is_mac = true`); `anchor` — метка корневой цели.
/// Выход: граф.
/// Ошибки: дерево не читается, файл GN не разбирается, у корневой цели нет файла.
/// Зависимости: [`parse_file`], [`eval_expr`].
/// Побочные эффекты: читает дерево эталона.
pub fn build_graph(root: &Path, args: &Env, anchor: &str) -> Result<Graph, String> {
    let mut evaluator = crate::gn::walk::Evaluator::new(root);
    evaluator.load_from_anchor(anchor, args)?;
    Ok(evaluator.finish())
}

#[cfg(test)]
mod tests;

