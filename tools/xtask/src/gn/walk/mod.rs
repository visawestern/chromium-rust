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
use crate::gn::graph::{Edge, Graph, Unresolved};
use crate::gn::labels::{label_dir, render, resolve_label};

mod exec;
mod helpers;

use helpers::*;

#[cfg(test)]
mod tests;

#[cfg(test)]
mod brief_tests;
use crate::gn::parser::{parse_file, Expr, Stmt};

/// Запомненный итог исполнения импортированного файла.
#[derive(Debug, Clone)]
struct ImportEffects {
    /// Изменённые переменные в порядке присваивания; только слой верхнего уровня.
    vars: Vec<(String, Value)>,
    /// Шаблоны, объявленные при исполнении, в порядке объявления.
    templates: Vec<(String, TemplateDef)>,
}

/// Запись первого исполнения импорта.
struct RecordState {
    /// Глубина окружения в начале импорта.
    base_depth: usize,
    /// Изменённые переменные.
    vars: Vec<(String, Value)>,
    /// Объявленные шаблоны.
    templates: Vec<(String, TemplateDef)>,
}



/// Место исполнения: каталог, условие-страж и файл для отчёта.
struct Site<'a> {
    dir: &'a str,
    guard: &'a str,
    file: &'a str,
}

/// Стандартные переменные цели GN, для которых `+=` начинается с пустого списка.
const STANDARD_TARGET_VARS: &[&str] = &[
    "sources",
    "defines",
    "include_dirs",
    "cflags",
    "cflags_cc",
    "ldflags",
    "inputs",
    "outputs",
    "data",
    "data_deps",
    "public_configs",
    "configs",
    "deps",
    "public_deps",
];

/// Относится ли имя к стандартным переменным цели.
///
/// Вход: `name`.
/// Выход: да, если имя входит в [`STANDARD_TARGET_VARS`].
/// Зависимости: нет. Побочные эффекты: нет.
fn is_standard_target_var(name: &str) -> bool {
    STANDARD_TARGET_VARS.contains(&name)
}

/// Виды вызовов, объявляющих цели GN.
const TARGET_KINDS: &[&str] = &[
    "config",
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

/// Определение шаблона: тело и захваченные при объявлении значения
/// свободных переменных (замыкание GN).
type TemplateDef = (Vec<Stmt>, BTreeMap<String, Value>);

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
    /// Видимые сейчас шаблоны по имени: область одного файла BUILD.gn
    /// поверх базовых из BUILDCONFIG.
    templates: BTreeMap<String, TemplateDef>,
    /// Базовые шаблоны из BUILDCONFIG, видимые в каждом файле.
    base_templates: BTreeMap<String, TemplateDef>,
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
    /// Уже поставленные в очередь метки цепочек инструментов.
    queued_toolchains: BTreeSet<String>,
    /// Имена, присвоенные текущим блоком вызова шаблона (стек вложенности).
    assigned_stack: Vec<BTreeSet<String>>,
    /// Предварительный проход: собираются только объявления и выходы.
    prepass: bool,
    /// Стек исполняемых шаблонов.
    template_stack: Vec<String>,
    /// Имя текущего экземпляра шаблона (значение target_name).
    instance_name: Option<String>,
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
            base_templates: BTreeMap::new(),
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
            queued_toolchains: BTreeSet::new(),
            assigned_stack: Vec::new(),
            prepass: false,
            template_stack: Vec::new(),
            instance_name: None,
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
        self.exec_dotfile_defaults(&mut base)?;
        self.exec_gn_file(&mut base, "build/config/gclient_args.gni")?;
        self.exec_buildconfig(&mut base)?;
        // Шаблоны BUILDCONFIG видны в каждом файле; дальше области файлов
        // изолированы (как в GN, где импорт определяет видимость шаблона).
        self.base_templates = self.templates.clone();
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
            // Зависимости самой цепочки инструментов входят в граф, как в GN.
            if self.queued_toolchains.insert(toolchain.clone()) {
                queue.push((toolchain.clone(), self.default_toolchain.clone()));
            }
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
            let dir = label_dir(&label).to_string();
            if self.loaded_dirs.contains(&(dir.clone(), toolchain.clone())) {
                // Файл уже разобран: раскрываем записанные зависимости цели.
                if std::env::var("XTASK_TRACE_NEEDED").is_ok() && full_label.contains("platform:platform") {
                eprintln!(
                    "раскрытие {full_label}: записано {}",
                    self.declared_deps.get(&full_label).map(|v| v.len()).unwrap_or(0)
                );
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
                let tc_dir = label_dir(&toolchain).to_string();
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
            if std::env::var("XTASK_TRACE_NEEDED").is_ok() && full_label.contains("platform:platform") {
                eprintln!(
                    "после загрузки {full_label}: записано {}",
                    self.declared_deps.get(&full_label).map(|v| v.len()).unwrap_or(0)
                );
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

    /// Применяет `default_args` из корневого файла `.gn` к базовому окружению.
    ///
    /// Как в GN, значения `default_args` главнее умолчаний `declare_args`,
    /// но ниже явных аргументов сборки; в нашем реестре аргументов
    /// (`registry/gn-args-mac.tsv`) ключи `default_args` отсутствуют как
    /// явные аргументы, поэтому они записываются поверх базового слоя.
    /// Неизвестные значения не записываются и отмечаются в отчёте.
    ///
    /// Вход: `env` — базовое окружение.
    /// Ошибки: файл `.gn` не читается или не разбирается.
    /// Побочные эффекты: изменяет `env`.
    fn exec_dotfile_defaults(&mut self, env: &mut Env) -> Result<(), String> {
        let path = self.root.join(".gn");
        if !path.exists() {
            return Ok(());
        }
        let text = std::fs::read_to_string(&path)
            .map_err(|e| format!("не читается {}: {e}", path.display()))?;
        let stmts = parse_file(&text).map_err(|e| format!("{}: {e}", path.display()))?;
        for stmt in &stmts {
            if let Stmt::Assign(name, op, expr) = stmt {
                if name == "default_args" && op == "=" {
                    match eval_expr(expr, env) {
                        Value::Scope(fields) => {
                            for (key, value) in fields {
                                if value == Value::Unknown {
                                    self.note(
                                        ".gn",
                                        "",
                                        format!("default_args: значение {key} неизвестно"),
                                    );
                                } else {
                                    env.set(&key, value);
                                }
                            }
                        }
                        other => {
                            self.note(
                                ".gn",
                                "",
                                format!("default_args: не область ({other:?})"),
                            );
                        }
                    }
                }
            }
        }
        Ok(())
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

    /// Исполняет главный строительный конфиг GN в окружении эталона.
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

    /// Дополняет окружение файла встроенными переменными каталога цели.
    ///
    /// Вход: `env`; `rel_dir` — каталог файла относительно корня.
    /// Выход: нет. Побочные эффекты: ставит `target_out_dir` и
    /// `target_gen_dir` от корневых каталогов сборки, как в GN.
    fn augment_dir_vars(env: &mut Env, rel_dir: &str) {
        for (root_name, target_name) in [
            ("root_out_dir", "target_out_dir"),
            ("root_gen_dir", "target_gen_dir"),
        ] {
            if let Value::Str(root) = env.get(root_name) {
                let value = if rel_dir.is_empty() {
                    root.clone()
                } else {
                    format!("{root}/{rel_dir}")
                };
                env.set(target_name, Value::Str(value));
            }
        }
    }

    /// Загружает и исполняет один файл `BUILD.gn`.
    ///
    /// Вход: `path`; `args` — настройки целевой сборки.
    /// Выход: успех после исполнения файла.
    /// Ошибки: файл не читается или не разбирается.
    /// Побочные эффекты: пополняет граф.
    pub fn eval_build_file(&mut self, path: &Path, args: &Env) -> Result<(), String> {
        let (stmts, rel_dir, file) = self.load_file_parts(path)?;
        // Предварительный проход: как GN при разрешении get_target_outputs,
        // сначала узнаём выходы целей этого файла. Проход идёт в отдельном
        // исполнителе, чтобы его побочные следствия не влияли на настоящий:
        // забираются только выходы целей.
        let mut scout = Evaluator::new(self.root);
        scout.prepass = true;
        scout.default_toolchain = self.default_toolchain.clone();
        scout.current_toolchain = self.current_toolchain.clone();
        scout.contexts = self.contexts.clone();
        scout.templates = self.base_templates.clone();
        scout.base_templates = self.base_templates.clone();
        let mut pre_env = args.clone();
        pre_env.set("__current_dir", Value::Str(rel_dir.clone()));
        if !scout.current_toolchain.is_empty() {
            pre_env.set(
                "current_toolchain",
                Value::Str(scout.current_toolchain.clone()),
            );
        }
        Self::augment_dir_vars(&mut pre_env, &rel_dir);
        scout.exec_stmts(&stmts, &mut pre_env, &rel_dir, "", &file)?;
        let mut runtime_enabled_seen = false;
        for (label, outputs) in scout.target_outputs {
            if label.contains("runtime_enabled") {
                runtime_enabled_seen = true;
            }
            self.target_outputs.insert(label, outputs);
        }
        if std::env::var("XTASK_TRACE_PREPASS").is_ok() {
            eprintln!(
                "предварительный проход {file}: выходов {}, runtime_enabled: {runtime_enabled_seen}",
                self.target_outputs.len()
            );
        }
        if std::env::var("XTASK_TRACE_PREPASS").is_ok() {
            eprintln!(
                "предварительный проход {file}: выходов целей {}",
                self.target_outputs.len()
            );
        }
        self.files_parsed += 1;
        self.loaded_dirs
            .insert((rel_dir.clone(), self.current_toolchain.clone()));
        let mut env = args.clone();
        env.set("__current_dir", Value::Str(rel_dir.clone()));
        if !self.current_toolchain.is_empty() {
            env.set(
                "current_toolchain",
                Value::Str(self.current_toolchain.clone()),
            );
        }
        Self::augment_dir_vars(&mut env, &rel_dir);
        // Область шаблонов этого файла: только базовые из BUILDCONFIG плюс
        // его импорты; после файла область восстанавливается.
        let saved_templates = std::mem::replace(&mut self.templates, self.base_templates.clone());
        let result = self.exec_stmts(&stmts, &mut env, &rel_dir, "", &file);
        self.templates = saved_templates;
        result
    }

    /// Читает и разбирает файл, возвращая записи, каталог и имя для отчёта.
    ///
    /// Вход: `path` - файл GN.
    /// Выход: записи, каталог относительно корня, имя файла относительно корня.
    /// Ошибки: файл не читается или не разбирается.
    fn load_file_parts(&mut self, path: &Path) -> Result<(Vec<Stmt>, String, String), String> {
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
        Ok((stmts, rel_dir, file))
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
        self.trace_var_from(file, guard, name, value, "");
    }

    /// Печатает значение переменной с указанием источника выражения.
    ///
    /// Вход: `file`; `guard`; `name`; `value`; `origin` - текст правой части.
    /// Побочные эффекты: пишет в поток ошибок при включённой трассировке.
    fn trace_var_from(
        &mut self,
        file: &str,
        guard: &str,
        name: &str,
        value: &Value,
        origin: &str,
    ) {
        if self.trace_limit == 0 {
            return;
        }
        let Ok(filter) = std::env::var("XTASK_TRACE_VAR") else { return };
        if !name.contains(filter.as_str()) {
            return;
        }
        if let Ok(target_filter) = std::env::var("XTASK_TRACE_VAR_TARGET") {
            let in_target = self
                .target_stack
                .iter()
                .any(|t| t.contains(target_filter.as_str()));
            let short = target_filter.rsplit(':').next().unwrap_or(&target_filter);
            let in_template = match self.instance_name.as_deref() {
                Some(instance) => instance == short || instance.starts_with(&format!("{short}_")),
                None => false,
            };
            if !in_target && !in_template {
                return;
            }
        }
        eprintln!(
            "{file} [{}] {}{name} = {}{}",
            if guard.is_empty() { "нет" } else { guard },
            match self.target_stack.last() {
                Some(target) => format!("{target}: "),
                None => String::new(),
            },
            value_brief(value),
            if origin.is_empty() { String::new() } else { format!(" ← {origin}") }
        );
        self.trace_limit -= 1;
        if self.trace_limit == 0 {
            eprintln!("… трассировка ограничена");
        }
    }

    /// Записывает неизвестное место, считая повторы.
    fn note(&mut self, file: &str, guard: &str, what: String) {
        if self.prepass {
            return;
        }
        // Привязка к текущей цели или шаблону делает отчёт пригодным для разбора.
        let what = match (self.target_stack.last(), self.template_stack.last()) {
            (Some(target), _) => format!("{what} [цель {target}]"),
            (None, Some(template)) => format!("{what} [шаблон {template}]"),
            (None, None) => what,
        };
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


    /// Записывает добавленные записи списков зависимостей текущей цели.
    ///
    /// Вход: `name` (deps или public_deps); `before`; `combined`; `guard`; `file`.
    /// Зависимости: [`Self::note`]. Побочные эффекты: пополняет записи зависимостей.
    fn track_deps(&mut self, name: &str, before: &Value, combined: &Value, guard: &str, file: &str) {
        // Вне цели зависимости не принадлежат никакой цели: в GN они попадут
        // в неё позже через invoker и будут учтены при переносе.
        let Some(target) = self.target_stack.last().cloned() else {
            return;
        };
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

}

impl Evaluator<'_> {
}












