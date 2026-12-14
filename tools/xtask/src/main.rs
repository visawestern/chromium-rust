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
        Some("libs") => match args.get(1).map(String::as_str) {
            Some("import") => {
                let html_path = flag_value(&args, "--html")?;
                let out = flag_value(&args, "--out")?;
                let rows = libs::parse_table(&read_text(&html_path)?)?;
                let c = libs::counts(&rows)?;
                std::fs::write(&out, libs::to_tsv(&rows))
                    .map_err(|e| format!("не записывается {out}: {e}"))?;
                println!(
                    "строк: {}, да: {}, нет: {}, не отмечено: {}",
                    c.total, c.yes, c.no, c.unmarked
                );
                Ok(ExitCode::SUCCESS)
            }
            Some("expand") => {
                let registry_path = flag_value(&args, "--registry")?;
                let reference = flag_value(&args, "--reference")?;
                let out = flag_value(&args, "--out")?;
                let rows = libs::parse_tsv(&read_text(&registry_path)?)?;
                let expanded = expand::expand(&rows, Path::new(&reference))?;
                let summary = expand::verify(&rows, &expanded)?;
                let text = expand::to_tsv(&expanded);
                std::fs::write(&out, &text).map_err(|e| format!("не записывается {out}: {e}"))?;
                if expand::parse_tsv(&text)? != expanded {
                    return Err("записанный список не читается обратно без изменений".to_string());
                }
                println!("развёрнуто записей: {}", summary.total);
                for (number, count) in &summary.per_parent {
                    println!("строка {number}: {count}");
                }
                Ok(ExitCode::SUCCESS)
            }
            Some("check") => {
                let html_path = flag_value(&args, "--html")?;
                let registry_path = flag_value(&args, "--registry")?;
                let rows = libs::parse_table(&read_text(&html_path)?)?;
                let saved = libs::parse_tsv(&read_text(&registry_path)?)?;
                if rows != saved {
                    let first = rows
                        .iter()
                        .zip(saved.iter())
                        .find(|(a, b)| a != b)
                        .map(|(a, b)| format!("первая разница: таблица {a:?}, реестр {b:?}"))
                        .unwrap_or_else(|| "различается число строк".to_string());
                    return Err(format!("реестр не совпадает с таблицей: {first}"));
                }
                let c = libs::counts(&rows)?;
                println!(
                    "реестр совпадает с таблицей: строк {}, да {}, нет {}",
                    c.total, c.yes, c.no
                );
                Ok(ExitCode::SUCCESS)
            }
            _ => Err("libs: нужна подкоманда import или check".to_string()),
        },
        Some("gn-graph") => {
            let root = flag_value(&args, "--root")?;
            let args_path = flag_value(&args, "--args")?;
            let out = flag_value(&args, "--out")?;
            let unresolved_out = flag_value(&args, "--unresolved")?;
            let env = load_gn_args(&args_path)?;
            let anchor =
                flag_value_optional(&args, "--anchor").unwrap_or_else(|| "//chrome:chrome".to_string());
            let graph = gn::graph::build_graph(Path::new(&root), &env, &anchor)?;
            std::fs::write(&out, graph.edges_tsv())
                .map_err(|e| format!("не записывается {out}: {e}"))?;
            std::fs::write(&unresolved_out, graph.unresolved_tsv())
                .map_err(|e| format!("не записывается {unresolved_out}: {e}"))?;
            println!(
                "целей: {}, рёбер: {}, неизвестных мест: {}, файлов разобрано: {}",
                graph.targets.len(),
                graph.edges.len(),
                graph.unresolved.values().sum::<usize>(),
                graph.files_parsed
            );
            println!(
                "кэш импортов: попаданий {}, исполнений {}, без кэша из-за большого контекста {}",
                graph.import_hits, graph.import_misses, graph.import_uncached
            );
            if let Some(targets_out) = flag_value_optional(&args, "--targets-out") {
                // Достижимые цели: с чем сравнивается замыкание настоящего GN.
                let mut text = String::new();
                for label in &graph.reachable {
                    text.push_str(label);
                    text.push('\n');
                }
                std::fs::write(&targets_out, text)
                    .map_err(|e| format!("не записывается {targets_out}: {e}"))?;
            }
            if let Some(declared_out) = flag_value_optional(&args, "--declared-out") {
                // Все объявленные цели в загруженных файлах.
                let mut text = String::new();
                for label in &graph.targets {
                    text.push_str(label);
                    text.push('\n');
                }
                std::fs::write(&declared_out, text)
                    .map_err(|e| format!("не записывается {declared_out}: {e}"))?;
            }
            Ok(ExitCode::SUCCESS)
        }
        Some("check-sync") => {
            let args_path = flag_value(&args, "--args")?;
            let registry_path = flag_value(&args, "--registry")?;
            let expanded_path = flag_value(&args, "--expanded")?;
            let settings = gates::check_args_unique(&read_text(&args_path)?)?;
            let (rows, links) = gates::check_expanded_links(
                &read_text(&registry_path)?,
                &read_text(&expanded_path)?,
            )?;
            println!(
                "согласовано: настроек {settings}, исходных решений {rows}, развёрнутых записей {links}"
            );
            Ok(ExitCode::SUCCESS)
        }
        Some("gn-compare") => {
            let oracle_path = flag_value(&args, "--oracle")?;
            let mine_path = flag_value(&args, "--mine")?;
            let top: usize = flag_value_optional(&args, "--top")
                .and_then(|v| v.parse().ok())
                .unwrap_or(20);
            let oracle = gncompare::parse_labels(&read_text(&oracle_path)?);
            let mine = gncompare::parse_labels(&read_text(&mine_path)?);
            let diffs = gncompare::diff_targets(&oracle, &mine);
            let missing: usize = diffs.iter().map(|d| d.missing.len()).sum();
            let extra: usize = diffs.iter().map(|d| d.extra.len()).sum();
            println!(
                "файлов с расхождением: {}, пропущено: {missing}, лишних: {extra}",
                diffs.len()
            );
            for d in diffs.iter().take(top) {
                println!(
                    "{}: пропущено {}, лишних {}",
                    d.file,
                    d.missing.len(),
                    d.extra.len()
                );
                for m in d.missing.iter().take(2) {
                    println!("  пропущена: {m}");
                }
                for e in d.extra.iter().take(2) {
                    println!("  лишняя: {e}");
                }
            }
            Ok(ExitCode::SUCCESS)
        }
        Some("selfcheck") => {
            let items = selfcheck::run()?;
            let mut failed = 0;
            for item in &items {
                let verdict = if item.detected { "обнаружено" } else { "ПРОПУЩЕНО" };
                if !item.detected {
                    failed += 1;
                }
                println!("{} {}: {verdict}", item.id, item.what);
            }
            println!("испытаний: {}, провалено: {}", items.len(), failed);
            if failed == 0 {
                Ok(ExitCode::SUCCESS)
            } else {
                Ok(ExitCode::FAILURE)
            }
        }
        Some("check-cycles") => {
            let deps_path = flag_value(&args, "--deps")?;
            let deps = runner::load_part_deps(Path::new(&deps_path))?;
            let cycles = runner::find_cycles(&deps);
            for cycle in &cycles {
                println!("{cycle}");
            }
            println!("частей: {}, циклов: {}", deps.len(), cycles.len());
            if cycles.is_empty() {
                Ok(ExitCode::SUCCESS)
            } else {
                Ok(ExitCode::FAILURE)
            }
        }
        Some("check-clippy") => {
            let status = Command::new("cargo")
                .args(["clippy", "--workspace", "--all-targets", "--", "-D", "warnings"])
                .current_dir(&root)
                .status()
                .map_err(|e| format!("не удалось запустить cargo: {e}"))?;
            if status.success() {
                println!("линтер без замечаний");
                Ok(ExitCode::SUCCESS)
            } else {
                Err(format!("линтер завершился с кодом {status}"))
            }
        }
        Some("check-warnings") => {
            let log_path = flag_value(&args, "--log")?;
            let warnings = gates::scan_warnings(&read_text(&log_path)?);
            for w in &warnings {
                println!("{w}");
            }
            println!("предупреждений: {}", warnings.len());
            if warnings.is_empty() {
                Ok(ExitCode::SUCCESS)
            } else {
                Ok(ExitCode::FAILURE)
            }
        }
        Some("check-derived") => {
            let derived_path = flag_value(&args, "--derived")?;
            let entries = gates::parse_derived(&read_text(&derived_path)?)?;
            let registry_paths: std::collections::BTreeSet<String> =
                match flag_value_optional(&args, "--registry") {
                    Some(path) => std::collections::BTreeSet::from_iter(
                        read_text(&path)?
                            .lines()
                            .filter_map(|l| l.split('\t').next())
                            .filter_map(|id| id.split_once(':').map(|(_, p)| p.to_string())),
                    ),
                    None => std::collections::BTreeSet::new(),
                };
            let problems =
                if registry_paths.is_empty() { Vec::new() } else { gates::check_derived_sources(&entries, &registry_paths) };
            for p in &problems {
                println!("{p}");
            }
            println!("записей учёта: {}, проблем: {}", entries.len(), problems.len());
            if problems.is_empty() {
                Ok(ExitCode::SUCCESS)
            } else {
                Ok(ExitCode::FAILURE)
            }
        }
        Some("quality") => {
            let evidence_path = flag_value(&args, "--evidence")?;
            let text = read_text(&evidence_path)?;
            let mut scores = Vec::new();
            for (n, line) in text.lines().enumerate() {
                if line.trim().is_empty() || line.starts_with('#') {
                    continue;
                }
                let fields: Vec<&str> = line.split('\t').collect();
                if fields.len() != 7 {
                    return Err(format!(
                        "{evidence_path}:{}: ожидается идентификатор и шесть долей К1–К6",
                        n + 1
                    ));
                }
                let mut k = [0.0f64; 6];
                for (i, kk) in k.iter_mut().enumerate() {
                    *kk = fields[i + 1]
                        .trim()
                        .parse()
                        .map_err(|_| format!("{evidence_path}:{}: доля не число", n + 1))?;
                }
                let item = gates::QualityItem { id: fields[0].to_string(), k };
                let score = gates::quality_score(&item)?;
                println!("{}: {score:.2}", item.id);
                scores.push(score);
            }
            if scores.is_empty() {
                return Err("файл свидетельств качества пуст".to_string());
            }
            let minimum = scores.iter().cloned().fold(f64::INFINITY, f64::min);
            println!("минимум: {minimum:.2} (проходной балл 95)");
            if minimum >= 95.0 {
                Ok(ExitCode::SUCCESS)
            } else {
                Ok(ExitCode::FAILURE)
            }
        }
        Some("check-provenance") => {
            let lock_path = flag_value(&args, "--lock")?;
            let packages = gates::parse_lock(&read_text(&lock_path)?)?;
            let allowed: Vec<String> = match flag_value_optional(&args, "--allowed") {
                Some(path) => read_text(&path)?
                    .lines()
                    .filter(|l| !l.trim().is_empty() && !l.starts_with('#'))
                    .map(|l| l.trim().to_string())
                    .collect(),
                None => Vec::new(),
            };
            let problems = gates::check_provenance(&packages, &allowed);
            for p in &problems {
                println!("{p}");
            }
            println!("пакетов: {}, нарушений: {}", packages.len(), problems.len());
            if problems.is_empty() {
                Ok(ExitCode::SUCCESS)
            } else {
                Ok(ExitCode::FAILURE)
            }
        }
        Some("metrics") => {
            let expected_path = flag_value(&args, "--expected")?;
            let actual_path = flag_value(&args, "--actual")?;
            let expected = compare::parse_expected(&read_text(&expected_path)?)?;
            let actual = read_actual(&actual_path)?;
            let m = gates::metrics(&expected, &actual);
            println!(
                "всего: {}, исполнено: {}, совпало: {}, полнота: {:.4}, поведение: {:.4}",
                m.total, m.executed, m.matched, m.fullness, m.behavior
            );
            for id in &m.missing {
                println!("не исполнено: {id}");
            }
            if m.missing.is_empty() && m.matched == m.total {
                Ok(ExitCode::SUCCESS)
            } else {
                Ok(ExitCode::FAILURE)
            }
        }
        Some("check-sources") => {
            // Проверяется пространство продукта: только файлы, отслеживаемые репозиторием.
            // Кэши инструментов и местные резервные копии продуктом не являются.
            let listed = Command::new("git")
                .args(["ls-files", "-z"])
                .current_dir(&root)
                .output()
                .map_err(|e| format!("не удалось запустить git: {e}"))?;
            if !listed.status.success() {
                return Err("git ls-files завершился неуспешно".to_string());
            }
            let files: Vec<String> = String::from_utf8_lossy(&listed.stdout)
                .split('\0')
                .filter(|s| !s.is_empty())
                .map(str::to_string)
                .collect();
            let violations = quality::check_files(&root, &files)?;
            let mandatory: Vec<_> = violations.iter().filter(|v| v.mandatory).collect();
            let optional = violations.len() - mandatory.len();
            let mut text = String::new();
            for v in &violations {
                text.push_str(&format!(
                    "{}\t{}\t{}\t{}\t{}\n",
                    v.file,
                    v.line,
                    v.rule,
                    if v.mandatory { "обязательно" } else { "к сведению" },
                    v.detail
                ));
            }
            if let Some(out) = flag_value_optional(&args, "--out") {
                std::fs::write(&out, &text)
                    .map_err(|e| format!("не записывается {out}: {e}"))?;
            }
            println!(
                "нарушений обязательно: {}, к сведению: {}",
                mandatory.len(),
                optional
            );
            if mandatory.is_empty() {
                Ok(ExitCode::SUCCESS)
            } else {
                for v in mandatory.iter().take(50) {
                    println!("{}:{} {} {}", v.file, v.line, v.rule, v.detail);
                }
                Ok(ExitCode::FAILURE)
            }
        }
        Some("gn-summary") => {
            let graph_path = flag_value(&args, "--graph")?;
            let out = flag_value(&args, "--out")?;
            let edges = gn::graph::parse_edges(&read_text(&graph_path)?)?;
            let summary = gn::graph::summarize_edges(&edges);
            let mut text = String::new();
            text.push_str(&format!("общие\t{}\n", summary.common));
            for (marker, count) in &summary.platform {
                text.push_str(&format!("платформа {marker}\t{count}\n"));
            }
            text.push_str(&format!("без объявленной цели\t{}\n", summary.undeclared));
            text.push_str(&format!("всего рёбер\t{}\n", summary.total));
            std::fs::write(&out, &text).map_err(|e| format!("не записывается {out}: {e}"))?;
            print!("{text}");
            Ok(ExitCode::SUCCESS)
        }
        Some("gn-defaults") => {
            let root = flag_value(&args, "--root")?;
            let args_path = flag_value(&args, "--args")?;
            let out = flag_value(&args, "--out")?;
            let env = load_gn_args(&args_path)?;
            let defaults = gn::defaults::collect_declare_args(Path::new(&root), &env)?;
            let mut text = read_text(&args_path)?;
            if !text.ends_with('\n') {
                text.push('\n');
            }
            let mut added = 0;
            for (name, value) in &defaults {
                if env.vars().contains_key(name) {
                    continue;
                }
                let value_text = match value {
                    gn::eval::Value::Bool(b) => b.to_string(),
                    gn::eval::Value::Str(s) => s.clone(),
                    _ => continue,
                };
                text.push_str(&format!("{name}\t{value_text}\n"));
                added += 1;
            }
            std::fs::write(&out, text).map_err(|e| format!("не записывается {out}: {e}"))?;
            println!("найдено умолчаний: {}, добавлено: {}", defaults.len(), added);
            Ok(ExitCode::SUCCESS)
        }
        Some("registry") => {
            let root = flag_value(&args, "--root")?;
            let out = flag_value(&args, "--out")?;
            let known_missing: Vec<String> = match flag_value_optional(&args, "--known-missing") {
                Some(path) => std::fs::read_to_string(&path)
                    .map_err(|e| format!("не читается {path}: {e}"))?
                    .lines()
                    .filter(|l| !l.trim().is_empty() && !l.starts_with('#'))
                    .map(|l| l.trim().to_string())
                    .collect(),
                None => Vec::new(),
            };
            registry_command(Path::new(&root), &out, &known_missing)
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
