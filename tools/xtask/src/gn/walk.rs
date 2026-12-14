//! Исполнение записей GN и сбор рёбер графа зависимостей.
//!
//! Исполнитель обходит дерево записей файла GN: ведёт значения переменных,
//! разворачивает `import` файлов GNI, шаблоны `template` и их вызовы,
//! `foreach` и `if`/`else`. При объявлении цели вида `source_set("x")`
//! создаётся метка `//путь:x`, а из итоговых списков `deps` и `public_deps`
//! добавляются рёбра с условием-стражем.
//!
//! Всё, что не удалось вычислить или развернуть, записывается в отчёт
//! неизвестных мест графа (см. [`Evaluator::unresolved`]) и никогда не
//! превращается молча в отсутствие зависимости.

use std::collections::{BTreeMap, BTreeSet};
use std::path::Path;

use crate::gn::eval::{eval_expr, truthiness, Env, Value};
use crate::gn::graph::{render, resolve_label, Edge, Graph, Unresolved};
use crate::gn::parser::{parse_file, Expr, Stmt};

/// Запомненный итог исполнения импортированного файла.
#[derive(Debug, Clone)]
struct ImportEffects {
    /// Изменённые переменные в порядке присваивания; только слой верхнего уровня.
    vars: Vec<(String, Value)>,
}

/// Запись первого исполнения импорта.
struct RecordState {
    /// Глубина окружения в начале импорта.
    base_depth: usize,
    /// Изменённые переменные.
    vars: Vec<(String, Value)>,
}

/// Краткая запись значения для трассировки: без вывода целых больших списков.
///
/// Вход: `value`.
/// Выход: короткая строка: логическое, строка (до 80 знаков), список с числом
/// записей и первыми тремя краткими, область с числом полей, неизвестность.
/// Зависимости: [`Value`]. Побочные эффекты: нет.
fn value_brief(value: &Value) -> String {
    match value {
        Value::Bool(b) => format!("логическое {b}"),
        Value::Str(s) => {
            let mut text: String = s.chars().take(80).collect();
            if s.chars().count() > 80 {
                text.push('…');
            }
            format!("строка {text:?}")
        }
        Value::List(items) => {
            let head: Vec<String> = items.iter().take(3).map(value_brief).collect();
            format!(
                "список[{}] ({}{})",
                items.len(),
                head.join(", "),
                if items.len() > 3 { ", …" } else { "" }
            )
        }
        Value::Scope(fields) => format!(
            "область[{}] {}",
            fields.len(),
            fields.keys().map(String::as_str).take(5).collect::<Vec<_>>().join(",")
        ),
        Value::Unknown => "НЕИЗВЕСТНО".to_string(),
    }
}

/// Разделяет запись зависимости на метку и явную цепочку инструментов.
///
/// Вход: `entry` — запись вида `//a:b` или `//a:b(//t:x)`.
/// Выход: метка без цепочки и цепочка, если она записана явно.
/// Зависимости: нет. Побочные эффекты: нет.
fn split_toolchain(entry: &str) -> (&str, Option<&str>) {
    match entry.split_once('(') {
        Some((label, toolchain)) => (label, Some(toolchain.trim_end_matches(')'))),
        None => (entry, None),
    }
}

/// Место исполнения: каталог, условие-страж и файл для отчёта.
struct Site<'a> {
    dir: &'a str,
    guard: &'a str,
    file: &'a str,
}

/// Виды вызовов, объявляющих цели GN.
const TARGET_KINDS: &[&str] = &[
    "executable",
    "static_library",
    "shared_library",
    "source_set",
    "component",
    "group",
    "loadable_module",
    "rust_library",
    "rust_static_library",
    "rust_shared_library",
    "rust_executable",
    "distributed_library",
    "proto_library",
    "generate_jni",
    "action",
    "action_foreach",
    "bundle_data",
    "create_bundle",
    "copy",
    "generated_file",
];

/// Исполнитель дерева GN, собирающий граф.
pub struct Evaluator<'a> {
    root: &'a Path,
    /// Объявленные цели.
    targets: BTreeSet<String>,
    /// Рёбра без повторов: (источник, страж, получатель).
    edges: BTreeSet<(String, String, String)>,
    /// Неизвестные места и число повторов.
    unresolved: BTreeMap<Unresolved, usize>,
    /// Уже отмеченные отсутствующие файлы импорта.
    missing_imports: BTreeSet<String>,
    /// Разобранные шаблоны по имени.
    templates: BTreeMap<String, Vec<Stmt>>,
    /// Разобранные GNI по пути `//...`.
    imports: BTreeMap<String, Vec<Stmt>>,
    /// Число разобранных файлов.
    files_parsed: usize,
    /// Уже загруженные пары (каталог файла `BUILD.gn`, цепочка инструментов).
    loaded_dirs: BTreeSet<(String, String)>,
    /// Базовое окружение каждой цепочки инструментов.
    contexts: BTreeMap<String, Env>,
    /// Цепочка инструментов по умолчанию.
    default_toolchain: String,
    /// Цепочка текущего исполнения.
    current_toolchain: String,
    /// Стек объявляемых сейчас целей.
    target_stack: Vec<String>,
    /// Добавленные зависимости с условием, по цели: запись и страж.
    dep_items: BTreeMap<String, Vec<(String, String)>>,
    /// Записанные зависимости объявленных целей до момента, когда цель нужна.
    declared_deps: BTreeMap<String, Vec<(String, String)>>,
    /// Нужные цели: достижимые от корневой.
    needed: BTreeSet<String>,
    /// Остаток записей трассировки значений переменных.
    trace_limit: usize,
    /// Объявленные выходы целей: метка -> пути.
    target_outputs: BTreeMap<String, Vec<String>>,
    /// Значения по умолчанию для видов целей и шаблонов (set_defaults).
    defaults: BTreeMap<String, Vec<Stmt>>,
    /// Итоги исполнения импортов по (путь, отпечаток контекста).
    import_effects: BTreeMap<(String, String), ImportEffects>,
    /// Свободные переменные каждого импортируемого файла.
    free_vars: BTreeMap<String, Vec<String>>,
    /// Активные записи первого исполнения импорта (вложенность).
    recordings: Vec<RecordState>,
    /// Попаданий в кэш импортов.
    import_hits: usize,
    /// Промахов кэша импортов.
    import_misses: usize,
    /// Импортов без кэша из-за большого контекста.
    import_uncached: usize,
    /// Глубина исполнения блоков declare_args.
    declare_args: usize,
}

impl<'a> Evaluator<'a> {
    /// Создаёт исполнитель для корня эталона.
    pub fn new(root: &'a Path) -> Self {
        Evaluator {
            root,
            targets: BTreeSet::new(),
            edges: BTreeSet::new(),
            unresolved: BTreeMap::new(),
            missing_imports: BTreeSet::new(),
            templates: BTreeMap::new(),
            imports: BTreeMap::new(),
            files_parsed: 0,
            loaded_dirs: BTreeSet::new(),
            contexts: BTreeMap::new(),
            default_toolchain: String::new(),
            current_toolchain: String::new(),
            target_stack: Vec::new(),
            dep_items: BTreeMap::new(),
            declared_deps: BTreeMap::new(),
            needed: BTreeSet::new(),
            trace_limit: 300,
            target_outputs: BTreeMap::new(),
            defaults: BTreeMap::new(),
            import_effects: BTreeMap::new(),
            free_vars: BTreeMap::new(),
            recordings: Vec::new(),
            import_hits: 0,
            import_misses: 0,
            import_uncached: 0,
            declare_args: 0,
        }
    }

    /// Загружает граф от корневой цели: файл цели, затем по требованию все
    /// файлы, на которые ссылаются зависимости.
    ///
    /// Вход: `anchor` — метка корневой цели; `args` — настройки сборки.
    /// Ошибки: у цели нет файла или файл не разбирается.
    /// Побочные эффекты: пополняет граф.
    pub fn load_from_anchor(&mut self, anchor: &str, args: &Env) -> Result<(), String> {
        // Как и GN, сначала исполняем главный строительный конфиг и
        // сгенерированную конфигурацию получения: они задают глобальные
        // значения (например, build_with_chromium) до всех целей.
        let mut base = args.clone();
        // Корневые каталоги генерации: первый каталог сборки проекта.
        for (name, value) in [
            ("root_build_dir", "//out/ref"),
            ("root_out_dir", "//out/ref"),
            ("root_gen_dir", "//out/ref/gen"),
        ] {
            if !base.contains(name) {
                base.set(name, Value::Str(value.to_string()));
            }
        }
        self.exec_gn_file(&mut base, "build/config/gclient_args.gni")?;
        self.exec_buildconfig(&mut base)?;
        let default_toolchain = match base.get("default_toolchain") {
            Value::Str(s) => s,
            _ => "//build/toolchain/mac:clang_x64".to_string(),
        };
        self.default_toolchain = default_toolchain.clone();
        self.contexts.insert(default_toolchain.clone(), base.clone());
        let mut queue: Vec<(String, String)> = vec![(anchor.to_string(), default_toolchain)];
        let started = std::time::Instant::now();
        let limit: Option<u64> = std::env::var("XTASK_LIMIT_SECS")
            .ok()
            .and_then(|v| v.parse().ok());
        while let Some((label, toolchain)) = queue.pop() {
            if let Some(limit) = limit {
                if started.elapsed().as_secs() >= limit {
                    eprintln!(
                        "предел времени {limit} с: загружено каталогов {}, попаданий кэша {}, исполнений {}, без кэша {}, очередь {}",
                        self.loaded_dirs.len(),
                        self.import_hits,
                        self.import_misses,
                        self.import_uncached,
                        queue.len()
                    );
                    break;
                }
            }
            let full_label = self.format_label(&label, &toolchain);
            self.needed.insert(full_label.clone());
            let dir = crate::gn::graph::label_dir(&label).to_string();
            if self.loaded_dirs.contains(&(dir.clone(), toolchain.clone())) {
                // Файл уже разобран: раскрываем записанные зависимости цели.
                if let Some(items) = self.declared_deps.remove(&full_label) {
                    for (item, item_guard) in items {
                        let (to, explicit) = split_toolchain(&item);
                        let to = resolve_label(&dir, to);
                        let next_tc = explicit
                            .map(str::to_string)
                            .unwrap_or_else(|| toolchain.clone());
                        queue.push((to.clone(), next_tc.clone()));
                        self.edges.insert((
                            full_label.clone(),
                            item_guard,
                            self.format_label(&to, &next_tc),
                        ));
                    }
                }
                continue;
            }
            let file = if dir.is_empty() {
                self.root.join("BUILD.gn")
            } else {
                self.root.join(&dir).join("BUILD.gn")
            };
            if !file.exists() {
                self.note(
                    &format!("{dir}/BUILD.gn"),
                    "",
                    format!("нет файла BUILD.gn для метки {label}"),
                );
                self.loaded_dirs.insert((dir, toolchain));
                continue;
            }
            let started_file = std::time::Instant::now();
            // Файл цепочки инструментов объявляет её; если цепочка ещё не
            // известна, сначала загружаем её файл в контексте по умолчанию.
            if !self.contexts.contains_key(&toolchain) {
                let tc_dir = crate::gn::graph::label_dir(&toolchain).to_string();
                let tc_file = self.root.join(&tc_dir).join("BUILD.gn");
                if tc_file.exists()
                    && !self
                        .loaded_dirs
                        .contains(&(tc_dir.clone(), self.default_toolchain.clone()))
                {
                    let base_context = self
                        .contexts
                        .get(&self.default_toolchain)
                        .cloned()
                        .unwrap_or_else(Env::new);
                    self.current_toolchain = self.default_toolchain.clone();
                    self.eval_build_file(&tc_file, &base_context)?;
                }
            }
            let context = self
                .contexts
                .get(&toolchain)
                .cloned()
                .ok_or_else(|| {
                    format!(
                        "нет окружения цепочки {toolchain}; известны: {:?}",
                        self.contexts.keys().collect::<Vec<_>>()
                    )
                })?;
            self.current_toolchain = toolchain.clone();
            self.eval_build_file(&file, &context)?;
            let spent = started_file.elapsed();
            if spent.as_secs() >= 2 {
                eprintln!("медленный файл {dir}: {spent:?}");
            }
            if let Some(items) = self.declared_deps.remove(&full_label) {
                for (item, item_guard) in items {
                    let (to, explicit) = split_toolchain(&item);
                    let to = resolve_label(&dir, to);
                    let next_tc = explicit
                        .map(str::to_string)
                        .unwrap_or_else(|| toolchain.clone());
                    queue.push((to.clone(), next_tc.clone()));
                    self.edges.insert((
                        full_label.clone(),
                        item_guard,
                        self.format_label(&to, &next_tc),
                    ));
                }
            }
        }
        Ok(())
    }

/// Записывает метку в формате GN: без цепочки для цепочки по умолчанию.
    fn format_label(&self, label: &str, toolchain: &str) -> String {
        if toolchain == self.default_toolchain {
            label.to_string()
        } else {
            format!("{label}({toolchain})")
        }
    }

    /// Исполняет `//build/config/BUILDCONFIG.gn`, если он есть в дереве.
    ///
    /// Вход: `env` — базовое окружение, пополняется значениями конфига.
    /// Ошибки: файл не читается или не разбирается.
    /// Побочные эффекты: изменяет `env`, пополняет определения шаблонов.
    fn exec_gn_file(&mut self, env: &mut Env, rel: &str) -> Result<(), String> {
        let path = self.root.join(rel);
        if !path.exists() || std::env::var("XTASK_NO_BUILDCONFIG").is_ok() {
            return Ok(());
        }
        let text = std::fs::read_to_string(&path)
            .map_err(|e| format!("не читается {}: {e}", path.display()))?;
        let stmts = parse_file(&text).map_err(|e| format!("{}: {e}", path.display()))?;
        self.files_parsed += 1;
        let dir = rel.rsplit_once('/').map(|(d, _)| d.to_string()).unwrap_or_default();
        self.exec_stmts(&stmts, env, &dir, "", rel)
    }

    fn exec_buildconfig(&mut self, env: &mut Env) -> Result<(), String> {
        let path = self.root.join("build/config/BUILDCONFIG.gn");
        if !path.exists() || std::env::var("XTASK_NO_BUILDCONFIG").is_ok() {
            return Ok(());
        }
        let before = env.vars().clone();
        let text = std::fs::read_to_string(&path)
            .map_err(|e| format!("не читается {}: {e}", path.display()))?;
        let stmts = parse_file(&text)
            .map_err(|e| format!("{}: {e}", path.display()))?;
        self.files_parsed += 1;
        let exec = self.exec_stmts(
            &stmts,
            env,
            "build/config",
            "",
            "build/config/BUILDCONFIG.gn",
        );
        if std::env::var("XTASK_TRACE_BUILDCONFIG").is_ok() {
            for (key, value) in env.vars() {
                if before.get(key) != Some(value) {
                    eprintln!(
                        "BUILDCONFIG {key}: {:?} -> {:?}",
                        before.get(key),
                        value
                    );
                }
            }
        }
        exec
    }

    /// Загружает и исполняет один файл `BUILD.gn`.
    ///
    /// Вход: `path`; `args` — настройки целевой сборки.
    /// Ошибки: файл не читается или не разбирается.
    /// Побочные эффекты: пополняет граф.
    pub fn eval_build_file(&mut self, path: &Path, args: &Env) -> Result<(), String> {
        let text = std::fs::read_to_string(path)
            .map_err(|e| format!("не читается {}: {e}", path.display()))?;
        let stmts = parse_file(&text)
            .map_err(|e| format!("{}: {e}", path.display()))?;
        let rel_dir = path
            .parent()
            .and_then(|p| p.strip_prefix(self.root).ok())
            .map(|p| p.to_string_lossy().to_string())
            .unwrap_or_default();
        let file = path
            .strip_prefix(self.root)
            .map(|p| p.display().to_string())
            .unwrap_or_else(|_| path.display().to_string());
        self.files_parsed += 1;
        self.loaded_dirs
            .insert((rel_dir.clone(), self.current_toolchain.clone()));
        let mut env = args.clone();
        self.exec_stmts(&stmts, &mut env, &rel_dir, "", &file)
    }

    /// Отдаёт собранный граф.
    ///
    /// Выход: граф с целями, рёбрами и неизвестными местами.
    /// Побочные эффекты: нет.
    pub fn finish(self) -> Graph {
        let mut edges: Vec<Edge> = self
            .edges
            .into_iter()
            .map(|(from, guard, to)| Edge { from, to, guard, declared: false })
            .collect();
        edges.sort_by(|a, b| (&a.from, &a.guard, &a.to).cmp(&(&b.from, &b.guard, &b.to)));
        let mut graph = Graph {
            targets: self.targets,
            reachable: self.needed,
            edges,
            unresolved: self.unresolved,
            files_parsed: self.files_parsed,
            import_hits: self.import_hits,
            import_misses: self.import_misses,
            import_uncached: self.import_uncached,
        };
        for e in &mut graph.edges {
            e.declared = graph.targets.contains(&e.to);
        }
        graph
    }

    /// Печатает значение переменной, если включена трассировка `XTASK_TRACE_VAR`.
    ///
    /// Вход: `file`; `guard`; `name`; `value`.
    /// Побочные эффекты: пишет в поток ошибок, ограничен числом записей.
    fn trace_var(&mut self, file: &str, guard: &str, name: &str, value: &Value) {
        if self.trace_limit == 0 {
            return;
        }
        let Ok(filter) = std::env::var("XTASK_TRACE_VAR") else { return };
        if !name.contains(filter.as_str()) {
            return;
        }
        eprintln!(
            "{file} [{}] {name} = {}",
            if guard.is_empty() { "нет" } else { guard },
            value_brief(value)
        );
        self.trace_limit -= 1;
        if self.trace_limit == 0 {
            eprintln!("… трассировка ограничена");
        }
    }

    /// Записывает неизвестное место, считая повторы.
    fn note(&mut self, file: &str, guard: &str, what: String) {
        *self
            .unresolved
            .entry(Unresolved { file: file.to_string(), guard: guard.to_string(), what })
            .or_insert(0) += 1;
    }

    /// Соединяет условия-стражи.
    fn join_guard(guard: &str, extra: &str) -> String {
        match (guard.is_empty(), extra.is_empty()) {
            (true, _) => extra.to_string(),
            (_, true) => guard.to_string(),
            _ => format!("{guard} && {extra}"),
        }
    }

    /// Читает и разбирает импортируемый файл, если его ещё нет в памяти.
    ///
    /// Вход: `key` — путь вида `//build/x.gni`.
    /// Выход: записи файла либо отсутствие, если файла нет (отмечается один раз).
    /// Ошибки: файл не читается или не разбирается.
    /// Побочные эффекты: пополняет кэш разобранных файлов.
    fn load_import_ast(&mut self, key: &str) -> Result<Option<Vec<Stmt>>, String> {
        if let Some(cached) = self.imports.get(key) {
            return Ok(Some(cached.clone()));
        }
        let rel = key.strip_prefix("//").unwrap_or(key);
        let full = self.root.join(rel);
        let text = match std::fs::read_to_string(&full) {
            Ok(text) => text,
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => {
                // Отмечаем каждый отсутствующий файл один раз.
                let what = format!("нет файла импорта: {}", full.display());
                if self.missing_imports.insert(full.display().to_string()) {
                    self.note(rel, "", what);
                }
                return Ok(None);
            }
            Err(e) => return Err(format!("не читается {}: {e}", full.display())),
        };
        let parsed = parse_file(&text).map_err(|e| format!("{}: {e}", full.display()))?;
        self.imports.insert(key.to_string(), parsed.clone());
        self.files_parsed += 1;
        Ok(Some(parsed))
    }

    /// Отпечаток контекста импорта: значения свободных переменных файла.
    ///
    /// Вход: `key`; `stmts`; `env`.
    /// Выход: sha256 строк «имя\tзначение» либо отсутствие, если значение
    /// хотя бы одной свободной переменной слишком велико для дешёвого отпечатка.
    /// Ошибки: нет.
    /// Зависимости: [`free_vars`], [`value_fingerprint`], [`is_small`], [`crate::hash::sha256_hex`].
    /// Побочные эффекты: пополняет кэш свободных переменных.
    fn context_fingerprint(
        &mut self,
        key: &str,
        stmts: &[Stmt],
        env: &Env,
    ) -> Result<Option<String>, String> {
        let free = match self.free_vars.get(key) {
            Some(list) => list.clone(),
            None => {
                let list: Vec<String> = free_vars(stmts).into_iter().collect();
                self.free_vars.insert(key.to_string(), list.clone());
                list
            }
        };
        let mut text = String::new();
        for name in &free {
            let value_text = match env.get_ref(name) {
                Some(value) => {
                    let mut budget = 64usize;
                    if !is_small(value, &mut budget) {
                        return Ok(None);
                    }
                    value_fingerprint(value)
                }
                None => "u".to_string(),
            };
            text.push_str(name);
            text.push('\t');
            text.push_str(&value_text);
            text.push('\n');
        }
        Ok(Some(crate::hash::sha256_hex(text.as_bytes())))
    }

    /// Исполняет список записей в заданном окружении.
    ///
    /// Вход: `stmts`; `env`; `dir` — каталог файла относительно корня;
    /// `guard` — текущее условие; `file` — имя файла для отчёта.
    /// Ошибки: вложенный файл не читается или не разбирается.
    /// Побочные эффекты: изменяет `env`, пополняет граф.
    fn exec_stmts(
        &mut self,
        stmts: &[Stmt],
        env: &mut Env,
        dir: &str,
        guard: &str,
        file: &str,
    ) -> Result<(), String> {
        for stmt in stmts {
            match stmt {
                Stmt::Assign(name, op, expr) => {
                    let expr =
                        &substitute_outputs(expr, &self.target_outputs, dir);
                    // Внутри declare_args значение по умолчанию не перекрывает
                    // уже заданное владельцем.
                    if self.declare_args > 0 && op == "=" && env.contains(name) {
                        continue;
                    }
                    let value = eval_expr(expr, env);
                    let tracks = (name == "deps" || name == "public_deps")
                        && !self.target_stack.is_empty();
                    // Для обычных переменных значение забирается без копии:
                    // `+=` на больших списках иначе становится квадратичным.
                    let before = if tracks { env.get(name) } else { Value::Unknown };
                    // Без копии значение забирается только из верхнего слоя:
                    // из нижнего слоя оно читается копией, иначе закрытие области
                    // стерло бы переменную внешней области.
                    let current = if env.has_in_top(name) {
                        env.take_top(name)
                    } else {
                        env.get(name)
                    };
                    let combined = match op.as_str() {
                        "=" => value,
                        "+=" => add(current, value),
                        "-=" => sub(current, value),
                        other => {
                            self.note(file, guard, format!("неизвестный знак присваивания {other}"));
                            Value::Unknown
                        }
                    };
                    if tracks {
                        self.track_deps(name, &before, &combined, guard, file);
                    }
                    if let Some(rec) = self.recordings.last_mut() {
                        if env.depth() == rec.base_depth {
                            rec.vars.push((name.clone(), combined.clone()));
                        }
                    }
                    env.set(name, combined);
                }
                Stmt::Import(expr) => {
                    let path = match eval_expr(expr, env) {
                        Value::Str(s) => s,
                        _ => {
                            self.note(
                                file,
                                guard,
                                format!("import: неизвестный путь {}", render(expr)),
                            );
                            continue;
                        }
                    };
                    // Путь с // разрешается от корня, иначе от каталога файла.
                    let key = if path.starts_with("//") {
                        path.clone()
                    } else if dir.is_empty() {
                        format!("//{path}")
                    } else {
                        format!("//{dir}/{path}")
                    };
                    let Some(stmts) = self.load_import_ast(&key)? else { continue };
                    // Повторное исполнение того же файла в том же контексте
                    // заменяется точным повторением записанного итога:
                    // отпечаток контекста считается по свободным переменным.
                    let fingerprint = self.context_fingerprint(&key, &stmts, env)?;
                    let cache_key = fingerprint.map(|fp| (key.clone(), fp));
                    if let Some(cache_key) = &cache_key {
                        if let Some(effects) = self.import_effects.get(cache_key) {
                            self.import_hits += 1;
                            for (name, value) in &effects.vars {
                                env.set(name, value.clone());
                            }
                            continue;
                        }
                        self.import_misses += 1;
                    } else {
                        // Контекст слишком велик для дешёвого отпечатка:
                        // честно исполняем без кэша, а не кэшируем вслепую.
                        self.import_uncached += 1;
                    }
                    let import_dir = key
                        .strip_prefix("//")
                        .and_then(|p| p.rsplit_once('/'))
                        .map(|(d, _)| d.to_string())
                        .unwrap_or_default();
                    let import_file = key.strip_prefix("//").unwrap_or(&key).to_string();
                    let recording = cache_key.is_some();
                    if recording {
                        self.recordings.push(RecordState {
                            base_depth: env.depth(),
                            vars: Vec::new(),
                        });
                    }
                    let exec = self.exec_stmts(&stmts, env, &import_dir, guard, &import_file);
                    if recording {
                        let rec = self.recordings.pop().expect("запись добавлена выше");
                        exec?;
                        if let Some(cache_key) = cache_key {
                            self.import_effects.insert(cache_key, ImportEffects { vars: rec.vars });
                        }
                    } else {
                        exec?;
                    }
                }
                Stmt::Foreach { var, list, body } => match eval_expr(list, env) {
                    Value::List(items) => {
                        let saved = env.get(var);
                        for item in items {
                            env.set(var, item);
                            self.exec_stmts(body, env, dir, guard, file)?;
                        }
                        env.set(var, saved);
                    }
                    _ => self.note(file, guard, format!("foreach: неизвестный список {}", render(list))),
                },
                Stmt::If { cond, then_branch, else_branch } => {
                    let text = render(cond);
                    let value = truthiness(&eval_expr(cond, env));
                    if let Ok(filter) = std::env::var("XTASK_TRACE_IF") {
                        if file.contains(filter.as_str()) {
                            eprintln!("{file}: if {text} => {value:?}");
                        }
                    }
                    match value {
                        Some(true) => {
                            self.exec_stmts(then_branch, env, dir, &Self::join_guard(guard, &text), file)?
                        }
                        Some(false) => {
                            if let Some(branch) = else_branch {
                                let negated = format!("!({text})");
                                self.exec_stmts(branch, env, dir, &Self::join_guard(guard, &negated), file)?;
                            }
                        }
                        None => self.note(file, guard, format!("if: неизвестное условие {text}")),
                    }
                }
                Stmt::Call { name, args, block } => {
                    self.exec_call(
                        name,
                        args,
                        block.as_deref(),
                        env,
                        &Site { dir, guard, file },
                    )?
                }
            }
        }
        Ok(())
    }

    /// Записывает добавленные записи списков зависимостей текущей цели.
    ///
    /// Вход: `name` (deps или public_deps); `before`; `combined`; `guard`; `file`.
    /// Зависимости: [`Self::note`]. Побочные эффекты: пополняет записи зависимостей.
    fn track_deps(&mut self, name: &str, before: &Value, combined: &Value, guard: &str, file: &str) {
        let target = self.target_stack.last().cloned().unwrap_or_default();
        match combined {
            Value::List(items) => {
                let old: Vec<Value> = match before {
                    Value::List(old) => old.clone(),
                    _ => Vec::new(),
                };
                for item in items {
                    if old.contains(item) {
                        continue;
                    }
                    match item {
                        Value::Str(s) => self
                            .dep_items
                            .entry(target.clone())
                            .or_default()
                            .push((s.clone(), guard.to_string())),
                        other => self.note(
                            file,
                            guard,
                            format!("{name} в {target}: запись не строка ({other:?})"),
                        ),
                    }
                }
            }
            Value::Unknown => {
                self.note(file, guard, format!("{name} в {target}: значение неизвестно"))
            }
            _ => {}
        }
    }

    /// Исполняет вызов с необязательным блоком.
    fn exec_call(
        &mut self,
        name: &str,
        args: &[crate::gn::parser::Expr],
        block: Option<&[Stmt]>,
        env: &mut Env,
        site: &Site<'_>,
    ) -> Result<(), String> {
        let (dir, guard, file) = (site.dir, site.guard, site.file);
        if name == "set_defaults" {
            // Значения по умолчанию для последующих целей указанного вида.
            if let (Some(arg), Some(block)) = (args.first(), block) {
                if let Value::Str(kind) = eval_expr(arg, env) {
                    self.defaults.insert(kind, block.to_vec());
                } else {
                    self.note(file, guard, "set_defaults: вид цели не строка".to_string());
                }
            }
            return Ok(());
        }
        if name == "toolchain" {
            // Объявление новой цепочки инструментов: её окружение - текущее
            // плюс переопределения из toolchain_args.
            if let Some(arg) = args.first() {
                let toolchain_name = match eval_expr(arg, env) {
                    Value::Str(s) => s,
                    other => {
                        self.note(
                            file,
                            guard,
                            format!("toolchain: имя неизвестно ({other:?})"),
                        );
                        return Ok(());
                    }
                };
                let toolchain_label = format!("//{dir}:{toolchain_name}");
                let mut tenv = env.clone();
                tenv.set("current_toolchain", Value::Str(toolchain_label.clone()));
                if let Some(block) = block {
                    let mut scope = tenv.clone();
                    scope.push_scope();
                    self.exec_stmts(block, &mut scope, dir, guard, file)?;
                    if let Value::Scope(fields) = scope.get("toolchain_args") {
                        for (key, value) in fields {
                            tenv.set(&key, value);
                        }
                    }
                    tenv.set("current_toolchain", Value::Str(toolchain_label.clone()));
                }
                self.contexts.entry(toolchain_label).or_insert(tenv);
            }
            return Ok(());
        }
        if name == "forward_variables_from" {
            // Встроенная функция GN: переносит переменные области (обычно invoker)
            // в текущую. Списо�� "*" переносит всё, кроме перечисленного третьим
            // доводом; список имён переносит только их.
            if let Some(Expr::Ident(scope)) = args.first() {
                let mut include_all = false;
                let mut names: Vec<String> = Vec::new();
                let mut exclude: Vec<String> = Vec::new();
                for (index, arg) in args.iter().enumerate().skip(1) {
                    match eval_expr(arg, env) {
                        Value::Str(s) if s == "*" => include_all = true,
                        Value::List(items) => {
                            let list: Vec<String> = items
                                .into_iter()
                                .filter_map(|v| if let Value::Str(s) = v { Some(s) } else { None })
                                .collect();
                            if index == 1 {
                                names.extend(list);
                            } else {
                                exclude.extend(list);
                            }
                        }
                        _ => {}
                    }
                }
                for (key, value) in env.with_prefix(&format!("{scope}.")) {
                    if exclude.contains(&key) {
                        continue;
                    }
                    if include_all || names.contains(&key) {
                        if key == "deps" || key == "public_deps" {
                            let before = env.get(&key);
                            self.track_deps(&key, &before, &value, guard, file);
                        }
                        env.set(&key, value);
                    }
                }
            }
            return Ok(());
        }
        if name == "declare_args" {
            // В GN declare_args задаёт переменные окружающей области, а не своей.
            if let Some(block) = block {
                self.declare_args += 1;
                let exec = self.exec_stmts(block, env, dir, guard, file);
                self.declare_args -= 1;
                exec?;
            }
            return Ok(());
        }
        if name == "template" {
            if let Some(crate::gn::parser::Expr::Str(template_name)) = args.first() {
                if let Some(body) = block {
                    self.templates.insert(template_name.clone(), body.to_vec());
                }
            } else {
                self.note(file, guard, "template без имени".to_string());
            }
            return Ok(());
        }
        if let Some(body) = self.templates.get(name).cloned() {
            // Область вызова: записи блока, затем область тела шаблона.
            env.push_scope();
            if let Some(block) = block {
                self.exec_stmts(block, env, dir, guard, file)?;
            }
            let invoker_vars = env.vars().clone();
            let target = match args.first() {
                Some(a) => match eval_expr(a, env) {
                    Value::Str(s) => s,
                    _ => name.to_string(),
                },
                None => name.to_string(),
            };
            env.push_scope();
            env.set("target_name", Value::Str(target));
            for (key, value) in invoker_vars {
                let name = format!("invoker.{key}");
                self.trace_var(file, guard, &name, &value);
                env.set(&name, value);
            }
            let exec = match self.defaults.get(name).cloned() {
                Some(defaults) => self
                    .exec_stmts(&defaults, env, dir, guard, file)
                    .and_then(|()| self.exec_stmts(&body, env, dir, guard, file)),
                None => self.exec_stmts(&body, env, dir, guard, file),
            };
            env.pop_scope();
            env.pop_scope();
            exec?;
            return Ok(());
        }
        if name == "target" {
            // Динамический вид цели: target(вид, имя) { ... }.
            let kind = args.first().map(|a| eval_expr(a, env)).unwrap_or(Value::Unknown);
            let target = args.get(1).map(|a| eval_expr(a, env)).unwrap_or(Value::Unknown);
            return match (kind, target) {
                (Value::Str(kind), Value::Str(target)) => {
                    self.exec_target(&kind, &target, block, env, site)
                }
                (kind, target) => {
                    self.note(
                        file,
                        guard,
                        format!("target(): вид {kind:?} или имя {target:?} неизвестны"),
                    );
                    Ok(())
                }
            };
        }
        if TARGET_KINDS.contains(&name) {
            let target = match args.first() {
                Some(a) => match eval_expr(a, env) {
                    Value::Str(s) => s,
                    other => {
                        self.note(file, guard, format!("цель {name}: имя не строка ({other:?})"));
                        return Ok(());
                    }
                },
                None => {
                    self.note(file, guard, format!("цель {name} без имени"));
                    return Ok(());
                }
            };
            return self.exec_target(name, &target, block, env, site);
        }
        // Неизвестный вызов с блоком: исполняется в отдежном окружении, а
        // объявленные внутри зависимости записываются как неизвестное место,
        // чтобы они не потерялись молча.
        if let Some(block) = block {
            if mentions_deps(block) {
                self.note(file, guard, format!("неизвестный вызов с зависимостями: {name}"));
            }
            env.push_scope();
            let exec = self.exec_stmts(block, env, dir, guard, file);
            env.pop_scope();
            exec?;
        }
        Ok(())
    }
}

impl Evaluator<'_> {
    /// Объявляет цель и собирает её зависимости.
    ///
    /// Вход: `target` — имя цели; `block`; `env`; `site`.
    /// Выход: успех после записи цели и её рёбер.
    /// Ошибки: вложенный файл не читается или не разбирается.
    /// Побочные эффекты: пополняет граф.
    fn exec_target(
        &mut self,
        kind: &str,
        target: &str,
        block: Option<&[Stmt]>,
        env: &mut Env,
        site: &Site<'_>,
    ) -> Result<(), String> {
        let (dir, file) = (site.dir, site.file);
        let label = self.format_label(&format!("//{dir}:{target}"), &self.current_toolchain);
        self.targets.insert(label.clone());
        env.push_scope();
        env.set("deps", Value::List(vec![]));
        env.set("public_deps", Value::List(vec![]));
        self.target_stack.push(label.clone());
        let defaults = self.defaults.get(kind).cloned().unwrap_or_default();
        let exec = self
            .exec_stmts(&defaults, env, dir, site.guard, file)
            .and_then(|()| match block {
                Some(block) => self.exec_stmts(block, env, dir, site.guard, file),
                None => Ok(()),
            });
        self.target_stack.pop();
        env.pop_scope();
        exec?;
        if let Value::List(items) = env.get("outputs") {
            let outputs: Vec<String> = items
                .into_iter()
                .filter_map(|v| if let Value::Str(s) = v { Some(s) } else { None })
                .collect();
            if !outputs.is_empty() {
                self.target_outputs.insert(label.clone(), outputs);
            }
        }
        if let Some(items) = self.dep_items.remove(&label) {
            // Цель объявлена, но нужной ещё не стала: зависимости хранятся и
            // раскрываются, когда на цель действительно сошлётся граф.
            self.declared_deps.entry(label).or_default().extend(items);
        }
        Ok(())
    }
}

/// Заменяет вызовы `get_target_outputs(<метка>)` на их значения из карты выходов.
///
/// Вход: `expr`; `outputs` — объявленные выходы целей; `dir` — каталог файла для
/// разрешения относительных меток.
/// Выход: выражение с подставленными списками; неизвестные вызовы остаются как есть.
/// Зависимости: [`resolve_label`]. Побочные эффекты: нет.
fn substitute_outputs(
    expr: &Expr,
    outputs: &BTreeMap<String, Vec<String>>,
    dir: &str,
) -> Expr {
    match expr {
        Expr::Call(name, args) if name == "get_target_outputs" && args.len() == 1 => {
            if let Expr::Str(label) = &args[0] {
                let full = resolve_label(dir, label);
                if let Some(list) = outputs.get(&full) {
                    return Expr::List(list.iter().map(|s| Expr::Str(s.clone())).collect());
                }
            }
            expr.clone()
        }
        Expr::Call(name, args) => Expr::Call(
            name.clone(),
            args.iter().map(|a| substitute_outputs(a, outputs, dir)).collect(),
        ),
        Expr::List(items) => {
            Expr::List(items.iter().map(|a| substitute_outputs(a, outputs, dir)).collect())
        }
        Expr::Binary(op, l, r) => Expr::Binary(
            op.clone(),
            Box::new(substitute_outputs(l, outputs, dir)),
            Box::new(substitute_outputs(r, outputs, dir)),
        ),
        Expr::Unary(op, inner) => Expr::Unary(
            op.clone(),
            Box::new(substitute_outputs(inner, outputs, dir)),
        ),
        Expr::Scope(stmts) => Expr::Scope(
            stmts
                .iter()
                .map(|s| match s {
                    Stmt::Assign(n, o, e) => {
                        Stmt::Assign(n.clone(), o.clone(), substitute_outputs(e, outputs, dir))
                    }
                    other => other.clone(),
                })
                .collect(),
        ),
        other => other.clone(),
    }
}

/// Стабильная запись значения для отпечатка контекста.
///
/// Вход: `value`.
/// Выход: строка, однозначно представляющая значение.
/// Зависимости: [`Value`]. Побочные эффекты: нет.
fn value_fingerprint(value: &Value) -> String {
    match value {
        Value::Bool(b) => format!("b:{b}"),
        Value::Str(s) => format!("s:{s}"),
        Value::List(items) => {
            let inner: Vec<String> = items.iter().map(value_fingerprint).collect();
            format!("l:[{}]", inner.join(","))
        }
        Value::Scope(fields) => {
            let inner: Vec<String> = fields
                .iter()
                .map(|(k, v)| format!("{k}={}", value_fingerprint(v)))
                .collect();
            format!("o:{{{}}}", inner.join(","))
        }
        Value::Unknown => "u".to_string(),
    }
}

/// Укладывается ли значение в небольшой предел, чтобы отпечаток был дешёвым.
///
/// Вход: `value`; `budget` — оставшееся число элементов.
/// Выход: да, если строки не длиннее 64 знаков и всего элементов не больше бюджета.
/// Зависимости: [`Value`]. Побочные эффекты: уменьшает `budget`.
fn is_small(value: &Value, budget: &mut usize) -> bool {
    match value {
        Value::Bool(_) | Value::Unknown => true,
        Value::Scope(fields) => {
            if fields.len() > *budget {
                return false;
            }
            *budget -= fields.len();
            fields.values().all(|item| is_small(item, budget))
        }
        Value::Str(s) => s.len() <= 64,
        Value::List(items) => {
            if items.len() > *budget {
                return false;
            }
            *budget -= items.len();
            items.iter().all(|item| is_small(item, budget))
        }
    }
}

/// Свободные переменные файла: читаемые, но не назначенные раньше в файле.
///
/// Считается с запасом в сторону ошибки: присваивания внутри блоков не
/// убирают имя из свободных, поэтому отпечаток контекста учитывает лишнее,
/// но никогда не пропускает нужное.
///
/// Вход: записи файла.
/// Выход: имена в порядке первого чтения.
/// Зависимости: нет. Побочные эффекты: нет.
fn free_vars(stmts: &[Stmt]) -> BTreeSet<String> {
    let mut assigned: BTreeSet<String> = BTreeSet::new();
    let mut free: Vec<String> = Vec::new();
    scan_stmts(stmts, &mut assigned, &mut free);
    free.into_iter().collect()
}

/// Обходит записи, собирая чтения и верхнеуровневые присваивания.
fn scan_stmts(stmts: &[Stmt], assigned: &mut BTreeSet<String>, free: &mut Vec<String>) {
    for stmt in stmts {
        match stmt {
            Stmt::Assign(name, op, expr) => {
                if op != "=" {
                    take_read(name, assigned, free);
                }
                scan_expr(expr, assigned, free);
                assigned.insert(name.clone());
            }
            Stmt::Import(expr) => scan_expr(expr, assigned, free),
            Stmt::If { cond, then_branch, else_branch } => {
                scan_expr(cond, assigned, free);
                scan_block(then_branch, assigned, free);
                if let Some(branch) = else_branch {
                    scan_block(branch, assigned, free);
                }
            }
            Stmt::Foreach { var, list, body } => {
                scan_expr(list, assigned, free);
                let mut inner = assigned.clone();
                inner.insert(var.clone());
                scan_block(body, &mut inner, free);
            }
            Stmt::Call { name: _, args, block } => {
                for arg in args {
                    scan_expr(arg, assigned, free);
                }
                if let Some(block) = block {
                    scan_block(block, assigned, free);
                }
            }
        }
    }
}

/// Обходит блок с запасом: присваивания внутри блока не сокращают свободные.
fn scan_block(stmts: &[Stmt], assigned: &mut BTreeSet<String>, free: &mut Vec<String>) {
    let mut inner = assigned.clone();
    scan_stmts(stmts, &mut inner, free);
}

/// Записывает чтение имени.
fn take_read(name: &str, assigned: &BTreeSet<String>, free: &mut Vec<String>) {
    if !assigned.contains(name) && !free.iter().any(|f| f == name) {
        free.push(name.to_string());
    }
}

/// Обходит выражение, собирая чтения имён.
fn scan_expr(expr: &Expr, assigned: &BTreeSet<String>, free: &mut Vec<String>) {
    match expr {
        Expr::Ident(name) => {
            if name != "true" && name != "false" {
                take_read(name, assigned, free);
            }
        }
        Expr::Bool(_) | Expr::Str(_) | Expr::Num(_) => {}
        Expr::List(items) => {
            for item in items {
                scan_expr(item, assigned, free);
            }
        }
        Expr::Call(_, args) => {
            for arg in args {
                scan_expr(arg, assigned, free);
            }
        }
        Expr::Binary(_, left, right) => {
            scan_expr(left, assigned, free);
            scan_expr(right, assigned, free);
        }
        Expr::Unary(_, inner) => scan_expr(inner, assigned, free),
        Expr::Scope(stmts) => {
            let mut inner = assigned.clone();
            scan_stmts(stmts, &mut inner, free);
        }
    }
}

/// Сложение значений для `+=`.
fn add(left: Value, right: Value) -> Value {
    match (left, right) {
        (Value::List(mut a), Value::List(b)) => {
            a.extend(b);
            Value::List(a)
        }
        (Value::Str(a), Value::Str(b)) => Value::Str(format!("{a}{b}")),
        (Value::List(mut a), Value::Str(b)) => {
            a.push(Value::Str(b));
            Value::List(a)
        }
        (Value::Unknown, _) | (_, Value::Unknown) => Value::Unknown,
        (Value::Scope(_), _) | (_, Value::Scope(_)) => Value::Unknown,
        _ => Value::Unknown,
    }
}

/// Вычитание значений для `-=`.
fn sub(left: Value, right: Value) -> Value {
    match (left, right) {
        (Value::List(a), Value::List(b)) => {
            Value::List(a.into_iter().filter(|x| !b.contains(x)).collect())
        }
        (Value::Unknown, _) | (_, Value::Unknown) => Value::Unknown,
        (Value::Scope(_), _) | (_, Value::Scope(_)) => Value::Unknown,
        _ => Value::Unknown,
    }
}

/// Есть ли в блоке записи, меняющие списки зависимостей.
fn mentions_deps(stmts: &[Stmt]) -> bool {
    stmts.iter().any(|s| match s {
        Stmt::Assign(name, _, _) => name == "deps" || name == "public_deps",
        Stmt::Call { block, .. } => block.as_deref().map(mentions_deps).unwrap_or(false),
        Stmt::If { then_branch, else_branch, .. } => {
            mentions_deps(then_branch)
                || else_branch.as_deref().map(mentions_deps).unwrap_or(false)
        }
        Stmt::Foreach { body, .. } => mentions_deps(body),
        _ => false,
    })
}

#[cfg(test)]
mod substitute_tests {
    use super::substitute_outputs;
    use crate::gn::parser::Expr;
    use std::collections::BTreeMap;

    #[test]
    fn replaces_known_target_outputs() {
        let mut map = BTreeMap::new();
        map.insert("//x:gen".to_string(), vec!["a.cc".to_string(), "b.h".to_string()]);
        let expr = Expr::Call(
            "get_target_outputs".into(),
            vec![Expr::Str(":gen".into())],
        );
        let out = substitute_outputs(&expr, &map, "x");
        assert_eq!(
            out,
            Expr::List(vec![Expr::Str("a.cc".into()), Expr::Str("b.h".into())])
        );
    }

    #[test]
    fn keeps_unknown_calls() {
        let map = BTreeMap::new();
        let expr = Expr::Call(
            "get_target_outputs".into(),
            vec![Expr::Str(":unknown".into())],
        );
        assert_eq!(substitute_outputs(&expr, &map, "x"), expr);
    }
}

#[cfg(test)]
mod brief_tests {
    use super::value_brief;
    use crate::gn::eval::Value;

    #[test]
    fn brief_forms() {
        assert_eq!(value_brief(&Value::Bool(true)), "логическое true");
        assert_eq!(value_brief(&Value::Unknown), "НЕИЗВЕСТНО");
        let long = "я".repeat(200);
        let brief = value_brief(&Value::Str(long));
        assert!(brief.chars().count() < 120, "длинная строка сокращается: {brief}");
        let list = Value::List(vec![Value::Str("a".into()), Value::Str("b".into())]);
        assert_eq!(value_brief(&list), "список[2] (строка \"a\", строка \"b\")");
    }
}
