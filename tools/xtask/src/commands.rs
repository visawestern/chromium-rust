//! Обработчики команд инструмента строительства.

use std::path::Path;
use std::process::ExitCode;

use crate::*;

/// Выполняет команду по первому аргументу.
///
/// Вход: `args` - аргументы без имени программы; `root` - корень проекта.
/// Выход: код завершения.
/// Ошибки: неизвестная команда, недостающие аргументы, ошибка подкоманды.
pub fn dispatch(args: &[String], root: &Path) -> Result<ExitCode, String> {
    match args.first().map(String::as_str) {
        Some("build") => {
            build::build(root)?;
            Ok(ExitCode::SUCCESS)
        }
        Some("check-clean-rebuild") => {
            let first = build::clean_build(root)?;
            let second = build::clean_build(root)?;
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
            let r = runner::Runner::new(root);
            report(&r.run_part(part)?)
        }
        Some("test-deps") => {
            if args.len() < 2 {
                return Err("test-deps: не указана часть".to_string());
            }
            let deps = runner::load_part_deps(&root.join("parts-deps.tsv"))?;
            let r = runner::Runner::new(root);
            report(&r.run_parts(&args[1..], &deps)?)
        }
        Some("test-all") => {
            let r = runner::Runner::new(root);
            report(&r.run_all()?)
        }
        Some("libs") => match args.get(1).map(String::as_str) {
            Some("import") => {
                let html_path = flag_value(args, "--html")?;
                let out = flag_value(args, "--out")?;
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
                let registry_path = flag_value(args, "--registry")?;
                let reference = flag_value(args, "--reference")?;
                let out = flag_value(args, "--out")?;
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
                let html_path = flag_value(args, "--html")?;
                let registry_path = flag_value(args, "--registry")?;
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
            let root = flag_value(args, "--root")?;
            let args_path = flag_value(args, "--args")?;
            let out = flag_value(args, "--out")?;
            let unresolved_out = flag_value(args, "--unresolved")?;
            let env = load_gn_args(&args_path)?;
            let anchor =
                flag_value_optional(args, "--anchor").unwrap_or_else(|| "//chrome:chrome".to_string());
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
            if let Some(targets_out) = flag_value_optional(args, "--targets-out") {
                // Достижимые цели: с чем сравнивается замыкание настоящего GN.
                let mut text = String::new();
                for label in &graph.reachable {
                    // Как вывод настоящего GN: без самой корневой цели и без
                    // определений цепочек инструментов.
                    let is_toolchain = graph
                        .target_kinds
                        .get(label)
                        .map(|k| k == "toolchain")
                        .unwrap_or(false);
                    let is_anchor = label == &anchor
                        || label.starts_with(&format!("{anchor}("));
                    if is_toolchain || is_anchor {
                        continue;
                    }
                    text.push_str(label);
                    text.push('\n');
                }
                std::fs::write(&targets_out, text)
                    .map_err(|e| format!("не записывается {targets_out}: {e}"))?;
            }
            if let Some(kinds_out) = flag_value_optional(args, "--kinds-out") {
                // Вид каждой объявленной цели: метка и вид через табуляцию.
                let mut text = String::new();
                for (label, kind) in &graph.target_kinds {
                    text.push_str(&format!("{label}\t{kind}\n"));
                }
                std::fs::write(&kinds_out, text)
                    .map_err(|e| format!("не записывается {kinds_out}: {e}"))?;
            }
            if let Some(declared_out) = flag_value_optional(args, "--declared-out") {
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
            let args_path = flag_value(args, "--args")?;
            let registry_path = flag_value(args, "--registry")?;
            let expanded_path = flag_value(args, "--expanded")?;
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
            let oracle_path = flag_value(args, "--oracle")?;
            let mine_path = flag_value(args, "--mine")?;
            let top: usize = flag_value_optional(args, "--top")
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
            if let Some(declared_path) = flag_value_optional(args, "--declared") {
                let declared = gncompare::parse_labels(&read_text(&declared_path)?);
                let split = gncompare::classify_missing(&oracle, &mine, &declared);
                println!(
                    "по причинам: файл не загружен {}, цель не объявлена {}, разрыв в рёбрах {}",
                    split.not_loaded.len(),
                    split.not_declared.len(),
                    split.edge_gap.len()
                );
                for (title, list) in [
                    ("файл не загружен", &split.not_loaded),
                    ("цель не объявлена", &split.not_declared),
                    ("разрыв в рёбрах", &split.edge_gap),
                ] {
                    for label in list.iter().take(2) {
                        println!("  {title}: {label}");
                    }
                }
            }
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
            let deps_path = flag_value(args, "--deps")?;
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
                .current_dir(root)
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
            let log_path = flag_value(args, "--log")?;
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
            let derived_path = flag_value(args, "--derived")?;
            let entries = gates::parse_derived(&read_text(&derived_path)?)?;
            let registry_paths: std::collections::BTreeSet<String> =
                match flag_value_optional(args, "--registry") {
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
            let evidence_path = flag_value(args, "--evidence")?;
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
            let lock_path = flag_value(args, "--lock")?;
            let packages = gates::parse_lock(&read_text(&lock_path)?)?;
            let allowed: Vec<String> = match flag_value_optional(args, "--allowed") {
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
            let expected_path = flag_value(args, "--expected")?;
            let actual_path = flag_value(args, "--actual")?;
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
                .current_dir(root)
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
            let violations = quality::check_files(root, &files)?;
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
            if let Some(out) = flag_value_optional(args, "--out") {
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
        Some("mojom-gen") => {
            let input = flag_value(args, "--in")?;
            let out = flag_value(args, "--out")?;
            let text = read_text(&input)?;
            let file = gn::mojom::parse_mojom(&text)?;
            let source_name = input.rsplit('/').next().unwrap_or(&input).to_string();
            let code = gn::mojom::generate_rust(&file, &source_name)?;
            std::fs::write(&out, &code).map_err(|e| format!("не записывается {out}: {e}"))?;
            println!("сгенерировано: {out} ({} байт)", code.len());
            Ok(ExitCode::SUCCESS)
        }
        Some("idl-gen") => {
            let input = flag_value(args, "--in")?;
            let out = flag_value(args, "--out")?;
            let text = read_text(&input)?;
            let file = gn::idl::parse_idl(&text)?;
            let source_name = input.rsplit('/').next().unwrap_or(&input).to_string();
            let code = gn::idl::generate_rust(&file, &source_name)?;
            std::fs::write(&out, &code).map_err(|e| format!("не записывается {out}: {e}"))?;
            println!("сгенерировано: {out} ({} байт)", code.len());
            Ok(ExitCode::SUCCESS)
        }
        Some("proto-gen") => {
            let input = flag_value(args, "--in")?;
            let out = flag_value(args, "--out")?;
            let text = read_text(&input)?;
            let file = gn::proto::parse_proto(&text)?;
            let source_name = input.rsplit('/').next().unwrap_or(&input).to_string();
            let code = gn::proto::generate_rust(&file, &source_name)?;
            std::fs::write(&out, &code).map_err(|e| format!("не записывается {out}: {e}"))?;
            println!("сгенерировано: {out} ({} байт)", code.len());
            Ok(ExitCode::SUCCESS)
        }
        Some("gn-analyze") => {
            let graph_path = flag_value(args, "--graph")?;
            let kinds_path = flag_value(args, "--kinds")?;
            let out = flag_value(args, "--out")?;
            let edges = gn::graph::parse_edges(&read_text(&graph_path)?)?;
            let mut kinds: std::collections::BTreeMap<String, String> =
                std::collections::BTreeMap::new();
            for line in read_text(&kinds_path)?.lines() {
                if let Some((label, kind)) = line.split_once('\t') {
                    kinds.insert(label.to_string(), kind.to_string());
                }
            }
            let text = gn::analyze::report(&edges, &kinds);
            std::fs::write(&out, &text).map_err(|e| format!("не записывается {out}: {e}"))?;
            print!("{text}");
            Ok(ExitCode::SUCCESS)
        }
        Some("gn-summary") => {
            let graph_path = flag_value(args, "--graph")?;
            let out = flag_value(args, "--out")?;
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
            let root = flag_value(args, "--root")?;
            let args_path = flag_value(args, "--args")?;
            let out = flag_value(args, "--out")?;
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
            let root = flag_value(args, "--root")?;
            let out = flag_value(args, "--out")?;
            let known_missing: Vec<String> = match flag_value_optional(args, "--known-missing") {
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
            let expected_path = flag_value(args, "--expected")?;
            let actual_path = flag_value(args, "--actual")?;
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
