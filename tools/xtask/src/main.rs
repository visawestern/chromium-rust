//! `xtask` — инструмент строительства и проверок проекта Chromium-Rust.
//!
//! Команды:
//! - `build` — собрать всё рабочее пространство;
//! - `check-clean-rebuild` — собрать с нуля дважды и сравнить отпечатки;
//! - `test <часть>` — проверить одну часть;
//! - `test-deps <часть>...` — проверить части и все их зависимости;
//! - `test-all` — полный применимый набор;
//! - `compare --expected <файл> --actual <файл>` — сравнить результаты с независимыми ожиданиями.
//!
//! Запускается из корня проекта.

mod build;
mod compare;
mod hash;
mod results;
mod runner;

use std::env;
use std::process::ExitCode;

fn main() -> ExitCode {
    match run(env::args().skip(1).collect()) {
        Ok(code) => code,
        Err(message) => {
            eprintln!("xtask: {message}");
            ExitCode::FAILURE
        }
    }
}

/// Выполняет команду по первому аргументу.
///
/// Вход: `args` — аргументы командной строки без имени программы.
/// Выход: код завершения.
/// Ошибки: неизвестная команда, недостающие аргументы, ошибка подкоманды.
fn run(args: Vec<String>) -> Result<ExitCode, String> {
    let root = env::current_dir().map_err(|e| e.to_string())?;
    match args.first().map(String::as_str) {
        Some("build") => {
            build::build(&root)?;
            Ok(ExitCode::SUCCESS)
        }
        Some("check-clean-rebuild") => {
            let first = build::clean_build(&root)?;
            let second = build::clean_build(&root)?;
            match build::compare_rebuilds(&first, &second) {
                Ok(()) => {
                    println!("чистая повторная сборка совпадает: файлов {}", first.len());
                    Ok(ExitCode::SUCCESS)
                }
                Err(diffs) => Err(format!("сборки различаются: {}", diffs.join("; "))),
            }
        }
        Some("test") => {
            let part = args.get(1).ok_or("test: не указана часть")?;
            let r = runner::Runner::new(&root);
            report(&r.run_part(part)?)
        }
        Some("test-deps") => {
            if args.len() < 2 {
                return Err("test-deps: не указана часть".to_string());
            }
            let deps = runner::load_part_deps(&root.join("parts-deps.tsv"))?;
            let r = runner::Runner::new(&root);
            report(&r.run_parts(&args[1..], &deps)?)
        }
        Some("test-all") => {
            let r = runner::Runner::new(&root);
            report(&r.run_all()?)
        }
        Some("compare") => {
            let expected_path = flag_value(&args, "--expected")?;
            let actual_path = flag_value(&args, "--actual")?;
            let expected = compare::parse_expected(
                &std::fs::read_to_string(&expected_path)
                    .map_err(|e| format!("не читается {expected_path}: {e}"))?,
            )?;
            let actual = read_actual(&actual_path)?;
            let report = compare::compare(&expected, &actual);
            println!("{}", report.summary());
            if report.ok() {
                Ok(ExitCode::SUCCESS)
            } else {
                Err(format!(
                    "расхождения: не выполнено {:?}; вне ожиданий {:?}; не совпало {:?}",
                    report.missing, report.unexpected, report.mismatched
                ))
            }
        }
        _ => {
            eprintln!(
                "использование: xtask <build|check-clean-rebuild|test <часть>|test-deps <часть>...|test-all|compare --expected <файл> --actual <файл>>"
            );
            Ok(ExitCode::FAILURE)
        }
    }
}

/// Печатает результаты прогона и возвращает код завершения.
///
/// Вход: `outcome` — итог запуска проверок.
/// Выход: успех, если набор завершился успешно и все проверки пройдены или пропущены.
/// Ошибки: нет; провал выражается кодом завершения.
fn report(outcome: &runner::RunOutcome) -> Result<ExitCode, String> {
    for r in &outcome.results {
        println!("{}", r.to_line());
    }
    let failed = outcome
        .results
        .iter()
        .filter(|r| r.status == results::Status::Failed)
        .count();
    println!(
        "итого: {} проверок, провалено {}, код завершения {}",
        outcome.results.len(),
        failed,
        if outcome.exit_ok { "успех" } else { "провал" }
    );
    if outcome.exit_ok && failed == 0 {
        Ok(ExitCode::SUCCESS)
    } else {
        Ok(ExitCode::FAILURE)
    }
}

/// Читает файл фактических результатов.
///
/// Вход: `path` — файл строк [`results::CheckResult::to_line`].
/// Выход: список результатов.
/// Ошибки: файл не читается либо строка неверна.
fn read_actual(path: &str) -> Result<Vec<results::CheckResult>, String> {
    let text = std::fs::read_to_string(path).map_err(|e| format!("не читается {path}: {e}"))?;
    text.lines()
        .filter(|l| !l.trim().is_empty())
        .map(results::CheckResult::parse_line)
        .collect()
}

/// Значение именованного флага вида `--имя значение`.
///
/// Вход: `args` — аргументы; `name` — имя флага.
/// Выход: значение после флага.
/// Ошибки: флаг отсутствует или значение пустое.
fn flag_value(args: &[String], name: &str) -> Result<String, String> {
    let idx = args
        .iter()
        .position(|a| a == name)
        .ok_or_else(|| format!("не указан {name}"))?;
    let value = args
        .get(idx + 1)
        .ok_or_else(|| format!("{name}: нет значения"))?;
    if value.is_empty() || value.starts_with("--") {
        return Err(format!("{name}: нет значения"));
    }
    Ok(value.clone())
}

#[cfg(test)]
mod tests {
    use super::flag_value;

    fn args(items: &[&str]) -> Vec<String> {
        items.iter().map(|s| s.to_string()).collect()
    }

    #[test]
    fn finds_flag_value() {
        let a = args(&["compare", "--expected", "e.tsv", "--actual", "a.tsv"]);
        assert_eq!(flag_value(&a, "--expected").unwrap(), "e.tsv");
        assert_eq!(flag_value(&a, "--actual").unwrap(), "a.tsv");
    }

    #[test]
    fn rejects_missing_and_empty() {
        assert!(flag_value(&args(&["compare"]), "--expected").is_err());
        assert!(flag_value(&args(&["compare", "--expected"]), "--expected").is_err());
        assert!(flag_value(&args(&["compare", "--expected", "--actual", "a"]), "--expected").is_err());
    }
}
