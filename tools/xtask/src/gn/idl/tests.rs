    use super::*;

    /// Проверяет разбор интерфейса с константами и атрибутами-методами.
    #[test]
    fn parses_interface_members() {
        let text = "interface T {\n const unsigned short UNKNOWN = 0;\n readonly attribute unsigned short type;\n [RaisesException] void setTranslate(float tx, float ty);\n};\n";
        let file = parse_idl(text).unwrap();
        match &file.decls[0] {
            Decl::Interface { members, .. } => {
                assert_eq!(members.len(), 3);
                assert!(matches!(members[0], Member::Const { .. }));
                assert!(matches!(members[1], Member::Attribute { readonly: true, .. }));
            }
            other => panic!("ожидался интерфейс, получено {other:?}"),
        }
    }

    /// Проверяет разбор словаря с умолчанием и перечисления строк.
    #[test]
    fn parses_dictionary_and_enum() {
        let text = "enum Durability { \"strict\", \"relaxed\" };\ndictionary Options { boolean persisted; Durability durability = \"strict\"; };\n";
        let file = parse_idl(text).unwrap();
        assert_eq!(file.decls.len(), 2);
        match &file.decls[1] {
            Decl::Dictionary { members, .. } => assert_eq!(members.len(), 2),
            other => panic!("ожидался словарь, получено {other:?}"),
        }
    }

    /// Проверяет отказ на незакрытом интерфейсе.
    #[test]
    fn rejects_unclosed_interface() {
        assert!(parse_idl("interface Foo { void bar(").is_err());
    }
