//! Кодировочные предикаты `ValueType` (`value-type.h`/`.cc`) эталона R0:
//! что нужно для бинарного кодирования типа.
//!
//! Вход: ValueType.
//! Выход: нужен ли heap-тип/shared/exact, является ли null-видом, код
//! числового типа и общий код значения.
//! Зависимости: [`super::wasm_value_type`], [`super::wasm_heap_type`],
//! [`super::wasm_constants`].
//! Побочные эффекты: нет.
//! Безопасности: unsafe нет.


use super::wasm_constants::{
    K_F16_CODE, K_F32_CODE, K_F64_CODE, K_I16_CODE, K_I32_CODE, K_I64_CODE, K_I8_CODE,
    K_REF_CODE, K_REF_NULL_CODE, K_S128_CODE,
};
use super::wasm_heap_type::value_type_code_generic_of;
use super::wasm_value_type::{GenericKind, NumericKind, SharedFlag, ValueType};

/// Код первого байта кодировки типа (value_type_code эталона):
/// numeric, ссылка с нужным heap-типом (ref/ref null) или родовой код.
///
/// Вход: ValueType. Выход: байт кодировки. Зависимости:
/// [`value_type_code_numeric_of`], [`encoding_needs_heap_type_of`],
/// [`value_type_code_generic_of`]. Побочные эффекты: нет; паникует на
/// индексированном типе без heap-типа (DCHECK эталона).
pub fn value_type_code_of(type_of: ValueType) -> u8 {
    if type_of.is_numeric() {
        return value_type_code_numeric_of(type_of);
    }
    if type_of.is_ref() && encoding_needs_heap_type_of(type_of) {
        return if type_of.is_nullable() {
            K_REF_NULL_CODE
        } else {
            K_REF_CODE
        };
    }
    assert!(
        !type_of.has_index(),
        "value_type_code: индексированный тип требует heap-тип"
    );
    value_type_code_generic_of(type_of)
}

/// Является ли вид null-видом (IsNullKind эталона).
pub fn is_null_kind(kind: GenericKind) -> bool {
    kind.raw() == GenericKind::K_NO_CONT.raw()
        || kind.raw() == GenericKind::K_NO_EXN.raw()
        || kind.raw() == GenericKind::K_NO_EXTERN.raw()
        || kind.raw() == GenericKind::K_NO_FUNC.raw()
        || kind.raw() == GenericKind::K_NO_WAITQUEUE.raw()
        || kind.raw() == GenericKind::K_NONE.raw()
}

/// Нужен ли heap-тип для кодирования (encoding_needs_heap_type):
/// индексированный всегда, обобщённая ссылка при non-nullable или shared.
pub fn encoding_needs_heap_type_of(type_of: ValueType) -> bool {
    if type_of.has_index() {
        return true;
    }
    if !type_of.is_abstract_ref() {
        return false;
    }
    !type_of.is_nullable() || matches!(type_of.is_shared(), SharedFlag::Shared)
}

/// Нужен ли shared-бит (encoding_needs_shared): обобщённая ссылка shared.
pub fn encoding_needs_shared_of(type_of: ValueType) -> bool {
    type_of.is_abstract_ref() && matches!(type_of.is_shared(), SharedFlag::Shared)
}

/// Нужен ли exact-бит (encoding_needs_exact).
pub fn encoding_needs_exact_of(type_of: ValueType) -> bool {
    type_of.is_exact()
}

/// Является ли тип null-видом (is_none_type; DCHECK не numeric).
pub fn is_none_type_of(type_of: ValueType) -> bool {
    assert!(!type_of.is_numeric(), "is_none_type: не numeric");
    if !type_of.is_abstract_ref() {
        return false;
    }
    is_null_kind(type_of.generic_kind())
}

/// Код числового типа значения (value_type_code_numeric эталона).
pub fn value_type_code_numeric_of(type_of: ValueType) -> u8 {
    let kind = type_of.numeric_kind();
    if kind.raw() == NumericKind::K_I32.raw() {
        K_I32_CODE
    } else if kind.raw() == NumericKind::K_I64.raw() {
        K_I64_CODE
    } else if kind.raw() == NumericKind::K_F32.raw() {
        K_F32_CODE
    } else if kind.raw() == NumericKind::K_F64.raw() {
        K_F64_CODE
    } else if kind.raw() == NumericKind::K_S128.raw() {
        K_S128_CODE
    } else if kind.raw() == NumericKind::K_I8.raw() {
        K_I8_CODE
    } else if kind.raw() == NumericKind::K_I16.raw() {
        K_I16_CODE
    } else {
        assert!(kind.raw() == NumericKind::K_F16.raw(), "value_type_code_numeric: известный вид");
        K_F16_CODE
    }
}

#[cfg(test)]
mod tests {
    use super::super::wasm_canonical_value_type::CanonicalValueType;
    use super::super::wasm_constants::{
        K_F16_CODE, K_F32_CODE, K_F64_CODE, K_FUNC_REF_CODE, K_I16_CODE, K_I32_CODE,
        K_I64_CODE, K_I8_CODE, K_REF_CODE, K_REF_NULL_CODE, K_S128_CODE,
    };
    use super::super::wasm_heap_type::heap_type_from_code_of;
    use super::super::wasm_module_primitives::CanonicalTypeIndex;
    use super::super::wasm_value_type::{
        GenericKind, Nullability, NumericKind, RefTypeKind, SharedFlag, ValueType,
        K_IS_EXACT_MASK, K_TYPE_KIND_MASK,
    };
    use super::super::wasm_value_type_encoding::*;

    /// Код значения: numeric, абстрактная и индексированная ссылки.
    #[test]
    fn value_type_codes() {
        assert_eq!(value_type_code_of(ValueType::primitive(NumericKind::K_I32)), K_I32_CODE);
        let func = heap_type_from_code_of(K_FUNC_REF_CODE, SharedFlag::Unshared);
        assert_eq!(value_type_code_of(func), K_FUNC_REF_CODE);
        let nullable = CanonicalValueType::ref_null(
            CanonicalTypeIndex::from_index(0),
            SharedFlag::Unshared,
            RefTypeKind::Struct,
        )
        .value_type();
        assert_eq!(value_type_code_of(nullable), K_REF_NULL_CODE);
        let non_null = CanonicalValueType::ref_(
            CanonicalTypeIndex::from_index(0),
            SharedFlag::Unshared,
            RefTypeKind::Struct,
        )
        .value_type();
        assert_eq!(value_type_code_of(non_null), K_REF_CODE);
    }

    /// Числовые типы: код значения, отсутствие heap/shared/exact и none.
    #[test]
    fn numeric_encoding() {
        for (kind, code) in [
            (NumericKind::K_I32, K_I32_CODE),
            (NumericKind::K_I64, K_I64_CODE),
            (NumericKind::K_F32, K_F32_CODE),
            (NumericKind::K_F64, K_F64_CODE),
            (NumericKind::K_S128, K_S128_CODE),
            (NumericKind::K_I8, K_I8_CODE),
            (NumericKind::K_I16, K_I16_CODE),
            (NumericKind::K_F16, K_F16_CODE),
        ] {
            let type_of = ValueType::primitive(kind);
            assert_eq!(value_type_code_numeric_of(type_of), code);
            assert!(!encoding_needs_heap_type_of(type_of));
            assert!(!encoding_needs_shared_of(type_of));
            assert!(!encoding_needs_exact_of(type_of));
        }
    }

    /// Обобщённая ссылка: heap-тип нужен для non-nullable или shared.
    #[test]
    fn generic_encoding() {
        let nullable = ValueType::generic(GenericKind::K_ANY, Nullability::Nullable, SharedFlag::Unshared);
        assert!(!encoding_needs_heap_type_of(nullable));
        assert!(!encoding_needs_shared_of(nullable));
        let non_nullable = ValueType::generic(GenericKind::K_ANY, Nullability::NonNullable, SharedFlag::Unshared);
        assert!(encoding_needs_heap_type_of(non_nullable));
        let shared = ValueType::generic(GenericKind::K_ANY, Nullability::Nullable, SharedFlag::Shared);
        assert!(encoding_needs_heap_type_of(shared));
        assert!(encoding_needs_shared_of(shared));
        // Индексированная ссылка всегда требует heap-тип, exact передаётся.
        let indexed = ValueType::from_bits(K_TYPE_KIND_MASK | (5 << 8) | K_IS_EXACT_MASK);
        assert!(encoding_needs_heap_type_of(indexed));
        assert!(encoding_needs_exact_of(indexed));
        assert!(!encoding_needs_exact_of(nullable));
    }

    /// Проверяет is_none_type для none-видов и прочих ссылок.
    #[test]
    fn none_types() {
        for kind in [
            GenericKind::K_NO_CONT,
            GenericKind::K_NO_EXN,
            GenericKind::K_NO_EXTERN,
            GenericKind::K_NO_FUNC,
            GenericKind::K_NO_WAITQUEUE,
            GenericKind::K_NONE,
        ] {
            assert!(is_null_kind(kind));
            let type_of = ValueType::generic(kind, Nullability::Nullable, SharedFlag::Unshared);
            assert!(is_none_type_of(type_of));
        }
        let func = ValueType::generic(GenericKind::K_FUNC, Nullability::Nullable, SharedFlag::Unshared);
        assert!(!is_null_kind(GenericKind::K_FUNC));
        assert!(!is_none_type_of(func));
        let indexed = ValueType::from_bits(K_TYPE_KIND_MASK | (5 << 8));
        assert!(!is_none_type_of(indexed));
    }

    /// DCHECK: is_none_type не для числового типа.
    #[test]
    #[should_panic]
    fn none_type_numeric_panics() {
        let _ = is_none_type_of(ValueType::primitive(NumericKind::K_I32));
    }
}
