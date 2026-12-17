//! `ValueType::kind()` и `short_name()` (`value-type.h`) эталона R0:
//! вид значения и его короткое имя.
//!
//! Вход: ValueType.
//! Выход: ValueKind или char.
//! Зависимости: [`super::wasm_value_type`].
//! Побочные эффекты: нет.
//! Короткое имя числового вида берётся из порядка FOREACH_NUMERIC_VALUE_TYPE.
//! Безопасности: unsafe нет.


use super::wasm_value_type::{NumericKind, ValueType};

/// Вид значения wasm (ValueKind эталона, порядок FOREACH_VALUE_TYPE).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ValueKind {
    /// void.
    Void,
    /// i32.
    I32,
    /// i64.
    I64,
    /// f32.
    F32,
    /// f64.
    F64,
    /// v128.
    S128,
    /// i8.
    I8,
    /// i16.
    I16,
    /// f16.
    F16,
    /// Ссылка.
    Ref,
    /// Nullable-ссылка.
    RefNull,
    /// top.
    Top,
    /// bottom.
    Bottom,
}

/// kind() эталона: числовой вид, sentinel или ссылка с nullable.
pub fn value_kind_of(type_of: ValueType) -> ValueKind {
    if type_of.is_numeric() {
        let kind = type_of.numeric_kind();
        if kind.raw() == NumericKind::K_I32.raw() {
            return ValueKind::I32;
        }
        if kind.raw() == NumericKind::K_I64.raw() {
            return ValueKind::I64;
        }
        if kind.raw() == NumericKind::K_F32.raw() {
            return ValueKind::F32;
        }
        if kind.raw() == NumericKind::K_F64.raw() {
            return ValueKind::F64;
        }
        if kind.raw() == NumericKind::K_S128.raw() {
            return ValueKind::S128;
        }
        if kind.raw() == NumericKind::K_I8.raw() {
            return ValueKind::I8;
        }
        if kind.raw() == NumericKind::K_I16.raw() {
            return ValueKind::I16;
        }
        assert!(kind.raw() == NumericKind::K_F16.raw(), "kind: известный числовой вид");
        return ValueKind::F16;
    }
    if type_of.is_top() {
        return ValueKind::Top;
    }
    if type_of.is_bottom() {
        return ValueKind::Bottom;
    }
    if type_of.is_void() {
        return ValueKind::Void;
    }
    if type_of.is_nullable() {
        ValueKind::RefNull
    } else {
        ValueKind::Ref
    }
}

/// short_name() эталона: 'n'/'r' для ссылок, 'v'/'\\'/'*' для sentinel,
/// иначе короткое имя числового вида.
pub fn short_name_of(type_of: ValueType) -> char {
    if type_of.is_ref() {
        return if type_of.is_nullable() { 'n' } else { 'r' };
    }
    if type_of.is_sentinel() {
        if type_of.is_void() {
            return 'v';
        }
        if type_of.is_top() {
            return '\\';
        }
        if type_of.is_bottom() {
            return '*';
        }
    }
    let kind = type_of.numeric_kind();
    if kind.raw() == NumericKind::K_I32.raw() {
        'i'
    } else if kind.raw() == NumericKind::K_I64.raw() {
        'l'
    } else if kind.raw() == NumericKind::K_F32.raw() {
        'f'
    } else if kind.raw() == NumericKind::K_F64.raw() {
        'd'
    } else if kind.raw() == NumericKind::K_S128.raw() {
        's'
    } else if kind.raw() == NumericKind::K_I8.raw() {
        'b'
    } else if kind.raw() == NumericKind::K_I16.raw() {
        'h'
    } else {
        assert!(kind.raw() == NumericKind::K_F16.raw(), "short_name: известный числовой вид");
        'p'
    }
}

#[cfg(test)]
mod tests {
    use super::super::wasm_value_kind::*;
    use super::super::wasm_value_type::{
        GenericKind, Nullability, NumericKind, SharedFlag, ValueType,
    };

    /// Числовые виды дают соответствующие ValueKind и короткие имена.
    #[test]
    fn numeric_kinds() {
        for (kind, value_kind, short) in [
            (NumericKind::K_I32, ValueKind::I32, 'i'),
            (NumericKind::K_I64, ValueKind::I64, 'l'),
            (NumericKind::K_F32, ValueKind::F32, 'f'),
            (NumericKind::K_F64, ValueKind::F64, 'd'),
            (NumericKind::K_S128, ValueKind::S128, 's'),
            (NumericKind::K_I8, ValueKind::I8, 'b'),
            (NumericKind::K_I16, ValueKind::I16, 'h'),
            (NumericKind::K_F16, ValueKind::F16, 'p'),
        ] {
            let type_of = ValueType::primitive(kind);
            assert_eq!(value_kind_of(type_of), value_kind);
            assert_eq!(short_name_of(type_of), short);
        }
    }

    /// Sentinel-виды: void/top/bottom.
    #[test]
    fn sentinel_kinds() {
        let void = ValueType::from_bits(GenericKind::K_VOID.raw());
        assert_eq!(value_kind_of(void), ValueKind::Void);
        assert_eq!(short_name_of(void), 'v');
        let top = ValueType::from_bits(GenericKind::K_TOP.raw());
        assert_eq!(value_kind_of(top), ValueKind::Top);
        assert_eq!(short_name_of(top), '\\');
        let bottom = ValueType::from_bits(GenericKind::K_BOTTOM.raw());
        assert_eq!(value_kind_of(bottom), ValueKind::Bottom);
        assert_eq!(short_name_of(bottom), '*');
    }

    /// Ссылки: nullable даёт RefNull/'n', non-nullable Ref/'r'.
    #[test]
    fn reference_kinds() {
        let nullable = ValueType::generic(GenericKind::K_ANY, Nullability::Nullable, SharedFlag::Unshared);
        assert_eq!(value_kind_of(nullable), ValueKind::RefNull);
        assert_eq!(short_name_of(nullable), 'n');
        let non_nullable = ValueType::generic(GenericKind::K_ANY, Nullability::NonNullable, SharedFlag::Unshared);
        assert_eq!(value_kind_of(non_nullable), ValueKind::Ref);
        assert_eq!(short_name_of(non_nullable), 'r');
        let indexed = ValueType::from_bits(super::super::wasm_value_type::K_TYPE_KIND_MASK);
        assert_eq!(value_kind_of(indexed), ValueKind::Ref);
    }
}
