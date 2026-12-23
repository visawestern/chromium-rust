//! Общий предок wasm-типов (`CommonAncestorLookup`/`ComputeCommonAncestor` в
//! `wasm-subtyping.cc`) эталона R0.
//!
//! Вход: два StandardType или сжатых индекса.
//! Выход: наименьший общий предок либо top.
//! Зависимости: [`super::wasm_standard_type`],
//! [`super::wasm_subtyping_helpers`].
//! Побочные эффекты: нет.
//! 2D constexpr-таблица эталона заменена рекурсивным вычислением.
//! Безопасности: unsafe нет.

use super::wasm_standard_type::StandardType;
use super::wasm_subtyping_helpers::{
    compute_is_subtype, condensed_index, condensed_to_standard, SUBTYPING_PAIRS,
};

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
}
