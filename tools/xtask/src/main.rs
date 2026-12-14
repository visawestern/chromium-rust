//! `xtask` — инструмент строительства и проверок проекта Chromium-Rust.
//!
//! Команды:
//! - `build` — собрать всё рабочее пространство;
//! - `check-clean-rebuild` — собрать с нуля дважды и сравнить отпечатки;
//! - `test <часть>` — проверить одну часть;
//! - `test-deps <часть>...` — проверить части и все их зависимости;
//! - `test-all` — полный применимый набор;
//! - `compare --expected <файл> --actual <файл>` — сравнить результаты с независимыми ожиданиями;
//! - `registry --root <эталон> --out <файл> [--known-missing <файл>]` — построить инвентарный
//!   реестр эталона и сверить его с независимым обходом деревьев;
//! - `gn-graph --root <эталон> --args <настройки> --out <рёбра> --unresolved <отчёт> [--anchor <метка>]` —
//!   построить граф модулей GN для целевой сборки от корневой цели (по умолчанию `//chrome:chrome`);
//! - `gn-defaults --root <эталон> --args <настройки> --out <файл>` — дописать в настройки
//!   значения по умолчанию всех `declare_args` эталона (заданные вручную важнее);
//! - `gn-summary --graph <рёбра> --out <итоги>` — разделить рёбра на общие и
//!   платформенные по условиям-стражам;
//! - `check-sources [--out <файл>]` — собственные проверки качества: запрещённые
//!   языки, предел 600 строк, документация функций, обоснование небезопасного кода;
//! - `selfcheck` — испытания самих проверяющих инструментов на учебных копиях;
//! - `gn-compare --oracle <список GN> --mine <мой список> [--top <N>]` — сводка
//!   расхождений по файлам для сведения разбора GN с настоящим GN;
//! - `libs import --html <файл> --out <файл>` — перенести таблицу решений владельца по
//!   сторонним библиотекам в машинный реестр;
//! - `libs check --html <файл> --registry <файл>` — сверить реестр с исходной таблицей.
//!
//! Запускается из корня проекта.

mod build;
mod compare;
mod expand;
mod gates;
mod gn;
mod commands;
mod gncompare;
mod hash;
mod libs;
mod quality;
mod registry;
mod results;
mod runner;
mod selfcheck;

use std::env;
use std::path::Path;
use std::process::{Command, ExitCode};

/// Точка входа инструмента: выполняет команду и печатает ошибку.
///
/// Вход: аргументы командной строки.
/// Выход: код завершения.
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
    commands::dispatch(&args, &root)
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

/// Строит реестр эталона, сверяет с обходом деревьев и записывает файл.
///
/// Вход: `root` — пространство эталона; `out` — файл реестра;
/// `known_missing` — заранее зарегистрированные отсутствующие пути.
/// Выход: код завершения; неуспех при незарегистрированных отсутствующих файлах.
/// Ошибки: хранилище не читается либо отсутствуют незарегистрированные файлы.
fn registry_command(
    root: &Path,
    out: &str,
    known_missing: &[String],
) -> Result<ExitCode, String> {
    let (entries, per_repo) = registry::build_registry(root)?;
    let mut text = String::new();
    for e in &entries {
        text.push_str(&e.to_line());
        text.push('\n');
    }
    std::fs::write(out, &text).map_err(|e| format!("не записывается {out}: {e}"))?;
    for (repo, count) in &per_repo {
        println!("хранилище {repo}: {count} файлов");
    }
    println!("всего строк реестра: {}", entries.len());
    println!("sha256 реестра: {}", hash::sha256_hex(text.as_bytes()));
    let mut by_category = std::collections::BTreeMap::new();
    for e in &entries {
        *by_category.entry(e.category.as_str()).or_insert(0usize) += 1;
    }
    for (category, count) in &by_category {
        println!("категория {category}: {count}");
    }
    let mut problems = Vec::new();
    let repo_roots = registry::find_repo_roots(root)?;
    for repo_root in &repo_roots {
        let tracked = registry::tracked_files(repo_root)?;
        let (missing, extra) = registry::cross_check(repo_root, &tracked, &repo_roots)?;
        let unregistered: Vec<&String> = missing
            .iter()
            .filter(|m| !known_missing.contains(m))
            .collect();
        println!(
            "сверка {}: отсутствуют {} (незарегистрированных {}), лишние {}",
            repo_root.display(),
            missing.len(),
            unregistered.len(),
            extra.len()
        );
        for path in &extra {
            println!("  лишний на диске: {path}");
        }
        problems.extend(unregistered.into_iter().cloned());
    }
    if problems.is_empty() {
        Ok(ExitCode::SUCCESS)
    } else {
        Err(format!("отсутствуют незарегистрированные файлы: {problems:?}"))
    }
}

/// Читает настройки целевой сборки GN.
///
/// Вход: `path` — файл строк `<имя>\t<значение>`; `true` и `false` становятся
/// логическими значениями, остальное — строками; строки с `#` пропускаются.
/// Выход: окружение вычисления.
/// Ошибки: файл не читается, строка без разделителя.
fn load_gn_args(path: &str) -> Result<gn::eval::Env, String> {
    let text = read_text(path)?;
    let mut pairs = Vec::new();
    for (n, line) in text.lines().enumerate() {
        if line.trim().is_empty() || line.starts_with('#') {
            continue;
        }
        let (key, value) = line
            .split_once('\t')
            .ok_or_else(|| format!("{path}:{}: нет разделителя", n + 1))?;
        let value = match value.trim() {
            "true" => gn::eval::Value::Bool(true),
            "false" => gn::eval::Value::Bool(false),
            other => gn::eval::Value::Str(other.to_string()),
        };
        pairs.push((key.trim().to_string(), value));
    }
    // Производные встроенные значения GN: для сборки под саму эту машину
    // текущая система и процессор совпадают с целевыми, порядок байтов
    // у x64 младшим концом вперёд. Они не записаны в файле настроек,
    // потому что не задаются, а выводятся.
    let find = |pairs: &[(String, gn::eval::Value)], name: &str| {
        pairs
            .iter()
            .find(|(k, _)| k == name)
            .map(|(_, v)| v.clone())
    };
    let mut derived = Vec::new();
    if let Some(os) = find(&pairs, "target_os") {
        derived.push(("current_os".to_string(), os));
    }
    if let Some(cpu) = find(&pairs, "target_cpu") {
        derived.push(("current_cpu".to_string(), cpu));
    }
    for name in ["host_byteorder", "target_byteorder"] {
        if find(&pairs, name).is_none() {
            derived.push((name.to_string(), gn::eval::Value::Str("little".to_string())));
        }
    }
    pairs.extend(derived);
    Ok(gn::eval::Env::from_pairs(pairs))
}

/// Читает текстовый файл.
///
/// Вход: `path` — путь.
/// Выход: содержимое файла.
/// Ошибки: файл не читается.
fn read_text(path: &str) -> Result<String, String> {
    std::fs::read_to_string(path).map_err(|e| format!("не читается {path}: {e}"))
}

/// Необязательное значение именованного флага вида `--имя значение`.
///
/// Вход: `args`; `name`.
/// Выход: значение либо `None`, если флага нет.
/// Ошибки: нет (пустое значение считается отсутствием).
fn flag_value_optional(args: &[String], name: &str) -> Option<String> {
    flag_value(args, name).ok()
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

    /// Создаёт список аргументов для проверок.
    fn args(items: &[&str]) -> Vec<String> {
        items.iter().map(|s| s.to_string()).collect()
    }

    /// Проверяет поиск значения флага.
    #[test]
    fn finds_flag_value() {
        let a = args(&["compare", "--expected", "e.tsv", "--actual", "a.tsv"]);
        assert_eq!(flag_value(&a, "--expected").unwrap(), "e.tsv");
        assert_eq!(flag_value(&a, "--actual").unwrap(), "a.tsv");
    }

    /// Проверяет отказ на отсутствующем и пустом значении.
    #[test]
    fn rejects_missing_and_empty() {
        assert!(flag_value(&args(&["compare"]), "--expected").is_err());
        assert!(flag_value(&args(&["compare", "--expected"]), "--expected").is_err());
        assert!(flag_value(&args(&["compare", "--expected", "--actual", "a"]), "--expected").is_err());
    }
}
