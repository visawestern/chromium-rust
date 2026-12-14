//! Сводка расхождений между моим разбором GN и настоящим GN по файлам.
//!
//! Сравниваются множества объявленных целей: список настоящего GN
//! (`gn ls //*`, все цели в загруженных GN файлах) и мой (`--declared-out`).
//! Метки с суффиксом цепочки инструментов `//цель(//toolchain:...)` сводятся к
//! одной цели: в GN одна цель живёт в нескольких цепочках, у меня цепочки
//! не моделируются.
//!
//! Результат отсортирован по числу пропущенных целей: сверху файл, который
//! нужно разобрать первым.

use std::collections::{BTreeMap, BTreeSet};

/// Расхождение по одному каталогу файла.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct FileDiff {
    /// Каталог объявления (`//путь` без имени цели).
    pub file: String,
    /// Цели, которые есть у настоящего GN, но не у меня.
    pub missing: Vec<String>,
    /// Цели, которые есть у меня, но не у настоящего GN.
    pub extra: Vec<String>,
}

/// Читает список меток, пропуская строки предупреждений и пустые.
///
/// Вход: `text` — строки меток.
/// Выход: множество меток без суффиксов цепочек инструментов.
/// Зависимости: нет. Побочные эффекты: нет.
pub fn parse_labels(text: &str) -> BTreeSet<String> {
    text.lines()
        .map(str::trim)
        .filter(|l| !l.is_empty())
        .filter(|l| !l.starts_with("WARNING") && !l.starts_with("enable_nacl") && !l.starts_with('^'))
        .map(|l| l.split('(').next().unwrap_or(l).to_string())
        .collect()
}

/// Считает расхождения по каталогам файлов.
///
/// Вход: `oracle`, `mine` — множества меток.
/// Выход: сводка по каталогам, отсортированная по числу пропущенных (по убыванию),
/// затем по числу лишних (по убыванию), затем по имени.
/// Зависимости: нет. Побочные эффекты: нет.
pub fn diff_targets(
    oracle: &BTreeSet<String>,
    mine: &BTreeSet<String>,
) -> Vec<FileDiff> {
    let mut by_file: BTreeMap<String, FileDiff> = BTreeMap::new();
    for label in oracle.difference(mine) {
        let file = label.rsplit_once(':').map(|(f, _)| f).unwrap_or(label).to_string();
        by_file
            .entry(file.clone())
            .or_insert_with(|| FileDiff { file, missing: Vec::new(), extra: Vec::new() })
            .missing
            .push(label.clone());
    }
    for label in mine.difference(oracle) {
        let file = label.rsplit_once(':').map(|(f, _)| f).unwrap_or(label).to_string();
        by_file
            .entry(file.clone())
            .or_insert_with(|| FileDiff { file, missing: Vec::new(), extra: Vec::new() })
            .extra
            .push(label.clone());
    }
    let mut list: Vec<FileDiff> = by_file.into_values().collect();
    list.sort_by(|a, b| {
        b.missing
            .len()
            .cmp(&a.missing.len())
            .then(b.extra.len().cmp(&a.extra.len()))
            .then(a.file.cmp(&b.file))
    });
    list
}

#[cfg(test)]
mod tests {
    use super::{diff_targets, parse_labels};
    use std::collections::BTreeSet;

    /// Создаёт множество меток для проверок.
    fn set(items: &[&str]) -> BTreeSet<String> {
        items.iter().map(|s| s.to_string()).collect()
    }

    /// Проверяет пропуск шума и срезание цепочек инструментов.
    #[test]
    fn parse_skips_noise_and_strips_toolchain() {
        let text = "WARNING at build arg file\n//a:a\n//b:b(//toolchain:default)\n^----\n\n";
        assert_eq!(parse_labels(text), set(&["//a:a", "//b:b"]));
    }

    /// Проверяет группировку расхождений по файлам и порядок.
    #[test]
    fn diff_groups_by_file_and_sorts() {
        let oracle = set(&["//a:x", "//a:y", "//b:z"]);
        let mine = set(&["//a:x", "//c:w"]);
        let diffs = diff_targets(&oracle, &mine);
        assert_eq!(diffs[0].file, "//a");
        assert_eq!(diffs[0].missing, vec!["//a:y"]);
        assert!(diffs[0].extra.is_empty());
        let b = diffs.iter().find(|d| d.file == "//b").unwrap();
        assert_eq!(b.missing, vec!["//b:z"]);
        let c = diffs.iter().find(|d| d.file == "//c").unwrap();
        assert_eq!(c.extra, vec!["//c:w"]);
    }

    /// Проверяет отсутствие расхождений при одинаковых множествах.
    #[test]
    fn identical_sets_have_no_diffs() {
        let s = set(&["//a:x"]);
        assert!(diff_targets(&s, &s).is_empty());
    }
}
