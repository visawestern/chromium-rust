//! Анализ графа GN: виды зависимостей, генераторы, связные группы и
//! замкнутые графы спайков этапа v2.3 (пункты 2.4.4–2.4.12 плана).
//!
//! Все функции чистые: вход — рёбра и виды целей уже построенного графа,
//! выход — множества и счётчики для отчёта. Классификации операционные
//! и документированы у каждой функции.

use crate::gn::graph::Edge;
use std::collections::{BTreeMap, BTreeSet, VecDeque};

/// Виды целей, производящих файлы на этапе сборки.
pub const GENERATOR_KINDS: &[&str] =
    &["action", "action_foreach", "copy", "generated_file", "bundle_data"];

/// Границы спайков v2.3 в терминах префиксов каталогов графа GN.
pub const SPIKES: &[(&str, &[&str])] = &[
    ("gpui", &[]),
    ("system", &["//base", "//mojo/public", "//ipc", "//sandbox"]),
    ("v8", &["//v8"]),
    ("blink", &["//third_party/blink"]),
];

/// Считает рёбра по видам зависимости.
///
/// Вход: `edges`.
/// Выход: вид → число рёбер.
/// Зависимости: нет. Побочные эффекты: нет.
pub fn edges_by_kind(edges: &[Edge]) -> BTreeMap<String, usize> {
    let mut out: BTreeMap<String, usize> = BTreeMap::new();
    for e in edges {
        *out.entry(e.kind.clone()).or_insert(0) += 1;
    }
    out
}

/// Цели, достижимые только через `data_deps` (время выполнения).
///
/// Вход: `edges`.
/// Выход: метки, у которых есть входящее ребро `data_deps` и нет ни одного
/// входящего ребра `deps`/`public_deps` в графе.
/// Зависимости: нет. Побочные эффекты: нет.
pub fn runtime_only_targets(edges: &[Edge]) -> BTreeSet<String> {
    let mut linked: BTreeSet<String> = BTreeSet::new();
    let mut runtime: BTreeSet<String> = BTreeSet::new();
    for e in edges {
        if e.kind == "data_deps" {
            runtime.insert(e.to.clone());
        } else {
            linked.insert(e.to.clone());
        }
    }
    runtime.difference(&linked).cloned().collect()
}

/// Цели-генераторы по видам целей.
///
/// Вход: `kinds` — метка → вид.
/// Выход: метки целей с видами из [`GENERATOR_KINDS`].
/// Зависимости: [`GENERATOR_KINDS`]. Побочные эффекты: нет.
pub fn generator_targets(kinds: &BTreeMap<String, String>) -> BTreeSet<String> {
    kinds
        .iter()
        .filter(|(_, k)| GENERATOR_KINDS.contains(&k.as_str()))
        .map(|(label, _)| label.clone())
        .collect()
}

/// Генераторы по префиксам каталогов (первые два компонента пути).
///
/// Вход: `kinds` — метка → вид.
/// Выход: префикс каталога → число генераторов.
/// Зависимости: [`generator_targets`]. Побочные эффекты: нет.
pub fn generators_by_dir(kinds: &BTreeMap<String, String>) -> BTreeMap<String, usize> {
    let mut out: BTreeMap<String, usize> = BTreeMap::new();
    for label in generator_targets(kinds) {
        let dir = label.rsplit_once(':').map(|(d, _)| d).unwrap_or(&label);
        let mut parts = dir.split('/').filter(|p| !p.is_empty());
        let first = parts.next().unwrap_or("");
        let second = parts.next().unwrap_or("");
        let prefix = if second.is_empty() {
            format!("//{first}")
        } else {
            format!("//{first}/{second}")
        };
        *out.entry(prefix).or_insert(0) += 1;
    }
    out
}

/// Достижимые из заданного множества целей по рёбрам графа.
///
/// Вход: `edges`; `roots` — стартовые метки.
/// Выход: все достижимые метки, включая сами корни.
/// Зависимости: нет. Побочные эффекты: нет.
pub fn reachable_from(edges: &[Edge], roots: &BTreeSet<String>) -> BTreeSet<String> {
    let mut adjacency: BTreeMap<&str, Vec<&str>> = BTreeMap::new();
    for e in edges {
        adjacency.entry(e.from.as_str()).or_default().push(e.to.as_str());
    }
    let mut seen: BTreeSet<String> = BTreeSet::new();
    let mut queue: VecDeque<String> = VecDeque::new();
    for r in roots {
        if seen.insert(r.clone()) {
            queue.push_back(r.clone());
        }
    }
    while let Some(cur) = queue.pop_front() {
        if let Some(nexts) = adjacency.get(cur.as_str()) {
            for next in nexts {
                if seen.insert((*next).to_string()) {
                    queue.push_back((*next).to_string());
                }
            }
        }
    }
    seen
}

/// Признак тестовой метки по каталогу или имени (эвристика отчёта 2.4.6).
///
/// Вход: `label`.
/// Выход: истина, если любой компонент каталога содержит `test` или имя
/// цели содержит `test`.
/// Зависимости: нет. Побочные эффекты: нет.
pub fn is_test_label(label: &str) -> bool {
    label.to_lowercase().contains("test")
}

/// Цели, достижимые только через тестовые цели.
///
/// Вход: edges.
/// Выход: нетестовые метки, у которых нет пути от продуктовых корней
/// (нетестовые метки без входящих рёбер), избегающего тестовых целей.
/// Зависимости: is_test_label. Побочные эффекты: нет.
pub fn test_only_targets(edges: &[Edge]) -> BTreeSet<String> {
    let mut nodes: BTreeSet<String> = BTreeSet::new();
    let mut has_incoming: BTreeSet<String> = BTreeSet::new();
    let mut adjacency: BTreeMap<&str, Vec<&str>> = BTreeMap::new();
    for e in edges {
        nodes.insert(e.from.clone());
        nodes.insert(e.to.clone());
        has_incoming.insert(e.to.clone());
        adjacency.entry(e.from.as_str()).or_default().push(e.to.as_str());
    }
    let mut product: BTreeSet<String> = BTreeSet::new();
    let mut queue: VecDeque<String> = VecDeque::new();
    for node in &nodes {
        if !is_test_label(node) && !has_incoming.contains(node) && product.insert(node.clone()) {
            queue.push_back(node.clone());
        }
    }
    while let Some(cur) = queue.pop_front() {
        if let Some(nexts) = adjacency.get(cur.as_str()) {
            for next in nexts {
                if !is_test_label(next) && product.insert((*next).to_string()) {
                    queue.push_back((*next).to_string());
                }
            }
        }
    }
    nodes.difference(&product).filter(|l| !is_test_label(l)).cloned().collect()
}

/// Сильно связные группы целей размером больше одной.
///
/// Вход: `edges`.
/// Выход: группы меток, отсортированные по размеру убыванию, затем по первой
/// метке. Алгоритм Косарaju (итеративный полный обход обеих ориентаций).
/// Зависимости: нет. Побочные эффекты: нет.
pub fn strongly_connected_groups(edges: &[Edge]) -> Vec<BTreeSet<String>> {
    let mut nodes: BTreeSet<&str> = BTreeSet::new();
    let mut forward: BTreeMap<&str, Vec<&str>> = BTreeMap::new();
    let mut backward: BTreeMap<&str, Vec<&str>> = BTreeMap::new();
    for e in edges {
        nodes.insert(e.from.as_str());
        nodes.insert(e.to.as_str());
        forward.entry(e.from.as_str()).or_default().push(e.to.as_str());
        backward.entry(e.to.as_str()).or_default().push(e.from.as_str());
    }
    // Первый проход: порядок завершения обхода в глубину.
    let mut visited: BTreeSet<&str> = BTreeSet::new();
    let mut order: Vec<&str> = Vec::new();
    for start in &nodes {
        if visited.contains(start) {
            continue;
        }
        let mut stack: Vec<(&str, bool)> = vec![(start, false)];
        while let Some((node, expanded)) = stack.pop() {
            if expanded {
                order.push(node);
                continue;
            }
            if !visited.insert(node) {
                continue;
            }
            stack.push((node, true));
            if let Some(nexts) = forward.get(node) {
                for next in nexts {
                    if !visited.contains(next) {
                        stack.push((next, false));
                    }
                }
            }
        }
    }
    // Второй проход: группы на транспонированном графе в обратном порядке.
    let mut assigned: BTreeSet<&str> = BTreeSet::new();
    let mut groups: Vec<BTreeSet<String>> = Vec::new();
    for start in order.iter().rev() {
        if assigned.contains(start) {
            continue;
        }
        let mut group: BTreeSet<String> = BTreeSet::new();
        let mut stack: Vec<&str> = vec![start];
        assigned.insert(start);
        while let Some(node) = stack.pop() {
            group.insert(node.to_string());
            if let Some(nexts) = backward.get(node) {
                for next in nexts {
                    if assigned.insert(next) {
                        stack.push(next);
                    }
                }
            }
        }
        if group.len() > 1 {
            groups.push(group);
        }
    }
    groups.sort_by(|a, b| b.len().cmp(&a.len()).then_with(|| a.iter().cmp(b.iter())));
    groups
}

/// Замыкание префиксов каталогов внутри себя и его внешняя граница.
///
/// Вход: `edges`; `prefixes` — префиксы каталогов вида `//base` (цель под
/// префиксом: сама метка, `префикс:имя` или `префикс/…`).
/// Выход: (метки под префиксами, достижимые внутри префиксов из целей под
/// префиксами, метки вне префиксов с ребром из замыкания).
/// Зависимости: нет. Побочные эффекты: нет.
pub fn prefix_closure(
    edges: &[Edge],
    prefixes: &[&str],
) -> (BTreeSet<String>, BTreeSet<String>) {
    let matches = |label: &str| {
        prefixes.iter().any(|p| {
            label == *p
                || label.starts_with(&format!("{p}:"))
                || label.starts_with(&format!("{p}/"))
        })
    };
    let mut adjacency: BTreeMap<&str, Vec<&str>> = BTreeMap::new();
    for e in edges {
        adjacency.entry(e.from.as_str()).or_default().push(e.to.as_str());
    }
    // Корни: все метки под префиксами из графа; обход не выходит за префиксы.
    let mut closure: BTreeSet<String> = BTreeSet::new();
    let mut queue: VecDeque<String> = VecDeque::new();
    for e in edges {
        for label in [&e.from, &e.to] {
            if matches(label) && closure.insert(label.clone()) {
                queue.push_back(label.clone());
            }
        }
    }
    while let Some(cur) = queue.pop_front() {
        if let Some(nexts) = adjacency.get(cur.as_str()) {
            for next in nexts {
                if matches(next) && closure.insert((*next).to_string()) {
                    queue.push_back((*next).to_string());
                }
            }
        }
    }
    let mut boundary: BTreeSet<String> = BTreeSet::new();
    for e in edges {
        if closure.contains(&e.from) && !matches(&e.to) {
            boundary.insert(e.to.clone());
        }
    }
    (closure, boundary)
}

/// Строит текстовый отчёт анализа графа (пункты 2.4.4–2.4.12).
///
/// Вход: `edges`; `kinds` — метка → вид цели.
/// Выход: строки отчёта с табуляцией.
/// Зависимости: все функции модуля. Побочные эффекты: нет.
pub fn report(edges: &[Edge], kinds: &BTreeMap<String, String>) -> String {
    let mut out = String::new();
    let by_kind = edges_by_kind(edges);
    for (kind, count) in &by_kind {
        out.push_str(&format!("рёбра {kind}\t{count}\n"));
    }
    out.push_str(&format!("runtime-only цели\t{}\n", runtime_only_targets(edges).len()));
    let generators = generator_targets(kinds);
    let into_generators = edges.iter().filter(|e| generators.contains(&e.to)).count();
    out.push_str(&format!("генераторов\t{}\n", generators.len()));
    out.push_str(&format!("рёбер в генераторы\t{into_generators}\n"));
    let mut gen_kinds: BTreeMap<String, usize> = BTreeMap::new();
    for label in &generators {
        if let Some(k) = kinds.get(label) {
            *gen_kinds.entry(k.clone()).or_insert(0) += 1;
        }
    }
    for (kind, count) in &gen_kinds {
        out.push_str(&format!("генераторы {kind}\t{count}\n"));
    }
    let v8_generators = generators.iter().filter(|l| l.starts_with("//v8")).count();
    out.push_str(&format!("генераторы v8\t{v8_generators}\n"));
    out.push_str(&format!("test-only цели\t{}\n", test_only_targets(edges).len()));
    let by_dir = generators_by_dir(kinds);
    let mut top_dirs: Vec<(&String, &usize)> = by_dir.iter().collect();
    top_dirs.sort_by(|a, b| b.1.cmp(a.1).then_with(|| a.0.cmp(b.0)));
    for (dir, count) in top_dirs.iter().take(15) {
        out.push_str(&format!("генераторы каталог {dir}\t{count}\n"));
    }
    let groups = strongly_connected_groups(edges);
    let largest = groups.first().map(|g| g.len()).unwrap_or(0);
    out.push_str(&format!("связных групп\t{}\n", groups.len()));
    out.push_str(&format!("крупнейшая связная группа\t{largest}\n"));
    for (name, prefixes) in SPIKES {
        if prefixes.is_empty() {
            out.push_str(&format!("спайк {name} в графе\t0\n"));
            continue;
        }
        let (closure, boundary) = prefix_closure(edges, prefixes);
        out.push_str(&format!("спайк {name} замкнуто\t{}\n", closure.len()));
        out.push_str(&format!("спайк {name} наружу\t{}\n", boundary.len()));
    }
    let gen_closure = reachable_from(edges, &generators);
    out.push_str(&format!("спайк generators замкнуто\t{}\n", gen_closure.len()));
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Собирает тестовое ребро с пустым стражем.
    fn edge(from: &str, to: &str, kind: &str) -> Edge {
        Edge {
            from: from.into(),
            to: to.into(),
            guard: String::new(),
            declared: true,
            kind: kind.into(),
        }
    }

    /// Проверяет счётчики видов рёбер и runtime-only множество.
    #[test]
    fn kinds_and_runtime_only() {
        let edges = vec![
            edge("//:a", "//:b", "deps"),
            edge("//:a", "//:c", "data_deps"),
            edge("//:x", "//:c", "public_deps"),
            edge("//:a", "//:d", "data_deps"),
        ];
        let by_kind = edges_by_kind(&edges);
        assert_eq!(by_kind.get("deps"), Some(&1));
        assert_eq!(by_kind.get("data_deps"), Some(&2));
        assert_eq!(runtime_only_targets(&edges), BTreeSet::from(["//:d".to_string()]));
    }

    /// Проверяет выбор генераторов и их группировку по каталогам.
    #[test]
    fn generators_grouped_by_dir() {
        let kinds: BTreeMap<String, String> = [
            ("//a/b:gen1".to_string(), "action".to_string()),
            ("//a/b/c:gen2".to_string(), "copy".to_string()),
            ("//a/lib".to_string(), "source_set".to_string()),
            ("//v8/src:gen3".to_string(), "generated_file".to_string()),
        ]
        .into_iter()
        .collect();
        let gens = generator_targets(&kinds);
        assert_eq!(gens.len(), 3);
        let by_dir = generators_by_dir(&kinds);
        assert_eq!(by_dir.get("//a/b"), Some(&2));
        assert_eq!(by_dir.get("//v8/src"), Some(&1));
    }

    /// Проверяет сильно связные группы и замыкание префикса с границей.
    #[test]
    fn scc_and_prefix_closure() {
        let edges = vec![
            edge("//a:x", "//a:y", "deps"),
            edge("//a:y", "//a:z", "deps"),
            edge("//a:z", "//a:x", "deps"),
            edge("//a:x", "//out:w", "deps"),
            edge("//b:solo", "//a:x", "deps"),
        ];
        let groups = strongly_connected_groups(&edges);
        assert_eq!(groups.len(), 1);
        assert_eq!(groups[0].len(), 3);
        assert!(groups[0].contains("//a:x"));
        let (closure, boundary) = prefix_closure(&edges, &["//a"]);
        assert_eq!(closure.len(), 3);
        assert_eq!(boundary, BTreeSet::from(["//out:w".to_string()]));
    }


    /// Проверяет test-only множество на малом графе.
    #[test]
    fn test_only_targets_detected() {
        let edges = vec![
            edge("//app:test_main", "//lib:helper", "deps"),
            edge("//app:main", "//lib:core", "deps"),
            edge("//lib:helper", "//lib:core", "deps"),
        ];
        let only = test_only_targets(&edges);
        assert_eq!(only, BTreeSet::from(["//lib:helper".to_string()]));
    }
}
