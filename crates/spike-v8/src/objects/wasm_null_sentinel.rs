//! Null-представители heap-типов (`NullSentinelImpl`, `IsSameTypeHierarchy`
//! в `wasm-subtyping.cc`) эталона R0.
//!
//! Вход: ValueType (heap-тип).
//! Выход: null-представитель того же иерархического семейства либо признак
//! общего семейства.
//! Зависимости: [`super::wasm_subtyping_helpers`],
//! [`super::wasm_standard_type`], [`super::wasm_value_type`].
//! Побочные эффекты: нет.
//! Список FOREACH_NONE_TYPE фиксирован константой.
//! Безопасности: unsafe нет.

use super::wasm_standard_type::StandardType;
use super::wasm_subtyping::is_heap_subtype_of;
use super::wasm_subtyping_helpers::{subtype_lookup, to_generic_kind, upcast_to_standard_type};
use super::wasm_value_type::{Nullability, ValueType};

/// None-типы в порядке FOREACH_NONE_TYPE эталона.
const NONE_TYPES: [StandardType; 6] = [
    StandardType::K_NO_CONT,
    StandardType::K_NO_EXN,
    StandardType::K_NO_EXTERN,
    StandardType::K_NO_FUNC,
    StandardType::K_NO_WAITQUEUE,
    StandardType::K_NONE,
];

/// Null-представитель heap-типа (NullSentinelImpl эталона).
///
/// Вход: ValueType. Выход: первый none-тип, являющийся подтипом родового вида
/// типа, с сохранением shared; для string view возвращается тот же вид с
/// нормализованной nullable.
/// Зависимости: [`upcast_to_standard_type`], [`subtype_lookup`],
/// [`to_generic_kind`]. Побочных эффектов нет; паникует, если семейство не
/// найдено (UNREACHABLE эталона).
pub fn null_sentinel_impl(type_of: ValueType) -> ValueType {
    let standard = upcast_to_standard_type(type_of);
    for candidate in NONE_TYPES {
        if subtype_lookup(candidate, standard) {
            return ValueType::generic(
                to_generic_kind(candidate),
                Nullability::Nullable,
                type_of.is_shared(),
            );
        }
    }
    if type_of.is_string_view() {
        // HeapType эталона не хранит nullability: нормализуем к nullable.
        return type_of.as_nullable(Nullability::Nullable);
    }
    panic!("NullSentinelImpl: нет null-представителя для типа");
}

/// Null-представитель как ValueType (ToNullSentinel эталона).
///
/// Вход: ValueType и модуль. Выход: nullable null-представитель; DCHECK
/// подтипности сохранён как assert. Зависимости: [`null_sentinel_impl`],
/// [`is_heap_subtype_of`]. Побочных эффектов нет; паникует при нарушении
/// подтипности (DCHECK эталона).
pub fn to_null_sentinel(type_of: ValueType, module: &super::wasm_module::WasmModule) -> ValueType {
    let null_heap = null_sentinel_impl(type_of);
    assert!(
        is_heap_subtype_of(null_heap, type_of, module),
        "ToNullSentinel: null-представитель должен быть подтипом"
    );
    null_heap.as_nullable(Nullability::Nullable)
}

/// Относятся ли два heap-типа к одному иерархическому семейству
/// (IsSameTypeHierarchy эталона).
///
/// Вход: два ValueType. Выход: совпадают ли их null-представители.
/// Зависимости: [`null_sentinel_impl`]. Побочных эффектов нет.
pub fn is_same_type_hierarchy(type1: ValueType, type2: ValueType) -> bool {
    null_sentinel_impl(type1) == null_sentinel_impl(type2)
}

#[cfg(test)]
mod tests {
    use super::super::wasm_constants::{
        K_ANY_REF_CODE, K_CONT_REF_CODE, K_EXN_REF_CODE, K_EXTERN_REF_CODE, K_FUNC_REF_CODE,
        K_NO_FUNC_CODE, K_STRING_VIEW_WTF8_CODE, K_WAITQUEUE_REF_CODE,
    };
    use super::super::wasm_heap_type::heap_type_from_code_of;
    use super::super::wasm_null_sentinel::*;
    use super::super::wasm_value_type::{GenericKind, SharedFlag, ValueType};

    /// Абстрактная ссылка по коду.
    fn reference(code: u8) -> ValueType {
        heap_type_from_code_of(code, SharedFlag::Unshared)
    }

    /// Null-представитель выбирает ближайший none-тип, а string view
    /// нормализуется к nullable.
    #[test]
    fn null_sentinels() {
        assert_eq!(
            null_sentinel_impl(reference(K_FUNC_REF_CODE)).generic_kind(),
            GenericKind::K_NO_FUNC
        );
        assert_eq!(
            null_sentinel_impl(reference(K_ANY_REF_CODE)).generic_kind(),
            GenericKind::K_NONE
        );
        assert_eq!(
            null_sentinel_impl(reference(K_EXTERN_REF_CODE)).generic_kind(),
            GenericKind::K_NO_EXTERN
        );
        assert_eq!(
            null_sentinel_impl(reference(K_EXN_REF_CODE)).generic_kind(),
            GenericKind::K_NO_EXN
        );
        assert_eq!(
            null_sentinel_impl(reference(K_CONT_REF_CODE)).generic_kind(),
            GenericKind::K_NO_CONT
        );
        assert_eq!(
            null_sentinel_impl(reference(K_WAITQUEUE_REF_CODE)).generic_kind(),
            GenericKind::K_NO_WAITQUEUE
        );
        let view = reference(K_STRING_VIEW_WTF8_CODE);
        assert_eq!(null_sentinel_impl(view), view);
        assert_eq!(null_sentinel_impl(view.as_non_null()), view);
        let shared_func = heap_type_from_code_of(K_FUNC_REF_CODE, SharedFlag::Shared);
        assert_eq!(
            null_sentinel_impl(shared_func).is_shared(),
            SharedFlag::Shared
        );
        let module = super::super::wasm_module::WasmModule::new();
        let nulled = to_null_sentinel(reference(K_FUNC_REF_CODE), &module);
        assert_eq!(nulled.generic_kind(), GenericKind::K_NO_FUNC);
        assert!(nulled.is_nullable());
        let shared_func = heap_type_from_code_of(K_FUNC_REF_CODE, SharedFlag::Shared);
        assert_eq!(
            to_null_sentinel(shared_func, &module).is_shared(),
            SharedFlag::Shared
        );
    }

    /// Одно семейство определяется равенством null-представителей.
    #[test]
    fn same_hierarchy() {
        assert!(is_same_type_hierarchy(
            reference(K_FUNC_REF_CODE),
            reference(K_NO_FUNC_CODE)
        ));
        assert!(!is_same_type_hierarchy(
            reference(K_FUNC_REF_CODE),
            reference(K_EXTERN_REF_CODE)
        ));
    }
}
