//! `wasm::HeapType` (`value-type.h`, `value-type.cc`) эталона R0:
//! кодирование heap-типов и равенство.
//!
//! Вход: код heap-типа или 32-битное поле ValueType.
//! Выход: ValueType вида или 32-битный код.
//! Зависимости: [`super::wasm_value_type`], [`super::wasm_constants`].
//! Побочные эффекты: нет.
//! `from_code` использует таблицу пар (код, GenericKind) в порядке
//! FOREACH_ABSTRACT_TYPE; равенство игнорирует биты ссылочности и nullable.
//! Безопасности: unsafe нет.

use super::wasm_constants::{
    K_ANY_REF_CODE, K_ARRAY_REF_CODE, K_CONT_REF_CODE, K_EQ_REF_CODE, K_EXN_REF_CODE,
    K_EXTERN_REF_CODE, K_FIRST_HEAP_TYPE_CODE, K_FUNC_REF_CODE, K_I31_REF_CODE,
    K_LAST_HEAP_TYPE_CODE, K_NONE_CODE, K_NO_CONT_CODE, K_NO_EXN_CODE, K_NO_EXTERN_CODE,
    K_NO_FUNC_CODE, K_NO_WAITQUEUE_CODE, K_STRING_REF_CODE, K_STRING_VIEW_ITER_CODE,
    K_STRING_VIEW_WTF16_CODE, K_STRING_VIEW_WTF8_CODE, K_STRUCT_REF_CODE, K_VOID_CODE,
    K_WAITQUEUE_REF_CODE,
};
use super::wasm_value_type::{
    GenericKind, Nullability, SharedFlag, ValueType, K_IS_NULLABLE_MASK, K_IS_REF_MASK,
};

/// Пары кода heap-типа и GenericKind в порядке FOREACH_ABSTRACT_TYPE.
pub const HEAP_TYPE_CODE_TABLE: &[(u8, GenericKind)] = &[
    (K_NO_CONT_CODE, GenericKind::K_NO_CONT),
    (K_NO_EXN_CODE, GenericKind::K_NO_EXN),
    (K_NO_EXTERN_CODE, GenericKind::K_NO_EXTERN),
    (K_NO_FUNC_CODE, GenericKind::K_NO_FUNC),
    (K_NO_WAITQUEUE_CODE, GenericKind::K_NO_WAITQUEUE),
    (K_NONE_CODE, GenericKind::K_NONE),
    (K_FUNC_REF_CODE, GenericKind::K_FUNC),
    (K_ANY_REF_CODE, GenericKind::K_ANY),
    (K_EXTERN_REF_CODE, GenericKind::K_EXTERN),
    (K_EXN_REF_CODE, GenericKind::K_EXN),
    (K_CONT_REF_CODE, GenericKind::K_CONT),
    (K_WAITQUEUE_REF_CODE, GenericKind::K_WAITQUEUE),
    (K_EQ_REF_CODE, GenericKind::K_EQ),
    (K_I31_REF_CODE, GenericKind::K_I31),
    (K_STRUCT_REF_CODE, GenericKind::K_STRUCT),
    (K_ARRAY_REF_CODE, GenericKind::K_ARRAY),
    (K_STRING_REF_CODE, GenericKind::K_STRING),
    (K_STRING_VIEW_WTF8_CODE, GenericKind::K_STRING_VIEW_WTF8),
    (K_STRING_VIEW_WTF16_CODE, GenericKind::K_STRING_VIEW_WTF16),
    (K_STRING_VIEW_ITER_CODE, GenericKind::K_STRING_VIEW_ITER),
];

/// HeapType::from_code эталона: код heap-типа в диапазоне абстрактных видов
/// даёт соответствующий GenericKind (nullable, с флагом shared), иначе
/// bottom.
pub fn heap_type_from_code_of(code: u8, shared: SharedFlag) -> ValueType {
    for (candidate, kind) in HEAP_TYPE_CODE_TABLE {
        if *candidate == code {
            return ValueType::generic(*kind, Nullability::Nullable, shared);
        }
    }
    let shared = if (K_FIRST_HEAP_TYPE_CODE..=K_LAST_HEAP_TYPE_CODE).contains(&code) {
        shared
    } else {
        SharedFlag::Unshared
    };
    ValueType::generic(GenericKind::K_BOTTOM, Nullability::Nullable, shared)
}

/// ValueTypeBase::value_type_code_generic эталона: код обобщённого вида;
/// void имеет кодировку, прочие внутренние виды недостижимы.
pub fn value_type_code_generic_of(type_of: ValueType) -> u8 {
    let kind = type_of.generic_kind();
    for (code, candidate) in HEAP_TYPE_CODE_TABLE {
        if candidate.raw() == kind.raw() {
            return *code;
        }
    }
    if kind.raw() == GenericKind::K_VOID.raw() {
        return K_VOID_CODE;
    }
    panic!("value_type_code_generic: внутренний тип без кодировки")
}

/// HeapType::code эталона: индекс для индексированного типа, иначе
/// 7-битный код со знаковым расширением до 32 бит.
pub fn heap_type_code_of(type_of: ValueType) -> i32 {
    if type_of.has_index() {
        return type_of.payload() as i32;
    }
    (0xFFFF_FF80u32 | u32::from(value_type_code_generic_of(type_of))) as i32
}

/// Равенство heap-типов эталона: игнорируются биты ссылочности и
/// nullable.
pub fn heap_types_equal_of(a: ValueType, b: ValueType) -> bool {
    const MASK: u32 = !K_IS_REF_MASK & !K_IS_NULLABLE_MASK;
    (a.bits() & MASK) == (b.bits() & MASK)
}

#[cfg(test)]
mod tests {
    use super::super::wasm_heap_type::*;
    use super::super::wasm_value_type::{
        GenericKind, Nullability, SharedFlag, ValueType, K_IS_NULLABLE_MASK,
    };

    /// Проверяет таблицу кодов и прямой поиск: каждый код даёт свой вид,
    /// неизвестный — bottom.
    #[test]
    fn from_code() {
        assert_eq!(HEAP_TYPE_CODE_TABLE.len(), 20);
        for (code, kind) in HEAP_TYPE_CODE_TABLE {
            let type_of = heap_type_from_code_of(*code, SharedFlag::Unshared);
            assert_eq!(type_of.generic_kind(), *kind, "{code:#x}");
            assert!(type_of.is_nullable());
        }
        let bottom = heap_type_from_code_of(0x00, SharedFlag::Unshared);
        assert_eq!(bottom.generic_kind(), GenericKind::K_BOTTOM);
        let shared_bottom = heap_type_from_code_of(0x00, SharedFlag::Shared);
        assert_eq!(shared_bottom.generic_kind(), GenericKind::K_BOTTOM);
        assert_eq!(shared_bottom.is_shared(), SharedFlag::Unshared);
        assert_ne!(shared_bottom.bits() & K_IS_NULLABLE_MASK, 0);
        // Код в диапазоне heap-типов, но не из таблицы: shared сохраняется.
        let unknown_in_range = heap_type_from_code_of(0x5d, SharedFlag::Shared);
        assert_eq!(unknown_in_range.generic_kind(), GenericKind::K_BOTTOM);
        assert_eq!(unknown_in_range.is_shared(), SharedFlag::Shared);
        let shared_func = heap_type_from_code_of(0x70, SharedFlag::Shared);
        assert_eq!(shared_func.generic_kind(), GenericKind::K_FUNC);
        assert_eq!(shared_func.is_shared(), SharedFlag::Shared);
    }

    /// Проверяет обратное кодирование: знаковое расширение от 7 бит и
    /// индекс для индексированных типов.
    #[test]
    fn code_of() {
        for (code, _) in HEAP_TYPE_CODE_TABLE {
            let type_of = heap_type_from_code_of(*code, SharedFlag::Unshared);
            assert_eq!(
                heap_type_code_of(type_of),
                (0xFFFF_FF80u32 | u32::from(*code)) as i32,
                "{code:#x}"
            );
        }
        let void = ValueType::from_bits(GenericKind::K_VOID.raw());
        assert_eq!(
            heap_type_code_of(void),
            (0xFFFF_FF80u32 | u32::from(0x40u8)) as i32
        );
        let indexed =
            ValueType::from_bits(super::super::wasm_value_type::K_TYPE_KIND_MASK | (5 << 8));
        assert_eq!(heap_type_code_of(indexed), 5);
    }

    /// Проверяет панику для внутреннего типа без кодировки.
    #[test]
    #[should_panic]
    fn bottom_code_panics() {
        let bottom = ValueType::from_bits(GenericKind::K_BOTTOM.raw());
        let _ = heap_type_code_of(bottom);
    }

    /// Проверяет равенство heap-типов с игнорированием битов ссылочности и
    /// nullable.
    #[test]
    fn equality() {
        let nullable = ValueType::generic(
            GenericKind::K_ANY,
            Nullability::Nullable,
            SharedFlag::Unshared,
        );
        let non_nullable = ValueType::generic(
            GenericKind::K_ANY,
            Nullability::NonNullable,
            SharedFlag::Unshared,
        );
        assert!(heap_types_equal_of(nullable, non_nullable));
        let eq = ValueType::generic(
            GenericKind::K_EQ,
            Nullability::Nullable,
            SharedFlag::Unshared,
        );
        assert!(!heap_types_equal_of(nullable, eq));
    }
}
