
    use super::substitute_outputs;
    use crate::gn::eval::{Env, Value};
    use crate::gn::parser::Expr;
    use std::collections::BTreeMap;

    /// Проверяет подстановку известных выходов цели.
    #[test]
    fn replaces_known_target_outputs() {
        let mut map = BTreeMap::new();
        map.insert("//x:gen".to_string(), vec!["a.cc".to_string(), "b.h".to_string()]);
        let expr = Expr::Call(
            "get_target_outputs".into(),
            vec![Expr::Str(":gen".into())],
        );
        let out = substitute_outputs(&expr, &map, "x", &Env::new());
        assert_eq!(
            out,
            Expr::List(vec![Expr::Str("a.cc".into()), Expr::Str("b.h".into())])
        );
    }

    /// Проверяет сохранение неизвестных вызовов без замены.
    #[test]
    fn keeps_unknown_calls() {
        let map = BTreeMap::new();
        let expr = Expr::Call(
            "get_target_outputs".into(),
            vec![Expr::Str(":unknown".into())],
        );
        assert_eq!(substitute_outputs(&expr, &map, "x", &Env::new()), expr);
    }

    /// Проверяет подстановку при метке из переменной.
    #[test]
    fn replaces_variable_label_outputs() {
        let mut map = BTreeMap::new();
        map.insert("//x:gen".to_string(), vec!["a.cc".to_string()]);
        let env = Env::from_pairs([("lbl".to_string(), Value::Str(":gen".into()))]);
        let expr = Expr::Call(
            "get_target_outputs".into(),
            vec![Expr::Ident("lbl".into())],
        );
        let out = substitute_outputs(&expr, &map, "x", &env);
        assert_eq!(out, Expr::List(vec![Expr::Str("a.cc".into())]));
    }

    /// Проверяет запасной поиск выходов по ключу с цепочкой инструментов.
    #[test]
    fn replaces_toolchain_suffixed_outputs() {
        let mut map = BTreeMap::new();
        map.insert(
            "//x:gen(//tc:default)".to_string(),
            vec!["a.cc".to_string()],
        );
        let expr = Expr::Call(
            "get_target_outputs".into(),
            vec![Expr::Str(":gen".into())],
        );
        let env = Env::from_pairs([(
            "current_toolchain".to_string(),
            Value::Str("//tc:default".into()),
        )]);
        let out = substitute_outputs(&expr, &map, "x", &env);
        assert_eq!(out, Expr::List(vec![Expr::Str("a.cc".into())]));
    }
