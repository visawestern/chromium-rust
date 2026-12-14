//! Запуск проверок одной части, нескольких зависимых частей и полного набора,
//! с записью результатов по постоянным идентификаторам.
//!
//! Проверки выполняются штатным средством `cargo test`; его человекочитаемый
//! вывод со строками `test <имя> ... ok|FAILED|ignored` разбирается в
//! [`crate::results::CheckResult`]. Идентификатор результата: `<часть>/<имя>`.

use std::collections::BTreeMap;
use std::path::{Path, PathBuf};
use std::process::Command;

use crate::results::{CheckResult, Status};

/// Запускатель проверок в каталоге проекта.
#[derive(Debug, Clone)]
pub struct Runner {
    root: PathBuf,
}

/// Итог запуска группы проверок.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RunOutcome {
    /// Результаты по идентификаторам.
    pub results: Vec<CheckResult>,
    /// Код завершения команды проверки был успешным.
    pub exit_ok: bool,
}

impl Runner {
    /// Создаёт запускатель для корня проекта.
    ///
    /// Вход: `root` — каталог с корневым описанием проекта.
    /// Ошибки: не возвращает. Побочные эффекты: нет.
    pub fn new(root: &Path) -> Self {
        Runner { root: root.to_path_buf() }
    }

    /// Запускает проверки одной части.
    ///
    /// Вход: `part` — имя части (имя пакета рабочего пространства).
    /// Выход: результаты и успешность завершения.
    /// Ошибки: `cargo` не запустился.
    pub fn run_part(&self, part: &str) -> Result<RunOutcome, String> {
        self.run_for_parts(&[part.to_string()])
    }

    /// Запускает проверки нескольких частей и всех их зависимых частей в порядке
    /// замыкания зависимостей (зависимости раньше зависимых).
    ///
    /// Вход: `parts` — запрошенные части; `deps` — карта `<часть> -> зависимые части>`.
    /// Выход: результаты и успешность завершения.
    /// Ошибки: неизвестная часть в карте либо `cargo` не запустился.
    pub fn run_parts(
        &self,
        parts: &[String],
        deps: &BTreeMap<String, Vec<String>>,
    ) -> Result<RunOutcome, String> {
        let ordered = dependency_closure(deps, parts)?;
        self.run_for_parts(&ordered)
    }

    /// Запускает полный применимый набор: все пакеты рабочего пространства.
    ///
    /// Выход: результаты и успешность завершения.
    /// Ошибки: `cargo` не запустился.
    pub fn run_all(&self) -> Result<RunOutcome, String> {
        let output = Command::new("cargo")
            .args(["test", "--workspace", "--no-fail-fast"])
            .current_dir(&self.root)
            .output()
            .map_err(|e| format!("не удалось запустить cargo: {e}"))?;
        let mut results = parse_libtest_output("workspace", &String::from_utf8_lossy(&output.stdout));
        results.extend(parse_libtest_output(
            "workspace",
            &String::from_utf8_lossy(&output.stderr),
        ));
        Ok(RunOutcome { results, exit_ok: output.status.success() })
    }

    /// Запускает `cargo test` для перечисленных пакетов по одному и объединяет результаты.
    ///
    /// Вход: `parts` в требуемом порядке.
    /// Выход: объединённые результаты; успешность — все пакеты завершились успешно.
    /// Ошибки: `cargo` не запустился либо часть не найдена.
    fn run_for_parts(&self, parts: &[String]) -> Result<RunOutcome, String> {
        let mut results = Vec::new();
        let mut exit_ok = true;
        for part in parts {
            let output = Command::new("cargo")
                .args(["test", "-p", part, "--no-fail-fast"])
                .current_dir(&self.root)
                .output()
                .map_err(|e| format!("не удалось запустить cargo: {e}"))?;
            let mut part_results =
                parse_libtest_output(part, &String::from_utf8_lossy(&output.stdout));
            part_results.extend(parse_libtest_output(
                part,
                &String::from_utf8_lossy(&output.stderr),
            ));
            if part_results.is_empty() {
                // Пакет не существует или не собрался: это не молчаливый успех.
                return Err(format!(
                    "часть {part}: ни одной проверки не выполнено, код завершения {:?}",
                    output.status.code()
                ));
            }
            exit_ok &= output.status.success();
            results.extend(part_results);
        }
        Ok(RunOutcome { results, exit_ok })
    }
}

/// Разбирает вывод средства проверок в результаты по идентификаторам.
///
/// Вход: `part` — имя части для префикса идентификаторов; `text` — вывод.
/// Выход: результаты для строк вида `test <имя> ... ok|FAILED|ignored|bench`.
/// Зависимости: [`Status`]. Побочные эффекты: нет.
pub fn parse_libtest_output(part: &str, text: &str) -> Vec<CheckResult> {
    let mut out = Vec::new();
    for line in text.lines() {
        let line = line.trim_end();
        let Some(rest) = line.strip_prefix("test ") else { continue };
        let Some((name, verdict)) = rest.rsplit_once(" ... ") else { continue };
        let status = match verdict.trim() {
            "ok" => Status::Passed,
            "FAILED" => Status::Failed,
            "ignored" | "bench" => Status::Skipped,
            _ => continue,
        };
        out.push(CheckResult::new(&format!("{part}/{name}"), part, status, ""));
    }
    out
}

/// Читает карту зависимостей частей из файла `<корень>/parts-deps.tsv`.
///
/// Вход: `path` — файл строк `<часть>\t<зависимая часть, через запятую>`;
/// строка без разделителя означает часть без зависимостей.
/// Выход: карта зависимостей.
/// Ошибки: файл не читается, пустое имя части.
/// Зависимости: файловая система. Побочные эффекты: нет.
pub fn load_part_deps(path: &Path) -> Result<BTreeMap<String, Vec<String>>, String> {
    let text = std::fs::read_to_string(path)
        .map_err(|e| format!("не читается {}: {e}", path.display()))?;
    let mut map = BTreeMap::new();
    for (n, line) in text.lines().enumerate() {
        let line = line.trim();
        if line.is_empty() || line.starts_with('#') {
            continue;
        }
        let (part, deps) = match line.split_once('\t') {
            Some((part, deps)) => (part, deps),
            None => (line, ""),
        };
        let part = part.trim();
        if part.is_empty() {
            return Err(format!("строка {}: пустое имя части", n + 1));
        }
        let list: Vec<String> = deps
            .split(',')
            .map(str::trim)
            .filter(|s| !s.is_empty())
            .map(str::to_string)
            .collect();
        map.insert(part.to_string(), list);
    }
    Ok(map)
}

/// Ищет циклы в карте зависимостей частей.
///
/// Вход: `deps` — карта `<часть> -> её зависимости>`.
/// Выход: перечень найденных циклов (по одной записи на цикл), пустой при их отсутствии.
/// Зависимости: [`dependency_closure`]. Побочные эффекты: нет.
pub fn find_cycles(deps: &BTreeMap<String, Vec<String>>) -> Vec<String> {
    let mut found: std::collections::BTreeSet<String> = std::collections::BTreeSet::new();
    for part in deps.keys() {
        if let Err(e) = dependency_closure(deps, std::slice::from_ref(part)) {
            found.insert(e);
        }
    }
    found.into_iter().collect()
}

/// Замыкание зависимостей: запрошенные части и всё, от чего они зависят,
/// в порядке «зависимости раньше зависимых», без повторов.
///
/// Вход: `deps` — карта `<часть> -> её зависимости>`, `parts` — запрос.
/// Выход: упорядоченный список частей.
/// Ошибки: запрошенная часть неизвестна карте; обнаружен цикл зависимостей.
/// Зависимости: [`BTreeMap`]. Побочные эффекты: нет.
pub fn dependency_closure(
    deps: &BTreeMap<String, Vec<String>>,
    parts: &[String],
) -> Result<Vec<String>, String> {
    /// Обходит одну часть и её зависимости: сначала зависимости, потом сама часть.
    ///
    /// Вход: `deps`; `part`; `stack` — текущий путь обхода; `done` — уже записанные части.
    /// Ошибки: неизвестная часть или цикл зависимостей.
    fn visit(
        deps: &BTreeMap<String, Vec<String>>,
        part: &str,
        stack: &mut Vec<String>,
        done: &mut Vec<String>,
    ) -> Result<(), String> {
        if done.iter().any(|p| p == part) {
            return Ok(());
        }
        if stack.iter().any(|p| p == part) {
            return Err(format!("цикл зависимостей через часть {part}"));
        }
        let children = deps
            .get(part)
            .ok_or_else(|| format!("неизвестная часть {part}"))?;
        stack.push(part.to_string());
        for child in children {
            visit(deps, child, stack, done)?;
        }
        stack.pop();
        done.push(part.to_string());
        Ok(())
    }

    let mut done = Vec::new();
    for part in parts {
        visit(deps, part, &mut Vec::new(), &mut done)?;
    }
    Ok(done)
}

#[cfg(test)]
mod tests {
    use super::{dependency_closure, parse_libtest_output};
    use crate::results::Status;
    use std::collections::BTreeMap;

    const SAMPLE: &str = "\
running 3 tests
test strings::tests::split ... ok
test strings::tests::join ... FAILED
test net::tests::connect ... ignored
test net::tests::slow ... bench
test result: FAILED. 1 passed; 1 failed; 2 ignored; 0 measured; 0 filtered out; finished in 0.01s
";

    /// Проверяет разбор состояний с префиксом части.
    #[test]
    fn parses_statuses_with_part_prefix() {
        let r = parse_libtest_output("base", SAMPLE);
        assert_eq!(r.len(), 4);
        assert_eq!(r[0].id, "base/strings::tests::split");
        assert_eq!(r[0].status, Status::Passed);
        assert_eq!(r[1].status, Status::Failed);
        assert_eq!(r[2].status, Status::Skipped);
        assert_eq!(r[3].status, Status::Skipped);
        assert!(r.iter().all(|x| x.part == "base"));
    }

    /// Проверяет пропуск строк, не являющихся проверками.
    #[test]
    fn ignores_non_test_lines() {
        assert!(parse_libtest_output("p", "hello\ntest result: ok\n").is_empty());
        assert!(parse_libtest_output("p", "test weird line\n").is_empty());
    }

    /// Создаёт карту зависимостей для проверок.
    fn deps() -> BTreeMap<String, Vec<String>> {
        let mut m = BTreeMap::new();
        m.insert("base".to_string(), vec![]);
        m.insert("url".to_string(), vec!["base".to_string()]);
        m.insert("net".to_string(), vec!["url".to_string(), "base".to_string()]);
        m
    }

    /// Проверяет порядок «зависимости раньше зависимых».
    #[test]
    fn closure_orders_dependencies_first() {
        let c = dependency_closure(&deps(), &["net".to_string()]).unwrap();
        assert_eq!(c, vec!["base", "url", "net"]);
    }

    /// Проверяет отсутствие повторов в замыкании.
    #[test]
    fn closure_deduplicates() {
        let c = dependency_closure(&deps(), &["url".to_string(), "net".to_string()]).unwrap();
        assert_eq!(c, vec!["base", "url", "net"]);
    }

    /// Проверяет обнаружение цикла.
    #[test]
    fn finds_cycles() {
        use super::find_cycles;
        let acyclic = deps();
        assert!(find_cycles(&acyclic).is_empty());
        let mut cyclic = deps();
        cyclic.insert("base".to_string(), vec!["net".to_string()]);
        let found = find_cycles(&cyclic);
        assert!(!found.is_empty());
        assert!(found[0].contains("цикл"));
    }

    /// Проверяет отказ на неизвестной части и цикле.
    #[test]
    fn closure_rejects_unknown_and_cycles() {
        assert!(dependency_closure(&deps(), &["nope".to_string()]).is_err());
        let mut m = deps();
        m.insert("base".to_string(), vec!["net".to_string()]);
        assert!(dependency_closure(&m, &["net".to_string()]).is_err());
    }
}
