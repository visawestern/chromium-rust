//! Общий предок heap-типов (`CommonAncestor`, `CommonAncestorWithAbstract` в
//! `wasm-subtyping.cc`) эталона R0.
//!
//! Вход: два heap-типа (ValueType) и модуль.
//! Выход: наименьший общий предок как heap-тип.
//! Зависимости: [`super::wasm_common_ancestor`],
//! [`super::wasm_heap_type_reader`], [`super::wasm_module`],
//! [`super::wasm_module_primitives`],
//! [`super::wasm_module_functions`], [`super::wasm_subtyping`],
//! [`super::wasm_subtyping_helpers`], [`super::wasm_value_type`].
//! Побочные эффекты: нет.
//! DCHECK эталона сохранены как assert.
//! Безопасности: unsafe нет.

use super::wasm_common_ancestor::common_ancestor_lookup;
use super::wasm_heap_type_reader::indexed_heap_type;
use super::wasm_module::WasmModule;
use super::wasm_module_functions::get_subtyping_depth;
use super::wasm_module_primitives::{ModuleTypeIndex, K_NO_SUPER_TYPE};
use super::wasm_subtyping::is_subtype_of_common_impl;
use super::wasm_subtyping_helpers::{
    equivalent_indices, to_generic_kind, upcast_to_standard_type,
};
use super::wasm_value_type::{Exactness, GenericKind, Nullability, SharedFlag, ValueType};

/// Top-значение (HeapType{kWasmTop} эталона).
fn top_value() -> ValueType {
    ValueType::generic(
        GenericKind::K_TOP,
        Nullability::Nullable,
        SharedFlag::Unshared,
    )
}

/// Наименьший общий предок двух индексированных heap-типов (CommonAncestor
/// эталона).
///
/// Вход: два индексированных ValueType и модуль. Выход: общий индексированный
/// предок либо generic-предок. Зависимости: [`get_subtyping_depth`],
/// [`WasmModule::supertype`], [`equivalent_indices`],
/// [`common_ancestor_lookup`], [`indexed_heap_type`].
/// Побочных эффектов нет; паникует при нарушении DCHECK эталона.
pub fn common_ancestor(type1: ValueType, type2: ValueType, module: &WasmModule) -> ValueType {
    assert!(
        type1.has_index() && type2.has_index(),
        "CommonAncestor: оба типа индексированы"
    );
    let both_shared = type1.is_shared();
    if both_shared != type2.is_shared() {
        return top_value();
    }
    let mut type_index1 = ModuleTypeIndex::from_index(type1.payload());
    let mut type_index2 = ModuleTypeIndex::from_index(type2.payload());
    {
        let mut depth1 = get_subtyping_depth(module, type_index1);
        let mut depth2 = get_subtyping_depth(module, type_index2);
        while depth1 > depth2 {
            type_index1 = module.supertype(type_index1);
            depth1 -= 1;
        }
        while depth2 > depth1 {
            type_index2 = module.supertype(type_index2);
            depth2 -= 1;
        }
    }
    assert_ne!(type_index1, K_NO_SUPER_TYPE, "CommonAncestor: первый надтип");
    assert_ne!(type_index2, K_NO_SUPER_TYPE, "CommonAncestor: второй надтип");
    while type_index1 != K_NO_SUPER_TYPE
        && !equivalent_indices(module, type_index1, type_index2)
    {
        type_index1 = module.supertype(type_index1);
        type_index2 = module.supertype(type_index2);
    }
    assert_eq!(
        type_index1 == K_NO_SUPER_TYPE,
        type_index2 == K_NO_SUPER_TYPE,
        "CommonAncestor: обе цепочки кончились одновременно"
    );
    let kind1 = type1.ref_type_kind();
    if type_index1 != K_NO_SUPER_TYPE {
        assert_eq!(
            kind1,
            type2.ref_type_kind(),
            "CommonAncestor: виды ссылок совпадают"
        );
        return indexed_heap_type(
            type_index1.index(),
            both_shared,
            kind1,
            Exactness::Inexact,
        );
    }
    let generic_ancestor = common_ancestor_lookup(
        upcast_to_standard_type(type1),
        upcast_to_standard_type(type2),
    );
    ValueType::generic(
        to_generic_kind(generic_ancestor),
        Nullability::Nullable,
        both_shared,
    )
}

/// Общий предок абстрактного и произвольного heap-типа
/// (CommonAncestorWithAbstract эталона).
///
/// Вход: абстрактная ссылка и второй heap-тип. Выход: второй тип, если первый
/// является его none-подтипом, иначе generic предок. Зависимости:
/// [`is_subtype_of_common_impl`], [`common_ancestor_lookup`].
/// Побочных эффектов нет; паникует при нарушении DCHECK эталона.
pub fn common_ancestor_with_abstract(heap1: ValueType, heap2: ValueType) -> ValueType {
    assert!(heap1.is_abstract_ref(), "CommonAncestorWithAbstract: heap1 абстрактный");
    let is_shared = heap1.is_shared();
    if is_shared != heap2.is_shared() {
        return top_value();
    }
    let is_sub = is_subtype_of_common_impl(heap1, heap2);
    assert!(
        is_sub.is_some(),
        "CommonAncestorWithAbstract: результат общей проверки"
    );
    if is_sub.unwrap() {
        return heap2;
    }
    let generic_ancestor = common_ancestor_lookup(
        upcast_to_standard_type(heap1),
        upcast_to_standard_type(heap2),
    );
    ValueType::generic(
        to_generic_kind(generic_ancestor),
        Nullability::Nullable,
        is_shared,
    )
}

#[cfg(test)]
mod tests {
    use super::super::wasm_feature_sets::{all_enabled_features, WasmDetectedFeatures};
    use super::super::wasm_function_signature::FunctionSignature;
    use super::super::wasm_heap_common_ancestor::*;
    use super::super::wasm_heap_type_reader::read_heap_type_of;
    use super::super::wasm_module::WasmModule;
    use super::super::wasm_module_primitives::{
        CanonicalTypeIndex, ModuleTypeIndex, K_NO_SUPER_TYPE,
    };
    use super::super::wasm_type_definition::TypeDefinition;
    use super::super::wasm_value_type::{
        GenericKind, Nullability, RefTypeKind, SharedFlag, ValueType, K_IS_SHARED_MASK,
    };
    use super::super::wasm_value_type_reader::ValueTypeReaderOptions;
    use super::super::wasm_value_type_validation::populate;

    /// Модуль с цепочкой типов 2 → 1 → 0 и разными каноническими id.
    fn module_with_chain() -> WasmModule {
        let mut module = WasmModule::new();
        for supertype in [K_NO_SUPER_TYPE, ModuleTypeIndex::from_index(0), ModuleTypeIndex::from_index(1)] {
            module.add_type_for_testing(TypeDefinition::function(
                FunctionSignature::build(&[], &[]),
                supertype,
                false,
                SharedFlag::Unshared,
            ));
        }
        for (index, canonical) in [10, 11, 12].into_iter().enumerate() {
            module.isorecursive_canonical_type_ids[index] = CanonicalTypeIndex::from_index(canonical);
        }
        module
    }

    /// Индексированный heap-тип по индексу, дополненный модулем.
    fn indexed(index: u32, module: &WasmModule) -> ValueType {
        let mut detected = WasmDetectedFeatures::default();
        let (mut type_of, _) = read_heap_type_of(
            &[index as u8],
            0,
            all_enabled_features(),
            &mut detected,
            ValueTypeReaderOptions::default(),
        )
        .unwrap();
        populate(&mut type_of, module);
        type_of
    }

    /// Общий предок в цепочке и по глубине.
    #[test]
    fn common_ancestor_chain() {
        let module = module_with_chain();
        let ancestor = common_ancestor(indexed(2, &module), indexed(1, &module), &module);
        assert_eq!(ancestor.payload(), 1);
        assert_eq!(ancestor.ref_type_kind(), RefTypeKind::Function);
        let same = common_ancestor(indexed(2, &module), indexed(2, &module), &module);
        assert_eq!(same.payload(), 2);
    }

    /// Разный shared даёт top.
    #[test]
    fn common_ancestor_shared_mismatch() {
        let module = module_with_chain();
        let unshared = indexed(0, &module);
        let shared = ValueType::from_bits(unshared.bits() | K_IS_SHARED_MASK);
        assert_eq!(
            common_ancestor(shared, unshared, &module).generic_kind(),
            GenericKind::K_TOP
        );
    }

    /// Без общего индексированного предка возвращается generic-предок.
    #[test]
    fn common_ancestor_generic() {
        let mut module = WasmModule::new();
        for _ in 0..2 {
            module.add_type_for_testing(TypeDefinition::function(
                FunctionSignature::build(&[], &[]),
                K_NO_SUPER_TYPE,
                false,
                SharedFlag::Unshared,
            ));
        }
        module.isorecursive_canonical_type_ids[0] = CanonicalTypeIndex::from_index(10);
        module.isorecursive_canonical_type_ids[1] = CanonicalTypeIndex::from_index(20);
        let ancestor = common_ancestor(indexed(0, &module), indexed(1, &module), &module);
        assert_eq!(ancestor.generic_kind(), GenericKind::K_FUNC);
    }

    /// Абстрактный none-тип и индексированный struct: второй тип является
    /// общим предком.
    #[test]
    fn common_ancestor_with_abstract_none() {
        let mut module = WasmModule::new();
        module.add_type_for_testing(TypeDefinition::struct_type(ModuleTypeIndex::from_index(0)));
        let none = ValueType::generic(
            GenericKind::K_NONE,
            Nullability::Nullable,
            SharedFlag::Unshared,
        );
        let ancestor = common_ancestor_with_abstract(none, indexed(0, &module));
        assert_eq!(ancestor.payload(), 0);
    }

    /// Разный shared и generic-ветка для двух абстрактных типов.
    #[test]
    fn common_ancestor_with_abstract_generic() {
        let func = super::super::wasm_heap_type::heap_type_from_code_of(
            super::super::wasm_constants::K_FUNC_REF_CODE,
            SharedFlag::Unshared,
        );
        let extern_shared = super::super::wasm_heap_type::heap_type_from_code_of(
            super::super::wasm_constants::K_EXTERN_REF_CODE,
            SharedFlag::Shared,
        );
        assert!(common_ancestor_with_abstract(func, extern_shared).is_top());
        let extern_unshared = super::super::wasm_heap_type::heap_type_from_code_of(
            super::super::wasm_constants::K_EXTERN_REF_CODE,
            SharedFlag::Unshared,
        );
        assert!(common_ancestor_with_abstract(func, extern_unshared).is_top());
    }
}
