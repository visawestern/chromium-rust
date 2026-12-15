use crate::gn::eval::{Env, Value};
use crate::gn::graph::build_graph;


    /// Проверяет разбор записей рёбер обратно и сводку по стражам.
    #[test]
    fn edges_roundtrip_and_summary() {
        use crate::gn::graph::{parse_edges, summarize_edges, Edge};
        let edges = vec![
            Edge { from: "//:a".into(), to: "//b:b".into(), guard: "".into(), declared: true, kind: "deps".into() },
            Edge { from: "//:a".into(), to: "//c:c".into(), guard: "is_mac".into(), declared: true, kind: "deps".into() },
            Edge {
                from: "//:a".into(),
                to: "//d:d".into(),
                guard: "is_mac && is_debug".into(),
                declared: false, kind: "data_deps".into(),
            },
            Edge { from: "//:a".into(), to: "//e:e".into(), guard: "enable_x".into(), declared: true, kind: "deps".into() },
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

    /// Вложенная цепочка шаблонов цепочек: явные поля toolchain_args
    /// внутреннего объёма доходят до контекста (как apple rust host toolchain).
    #[test]
    fn nested_toolchain_args_reach_context() {
        let root = std::env::temp_dir().join(format!("xtask-gn-ntc-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&root);
        for d in ["y", "w", "m"] {
            std::fs::create_dir_all(root.join(d)).unwrap();
        }
        std::fs::write(
            root.join("tc.gni"),
            "template(\"single_tc\") {\n  toolchain(target_name) {\n    forward_variables_from(invoker, \"*\", [ \"toolchain_args\" ])\n    toolchain_args = {\n      forward_variables_from(invoker.toolchain_args, \"*\")\n      host_toolchain = \"default\"\n    }\n  }\n}\ntemplate(\"wrapper_tc\") {\n  single_tc(target_name) {\n    forward_variables_from(invoker, \"*\", [ \"toolchain_args\" ])\n    toolchain_args = {\n      forward_variables_from(invoker.toolchain_args, \"*\")\n      host_flag = true\n    }\n  }\n}\n",
        )
        .unwrap();
        std::fs::write(
            root.join("BUILD.gn"),
            "import(\"//tc.gni\")\nwrapper_tc(\"host\") {\n  toolchain_args = {\n    current_cpu = \"x64\"\n  }\n}\nsource_set(\"x\") {\n  deps = [ \"//y(//:host)\" ]\n}\n",
        )
        .unwrap();
        std::fs::write(
            root.join("y/BUILD.gn"),
            "source_set(\"y\") {\n  if (host_flag) {\n    deps = [ \"//w\" ]\n  } else {\n    deps = [ \"//m\" ]\n  }\n}\n",
        )
        .unwrap();
        std::fs::write(root.join("w/BUILD.gn"), "source_set(\"w\") {}\n").unwrap();
        std::fs::write(root.join("m/BUILD.gn"), "source_set(\"m\") {}\n").unwrap();
        let graph = build_graph(&root, &Env::new(), "//:x").unwrap();
        let edges: Vec<(&str, &str)> =
            graph.edges.iter().map(|e| (e.from.as_str(), e.to.as_str())).collect();
        assert!(
            edges.contains(&("//y:y(//:host)", "//w:w(//:host)")),
            "host_flag из вложенного toolchain_args действует: {edges:?}"
        );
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

