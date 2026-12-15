//! Построение графа модулей из дерева GN эталона.
//!
//! Обход начинается с файлов `BUILD.gn` основного хранилища R0; каталоги
//! вложенных хранилищ пропускаются (у них собственный мир GN). Каждая
//! объявленная цель получает постоянную метку `//путь:имя`; рёбра берутся из
//! списков `deps` и `public_deps` после вычисления условий с настройками
//! целевой сборки. Для каждого ребра сохраняется условие-страж, при котором
//! оно возникло, поэтому общие и платформенные зависимости различаются по
//! записи, а не на глаз.
//!
//! Что разворачивается: `template` с последующим вызовом, `foreach`,
//! `import` файлов GNI, `if`/`else` при известных значениях настроек.
//!
//! Что не разворачивается и записывается в отчёт неизвестных мест: вызов
//! шаблона до его объявления, функции вычисления значений, неизвестные
//! переменные в условиях, вызовы `action`-подобных целей без явного списка
//! зависимостей.

use std::collections::{BTreeMap, BTreeSet};
use std::path::Path;

use crate::gn::eval::Env;

/// Ребро графа зависимостей.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Edge {
    /// Метка цели-источника.
    pub from: String,
    /// Метка цели-получателя.
    pub to: String,
    /// Условие-страж, при котором возникло ребро; пусто для безусловного.
    pub guard: String,
    /// Цель-получатель объявлена в разобранном дереве.
    pub declared: bool,
}

/// Неизвестное место, требующее ручного решения.
#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord)]
pub struct Unresolved {
    /// Файл эталона, где встретилось.
    pub file: String,
    /// Условие-страж в этот момент.
    pub guard: String,
    /// Что именно не развёрнуто.
    pub what: String,
}

/// Итог построения графа.
#[derive(Debug, Default)]
pub struct Graph {
    /// Все объявленные цели.
    pub targets: BTreeSet<String>,
    /// Достижимые от корневой цели.
    pub reachable: BTreeSet<String>,
    /// Все рёбра.
    pub edges: Vec<Edge>,
    /// Не развёрнутые места и число повторов каждого.
    pub unresolved: BTreeMap<Unresolved, usize>,
    /// Разобранных файлов GN и GNI.
    pub files_parsed: usize,
    /// Попаданий в кэш импортов.
    pub import_hits: usize,
    /// Промахов кэша импортов.
    pub import_misses: usize,
    /// Импортов без кэша из-за большого контекста.
    pub import_uncached: usize,
}

impl Graph {
    /// Записывает рёбра в текстовый вид: `<источник>\t<страж>\t<получатель>`.
    pub fn edges_tsv(&self) -> String {
        let mut out = String::new();
        for e in &self.edges {
            out.push_str(&format!("{}\t{}\t{}\n", e.from, e.guard, e.to));
        }
        out
    }

    /// Записывает неизвестные места: `<повторов>\t<файл>\t<страж>\t<что>`.
    pub fn unresolved_tsv(&self) -> String {
        let mut out = String::new();
        for (u, count) in &self.unresolved {
            out.push_str(&format!("{count}\t{}\t{}\t{}\n", u.file, u.guard, u.what));
        }
        out
    }
}

/// Итоги графа по условиям-стражам рёбер.
#[derive(Debug, Default, Clone, PartialEq, Eq)]
pub struct EdgeSummary {
    /// Всего рёбер.
    pub total: usize,
    /// Рёбер без условия: общие для всех платформ.
    pub common: usize,
    /// Рёбер под платформенными условиями по имени условия.
    pub platform: BTreeMap<String, usize>,
    /// Рёбер в цели, не объявленные в разобранном дереве.
    pub undeclared: usize,
}

/// Имена платформенных условий GN.
const PLATFORM_MARKERS: &[&str] = &[
    "is_mac",
    "is_apple",
    "is_win",
    "is_linux",
    "is_android",
    "is_ios",
    "is_chromeos",
    "is_fuchsia",
    "is_posix",
    "target_os",
    "host_os",
    "is_castos",
];

/// Разбирает запись рёбер обратно из текста [`Graph::edges_tsv`].
///
/// Вход: `text` — строки `<источник>\t<страж>\t<получатель>`.
/// Выход: рёбра.
/// Ошибки: строка с неверным числом полей.
/// Побочные эффекты: нет.
pub fn parse_edges(text: &str) -> Result<Vec<Edge>, String> {
    let mut out = Vec::new();
    for (n, line) in text.lines().enumerate() {
        if line.trim().is_empty() {
            continue;
        }
        let fields: Vec<&str> = line.split('\t').collect();
        if fields.len() != 3 {
            return Err(format!("строка {}: неверное число полей", n + 1));
        }
        out.push(Edge {
            from: fields[0].to_string(),
            guard: fields[1].to_string(),
            to: fields[2].to_string(),
            declared: true,
        });
    }
    Ok(out)
}

/// Делит рёбра на общие и платформенные по условию-стражу.
///
/// Вход: `edges` — рёбра графа.
/// Выход: итоги.
/// Зависимости: [`PLATFORM_MARKERS`]. Побочные эффекты: нет.
pub fn summarize_edges(edges: &[Edge]) -> EdgeSummary {
    let mut summary = EdgeSummary { total: edges.len(), ..EdgeSummary::default() };
    for e in edges {
        if !e.declared {
            summary.undeclared += 1;
        }
        if e.guard.is_empty() {
            summary.common += 1;
            continue;
        }
        match PLATFORM_MARKERS.iter().find(|m| e.guard.contains(**m)) {
            Some(marker) => *summary.platform.entry((*marker).to_string()).or_insert(0) += 1,
            None => summary.common += 1,
        }
    }
    summary
}

/// Собирает граф зависимостей по дереву эталона.
///
/// Как и настоящий GN, загружаются только файлы, достижимые от корневой
/// цели: `//chrome:chrome` для первой целевой сборки. Прочие файлы дерева
/// (например, оболочки чужих систем) не исполняются и в граф не попадают.
///
/// Вход: `root` — корень основного хранилища R0; `args` — значения настроек
/// целевой сборки (например, `is_mac = true`); `anchor` — метка корневой цели.
/// Выход: граф.
/// Ошибки: дерево не читается, файл GN не разбирается, у корневой цели нет файла.
/// Зависимости: [`parse_file`], [`eval_expr`].
/// Побочные эффекты: читает дерево эталона.
pub fn build_graph(root: &Path, args: &Env, anchor: &str) -> Result<Graph, String> {
    let mut evaluator = crate::gn::walk::Evaluator::new(root);
    evaluator.load_from_anchor(anchor, args)?;
    Ok(evaluator.finish())
}

#[cfg(test)]
mod tests {
    use super::build_graph;
    use crate::gn::eval::{Env, Value};

    /// Проверяет разбор записей рёбер обратно и сводку по стражам.
    #[test]
    fn edges_roundtrip_and_summary() {
        use super::{parse_edges, summarize_edges, Edge};
        let edges = vec![
            Edge { from: "//:a".into(), to: "//b:b".into(), guard: "".into(), declared: true },
            Edge { from: "//:a".into(), to: "//c:c".into(), guard: "is_mac".into(), declared: true },
            Edge {
                from: "//:a".into(),
                to: "//d:d".into(),
                guard: "is_mac && is_debug".into(),
                declared: false,
            },
            Edge { from: "//:a".into(), to: "//e:e".into(), guard: "enable_x".into(), declared: true },
        ];
        let text = {
            let mut s = String::new();
            for e in &edges {
                s.push_str(&format!("{}\t{}\t{}\n", e.from, e.guard, e.to));
            }
            s
        };
        assert_eq!(parse_edges(&text).unwrap().len(), 4);
        assert!(parse_edges("a\tb").is_err());
        let summary = summarize_edges(&edges);
        assert_eq!(summary.total, 4);
        assert_eq!(summary.common, 2);
        assert_eq!(summary.platform.get("is_mac"), Some(&2));
        assert_eq!(summary.undeclared, 1);
    }

    /// Проверяет перенос зависимостей из invoker в цель.
    #[test]
    fn forward_variables_from_invoker_keeps_deps() {
        let root = std::env::temp_dir().join(format!("xtask-gn-fwd-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&root);
        std::fs::create_dir_all(&root).unwrap();
        std::fs::write(
            root.join("BUILD.gn"),
            r#"
template("my_component") {
  source_set(target_name) {
    forward_variables_from(invoker, "*")
  }
}
my_component("x") {
  deps = [ "//a" ]
}
"#,
        )
        .unwrap();
        let graph = build_graph(&root, &Env::new(), "//:x").unwrap();
        let deps: Vec<&str> = graph.edges.iter().map(|e| e.to.as_str()).collect();
        assert_eq!(deps, vec!["//a:a"]);
        let _ = std::fs::remove_dir_all(&root);
    }

    /// Проверяет умолчания set_defaults для вида цели.
    #[test]
    fn invoker_has_only_block_assignments() {
        let root = std::env::temp_dir().join(format!("xtask-gn-inv2-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&root);
        std::fs::create_dir_all(&root).unwrap();
        std::fs::write(
            root.join("BUILD.gn"),
            r#"
template("inner") {
  source_set(target_name) {
    if (defined(invoker.outputs)) {
      deps = [ "//bad" ]
    } else {
      deps = [ "//good" ]
    }
  }
}
template("outer") {
  outputs = [ "x" ]
  inner("t") {
  }
}
outer("o") {
}
"#,
        )
        .unwrap();
        let graph = build_graph(&root, &Env::new(), "//:t").unwrap();
        let deps: Vec<&str> = graph.edges.iter().map(|e| e.to.as_str()).collect();
        assert_eq!(deps, vec!["//good:good"], "стандартные переменные не попадают в invoker: {deps:?}");
        let _ = std::fs::remove_dir_all(&root);
    }

    #[test]
    /// Проверяет запасное разрешение invoker из объемлющей области.
    fn invoker_falls_back_to_enclosing_scope() {
        let root = std::env::temp_dir().join(format!("xtask-gn-inv-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&root);
        std::fs::create_dir_all(&root).unwrap();
        std::fs::write(
            root.join("BUILD.gn"),
            r#"
template("inner") {
  source_set(target_name) {
    deps = invoker.x
  }
}
template("outer") {
  x = [ "//a" ]
  inner("t") {
  }
}
outer("o") {
}
"#,
        )
        .unwrap();
        let graph = build_graph(&root, &Env::new(), "//:o").unwrap();
        assert!(graph.targets.contains("//:t"), "цель объявлена: {:?}", graph.targets);
        let _ = std::fs::remove_dir_all(&root);
    }

    #[test]
    /// Проверяет применение set_defaults к целям.
    fn set_defaults_apply_to_targets() {
        let root = std::env::temp_dir().join(format!("xtask-gn-sd-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&root);
        std::fs::create_dir_all(&root).unwrap();
        std::fs::write(
            root.join("BUILD.gn"),
            "set_defaults(\"source_set\") {\n  deps = [ \"//d\" ]\n}\nsource_set(\"a\") {\n}\n",
        )
        .unwrap();
        let graph = build_graph(&root, &Env::new(), "//:a").unwrap();
        let deps: Vec<&str> = graph.edges.iter().map(|e| e.to.as_str()).collect();
        assert_eq!(deps, vec!["//d:d"]);
        let _ = std::fs::remove_dir_all(&root);
    }

    /// Проверяет отдельные контексты цепочек и настройки из toolchain_args.
    #[test]
    fn toolchain_target_deps_are_included() {
        let root = std::env::temp_dir().join(format!("xtask-gn-tcd-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&root);
        std::fs::create_dir_all(root.join("x")).unwrap();
        std::fs::write(
            root.join("BUILD.gn"),
            "toolchain(\"host\") {\n  deps = [ \"//x\" ]\n}\ngroup(\"g\") {\n  deps = [ \"//:g2(//:host)\" ]\n}\ngroup(\"g2\") {}\n",
        )
        .unwrap();
        std::fs::write(root.join("x/BUILD.gn"), "group(\"x\") {}\n").unwrap();
        let graph = build_graph(&root, &Env::new(), "//:g").unwrap();
        let edges: Vec<(&str, &str)> =
            graph.edges.iter().map(|e| (e.from.as_str(), e.to.as_str())).collect();
        assert!(
            edges.contains(&("//:host", "//x:x")),
            "зависимости цели цепочки входят в граф: {edges:?}"
        );
        let _ = std::fs::remove_dir_all(&root);
    }

    #[test]
    /// Проверяет разрешение выходов цели, объявленной позже.
    fn prepass_resolves_late_target_outputs() {
        let root = std::env::temp_dir().join(format!("xtask-gn-pre-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&root);
        std::fs::create_dir_all(&root).unwrap();
        std::fs::write(
            root.join("BUILD.gn"),
            r#"
template("t") {
  source_set(target_name) {
    deps = invoker.dep
  }
}
t("a") {
  dep = get_target_outputs(":gen")
}
action("gen") {
  outputs = [ "//out/ref/gen/x.cc" ]
  script = "x.py"
}
"#,
        )
        .unwrap();
        let graph = build_graph(&root, &Env::new(), "//:a").unwrap();
        eprintln!("граф: {graph:?}");
        let deps: Vec<&str> = graph.edges.iter().map(|e| e.to.as_str()).collect();
        assert!(
            deps.iter().any(|d| d.contains("x.cc")),
            "выход цели, объявленной позже, обязан быть известен: {deps:?}"
        );
        let _ = std::fs::remove_dir_all(&root);
    }

    #[test]
    /// Проверяет изоляцию контекстов цепочек инструментов.
    fn toolchains_are_separate_contexts() {
        let root = std::env::temp_dir().join(format!("xtask-gn-tc-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&root);
        for d in ["y", "z", "w", "m"] {
            std::fs::create_dir_all(root.join(d)).unwrap();
        }
        std::fs::write(
            root.join("BUILD.gn"),
            r#"
toolchain("host") {
  toolchain_args = {
    is_win = true
  }
}
source_set("x") {
  deps = [ "//y(//:host)", "//z" ]
}
"#,
        )
        .unwrap();
        std::fs::write(
            root.join("y/BUILD.gn"),
            "source_set(\"y\") {\n  if (is_win) {\n    deps = [ \"//w\" ]\n  } else {\n    deps = [ \"//m\" ]\n  }\n}\n",
        )
        .unwrap();
        std::fs::write(root.join("z/BUILD.gn"), "source_set(\"z\") {}\n").unwrap();
        std::fs::write(root.join("w/BUILD.gn"), "source_set(\"w\") {}\n").unwrap();
        std::fs::write(root.join("m/BUILD.gn"), "source_set(\"m\") {}\n").unwrap();
        let args = Env::from_pairs([("is_win".to_string(), Value::Bool(false))]);
        let graph = build_graph(&root, &args, "//:x").unwrap();
        let edges: Vec<(&str, &str)> =
            graph.edges.iter().map(|e| (e.from.as_str(), e.to.as_str())).collect();
        assert!(edges.contains(&("//:x", "//y:y(//:host)")), "явная цепочка сохраняется: {edges:?}");
        assert!(edges.contains(&("//:x", "//z:z")));
        assert!(
            edges.contains(&("//y:y(//:host)", "//w:w(//:host)")),
            "в цепочке host действует is_win=true: {edges:?}"
        );
        assert!(!edges.iter().any(|(_, to)| to.starts_with("//m:m")), "ветка else не исполняется");
        let _ = std::fs::remove_dir_all(&root);
    }

    /// Проверяет разрешение относительного импорта от каталога файла.
    #[test]
    fn template_invocation_scope_has_target_defaults() {
        let root = std::env::temp_dir().join(format!("xtask-gn-invsc-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&root);
        std::fs::create_dir_all(&root).unwrap();
        std::fs::write(
            root.join("BUILD.gn"),
            r#"
template("t") {
  source_set(target_name) {
    forward_variables_from(invoker, "*")
  }
}
t("x") {
  deps += [ "//d" ]
}
"#,
        )
        .unwrap();
        let graph = build_graph(&root, &Env::new(), "//:x").unwrap();
        let deps: Vec<&str> = graph.edges.iter().map(|e| e.to.as_str()).collect();
        assert_eq!(deps, vec!["//d:d"]);
        let _ = std::fs::remove_dir_all(&root);
    }

    #[test]
    /// Проверяет начальные configs цели из цепочки.
    fn target_configs_start_from_toolchain_defaults() {
        let root = std::env::temp_dir().join(format!("xtask-gn-cfg-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&root);
        std::fs::create_dir_all(root.join("build/config")).unwrap();
        std::fs::write(
            root.join("build/config/BUILDCONFIG.gn"),
            "default_compiler_configs = [ \"//c:x\" ]\n",
        )
        .unwrap();
        std::fs::write(
            root.join("BUILD.gn"),
            "source_set(\"a\") {\n  deps = filter_include(configs, [ \"//c:x\" ])\n}\n",
        )
        .unwrap();
        let graph = build_graph(&root, &Env::new(), "//:a").unwrap();
        let deps: Vec<&str> = graph.edges.iter().map(|e| e.to.as_str()).collect();
        assert_eq!(deps, vec!["//c:x"]);
        let _ = std::fs::remove_dir_all(&root);
    }

    #[test]
    /// Проверяет относительные импорты от каталога файла.
    fn relative_imports_resolve_from_importing_dir() {
        let root = std::env::temp_dir().join(format!("xtask-gn-rel-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&root);
        std::fs::create_dir_all(root.join("sub")).unwrap();
        std::fs::write(root.join("sub/local.gni"), "local_flag = true\n").unwrap();
        std::fs::write(
            root.join("sub/BUILD.gn"),
            "import(\"local.gni\")\nsource_set(\"a\") {\n  if (local_flag) {\n    deps = [ \"//x\" ]\n  }\n}\n",
        )
        .unwrap();
        let graph = build_graph(&root, &Env::new(), "//sub:a").unwrap();
        let deps: Vec<&str> = graph.edges.iter().map(|e| e.to.as_str()).collect();
        assert_eq!(deps, vec!["//x:x"]);
        let _ = std::fs::remove_dir_all(&root);
    }

    /// Проверяет, что значения gclient_args видны до всех целей.
    #[test]
    fn gclient_args_are_seeded_first() {
        let root = std::env::temp_dir().join(format!("xtask-gn-gca-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&root);
        std::fs::create_dir_all(root.join("build/config")).unwrap();
        std::fs::write(
            root.join("build/config/gclient_args.gni"),
            "build_with_chromium = true\n",
        )
        .unwrap();
        std::fs::write(
            root.join("BUILD.gn"),
            "source_set(\"a\") {\n  if (build_with_chromium) {\n    deps = [ \"//x\" ]\n  }\n}\n",
        )
        .unwrap();
        let graph = build_graph(&root, &Env::new(), "//:a").unwrap();
        let deps: Vec<&str> = graph.edges.iter().map(|e| e.to.as_str()).collect();
        assert_eq!(deps, vec!["//x:x"]);
        let _ = std::fs::remove_dir_all(&root);
    }

    /// Шаблон, объявленный в цикле, захватывает значение переменной цикла
    /// из места определения (как в BUILDCONFIG для executable/shared_library).
    #[test]
    fn loop_defined_template_captures_loop_variable() {
        let root = std::env::temp_dir().join(format!("xtask-gn-ltc-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&root);
        std::fs::create_dir_all(root.join("build/config")).unwrap();
        std::fs::write(
            root.join("build/config/BUILDCONFIG.gn"),
            "foreach(_target_type, [ \"executable\", \"shared_library\" ]) {\n  template(_target_type) {\n    target(_target_type, target_name) {\n      forward_variables_from(invoker, \"*\")\n      deps += [ \"//build/config:${_target_type}_deps\" ]\n    }\n  }\n}\n",
        )
        .unwrap();
        std::fs::write(
            root.join("BUILD.gn"),
            "executable(\"e1\") {}\nshared_library(\"s1\") {}\ngroup(\"g\") {\n  deps = [ \":e1\", \":s1\" ]\n}\n",
        )
        .unwrap();
        let graph = build_graph(&root, &Env::new(), "//:g").unwrap();
        let edges: Vec<(&str, &str)> =
            graph.edges.iter().map(|e| (e.from.as_str(), e.to.as_str())).collect();
        assert!(
            edges.contains(&("//:e1", "//build/config:executable_deps")),
            "executable получает свой _deps: {edges:?}"
        );
        assert!(
            edges.contains(&("//:s1", "//build/config:shared_library_deps")),
            "shared_library получает свой _deps: {edges:?}"
        );
        let _ = std::fs::remove_dir_all(&root);
    }

    /// Вложенный шаблон получает invoker через forward_variables_from
    /// во внешнем шаблоне (паттерн devtools_module -> ts_library).
    #[test]
    fn nested_template_sees_forwarded_invoker_vars() {
        let root = std::env::temp_dir().join(format!("xtask-gn-nfv-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&root);
        std::fs::create_dir_all(&root).unwrap();
        std::fs::write(
            root.join("BUILD.gn"),
            "template(\"inner\") {\n  group(target_name) {\n    deps = invoker.mydeps\n  }\n}\ntemplate(\"outer\") {\n  inner(target_name) {\n    forward_variables_from(invoker, \"*\")\n  }\n}\nouter(\"x\") {\n  mydeps = [ \"//d\" ]\n}\n",
        )
        .unwrap();
        let graph = build_graph(&root, &Env::new(), "//:x").unwrap();
        let edges: Vec<(&str, &str)> =
            graph.edges.iter().map(|e| (e.from.as_str(), e.to.as_str())).collect();
        assert!(
            edges.contains(&("//:x", "//d:d")),
            "вложенный шаблон видит перенесённые переменные: {edges:?}"
        );
        let _ = std::fs::remove_dir_all(&root);
    }

    /// Одноимённые шаблоны из разных импортов не перезаписывают друг друга
    /// в разных файлах BUILD.gn (паттерн двух ts_library).
    #[test]
    fn templates_are_scoped_per_file() {
        let root = std::env::temp_dir().join(format!("xtask-gn-tsc-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&root);
        for d in ["a", "b", "c"] {
            std::fs::create_dir_all(root.join(d)).unwrap();
        }
        std::fs::write(
            root.join("defs1.gni"),
            "template(\"t\") {\n  group(target_name) {\n    deps = invoker.mydep + [ \"//only1\" ]\n  }\n}\n",
        )
        .unwrap();
        std::fs::write(
            root.join("defs2.gni"),
            "template(\"t\") {\n  group(target_name) {\n    deps = invoker.mydep + [ \"//only2\" ]\n  }\n}\n",
        )
        .unwrap();
        std::fs::write(
            root.join("a/BUILD.gn"),
            "import(\"//defs1.gni\")\nt(\"x\") {\n  mydep = [ \"//da\" ]\n}\n",
        )
        .unwrap();
        std::fs::write(
            root.join("b/BUILD.gn"),
            "import(\"//defs2.gni\")\nt(\"y\") {\n  mydep = [ \"//db\" ]\n}\n",
        )
        .unwrap();
        std::fs::write(
            root.join("c/BUILD.gn"),
            "import(\"//defs1.gni\")\nt(\"z\") {\n  mydep = [ \"//dc\" ]\n}\n",
        )
        .unwrap();
        std::fs::write(
            root.join("BUILD.gn"),
            "group(\"g\") {\n  deps = [ \"//a:x\", \"//b:y\", \"//c:z\" ]\n}\n",
        )
        .unwrap();
        let graph = build_graph(&root, &Env::new(), "//:g").unwrap();
        let edges: Vec<(&str, &str)> =
            graph.edges.iter().map(|e| (e.from.as_str(), e.to.as_str())).collect();
        for want in [
            ("//a:x", "//only1:only1"),
            ("//a:x", "//da:da"),
            ("//b:y", "//only2:only2"),
            ("//b:y", "//db:db"),
            ("//c:z", "//only1:only1"),
            ("//c:z", "//dc:dc"),
        ] {
            assert!(edges.contains(&want), "есть ребро {want:?}: {edges:?}");
        }
        for unwanted in [
            ("//a:x", "//only2:only2"),
            ("//b:y", "//only1:only1"),
            ("//c:z", "//only2:only2"),
        ] {
            assert!(!edges.contains(&unwanted), "нет чужого ребра {unwanted:?}: {edges:?}");
        }
        let _ = std::fs::remove_dir_all(&root);
    }

    /// get_target_outputs с меткой из переменной разрешается по известным выходам.
    #[test]
    fn target_outputs_with_variable_label() {
        let root = std::env::temp_dir().join(format!("xtask-gn-tov-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&root);
        std::fs::create_dir_all(&root).unwrap();
        std::fs::write(
            root.join("BUILD.gn"),
            "action(\"gen\") {\n  script = \"//noop.py\"\n  outputs = [ \"$target_gen_dir/out.txt\" ]\n}\nlbl = \":gen\"\nsource_set(\"a\") {\n  if (get_target_outputs(lbl) != []) {\n    deps = [ \"//x\" ]\n  }\n}\n",
        )
        .unwrap();
        let graph = build_graph(&root, &Env::new(), "//:a").unwrap();
        let edges: Vec<(&str, &str)> =
            graph.edges.iter().map(|e| (e.from.as_str(), e.to.as_str())).collect();
        assert!(
            edges.contains(&("//:a", "//x:x")),
            "выходы по переменной-метке найдены: {edges:?}"
        );
        let _ = std::fs::remove_dir_all(&root);
    }

    /// default_args из корневого .gn задают значения до declare_args.
    #[test]
    fn dotfile_default_args_are_applied() {
        let root = std::env::temp_dir().join(format!("xtask-gn-dot-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&root);
        std::fs::create_dir_all(&root).unwrap();
        std::fs::write(
            root.join(".gn"),
            "default_args = {\n  my_mode = \"chromium\"\n}\n",
        )
        .unwrap();
        std::fs::write(
            root.join("BUILD.gn"),
            "declare_args() {\n  my_mode = \"standalone\"\n}\nsource_set(\"a\") {\n  if (my_mode == \"chromium\") {\n    deps = [ \"//x\" ]\n  }\n}\n",
        )
        .unwrap();
        let graph = build_graph(&root, &Env::new(), "//:a").unwrap();
        let edges: Vec<(&str, &str)> =
            graph.edges.iter().map(|e| (e.from.as_str(), e.to.as_str())).collect();
        assert!(
            edges.contains(&("//:a", "//x:x")),
            "default_args из .gn применились: {edges:?}"
        );
        let _ = std::fs::remove_dir_all(&root);
    }

    /// Проверяет, что BUILDCONFIG исполняется первым.
    #[test]
    fn buildconfig_is_executed_first() {
        let root = std::env::temp_dir().join(format!("xtask-gn-bc-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&root);
        std::fs::create_dir_all(root.join("build/config")).unwrap();
        std::fs::write(
            root.join("build/config/BUILDCONFIG.gn"),
            "global_flag = true\n",
        )
        .unwrap();
        std::fs::write(
            root.join("BUILD.gn"),
            "source_set(\"a\") {\n  if (global_flag) {\n    deps = [ \"//x\" ]\n  }\n}\n",
        )
        .unwrap();
        let graph = build_graph(&root, &Env::new(), "//:a").unwrap();
        let deps: Vec<&str> = graph.edges.iter().map(|e| e.to.as_str()).collect();
        assert_eq!(deps, vec!["//x:x"]);
        let _ = std::fs::remove_dir_all(&root);
    }

    /// Проверяет, что умолчания не перекрывают значение владельца.
    #[test]
    fn declare_args_defaults_do_not_override_owner_values() {
        let root = std::env::temp_dir().join(format!("xtask-gn-da-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&root);
        std::fs::create_dir_all(&root).unwrap();
        std::fs::write(
            root.join("features.gni"),
            "declare_args() {\n  flag = true\n  other = true\n}\n",
        )
        .unwrap();
        std::fs::write(
            root.join("BUILD.gn"),
            r#"
import("//features.gni")
source_set("a") {
  if (flag) {
    deps = [ "//x" ]
  }
  if (other) {
    deps = [ "//y" ]
  }
}
"#,
        )
        .unwrap();
        // Владелец задал flag = false: умолчание не перекрывает его.
        let args = Env::from_pairs([("flag".to_string(), Value::Bool(false))]);
        let graph = build_graph(&root, &args, "//:a").unwrap();
        let deps: Vec<&str> = graph.edges.iter().map(|e| e.to.as_str()).collect();
        assert_eq!(deps, vec!["//y:y"], "только other развёрнут умолчанием");
        let _ = std::fs::remove_dir_all(&root);
    }

    /// Проверяет точность запоминания импортов при том же и изменённом контексте.
    #[test]
    fn import_memoization_is_exact() {
        let root = std::env::temp_dir().join(format!("xtask-gn-memo-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&root);
        std::fs::create_dir_all(&root).unwrap();
        std::fs::write(
            root.join("args.gni"),
            "shared = [ \"//base\" ]\nif (is_mac) {\n  shared += [ \"//mac\" ]\n}\n",
        )
        .unwrap();
        std::fs::write(
            root.join("mode.gni"),
            "if (flag) {\n  mode = [ \"//on\" ]\n} else {\n  mode = [ \"//off\" ]\n}\n",
        )
        .unwrap();
        std::fs::write(
            root.join("BUILD.gn"),
            r#"
import("//args.gni")
source_set("a") { deps = shared + [ "//:b", "//:t1", "//:t2" ] }
source_set("b") { deps = shared }
flag = true
import("//mode.gni")
source_set("t1") { deps = mode }
flag = false
import("//mode.gni")
source_set("t2") { deps = mode }
"#,
        )
        .unwrap();
        let args = Env::from_pairs([("is_mac".to_string(), Value::Bool(true))]);
        let graph = build_graph(&root, &args, "//:a").unwrap();
        let deps_of = |from: &str| -> Vec<String> {
            graph
                .edges
                .iter()
                .filter(|e| e.from == from)
                .map(|e| e.to.clone())
                .collect()
        };
        assert_eq!(deps_of("//:a"), vec!["//:b", "//:t1", "//:t2", "//base:base", "//mac:mac"]);
        assert_eq!(deps_of("//:b"), vec!["//base:base", "//mac:mac"], "повтор импорта в том же контексте обязан совпасть");
        assert_eq!(deps_of("//:t1"), vec!["//on:on"]);
        assert_eq!(deps_of("//:t2"), vec!["//off:off"], "изменённый контекст обязан исполниться заново");
        let _ = std::fs::remove_dir_all(&root);
    }




    /// Проверяет изоляцию области шаблона от внешних переменных.
    #[test]
    fn template_scope_does_not_change_outer_variables() {
        let root = std::env::temp_dir().join(format!("xtask-gn-scope-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&root);
        std::fs::create_dir_all(&root).unwrap();
        std::fs::write(
            root.join("BUILD.gn"),
            r#"
outer = [ "//base" ]
template("t") {
  source_set("s") {
    deps = outer
    outer += [ "//net" ]
  }
}
t("x")
source_set("after") {
  deps = outer
}
"#,
        )
        .unwrap();
        let graph = build_graph(&root, &Env::new(), "//:after").unwrap();
        let after: Vec<&str> = graph
            .edges
            .iter()
            .filter(|e| e.from == "//:after")
            .map(|e| e.to.as_str())
            .collect();
        assert_eq!(after, vec!["//base:base"], "внешняя переменная не должна меняться из шаблона");
        // //:s не достижима от корня, поэтому её зависимости не раскрываются
        // (как в настоящем GN); сама цель при этом объявлена.
        assert!(graph.targets.contains("//:s"));
        assert!(!graph.edges.iter().any(|e| e.from == "//:s"));
        let _ = std::fs::remove_dir_all(&root);
    }

    /// Проверяет граф на условиях, шаблонах и переборе.
    #[test]
    fn builds_graph_with_conditions_templates_foreach() {
        let root = std::env::temp_dir().join(format!("xtask-gn-graph-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&root);
        std::fs::create_dir_all(root.join("base")).unwrap();
        std::fs::create_dir_all(root.join("platform")).unwrap();
        std::fs::create_dir_all(root.join("build")).unwrap();
        std::fs::write(root.join("BUILD.gn"), r#"
import("//build/args.gni")
source_set("core") {
  deps = [ "//base", "//:extra" ]
  if (is_mac) {
    deps += [ "//platform:mac" ]
  } else {
    deps += [ "//platform:other" ]
  }
}
template("my_lib") {
  source_set(target_name) {
    foreach (d, invoker.deps) {
      deps += [ d ]
    }
  }
}
my_lib("extra") {
  deps = [ "//ext:one", "//ext:two" ]
}
"#).unwrap();
        std::fs::write(root.join("base/BUILD.gn"), "group(\"base\") {}\n").unwrap();
        std::fs::write(root.join("platform/BUILD.gn"), "group(\"mac\") {}\ngroup(\"other\") {}\n").unwrap();
        std::fs::write(root.join("build/args.gni"), "is_mac = true\n").unwrap();
        let args = Env::from_pairs([("is_mac".to_string(), Value::Bool(true))]);
        let graph = build_graph(&root, &args, "//:core").unwrap();
        let targets: Vec<&str> = graph.targets.iter().map(String::as_str).collect();
        assert!(targets.contains(&"//:core"));
        assert!(targets.contains(&"//:extra"));
        assert!(targets.contains(&"//base:base"));
        assert!(!targets.iter().any(|t| t.contains("my_lib")));
        let edges: Vec<(&str, &str, &str)> = graph
            .edges
            .iter()
            .map(|e| (e.from.as_str(), e.guard.as_str(), e.to.as_str()))
            .collect();
        assert!(edges.contains(&("//:core", "", "//base:base")));
        assert!(edges.contains(&("//:core", "", "//:extra")));
        assert!(edges.contains(&("//:core", "is_mac", "//platform:mac")));
        assert!(!edges.iter().any(|(_, _, to)| *to == "//platform:other"));
        assert!(edges.contains(&("//:extra", "", "//ext:one")));
        assert!(edges.contains(&("//:extra", "", "//ext:two")));
        let _ = std::fs::remove_dir_all(&root);
    }
}
