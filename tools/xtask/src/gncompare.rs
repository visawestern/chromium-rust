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
        .filter(|l| l.starts_with("//"))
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

/// Разделение пропущенных целей по классам причин.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct CauseSplit {
    /// Файл цели вовсе не загружался.
    pub not_loaded: Vec<String>,
    /// Файл загружен, но цель не объявлена.
    pub not_declared: Vec<String>,
    /// Цель объявлена и достижима, но ребро не найдено.
    pub edge_gap: Vec<String>,
}

/// Делит пропущенные цели на классы причин.
///
/// Вход: `oracle` и `mine` - множества достижимых меток; `declared` - множество
/// объявленных меток моего разбора.
/// Выход: три класса пропущенных целей, внутри отсортированы.
/// Зависимости: нет. Побочные эффекты: нет.
pub fn classify_missing(
    oracle: &BTreeSet<String>,
    mine: &BTreeSet<String>,
    declared: &BTreeSet<String>,
) -> CauseSplit {
    let declared_dirs: BTreeSet<&str> = declared
        .iter()
        .map(|l| l.rsplit_once(':').map(|(d, _)| d).unwrap_or(l.as_str()))
        .collect();
    let mut split = CauseSplit::default();
    for label in oracle.difference(mine) {
        let dir = label.rsplit_once(':').map(|(d, _)| d).unwrap_or(label.as_str());
        if !declared_dirs.contains(dir) {
            split.not_loaded.push(label.clone());
        } else if !declared.contains(label) {
            split.not_declared.push(label.clone());
        } else {
            split.edge_gap.push(label.clone());
        }
    }
    split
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
        let text = "WARNING at build arg file\nThe variable \"enable_nacl\" was set as a build argument\nbut never appeared in a declare_args block in any buildfile.\n//a:a\n//b:b(//toolchain:default)\n^----\n\nThe build continued as if that argument was unspecified.\n";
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
    /// Проверяет разделение пропущенного на три класса причин.
    fn missing_is_classified() {
        use super::classify_missing;
        let oracle = set(&["//a:x", "//b:y", "//c:z", "//c:w", "//d:v"]);
        let mine = set(&["//a:other"]);
        let declared = set(&["//a:other", "//b:y", "//c:w"]);
        let split = classify_missing(&oracle, &mine, &declared);
        assert_eq!(split.not_loaded, vec!["//d:v"]);
        assert_eq!(split.not_declared, vec!["//a:x", "//c:z"]);
        assert_eq!(split.edge_gap, vec!["//b:y", "//c:w"]);
    }

    #[test]
    /// Проверяет отсутствие расхождений у одинаковых множеств.
    fn identical_sets_have_no_diffs() {
        let s = set(&["//a:x"]);
        assert!(diff_targets(&s, &s).is_empty());
    }
}
