//! `ValueTypeBase::name()` и `generic_heaptype_name` (`value-type.cc`)
//! эталона R0: текстовые имена wasm-типов.
//!
//! Вход: ValueType.
//! Выход: строка имени (числовая, индексированная ссылка или обобщённый вид).
//! Зависимости: [`super::wasm_value_type`].
//! Побочные эффекты: нет.
//! Печать в поток заменена возвратом String.
//! Безопасности: unsafe нет.


use super::wasm_value_type::{
    GenericKind, NumericKind, SharedFlag, ValueType,
};

/// Имя обобщённого вида по таблице FOREACH_GENERIC_TYPE (последний
/// параметр макроса).
fn generic_kind_name(kind: GenericKind) -> &'static str {
    if kind.raw() == GenericKind::K_VOID.raw() {
        "<void>"
    } else if kind.raw() == GenericKind::K_TOP.raw() {
        "<top>"
    } else if kind.raw() == GenericKind::K_BOTTOM.raw() {
        "<bot>"
    } else if kind.raw() == GenericKind::K_EXTERN_STRING.raw() {
        "<extern_string>"
    } else if kind.raw() == GenericKind::K_NO_CONT.raw() {
        "nocont"
    } else if kind.raw() == GenericKind::K_NO_EXN.raw() {
        "noexn"
    } else if kind.raw() == GenericKind::K_NO_EXTERN.raw() {
        "noextern"
    } else if kind.raw() == GenericKind::K_NO_FUNC.raw() {
        "nofunc"
    } else if kind.raw() == GenericKind::K_NO_WAITQUEUE.raw() {
        "nowaitqueue"
    } else if kind.raw() == GenericKind::K_NONE.raw() {
        "none"
    } else if kind.raw() == GenericKind::K_FUNC.raw() {
        "func"
    } else if kind.raw() == GenericKind::K_ANY.raw() {
        "any"
    } else if kind.raw() == GenericKind::K_EXTERN.raw() {
        "extern"
    } else if kind.raw() == GenericKind::K_EXN.raw() {
        "exn"
    } else if kind.raw() == GenericKind::K_CONT.raw() {
        "cont"
    } else if kind.raw() == GenericKind::K_WAITQUEUE.raw() {
        "waitqueue"
    } else if kind.raw() == GenericKind::K_EQ.raw() {
        "eq"
    } else if kind.raw() == GenericKind::K_I31.raw() {
        "i31"
    } else if kind.raw() == GenericKind::K_STRUCT.raw() {
        "struct"
    } else if kind.raw() == GenericKind::K_ARRAY.raw() {
        "array"
    } else if kind.raw() == GenericKind::K_STRING.raw() {
        "string"
    } else if kind.raw() == GenericKind::K_STRING_VIEW_WTF8.raw() {
        "stringview_wtf8"
    } else if kind.raw() == GenericKind::K_STRING_VIEW_WTF16.raw() {
        "stringview_wtf16"
    } else if kind.raw() == GenericKind::K_STRING_VIEW_ITER.raw() {
        "stringview_iter"
    } else {
        panic!("generic_heaptype_name: неизвестный вид")
    }
}

/// generic_heaptype_name эталона: префикс shared и имя вида.
pub fn generic_heaptype_name_of(type_of: ValueType) -> String {
    let mut name = String::new();
    if matches!(type_of.is_shared(), SharedFlag::Shared) {
        name.push_str("shared ");
    }
    name.push_str(generic_kind_name(type_of.generic_kind()));
    name
}

/// Числовое имя вида (последний параметр FOREACH_NUMERIC_VALUE_TYPE).
fn numeric_name(kind: NumericKind) -> &'static str {
    if kind.raw() == NumericKind::K_I32.raw() {
        "i32"
    } else if kind.raw() == NumericKind::K_I64.raw() {
        "i64"
    } else if kind.raw() == NumericKind::K_F32.raw() {
        "f32"
    } else if kind.raw() == NumericKind::K_F64.raw() {
        "f64"
    } else if kind.raw() == NumericKind::K_S128.raw() {
        "v128"
    } else if kind.raw() == NumericKind::K_I8.raw() {
        "i8"
    } else if kind.raw() == NumericKind::K_I16.raw() {
        "i16"
    } else if kind.raw() == NumericKind::K_F16.raw() {
        "f16"
    } else {
        panic!("name: неизвестный числовой вид")
    }
}

/// PrintGenericHeaptypeName эталона: особые null-имена для none/noexn/
/// noextern/nofunc/nocont, иначе имя обобщённого вида.
fn print_generic_heaptype_name(type_of: ValueType) -> String {
    assert!(type_of.is_generic(), "PrintGenericHeaptypeName: generic");
    if type_of.is_nullable() {
        let kind = type_of.generic_kind();
        let shared = matches!(type_of.is_shared(), SharedFlag::Shared);
        if kind.raw() == GenericKind::K_NONE.raw() {
            return if shared {
                String::from("(shared nullref)")
            } else {
                String::from("nullref")
            };
        }
        if kind.raw() == GenericKind::K_NO_EXN.raw() {
            return if shared {
                String::from("(shared nullexnref)")
            } else {
                String::from("nullexnref")
            };
        }
        if kind.raw() == GenericKind::K_NO_EXTERN.raw() {
            return if shared {
                String::from("(shared nullexternref)")
            } else {
                String::from("nullexternref")
            };
        }
        if kind.raw() == GenericKind::K_NO_FUNC.raw() {
            return if shared {
                String::from("(shared nullfuncref)")
            } else {
                String::from("nullfuncref")
            };
        }
        if kind.raw() == GenericKind::K_NO_CONT.raw() {
            return if shared {
                String::from("(shared nullcontref)")
            } else {
                String::from("nullcontref")
            };
        }
    }
    generic_heaptype_name_of(type_of)
}

/// name эталона: числовое имя; индексированная ссылка в скобках с null и
/// exact; обобщённый вид с shorthand-правилами.
pub fn value_type_name_of(type_of: ValueType) -> String {
    if type_of.is_numeric() {
        return String::from(numeric_name(type_of.numeric_kind()));
    }
    if type_of.has_index() {
        let mut name = String::from("(ref ");
        if type_of.is_nullable() {
            name.push_str("null ");
        }
        if type_of.is_exact() {
            name.push_str("exact ");
        }
        name.push_str(&type_of.payload().to_string());
        name.push(')');
        return name;
    }
    assert!(type_of.is_generic(), "name: обобщённый вид");
    if type_of.is_nullable() {
        let kind = type_of.generic_kind();
        if kind.raw() == GenericKind::K_NONE.raw() {
            return if matches!(type_of.is_shared(), SharedFlag::Shared) {
                String::from("(shared nullref)")
            } else {
                String::from("nullref")
            };
        }
        if kind.raw() == GenericKind::K_NO_EXN.raw() {
            return if matches!(type_of.is_shared(), SharedFlag::Shared) {
                String::from("(shared nullexnref)")
            } else {
                String::from("nullexnref")
            };
        }
        if kind.raw() == GenericKind::K_NO_EXTERN.raw() {
            return if matches!(type_of.is_shared(), SharedFlag::Shared) {
                String::from("(shared nullexternref)")
            } else {
                String::from("nullexternref")
            };
        }
        if kind.raw() == GenericKind::K_NO_FUNC.raw() {
            return if matches!(type_of.is_shared(), SharedFlag::Shared) {
                String::from("(shared nullfuncref)")
            } else {
                String::from("nullfuncref")
            };
        }
        if kind.raw() == GenericKind::K_NO_CONT.raw() {
            return if matches!(type_of.is_shared(), SharedFlag::Shared) {
                String::from("(shared nullcontref)")
            } else {
                String::from("nullcontref")
            };
        }
    }
    let shorthand =
        (type_of.is_nullable() || type_of.is_sentinel() || type_of.is_string_view())
            && !type_of.is_exact();
    let append_ref = type_of.is_nullable() && !type_of.is_sentinel() && !type_of.is_exact();
    let mut name = String::new();
    if !shorthand {
        name.push_str("(ref ");
        if type_of.is_nullable() {
            name.push_str("null ");
        }
    }
    name.push_str(&print_generic_heaptype_name(type_of));
    if append_ref {
        name.push_str("ref");
    }
    if !shorthand {
        name.push(')');
    }
    name
}

#[cfg(test)]
mod tests {
    use super::super::wasm_value_type::{
        GenericKind, Nullability, NumericKind, SharedFlag, ValueType,
    };
    use super::super::wasm_value_type_name::*;

    /// Числовые имена всех числовых видов.
    #[test]
    fn numeric_names() {
        assert_eq!(value_type_name_of(ValueType::primitive(NumericKind::K_I32)), "i32");
        assert_eq!(value_type_name_of(ValueType::primitive(NumericKind::K_I64)), "i64");
        assert_eq!(value_type_name_of(ValueType::primitive(NumericKind::K_F32)), "f32");
        assert_eq!(value_type_name_of(ValueType::primitive(NumericKind::K_F64)), "f64");
        assert_eq!(value_type_name_of(ValueType::primitive(NumericKind::K_S128)), "v128");
        assert_eq!(value_type_name_of(ValueType::primitive(NumericKind::K_I8)), "i8");
        assert_eq!(value_type_name_of(ValueType::primitive(NumericKind::K_I16)), "i16");
        assert_eq!(value_type_name_of(ValueType::primitive(NumericKind::K_F16)), "f16");
    }

    /// Имена индексированных ссылок с null и exact.
    #[test]
    fn indexed_names() {
        use super::super::wasm_value_type::K_TYPE_KIND_MASK;
        let plain = ValueType::from_bits(K_TYPE_KIND_MASK | (5 << 8));
        assert_eq!(value_type_name_of(plain), "(ref 5)");
        let nullable = ValueType::from_bits(plain.bits() | super::super::wasm_value_type::K_IS_NULLABLE_MASK);
        assert_eq!(value_type_name_of(nullable), "(ref null 5)");
        let exact = ValueType::from_bits(nullable.bits() | super::super::wasm_value_type::K_IS_EXACT_MASK);
        assert_eq!(value_type_name_of(exact), "(ref null exact 5)");
    }

    /// Имена обобщённых видов: shorthand, скобки и особые null-случаи.
    #[test]
    fn generic_names() {
        let any_nullable = ValueType::generic(GenericKind::K_ANY, Nullability::Nullable, SharedFlag::Unshared);
        assert_eq!(value_type_name_of(any_nullable), "anyref");
        let any_non_null = ValueType::generic(GenericKind::K_ANY, Nullability::NonNullable, SharedFlag::Unshared);
        assert_eq!(value_type_name_of(any_non_null), "(ref any)");
        let none_nullable = ValueType::generic(GenericKind::K_NONE, Nullability::Nullable, SharedFlag::Unshared);
        assert_eq!(value_type_name_of(none_nullable), "nullref");
        let shared_none = ValueType::generic(GenericKind::K_NONE, Nullability::Nullable, SharedFlag::Shared);
        assert_eq!(value_type_name_of(shared_none), "(shared nullref)");
        let no_func = ValueType::generic(GenericKind::K_NO_FUNC, Nullability::Nullable, SharedFlag::Unshared);
        assert_eq!(value_type_name_of(no_func), "nullfuncref");
        let struct_shared = ValueType::generic(GenericKind::K_STRUCT, Nullability::Nullable, SharedFlag::Shared);
        assert_eq!(value_type_name_of(struct_shared), "shared structref");
        let void = ValueType::from_bits(GenericKind::K_VOID.raw());
        assert_eq!(value_type_name_of(void), "<void>");
        let bottom = ValueType::from_bits(GenericKind::K_BOTTOM.raw());
        assert_eq!(value_type_name_of(bottom), "<bot>");
    }
}
