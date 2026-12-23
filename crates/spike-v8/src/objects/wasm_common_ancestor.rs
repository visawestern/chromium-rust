//! Общий предок и top-тип wasm-типов (`CommonAncestorLookup`,
//! `ComputeCommonAncestor`, `ToTopType` в `wasm-subtyping.cc`) эталона R0.
//!
//! Вход: два StandardType или сжатых индекса; ValueType для ToTopType.
//! Выход: наименьший общий предок, top-тип либо top.
//! Зависимости: [`super::wasm_standard_type`],
//! [`super::wasm_subtyping_helpers`].
//! Побочные эффекты: нет.
//! 2D constexpr-таблица эталона заменена рекурсивным вычислением.
//! Безопасности: unsafe нет.

use super::wasm_standard_type::StandardType;
use super::wasm_subtyping_helpers::{
    compute_is_subtype, condensed_index, condensed_to_standard, subtype_lookup, to_generic_kind,
    upcast_to_standard_type, SUBTYPING_PAIRS,
};
use super::wasm_value_type::{GenericKind, Nullability, SharedFlag, ValueType};

/// Наименьший общий предок в сжатом пространстве (ComputeCommonAncestor
/// эталона).
///
/// Вход: сжатые индексы. Выход: StandardType общего предка или top.
/// Зависимости: [`compute_is_subtype`], [`condensed_to_standard`],
/// [`SUBTYPING_PAIRS`]. Побочных эффектов нет; unwrap не паникует, так как
/// оба конца каждой пары входят в отношение и имеют сжатый индекс.
pub fn compute_common_ancestor(t1: u8, t2: u8) -> StandardType {
    if compute_is_subtype(t1, t2) {
        return condensed_to_standard(t2);
    }
    if compute_is_subtype(t2, t1) {
        return condensed_to_standard(t1);
    }
    for (pair_sub, pair_sup) in SUBTYPING_PAIRS {
        let raw_sub = condensed_index(*pair_sub).unwrap();
        if t1 == raw_sub {
            let raw_sup = condensed_index(*pair_sup).unwrap();
            return compute_common_ancestor(raw_sup, t2);
        }
    }
    StandardType::K_TOP
}

/// Общий предок StandardType (CommonAncestorLookup эталона).
///
/// Вход: два типа. Выход: наименьший общий предок с особыми случаями
/// bottom/top и top для типов вне отношения.
/// Зависимости: [`condensed_index`], [`compute_common_ancestor`].
/// Побочных эффектов нет.
pub fn common_ancestor_lookup(t1: StandardType, t2: StandardType) -> StandardType {
    if t1 == StandardType::K_BOTTOM {
        return t2;
    }
    if t2 == StandardType::K_BOTTOM {
        return t1;
    }
    if t1 == StandardType::K_TOP {
        return t1;
    }
    if t2 == StandardType::K_TOP {
        return t2;
    }
    let Some(t1_condensed) = condensed_index(t1) else {
        return if t2 == t1 { t1 } else { StandardType::K_TOP };
    };
    let Some(t2_condensed) = condensed_index(t2) else {
        return StandardType::K_TOP;
    };
    compute_common_ancestor(t1_condensed, t2_condensed)
}

/// Top-типы в порядке FOREACH_TOP_TYPE эталона.
const TOP_TYPES: [StandardType; 6] = [
    StandardType::K_FUNC,
    StandardType::K_ANY,
    StandardType::K_EXTERN,
    StandardType::K_EXN,
    StandardType::K_CONT,
    StandardType::K_WAITQUEUE,
];

/// Наименьший top-тип, покрывающий тип (ToTopType эталона).
///
/// Вход: ValueType. Выход: первый top-кандидат, которому тип является
/// подтипом, с сохранением shared; string view даёт top (shared
/// отбрасывается, как в эталоне), иначе паника
/// (UNREACHABLE эталона). Зависимости: [`upcast_to_standard_type`],
/// [`subtype_lookup`], [`to_generic_kind`]. Побочных эффектов нет.
pub fn to_top_type(type_of: ValueType) -> ValueType {
    let standard = upcast_to_standard_type(type_of);
    for candidate in TOP_TYPES {
        if subtype_lookup(standard, candidate) {
            return ValueType::generic(
                to_generic_kind(candidate),
                Nullability::Nullable,
                type_of.is_shared(),
            );
        }
    }
    if type_of.is_string_view() {
        return ValueType::generic(
            GenericKind::K_TOP,
            Nullability::Nullable,
            SharedFlag::Unshared,
        );
    }
    panic!("ToTopType: нет top-типа для типа");
}

#[cfg(test)]
mod tests {
    use super::super::wasm_common_ancestor::*;
    use super::super::wasm_standard_type::StandardType;

    /// Общий предок: транзитивность, top/bottom и типы вне отношения.
    #[test]
    fn common_ancestor_lookup_cases() {
        assert_eq!(
            common_ancestor_lookup(StandardType::K_STRUCT, StandardType::K_ARRAY),
            StandardType::K_EQ
        );
        assert_eq!(
            common_ancestor_lookup(StandardType::K_NONE, StandardType::K_FUNC),
            StandardType::K_TOP
        );
        assert_eq!(
            common_ancestor_lookup(StandardType::K_NONE, StandardType::K_STRING),
            StandardType::K_STRING
        );
        assert_eq!(
            common_ancestor_lookup(StandardType::K_BOTTOM, StandardType::K_FUNC),
            StandardType::K_FUNC
        );
        assert_eq!(
            common_ancestor_lookup(StandardType::K_TOP, StandardType::K_FUNC),
            StandardType::K_TOP
        );
        assert_eq!(
            common_ancestor_lookup(
                StandardType::K_STRING_VIEW_WTF8,
                StandardType::K_STRING_VIEW_WTF8
            ),
            StandardType::K_STRING_VIEW_WTF8
        );
        assert_eq!(
            common_ancestor_lookup(StandardType::K_STRING_VIEW_WTF8, StandardType::K_ANY),
            StandardType::K_TOP
        );
        assert_eq!(
            common_ancestor_lookup(StandardType::K_ANY, StandardType::K_STRING_VIEW_WTF8),
            StandardType::K_TOP
        );
    }

    /// Top-тип: первое покрывающее семейство, string view даёт top.
    #[test]
    fn top_types() {
        use super::super::wasm_constants::{
            K_CONT_REF_CODE, K_EXN_REF_CODE, K_EXTERN_REF_CODE, K_FUNC_REF_CODE,
            K_STRING_VIEW_WTF8_CODE, K_STRUCT_REF_CODE, K_WAITQUEUE_REF_CODE,
        };
        use super::super::wasm_heap_type::heap_type_from_code_of;
        use super::super::wasm_value_type::{GenericKind, SharedFlag};

        /// Абстрактная ссылка по коду.
        fn reference(code: u8) -> ValueType {
            heap_type_from_code_of(code, SharedFlag::Unshared)
        }

        assert_eq!(
            to_top_type(reference(K_FUNC_REF_CODE)).generic_kind(),
            GenericKind::K_FUNC
        );
        assert_eq!(
            to_top_type(reference(K_STRUCT_REF_CODE)).generic_kind(),
            GenericKind::K_ANY
        );
        assert_eq!(
            to_top_type(reference(K_EXTERN_REF_CODE)).generic_kind(),
            GenericKind::K_EXTERN
        );
        assert_eq!(
            to_top_type(reference(K_EXN_REF_CODE)).generic_kind(),
            GenericKind::K_EXN
        );
        assert_eq!(
            to_top_type(reference(K_CONT_REF_CODE)).generic_kind(),
            GenericKind::K_CONT
        );
        assert_eq!(
            to_top_type(reference(K_WAITQUEUE_REF_CODE)).generic_kind(),
            GenericKind::K_WAITQUEUE
        );
        assert_eq!(
            to_top_type(reference(K_STRING_VIEW_WTF8_CODE)).generic_kind(),
            GenericKind::K_TOP
        );
        let shared_func = heap_type_from_code_of(K_FUNC_REF_CODE, SharedFlag::Shared);
        let top = to_top_type(shared_func);
        assert_eq!(top.generic_kind(), GenericKind::K_FUNC);
        assert_eq!(top.is_shared(), SharedFlag::Shared);
    }
}
