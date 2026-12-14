//! Ворота качества проекта (этап v2.2.6, пункты 2.6.2, 2.6.10–2.6.12).
//!
//! - проверка учёта производных артефактов сборки (`registry/derived.tsv`);
//! - ворота предупреждений: в журнале сборки не должно быть предупреждений;
//! - раздельные показатели полноты и совпадения поведения;
//! - обнаружение неисполненных обязательных проверок;
//! - балл качества по шести критериям правил кодинга §3.

use std::collections::BTreeSet;

use crate::compare::Expected;
use crate::results::CheckResult;

/// Одна запись учёта производного артефакта.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct DerivedEntry {
    /// Путь производного артефакта.
    pub artifact: String,
    /// Исходный файл или схема.
    pub source: String,
    /// Собственный генератор.
    pub generator: String,
}

/// Разбирает учёт производных артефактов.
///
/// Вход: `text` — строки `<артефакт>\t<источник>\t<генератор>`; строки с `#`
/// и пустые пропускаются.
/// Выход: записи.
/// Ошибки: неверное число полей, пустое поле, повтор артефакта.
/// Зависимости: нет. Побочные эффекты: нет.
pub fn parse_derived(text: &str) -> Result<Vec<DerivedEntry>, String> {
    let mut out = Vec::new();
    let mut seen = BTreeSet::new();
    for (n, line) in text.lines().enumerate() {
        if line.trim().is_empty() || line.starts_with('#') {
            continue;
        }
        let fields: Vec<&str> = line.split('\t').collect();
        if fields.len() != 3 || fields.iter().any(|f| f.trim().is_empty()) {
            return Err(format!("строка {}: ожидаются три непустых поля", n + 1));
        }
        if !seen.insert(fields[0].to_string()) {
            return Err(format!("строка {}: повтор артефакта {}", n + 1, fields[0]));
        }
        out.push(DerivedEntry {
            artifact: fields[0].to_string(),
            source: fields[1].to_string(),
            generator: fields[2].to_string(),
        });
    }
    Ok(out)
}

/// Проверяет, что каждый источник производного артефакта есть в реестре эталона.
///
/// Вход: `entries`; `registry_paths` — пути файлов эталона из реестра.
/// Выход: перечень проблем; пустой перечень означает соответствие.
/// Зависимости: [`DerivedEntry`]. Побочные эффекты: нет.
pub fn check_derived_sources(
    entries: &[DerivedEntry],
    registry_paths: &BTreeSet<String>,
) -> Vec<String> {
    let mut problems = Vec::new();
    for entry in entries {
        if !registry_paths.contains(&entry.source) {
            problems.push(format!(
                "источник {} артефакта {} отсутствует в реестре",
                entry.source, entry.artifact
            ));
        }
    }
    problems
}

/// Находит предупреждения в журнале сборки.
///
/// Вход: `log` — журнал.
/// Выход: строки с предупреждениями компилятора или линтера.
/// Зависимости: нет. Побочные эффекты: нет.
pub fn scan_warnings(log: &str) -> Vec<String> {
    log.lines()
        .filter(|line| {
            let trimmed = line.trim_start();
            trimmed.starts_with("warning:") || trimmed.starts_with("warning[")
        })
        .map(|line| line.trim().to_string())
        .collect()
}

/// Раздельные показатели принимаемого среза.
#[derive(Debug, Clone, PartialEq)]
pub struct Metrics {
    /// Всего обязательных случаев.
    pub total: usize,
    /// Исполненных случаев.
    pub executed: usize,
    /// Совпавших с ожиданием случаев.
    pub matched: usize,
    /// Обязательные случаи без результата.
    pub missing: Vec<String>,
    /// Доля полноты: исполненные к обязательным.
    pub fullness: f64,
    /// Доля совпадения поведения: совпавшие к обязательным.
    pub behavior: f64,
}

/// Считает полноту и совпадение поведения по идентификаторам.
///
/// Вход: `expected`; `actual`.
/// Выход: показатели; неисполненные случаи перечислены поименно.
/// Зависимости: [`Expected`], [`CheckResult`]. Побочные эффекты: нет.
pub fn metrics(expected: &Expected, actual: &[CheckResult]) -> Metrics {
    // Сравнение по идентификаторам через тот же разбор, что и ворота сравнения.
    let report_actual: Vec<CheckResult> = actual.to_vec();
    // Ожидания доступны только внутри Expected; сравниваем через общедоступную функцию.
    let comparison = crate::compare::compare(expected, &report_actual);
    let total = expected.len();
    let executed = total - comparison.missing.len();
    let matched = comparison.matched;
    let fullness = if total == 0 { 0.0 } else { executed as f64 / total as f64 };
    let behavior = if total == 0 { 0.0 } else { matched as f64 / total as f64 };
    Metrics {
        total,
        executed,
        matched,
        missing: comparison.missing,
        fullness,
        behavior,
    }
}

/// Одна запись закреплённой зависимости из `Cargo.lock`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct LockPackage {
    /// Имя.
    pub name: String,
    /// Версия.
    pub version: String,
    /// Источник; пустая строка для частей самого проекта.
    pub source: String,
}

/// Разбирает записи пакетов из `Cargo.lock`.
///
/// Вход: `text` — содержимое `Cargo.lock`.
/// Выход: записи пакетов в порядке файла.
/// Ошибки: запись без имени или версии.
/// Зависимости: нет. Побочные эффекты: нет.
pub fn parse_lock(text: &str) -> Result<Vec<LockPackage>, String> {
    let mut out: Vec<LockPackage> = Vec::new();
    let mut in_package = false;
    for line in text.lines() {
        let line = line.trim();
        if line == "[[package]]" {
            in_package = true;
            out.push(LockPackage { name: String::new(), version: String::new(), source: String::new() });
            continue;
        }
        if line.starts_with('[') && line != "[[package]]" {
            in_package = false;
            continue;
        }
        if !in_package {
            continue;
        }
        let Some((key, value)) = line.split_once('=') else { continue };
        let value = value.trim().trim_matches('"').to_string();
        let entry = out.last_mut().expect("запись создана при [[package]]");
        match key.trim() {
            "name" => entry.name = value,
            "version" => entry.version = value,
            "source" => entry.source = value,
            _ => {}
        }
    }
    for (n, p) in out.iter().enumerate() {
        if p.name.is_empty() || p.version.is_empty() {
            return Err(format!("запись пакета {} без имени или версии", n + 1));
        }
    }
    Ok(out)
}

/// Проверяет происхождение зависимостей: всё из общего хранилища библиотек
/// Раста, иначе источник должен быть в разрешённом списке.
///
/// Вход: `packages`; `allowed_sources` — разрешённые нерегистрируемые источники.
/// Выход: перечень нарушений; пусто означает соответствие.
/// Зависимости: [`LockPackage`]. Побочные эффекты: нет.
pub fn check_provenance(packages: &[LockPackage], allowed_sources: &[String]) -> Vec<String> {
    let mut problems = Vec::new();
    for p in packages {
        if p.source.is_empty() {
            // Часть самого проекта.
            continue;
        }
        let registry = p.source.starts_with("registry+https://github.com/rust-lang/crates.io-index");
        if !registry && !allowed_sources.contains(&p.source) {
            problems.push(format!(
                "{} {}: источник {} не разрешён",
                p.name, p.version, p.source
            ));
        }
    }
    problems
}

/// Проверяет уникальность имён в настройках целевой сборки.
///
/// Вход: `text` — строки `<имя>\t<значение>`; `#` и пустые пропускаются.
/// Выход: число настроек, если все имена уникальны.
/// Ошибки: повтор имени с перечнем повторов.
/// Зависимости: нет. Побочные эффекты: нет.
pub fn check_args_unique(text: &str) -> Result<usize, String> {
    let mut seen: BTreeSet<&str> = BTreeSet::new();
    let mut duplicates: Vec<&str> = Vec::new();
    let mut count = 0;
    for line in text.lines() {
        if line.trim().is_empty() || line.starts_with('#') {
            continue;
        }
        let name = line.split('\t').next().unwrap_or("").trim();
        if name.is_empty() {
            return Err(format!("настройка без имени: {line}"));
        }
        if !seen.insert(name) {
            duplicates.push(name);
        }
        count += 1;
    }
    if duplicates.is_empty() {
        Ok(count)
    } else {
        duplicates.sort_unstable();
        duplicates.dedup();
        Err(format!("повторяются настройки: {duplicates:?}"))
    }
}

/// Сверяет развёрнутый реестр с исходным реестром решений.
///
/// Вход: `registry_text` — строки [`crate::libs::Row`]; `expanded_text` — строки
/// [`crate::expand::Expanded`].
/// Выход: число исходных решений и число развёрнутых записей.
/// Ошибки: разбор не удался либо нарушены связи (родитель, имя, решение, повторы).
/// Зависимости: [`crate::libs::parse_tsv`], [`crate::expand::parse_tsv`], [`crate::expand::verify`].
/// Побочные эффекты: нет.
pub fn check_expanded_links(
    registry_text: &str,
    expanded_text: &str,
) -> Result<(usize, usize), String> {
    let rows = crate::libs::parse_tsv(registry_text)?;
    let expanded = crate::expand::parse_tsv(expanded_text)?;
    let summary = crate::expand::verify(&rows, &expanded)?;
    Ok((rows.len(), summary.total))
}

/// Свидетельство качества одного пункта по шести критериям правил §3.
#[derive(Debug, Clone, PartialEq)]
pub struct QualityItem {
    /// Идентификатор пункта.
    pub id: String,
    /// Доли выполнения критериев К1–К6, каждая от 0 до 1.
    pub k: [f64; 6],
}

/// Считает балл качества пункта по формуле правил кодинга §3.3.
///
/// Вход: `item`.
/// Выход: балл `25*К1 + 20*К2 + 20*К3 + 15*К4 + 10*К5 + 10*К6`.
/// Ошибки: доля вне пределов 0..=1.
/// Зависимости: нет. Побочные эффекты: нет.
pub fn quality_score(item: &QualityItem) -> Result<f64, String> {
    for (i, k) in item.k.iter().enumerate() {
        if !(0.0..=1.0).contains(k) {
            return Err(format!(
                "{}: доля критерия К{} вне пределов 0..=1: {k}",
                item.id,
                i + 1
            ));
        }
    }
    let weights = [25.0, 20.0, 20.0, 15.0, 10.0, 10.0];
    Ok(weights.iter().zip(item.k.iter()).map(|(w, k)| w * k).sum())
}

#[cfg(test)]
mod tests {
    use super::{
        check_derived_sources, metrics, parse_derived, quality_score, scan_warnings, QualityItem,
    };
    use crate::compare::parse_expected;
    use crate::results::CheckResult;
    use std::collections::BTreeSet;

    /// Проверяет уникальность имён настроек и отказ на повторе.
    #[test]
    fn args_uniqueness() {
        use super::check_args_unique;
        assert_eq!(check_args_unique("a\t1\nb\t2\n").unwrap(), 2);
        assert!(check_args_unique("a\t1\na\t2\n").is_err());
        assert_eq!(check_args_unique("# c\n\n").unwrap(), 0);
    }

    /// Проверяет сверку развёрнутого реестра с исходным.
    #[test]
    fn expanded_links() {
        use super::check_expanded_links;
        let registry = "1\tblink/renderer/core\tда\t\n";
        let expanded = "1\tblink/renderer/core\tthird_party/blink/renderer/core/css\tда\n";
        let (rows, links) = check_expanded_links(registry, expanded).unwrap();
        assert_eq!((rows, links), (1, 1));
        let wrong = "1\tblink/renderer/core\tthird_party/blink/renderer/core/css\tнет\n";
        assert!(check_expanded_links(registry, wrong).is_err());
        assert!(check_expanded_links(registry, "").is_err(), "обязательная строка без записей");
    }

    /// Проверяет разбор учёта производных артефактов и сверку источников.
    #[test]
    fn derived_accounting() {
        assert!(parse_derived("# комментарий\n").unwrap().is_empty());
        let text = "out/gen/x.cc\tsrc/x.mojom\tgen_mojom\n";
        let entries = parse_derived(text).unwrap();
        assert_eq!(entries.len(), 1);
        assert_eq!(entries[0].generator, "gen_mojom");
        assert!(parse_derived("a\tb\n").is_err());
        assert!(parse_derived("a\tb\tc\na\td\te\n").is_err());
        let registry: BTreeSet<String> = ["src/x.mojom".to_string()].into();
        assert!(check_derived_sources(&entries, &registry).is_empty());
        let missing: BTreeSet<String> = ["other".to_string()].into();
        assert_eq!(check_derived_sources(&entries, &missing).len(), 1);
    }

    /// Проверяет поиск предупреждений в журнале сборки.
    #[test]
    fn warnings_gate() {
        let log = "Compiling xtask\nwarning: unused variable `x`\nFinished\n";
        assert_eq!(scan_warnings(log).len(), 1);
        assert!(scan_warnings("Compiling xtask\nFinished\n").is_empty());
    }

    /// Проверяет раздельные показатели полноты и совпадения поведения.
    #[test]
    fn separate_metrics() {
        let expected = parse_expected("a\tpassed\nb\tpassed\nc\tfailed\n").unwrap();
        let actual = vec![
            CheckResult::new("a", "p", crate::results::Status::Passed, ""),
            CheckResult::new("b", "p", crate::results::Status::Failed, ""),
        ];
        let m = metrics(&expected, &actual);
        assert_eq!(m.total, 3);
        assert_eq!(m.executed, 2);
        assert_eq!(m.matched, 1);
        assert_eq!(m.missing, vec!["c"]);
        assert!((m.fullness - 2.0 / 3.0).abs() < 1e-9);
        assert!((m.behavior - 1.0 / 3.0).abs() < 1e-9);
    }

    /// Проверяет разбор Cargo.lock и контроль происхождения зависимостей.
    #[test]
    fn lock_provenance() {
        use super::{check_provenance, parse_lock};
        let lock = "version = 4\n\n[[package]]\nname = \"xtask\"\nversion = \"0.1.0\"\n\n[[package]]\nname = \"serde\"\nversion = \"1.0.0\"\nsource = \"registry+https://github.com/rust-lang/crates.io-index\"\n\n[[package]]\nname = \"evil\"\nversion = \"0.1.0\"\nsource = \"git+https://example.com/evil.git\"\n";
        let packages = parse_lock(lock).unwrap();
        assert_eq!(packages.len(), 3);
        assert_eq!(packages[0].source, "");
        assert!(check_provenance(&packages, &[]).len() == 1);
        let allowed = vec!["git+https://example.com/evil.git".to_string()];
        assert!(check_provenance(&packages, &allowed).is_empty());
    }

    /// Проверяет формулу балла качества по шести критериям.
    #[test]
    fn quality_formula() {
        let item = QualityItem { id: "x".into(), k: [1.0, 1.0, 1.0, 1.0, 1.0, 1.0] };
        assert_eq!(quality_score(&item).unwrap(), 100.0);
        let item = QualityItem { id: "x".into(), k: [0.96, 0.96, 0.96, 0.96, 0.96, 0.96] };
        assert!((quality_score(&item).unwrap() - 96.0).abs() < 1e-9);
        let bad = QualityItem { id: "x".into(), k: [1.1, 0.0, 0.0, 0.0, 0.0, 0.0] };
        assert!(quality_score(&bad).is_err());
    }
}
