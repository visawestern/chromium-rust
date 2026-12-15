
    use super::{eval_expr, matches_label_pattern, truthiness, Env, Value};
    use crate::gn::parser::{Expr, Stmt};

    /// Создаёт окружение проверок с известными значениями.
    fn env() -> Env {
        Env::from_pairs([
            ("is_mac".to_string(), Value::Bool(true)),
            ("is_win".to_string(), Value::Bool(false)),
            ("target_os".to_string(), Value::Str("mac".into())),
            ("empty".to_string(), Value::List(vec![])),
            ("items".to_string(), Value::List(vec![Value::Str("a".into()), Value::Str("b".into())])),
        ])
    }

    /// Проверяет вычисление простых значений и неизвестной переменной.
    #[test]
    fn simple_values() {
        let e = env();
        assert_eq!(eval_expr(&Expr::Ident("is_mac".into()), &e), Value::Bool(true));
        assert_eq!(eval_expr(&Expr::Bool(false), &e), Value::Bool(false));
        assert_eq!(eval_expr(&Expr::Str("x".into()), &e), Value::Str("x".into()));
        assert_eq!(eval_expr(&Expr::Ident("missing".into()), &e), Value::Unknown);
    }

    /// Проверяет сравнения на равенство и неравенство.
    #[test]
    fn comparisons() {
        let e = env();
        let eq = Expr::Binary(
            "==".into(),
            Box::new(Expr::Ident("target_os".into())),
            Box::new(Expr::Str("mac".into())),
        );
        assert_eq!(eval_expr(&eq, &e), Value::Bool(true));
        let ne = Expr::Binary(
            "!=".into(),
            Box::new(Expr::Ident("is_win".into())),
            Box::new(Expr::Ident("is_mac".into())),
        );
        assert_eq!(eval_expr(&ne, &e), Value::Bool(true));
    }

    /// Проверяет «и», «или» и отрицание.
    #[test]
    fn logic_operators() {
        let e = env();
        let and = Expr::Binary(
            "&&".into(),
            Box::new(Expr::Ident("is_mac".into())),
            Box::new(Expr::Ident("is_win".into())),
        );
        assert_eq!(eval_expr(&and, &e), Value::Bool(false));
        let or = Expr::Binary(
            "||".into(),
            Box::new(Expr::Ident("is_mac".into())),
            Box::new(Expr::Ident("is_win".into())),
        );
        assert_eq!(eval_expr(&or, &e), Value::Bool(true));
        let not = Expr::Unary("!".into(), Box::new(Expr::Ident("is_win".into())));
        assert_eq!(eval_expr(&not, &e), Value::Bool(true));
    }

    /// Проверяет распространение неизвестности и короткое замыкание.
    #[test]
    fn unknown_propagates() {
        let e = env();
        let and = Expr::Binary(
            "&&".into(),
            Box::new(Expr::Ident("missing".into())),
            Box::new(Expr::Ident("is_mac".into())),
        );
        assert_eq!(eval_expr(&and, &e), Value::Unknown);
        let or = Expr::Binary(
            "||".into(),
            Box::new(Expr::Ident("is_mac".into())),
            Box::new(Expr::Ident("missing".into())),
        );
        assert_eq!(eval_expr(&or, &e), Value::Bool(true));
    }

    /// Проверяет сложение списков.
    #[test]
    fn lists_concatenate() {
        let e = env();
        let plus = Expr::Binary(
            "+".into(),
            Box::new(Expr::Ident("empty".into())),
            Box::new(Expr::Ident("items".into())),
        );
        assert_eq!(
            eval_expr(&plus, &e),
            Value::List(vec![Value::Str("a".into()), Value::Str("b".into())])
        );
    }

    /// Проверяет поля области, доступ к полю и defined.
    #[test]
    fn scopes_have_fields() {
        let e = env();
        let scope = Expr::Scope(vec![
            Stmt::Assign(
                "name".into(),
                "=".into(),
                Expr::Str("blink".into()),
            ),
            Stmt::Assign(
                "suffix".into(),
                "=".into(),
                Expr::Str("_blink".into()),
            ),
        ]);
        let value = eval_expr(&scope, &e);
        match &value {
            Value::Scope(fields) => {
                assert_eq!(fields.get("name"), Some(&Value::Str("blink".into())));
                assert_eq!(fields.get("suffix"), Some(&Value::Str("_blink".into())));
            }
            other => panic!("ожидалась область, получено {other:?}"),
        }
        let mut with_scope = e.clone();
        with_scope.set("variant", value);
        let access = Expr::Binary(
            ".".into(),
            Box::new(Expr::Ident("variant".into())),
            Box::new(Expr::Ident("name".into())),
        );
        assert_eq!(eval_expr(&access, &with_scope), Value::Str("blink".into()));
        let defined = Expr::Call(
            "defined".into(),
            vec![Expr::Binary(
                ".".into(),
                Box::new(Expr::Ident("variant".into())),
                Box::new(Expr::Ident("suffix".into())),
            )],
        );
        assert_eq!(eval_expr(&defined, &with_scope), Value::Bool(true));
    }

    /// Проверяет подстановку логических значений в строки.
    #[test]
    fn string_interpolation_of_bools() {
        let e = env();
        assert_eq!(
            eval_expr(&Expr::Str("mac=$is_mac".into()), &e),
            Value::Str("mac=true".into())
        );
        assert_eq!(
            eval_expr(&Expr::Str("win=$is_win".into()), &e),
            Value::Str("win=false".into())
        );
        assert_eq!(eval_expr(&Expr::Str("x=$missing".into()), &e), Value::Unknown);
        assert_eq!(
            eval_expr(&Expr::Str("v=${items[1]}".into()), &e),
            Value::Str("v=b".into())
        );
    }

    /// Проверяет пересчёт путей между каталогами.
    #[test]
    fn rebase_path_arithmetic() {
        let e = env();
        let call = |input: &str, from: &str, to: Option<&str>| {
            let mut args = vec![Expr::Str(input.into()), Expr::Str(from.into())];
            if let Some(to) = to {
                args.push(Expr::Str(to.into()));
            }
            eval_expr(&Expr::Call("rebase_path".into(), args), &e)
        };
        assert_eq!(call("//a/b", "//out/ref", None), Value::Str("//a/b".into()));
        assert_eq!(call("//a/b", "//out/ref", Some("//")), Value::Str("a/b".into()));
        assert_eq!(
            call("gen/x", "out/ref", Some("//out/ref")),
            Value::Str("gen/x".into())
        );
        assert_eq!(
            call("//a/b", "//out/ref", Some("//out")),
            Value::Str("../a/b".into())
        );
        let list_call = eval_expr(
            &Expr::Call(
                "rebase_path".into(),
                vec![
                    Expr::List(vec![Expr::Str("x/a.cc".into()), Expr::Str("y/b.h".into())]),
                    Expr::Str("out/ref".into()),
                    Expr::Str("//out/ref".into()),
                ],
            ),
            &e,
        );
        assert_eq!(
            list_call,
            Value::List(vec![Value::Str("x/a.cc".into()), Value::Str("y/b.h".into())])
        );
    }

    /// Проверяет отбор по шаблонам и свойства пути.
    #[test]
    fn filter_include_and_get_path_info() {
        let e = env();
        let filter = Expr::Call(
            "filter_include".into(),
            vec![
                Expr::List(vec![
                    Expr::Str("a.cc".into()),
                    Expr::Str("b.h".into()),
                    Expr::Str("c.cc".into()),
                ]),
                Expr::List(vec![Expr::Str("*.cc".into())]),
            ],
        );
        assert_eq!(
            eval_expr(&filter, &e),
            Value::List(vec![Value::Str("a.cc".into()), Value::Str("c.cc".into())])
        );
        let info = |what: &str| {
            eval_expr(
                &Expr::Call(
                    "get_path_info".into(),
                    vec![Expr::Str("base/strings/x.cc".into()), Expr::Str(what.into())],
                ),
                &e,
            )
        };
        assert_eq!(info("dir"), Value::Str("base/strings".into()));
        assert_eq!(info("name"), Value::Str("x".into()));
        assert_eq!(info("extension"), Value::Str("cc".into()));
        assert_eq!(info("file_name"), Value::Str("x.cc".into()));
        assert_eq!(info("abspath"), Value::Str("//base/strings/x.cc".into()));
        let list = eval_expr(
            &Expr::Call(
                "get_path_info".into(),
                vec![
                    Expr::List(vec![Expr::Str("a/x.cc".into()), Expr::Str("b/y.h".into())]),
                    Expr::Str("abspath".into()),
                ],
            ),
            &e,
        );
        assert_eq!(
            list,
            Value::List(vec![Value::Str("//a/x.cc".into()), Value::Str("//b/y.h".into())])
        );
        // Относительный путь в abspath считается от каталога текущего файла.
        let mut deep = env();
        deep.set("__current_dir", Value::Str("a/b".into()));
        let up = eval_expr(
            &Expr::Call(
                "get_path_info".into(),
                vec![Expr::Str("..".into()), Expr::Str("abspath".into())],
            ),
            &deep,
        );
        assert_eq!(up, Value::Str("//a".into()));
    }

    /// Проверяет замену в строке и неизвестность при неверных видах.
    #[test]
    /// Проверяет отбор и исключение меток по шаблонам меток.
    fn filter_labels_by_patterns() {
        let e = env();
        let call = |include: bool| {
            let name = if include { "filter_labels_include" } else { "filter_labels_exclude" };
            eval_expr(
                &Expr::Call(
                    name.into(),
                    vec![
                        Expr::List(vec![
                            Expr::Str("//foo:baz".into()),
                            Expr::Str("//foo/bar:baz".into()),
                            Expr::Str("//bar:baz".into()),
                        ]),
                        Expr::List(vec![Expr::Str("//foo:*".into())]),
                    ],
                ),
                &e,
            )
        };
        assert_eq!(call(true), Value::List(vec![Value::Str("//foo:baz".into())]));
        assert_eq!(
            call(false),
            Value::List(vec![
                Value::Str("//foo/bar:baz".into()),
                Value::Str("//bar:baz".into())
            ])
        );
        assert!(matches_label_pattern("//foo/bar:x", "//foo/*"));
        assert!(matches_label_pattern("//foo:x", "//foo:*"));
        assert!(!matches_label_pattern("//foo/bar:x", "//foo:*"));
        assert!(matches_label_pattern("//any:thing(//tc:x)", "*"));
    }

    #[test]
    /// Проверяет раскрытие шаблонов имён файлов по каждому исходнику.
    fn process_file_template_expands() {
        let mut e = env();
        e.set("root_gen_dir", Value::Str("//out/ref/gen".into()));
        let call = eval_expr(
            &Expr::Call(
                "process_file_template".into(),
                vec![
                    Expr::List(vec![
                        Expr::Str("ui/a.json5".into()),
                        Expr::Str("gfx/b.json5".into()),
                    ]),
                    Expr::List(vec![
                        Expr::Str("{{source_gen_dir}}/{{source_name_part}}.cc".into()),
                        Expr::Str("{{source_dir}}/{{source_file_part}}.h".into()),
                    ]),
                ],
            ),
            &e,
        );
        assert_eq!(
            call,
            Value::List(vec![
                Value::Str("//out/ref/gen/ui/a.cc".into()),
                Value::Str("ui/a.json5.h".into()),
                Value::Str("//out/ref/gen/gfx/b.cc".into()),
                Value::Str("gfx/b.json5.h".into()),
            ])
        );
        // Второй довод может быть одной строкой-шаблоном.
        let single = eval_expr(
            &Expr::Call(
                "process_file_template".into(),
                vec![
                    Expr::List(vec![Expr::Str("ui/a.json5".into())]),
                    Expr::Str("{{source_dir}}/{{source_file_part}}".into()),
                ],
            ),
            &e,
        );
        assert_eq!(single, Value::List(vec![Value::Str("ui/a.json5".into())]));
    }

    #[test]
    /// Проверяет чтение переменной окружения и неизвестность для отсутствующей.
    fn getenv_reads_environment() {
        std::env::set_var("CHROMIUM_RUST_TEST_ENV_VAR", "значение");
        let e = env();
        let call = |name: &str| {
            eval_expr(
                &Expr::Call("getenv".into(), vec![Expr::Str(name.into())]),
                &e,
            )
        };
        assert_eq!(call("CHROMIUM_RUST_TEST_ENV_VAR"), Value::Str("значение".into()));
        assert_eq!(call("CHROMIUM_RUST_TEST_ENV_VAR_MISSING_X"), Value::Unknown);
    }

    #[test]
    /// Проверяет string_replace в выражениях.
    fn string_replace_works() {
        let e = env();
        let call = Expr::Call(
            "string_replace".into(),
            vec![
                Expr::Str("en-US".into()),
                Expr::Str("-".into()),
                Expr::Str("_".into()),
            ],
        );
        assert_eq!(eval_expr(&call, &e), Value::Str("en_US".into()));
        let unknown = Expr::Call(
            "string_replace".into(),
            vec![Expr::Str("a".into()), Expr::Ident("missing".into()), Expr::Str("b".into())],
        );
        assert_eq!(eval_expr(&unknown, &e), Value::Unknown);
    }

    /// Проверяет свойства метки get_label_info.
    #[test]
    fn label_info_parts() {
        let e = env();
        let call = |label: &str, what: &str| {
            eval_expr(
                &Expr::Call(
                    "get_label_info".into(),
                    vec![Expr::Str(label.into()), Expr::Str(what.into())],
                ),
                &e,
            )
        };
        assert_eq!(call("//a/b:c", "name"), Value::Str("c".into()));
        assert_eq!(call("//a/b:c", "dir"), Value::Str("//a/b".into()));
        assert_eq!(call("//a/b:c", "target_label"), Value::Str("//a/b:c".into()));
        assert_eq!(
            call("//a/b:c(//t:default)", "label_no_toolchain"),
            Value::Str("//a/b:c".into())
        );
        assert_eq!(
            call("//a/b:c(//t:default)", "toolchain"),
            Value::Str("//t:default".into())
        );
        assert_eq!(
            call("//a/b:c(//t:default)", "label_with_toolchain"),
            Value::Str("//a/b:c(//t:default)".into())
        );
        assert_eq!(call("//a/b:c", "root_out_dir"), Value::Unknown);
        // Метка без имени цели дополняется последним компонентом пути.
        assert_eq!(
            call("//media/mojo/mojom", "label_no_toolchain"),
            Value::Str("//media/mojo/mojom:mojom".into())
        );
        assert_eq!(call("//media/mojo/mojom", "name"), Value::Str("mojom".into()));
        assert_eq!(
            call("//a/b:", "label_no_toolchain"),
            Value::Str("//a/b:b".into())
        );
        assert_eq!(
            call("//media/mojo/mojom/", "label_no_toolchain"),
            Value::Str("//media/mojo/mojom:mojom".into())
        );
        assert_eq!(call("//media/mojo/mojom", "dir"), Value::Str("//media/mojo/mojom".into()));
        // Относительные метки разрешаются от текущего каталога файла,
        // отсутствующая цепочка — текущая из окружения.
        let mut local = env();
        local.set("__current_dir", Value::Str("a/b".into()));
        local.set("current_toolchain", Value::Str("//tc:default".into()));
        let call_local = |label: &str, what: &str| {
            eval_expr(
                &Expr::Call(
                    "get_label_info".into(),
                    vec![Expr::Str(label.into()), Expr::Str(what.into())],
                ),
                &local,
            )
        };
        assert_eq!(
            call_local(":foo", "label_no_toolchain"),
            Value::Str("//a/b:foo".into())
        );
        assert_eq!(
            call_local("sub", "label_no_toolchain"),
            Value::Str("//a/b/sub:sub".into())
        );
        assert_eq!(
            call_local("//x/y:z", "toolchain"),
            Value::Str("//tc:default".into())
        );
        let mut with_roots = env();
        with_roots.set("root_out_dir", Value::Str("//out/ref".into()));
        with_roots.set("root_gen_dir", Value::Str("//out/ref/gen".into()));
        let call_roots = |label: &str, what: &str| {
            eval_expr(
                &Expr::Call(
                    "get_label_info".into(),
                    vec![Expr::Str(label.into()), Expr::Str(what.into())],
                ),
                &with_roots,
            )
        };
        assert_eq!(call_roots("//a/b:c", "root_out_dir"), Value::Str("//out/ref".into()));
        assert_eq!(call_roots("//a/b:c", "target_out_dir"), Value::Str("//out/ref/a/b".into()));
        assert_eq!(call_roots("//a/b:c", "target_gen_dir"), Value::Str("//out/ref/gen/a/b".into()));
    }

    /// Проверяет defined для переменной, отсутствия и поля области.
    #[test]
    fn defined_checks_presence() {
        let e = env();
        assert_eq!(
            eval_expr(&Expr::Call("defined".into(), vec![Expr::Ident("is_mac".into())]), &e),
            Value::Bool(true)
        );
        assert_eq!(
            eval_expr(&Expr::Call("defined".into(), vec![Expr::Ident("missing".into())]), &e),
            Value::Bool(false)
        );
        assert_eq!(
            eval_expr(
                &Expr::Call(
                    "defined".into(),
                    vec![Expr::Binary(
                        ".".into(),
                        Box::new(Expr::Ident("invoker".into())),
                        Box::new(Expr::Ident("deps".into()))
                    )]
                ),
                &e
            ),
            Value::Bool(false)
        );
    }

    /// Проверяет, что условием является только логическое значение.
    #[test]
    fn truthiness_only_for_bool() {
        assert_eq!(truthiness(&Value::Bool(true)), Some(true));
        assert_eq!(truthiness(&Value::Str("x".into())), None);
        assert_eq!(truthiness(&Value::Unknown), None);
    }
