//! `operator<<` для `FunctionSig` и `IsJSCompatibleSignature`
//! (`wasm-opcodes.cc`) эталона R0.
//!
//! Вход: обычная или каноническая сигнатура.
//! Выход: строка «возвраты_параметры» либо признак JS-совместимости.
//! Зависимости: [`super::wasm_function_signature`],
//! [`super::wasm_value_kind`], [`super::wasm_value_type`].
//! Побочные эффекты: нет.
//! Печать в ostream моделируется Display; «v» означает пустой список.
//! Безопасности: unsafe нет.

use super::wasm_function_signature::{CanonicalSignature, SignatureOf};
use super::wasm_value_kind::short_name_of;
use super::wasm_value_type::{GenericKind, NumericKind, RefTypeKind, ValueType};

impl std::fmt::Display for SignatureOf<ValueType> {
    /// Печатает сигнатуру как в эталоне: возвраты, «_», параметры; пустой
    /// список обозначается «v».
    fn fmt(&self, formatter: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        if self.return_count() == 0 {
            formatter.write_str("v")?;
        }
        for result in self.returns() {
            write!(formatter, "{}", short_name_of(*result))?;
        }
        formatter.write_str("_")?;
        if self.parameter_count() == 0 {
            formatter.write_str("v")?;
        }
        for parameter in self.parameters() {
            write!(formatter, "{}", short_name_of(*parameter))?;
        }
        Ok(())
    }
}

/// Совместима ли сигнатура с JS (IsJSCompatibleSignature эталона).
///
/// Вход: каноническая сигнатура. Выход: false для v128, абстрактных
/// string view/exn/cont/waitqueue и индексированного continuation-типа.
/// Зависимости: [`GenericKind`], [`RefTypeKind`]. Побочных эффектов нет.
pub fn is_js_compatible_signature(signature: &CanonicalSignature) -> bool {
    for canonical in signature.all() {
        let type_of = canonical.value_type();
        if type_of == ValueType::primitive(NumericKind::K_S128) {
            return false;
        }
        if type_of.is_ref() && !type_of.has_index() {
            let kind = type_of.generic_kind();
            if kind == GenericKind::K_STRING_VIEW_WTF8
                || kind == GenericKind::K_STRING_VIEW_WTF16
                || kind == GenericKind::K_STRING_VIEW_ITER
                || kind == GenericKind::K_EXN
                || kind == GenericKind::K_NO_EXN
                || kind == GenericKind::K_CONT
                || kind == GenericKind::K_NO_CONT
                || kind == GenericKind::K_WAITQUEUE
                || kind == GenericKind::K_NO_WAITQUEUE
            {
                return false;
            }
        } else if type_of.has_index() && type_of.ref_type_kind() == RefTypeKind::Cont {
            return false;
        }
    }
    true
}

#[cfg(test)]
mod tests {
    use super::super::wasm_canonical_value_type::CanonicalValueType;
    use super::super::wasm_function_signature::{CanonicalSignature, FunctionSignature};
    use super::super::wasm_module_primitives::CanonicalTypeIndex;
    use super::super::wasm_opcodes_signature::*;
    use super::super::wasm_value_type::{
        GenericKind, NumericKind, RefTypeKind, SharedFlag, ValueType,
    };

    /// Каноническая сигнатура с одним параметром.
    fn canonical(parameter: CanonicalValueType) -> CanonicalSignature {
        CanonicalSignature::build(&[], &[parameter])
    }

    /// Печать обычной сигнатуры: возвраты, разделитель, параметры.
    #[test]
    fn displays_function_signature() {
        let signature = FunctionSignature::build(
            &[ValueType::primitive(NumericKind::K_I32)],
            &[
                ValueType::primitive(NumericKind::K_I32),
                ValueType::generic(
                    GenericKind::K_ANY,
                    super::super::wasm_value_type::Nullability::Nullable,
                    SharedFlag::Unshared,
                ),
            ],
        );
        assert_eq!(format!("{signature}"), "i_in");
        assert_eq!(
            format!(
                "{}",
                FunctionSignature::build(
                    &[ValueType::primitive(NumericKind::K_I32)],
                    &[]
                )
            ),
            "i_v"
        );
        assert_eq!(format!("{}", FunctionSignature::build(&[], &[])), "v_v");
        assert_eq!(
            format!(
                "{}",
                FunctionSignature::build(
                    &[],
                    &[ValueType::primitive(NumericKind::K_F64)]
                )
            ),
            "v_d"
        );
    }

    /// v128 и специальные ссылочные виды несовместимы с JS.
    #[test]
    fn js_compatibility() {
        assert!(is_js_compatible_signature(&canonical(
            CanonicalValueType::primitive(NumericKind::K_I32)
        )));
        assert!(is_js_compatible_signature(&canonical(
            CanonicalValueType::from_raw_bit_field(GenericKind::K_ANY.raw())
        )));
        assert!(!is_js_compatible_signature(&canonical(
            CanonicalValueType::primitive(NumericKind::K_S128)
        )));
        for kind in [
            GenericKind::K_STRING_VIEW_WTF8,
            GenericKind::K_STRING_VIEW_WTF16,
            GenericKind::K_STRING_VIEW_ITER,
            GenericKind::K_EXN,
            GenericKind::K_NO_EXN,
            GenericKind::K_CONT,
            GenericKind::K_NO_CONT,
            GenericKind::K_WAITQUEUE,
            GenericKind::K_NO_WAITQUEUE,
        ] {
            assert!(
                !is_js_compatible_signature(&canonical(
                    CanonicalValueType::from_raw_bit_field(kind.raw())
                )),
                "{kind:?}"
            );
        }
        let cont = CanonicalValueType::ref_null(
            CanonicalTypeIndex::from_index(0),
            SharedFlag::Unshared,
            RefTypeKind::Cont,
        );
        assert!(!is_js_compatible_signature(&canonical(cont)));
        let struct_ref = CanonicalValueType::ref_null(
            CanonicalTypeIndex::from_index(0),
            SharedFlag::Unshared,
            RefTypeKind::Struct,
        );
        assert!(is_js_compatible_signature(&canonical(struct_ref)));
    }
}
