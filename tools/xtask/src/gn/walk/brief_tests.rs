use super::value_brief;
    use crate::gn::eval::Value;

    /// Проверяет краткую запись значений для трассировки.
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
