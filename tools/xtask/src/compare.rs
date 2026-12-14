//! Сравнение фактических результатов проверок с независимыми ожидаемыми значениями.
//!
//! Независимый источник ожидаемого результата: файл ожиданий
//! `<идент>\t<ожидаемое состояние>`, созданный по эталону или утверждённой
//! спецификации. Брать ожидания из результатов собственной реализации запрещено
//! правилами кодинга §1.

use std::collections::BTreeMap;

use crate::results::{CheckResult, Status};

/// Ожидаемые состояния по идентификаторам проверок.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Expected {
    map: BTreeMap<String, Status>,
}

impl Expected {
    /// Число ожидаемых проверок.
    pub fn len(&self) -> usize {
        self.map.len()
    }

    /// Пусто ли множество ожиданий.
    pub fn is_empty(&self) -> bool {
        self.map.is_empty()
    }
}

/// Разбирает файл ожиданий.
///
/// Вход: `text` — строки `<идент>\t<состояние>`; пустые строки и строки,
/// начинающиеся со знака `#`, пропускаются.
/// Выход: множество ожиданий.
/// Ошибки: неверная строка либо повторяющийся идентификатор.
/// Зависимости: [`Status::parse`]. Побочные эффекты: нет.
pub fn parse_expected(text: &str) -> Result<Expected, String> {
    let mut map = BTreeMap::new();
    for (n, line) in text.lines().enumerate() {
        let line = line.trim_end();
        if line.is_empty() || line.starts_with('#') {
            continue;
        }
        let (id, st) = line
            .split_once('\t')
            .ok_or_else(|| format!("строка {}: нет разделителя", n + 1))?;
        let status = Status::parse(st.trim())
            .ok_or_else(|| format!("строка {}: неизвестное состояние {}", n + 1, st))?;
        if map.insert(id.to_string(), status).is_some() {
            return Err(format!("строка {}: повтор идентификатора {}", n + 1, id));
        }
    }
    let expected = Expected { map };
    if expected.is_empty() {
        return Err("файл ожиданий пуст".to_string());
    }
    Ok(expected)
}

/// Одно расхождение: проверка выполнена, состояние не совпало.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Mismatch {
    /// Идентификатор проверки.
    pub id: String,
    /// Независимое ожидание.
    pub expected: Status,
    /// Фактическое состояние.
    pub actual: Status,
}

/// Итог сравнения.
#[derive(Debug, Default, Clone, PartialEq, Eq)]
pub struct ComparisonReport {
    /// Проверки с совпавшим состоянием.
    pub matched: usize,
    /// Ожидались, но не были выполнены.
    pub missing: Vec<String>,
    /// Выполнены, но не ожидались.
    pub unexpected: Vec<String>,
    /// Выполнены с другим состоянием.
    pub mismatched: Vec<Mismatch>,
}

impl ComparisonReport {
    /// Успешно ли сравнение: нет ни пропусков, ни лишнего, ни расхождений.
    pub fn ok(&self) -> bool {
        self.missing.is_empty() && self.unexpected.is_empty() && self.mismatched.is_empty()
    }

    /// Короткая сводка для отчёта.
    pub fn summary(&self) -> String {
        format!(
            "совпало: {}; не выполнено: {}; вне ожиданий: {}; расхождений: {}",
            self.matched,
            self.missing.len(),
            self.unexpected.len(),
            self.mismatched.len()
        )
    }
}

/// Сравнивает фактические результаты с независимыми ожиданиями.
///
/// Вход: `expected` — ожидания; `actual` — фактические результаты (порядок не важен).
/// Выход: отчёт сравнения по идентификаторам.
/// Ошибки: не возвращает; повтор фактического идентификатора считается
/// расхождением отчёта через `unexpected`.
/// Зависимости: [`Expected`], [`CheckResult`]. Побочные эффекты: нет.
pub fn compare(expected: &Expected, actual: &[CheckResult]) -> ComparisonReport {
    let mut report = ComparisonReport::default();
    let mut seen: BTreeMap<&str, &Status> = BTreeMap::new();
    for r in actual {
        if seen.insert(&r.id, &r.status).is_some() {
            report.unexpected.push(format!("{} (повтор)", r.id));
            continue;
        }
        match expected.map.get(&r.id) {
            None => report.unexpected.push(r.id.clone()),
            Some(exp) if *exp == r.status => report.matched += 1,
            Some(exp) => report.mismatched.push(Mismatch {
                id: r.id.clone(),
                expected: *exp,
                actual: r.status,
            }),
        }
    }
    for id in expected.map.keys() {
        if !seen.contains_key(id.as_str()) {
            report.missing.push(id.clone());
        }
    }
    report
}

#[cfg(test)]
mod tests {
    use super::{compare, parse_expected};
    use crate::results::{CheckResult, Status};

    /// Разбирает ожидания из текста для проверок.
    fn parse(text: &str) -> super::Expected {
        parse_expected(text).unwrap()
    }

    /// Проверяет пропуск комментариев и пустых строк при разборе.
    #[test]
    fn parses_with_comments_and_blanks() {
        let e = parse("# комментарий\n\na\tpassed\nb\tfailed\n");
        assert_eq!(e.map.len(), 2);
    }

    /// Проверяет отказ на неверной записи ожиданий.
    #[test]
    fn rejects_bad_expected() {
        assert!(parse_expected("a").is_err());
        assert!(parse_expected("a\tnope").is_err());
        assert!(parse_expected("a\tpassed\na\tfailed").is_err());
    }

    /// Проверяет полное совпадение ожиданий и результатов.
    #[test]
    fn full_match() {
        let e = parse("a\tpassed\nb\tfailed");
        let a = vec![
            CheckResult::new("a", "p", Status::Passed, ""),
            CheckResult::new("b", "p", Status::Failed, "boom"),
        ];
        let r = compare(&e, &a);
        assert!(r.ok());
        assert_eq!(r.matched, 2);
        assert_eq!(r.summary(), "совпало: 2; не выполнено: 0; вне ожиданий: 0; расхождений: 0");
    }

    /// Проверяет обнаружение пропущенного, лишнего и несовпавшего.
    #[test]
    fn detects_missing_unexpected_mismatch() {
        let e = parse("a\tpassed\nb\tpassed\nc\tpassed");
        let a = vec![
            CheckResult::new("a", "p", Status::Passed, ""),
            CheckResult::new("b", "p", Status::Failed, ""),
            CheckResult::new("d", "p", Status::Passed, ""),
        ];
        let r = compare(&e, &a);
        assert!(!r.ok());
        assert_eq!(r.matched, 1);
        assert_eq!(r.missing, vec!["c"]);
        assert_eq!(r.unexpected, vec!["d"]);
        assert_eq!(r.mismatched.len(), 1);
        assert_eq!(r.mismatched[0].id, "b");
        assert_eq!(r.mismatched[0].expected, Status::Passed);
        assert_eq!(r.mismatched[0].actual, Status::Failed);
    }

    /// Проверяет, что повтор фактического результата считается лишним.
    #[test]
    fn duplicate_actual_is_unexpected() {
        let e = parse("a\tpassed");
        let a = vec![
            CheckResult::new("a", "p", Status::Passed, ""),
            CheckResult::new("a", "p", Status::Passed, ""),
        ];
        let r = compare(&e, &a);
        assert!(!r.ok());
        assert_eq!(r.unexpected.len(), 1);
    }
}
