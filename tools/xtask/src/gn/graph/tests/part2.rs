use crate::gn::eval::{Env, Value};
use crate::gn::graph::build_graph;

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

    /// Зависимости data_deps входят в замыкание, как в GN (DEPS_ALL).
    #[test]
    fn data_deps_are_included() {
        let root = std::env::temp_dir().join(format!("xtask-gn-dd-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&root);
        std::fs::create_dir_all(root.join("x")).unwrap();
        std::fs::write(
            root.join("BUILD.gn"),
            "action(\"checked\") {\n  script = \"//noop.py\"\n  outputs = [ \"$target_gen_dir/out.txt\" ]\n}\ngroup(\"g\") {\n  data_deps = [ \":checked\" ]\n}\n",
        )
        .unwrap();
        std::fs::write(root.join("x/BUILD.gn"), "group(\"x\") {}\n").unwrap();
        let graph = build_graph(&root, &Env::new(), "//:g").unwrap();
        let edges: Vec<(&str, &str)> =
            graph.edges.iter().map(|e| (e.from.as_str(), e.to.as_str())).collect();
        assert!(
            edges.contains(&("//:g", "//:checked")),
            "data_deps запись в графе: {edges:?}"
        );
        let _ = std::fs::remove_dir_all(&root);
    }

    /// Импорт через abspath из вложенного GNI считается от его каталога.
    #[test]
    fn import_via_abspath_from_nested_gni() {
        let root = std::env::temp_dir().join(format!("xtask-gn-abs-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&root);
        std::fs::create_dir_all(root.join("sub/inner")).unwrap();
        std::fs::write(root.join("sub/other.gni"), "myflag = true\n").unwrap();
        std::fs::write(
            root.join("sub/inner/defs.gni"),
            "droot = get_path_info(\"..\", \"abspath\")\nimport(\"${droot}/other.gni\")\n",
        )
        .unwrap();
        std::fs::write(
            root.join("BUILD.gn"),
            "import(\"sub/inner/defs.gni\")\nsource_set(\"a\") {\n  if (myflag) {\n    deps = [ \"//x\" ]\n  }\n}\n",
        )
        .unwrap();
        let graph = build_graph(&root, &Env::new(), "//:a").unwrap();
        let edges: Vec<(&str, &str)> =
            graph.edges.iter().map(|e| (e.from.as_str(), e.to.as_str())).collect();
        assert!(
            edges.contains(&("//:a", "//x:x")),
            "импорт по abspath из вложенного GNI работает: {edges:?}"
        );
        let _ = std::fs::remove_dir_all(&root);
    }

    /// target(kind, name) с именем шаблона вызывает шаблон (как в GN),
    /// кроме случая внутри самого этого шаблона.
    #[test]
    fn target_with_template_kind_dispatches() {
        let root = std::env::temp_dir().join(format!("xtask-gn-tk-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&root);
        std::fs::create_dir_all(&root).unwrap();
        std::fs::write(
            root.join("BUILD.gn"),
            "template(\"mykind\") {\n  group(target_name) {\n    deps = invoker.mydeps\n  }\n}\ntarget(\"mykind\", \"x\") {\n  mydeps = [ \"//d\" ]\n}\n",
        )
        .unwrap();
        let graph = build_graph(&root, &Env::new(), "//:x").unwrap();
        let edges: Vec<(&str, &str)> =
            graph.edges.iter().map(|e| (e.from.as_str(), e.to.as_str())).collect();
        assert!(
            edges.contains(&("//:x", "//d:d")),
            "target(kind) вызвал шаблон: {edges:?}"
        );
        let _ = std::fs::remove_dir_all(&root);
    }

    /// data_deps, назначенные в блоке вызова, доходят через два шаблона
    /// вперёд (паттерн component в ui/gl).
    #[test]
    fn data_deps_forward_through_templates() {
        let root = std::env::temp_dir().join(format!("xtask-gn-ddf-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&root);
        std::fs::create_dir_all(&root).unwrap();
        std::fs::write(
            root.join("BUILD.gn"),
            "template(\"component\") {\n  target(\"static_library\", target_name) {\n    forward_variables_from(invoker, \"*\")\n  }\n}\ntemplate(\"static_library\") {\n  target(\"static_library\", target_name) {\n    forward_variables_from(invoker, \"*\")\n  }\n}\ngroup(\"stub\") {}\ncomponent(\"gl\") {\n  data_deps = []\n  if (true) {\n    data_deps += [ \":stub\" ]\n  }\n}\n",
        )
        .unwrap();
        let graph = build_graph(&root, &Env::new(), "//:gl").unwrap();
        let edges: Vec<(&str, &str)> =
            graph.edges.iter().map(|e| (e.from.as_str(), e.to.as_str())).collect();
        assert!(
            edges.contains(&("//:gl", "//:stub")),
            "data_deps дошёл через шаблоны: {edges:?}"
        );
        let _ = std::fs::remove_dir_all(&root);
    }

    /// Внешний invoker не протекает во внутренний шаблон через forward.
    #[test]
    fn outer_invoker_does_not_leak_into_inner() {
        let root = std::env::temp_dir().join(format!("xtask-gn-leak-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&root);
        std::fs::create_dir_all(&root).unwrap();
        std::fs::write(
            root.join("BUILD.gn"),
            "template(\"inner\") {\n  group(target_name) {\n    forward_variables_from(invoker, \"*\")\n  }\n}\ntemplate(\"outer\") {\n  inner(target_name) {\n  }\n}\nouter(\"x\") {\n  deps = [ \"//d\" ]\n}\n",
        )
        .unwrap();
        let graph = build_graph(&root, &Env::new(), "//:x").unwrap();
        let edges: Vec<(&str, &str)> =
            graph.edges.iter().map(|e| (e.from.as_str(), e.to.as_str())).collect();
        assert!(
            !edges.contains(&("//:x", "//d:d")),
            "внешний invoker.deps не должен попасть во внутренний шаблон: {edges:?}"
        );
        let _ = std::fs::remove_dir_all(&root);
    }

    /// Присваивание полю области обновляет саму область (`attrs.deps += …`).
    #[test]
    fn scope_field_assignment_updates_scope() {
        let root = std::env::temp_dir().join(format!("xtask-gn-sf-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&root);
        std::fs::create_dir_all(&root).unwrap();
        std::fs::write(
            root.join("BUILD.gn"),
            "action(\"a\") {\n  script = \"//noop.py\"\n  outputs = [ \"$target_gen_dir/out.txt\" ]\n  attrs = {\n    deps = []\n  }\n  attrs.deps += [ \"//x\" ]\n  deps = attrs.deps\n}\n",
        )
        .unwrap();
        let graph = build_graph(&root, &Env::new(), "//:a").unwrap();
        let edges: Vec<(&str, &str)> =
            graph.edges.iter().map(|e| (e.from.as_str(), e.to.as_str())).collect();
        assert!(
            edges.contains(&("//:a", "//x:x")),
            "поле области обновилось: {edges:?}"
        );
        let _ = std::fs::remove_dir_all(&root);
    }

    /// Запись метки с пустым именем (`//x:`) разрешается в имя каталога.
    #[test]
    fn empty_name_label_resolves_to_dir_name() {
        let root = std::env::temp_dir().join(format!("xtask-gn-enl-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&root);
        std::fs::create_dir_all(root.join("x")).unwrap();
        std::fs::write(root.join("x/BUILD.gn"), "group(\"x\") {}\n").unwrap();
        std::fs::write(
            root.join("BUILD.gn"),
            "group(\"g\") {\n  deps = [ \"//x:\" ]\n}\n",
        )
        .unwrap();
        let graph = build_graph(&root, &Env::new(), "//:g").unwrap();
        let edges: Vec<(&str, &str)> =
            graph.edges.iter().map(|e| (e.from.as_str(), e.to.as_str())).collect();
        assert!(
            edges.contains(&("//:g", "//x:x")),
            "пустое имя метки разрешилось: {edges:?}"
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
