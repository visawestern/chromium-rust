//! Отношение подтипирования wasm-типов (`IsSubtypeOf`, `IsHeapSubtypeOf`,
//! `HeapTypesUnrelated` в `wasm-subtyping.h/.cc`) эталона R0.
//!
//! Вход: ValueType (включая heap-типы) и модули, в которых они определены.
//! Выход: признак подтипа или несвязанности.
//! Зависимости: [`super::wasm_canonical_value_type`], [`super::wasm_module`],
//! [`super::wasm_module_primitives`], [`super::wasm_subtyping_helpers`],
//! [`super::wasm_value_type`].
//! Побочные эффекты: нет.
//! CanonicalValueType-перегрузка реализована здесь; TypeCanonicalizer::
//! IsHeapSubtype остаётся слою канонизации.
//! Безопасности: unsafe нет.

use super::wasm_canonical_value_type::CanonicalValueType;
use super::wasm_module::WasmModule;
use super::wasm_module_primitives::{CanonicalTypeIndex, ModuleTypeIndex};
use super::wasm_subtyping_helpers::{
    is_generic_subtype_of_indexed_types, subtype_lookup, upcast_to_standard_type,
};
use super::wasm_value_type::{ValueType, K_IS_NULLABLE_MASK, K_IS_REF_MASK};

/// Маска равенства HeapType эталона: без nullable и IsRef-бита.
const HEAP_MASK: u32 = !(K_IS_NULLABLE_MASK | K_IS_REF_MASK);

/// Общая часть проверки для value/heap типов (IsSubtypeOf_CommonImpl
/// эталона).
///
/// Вход: подтип и надтип (не числовые). Выход: Some(готовый ответ) или None,
/// если нужна проверка индексов. Зависимости:
/// [`is_generic_subtype_of_indexed_types`], [`subtype_lookup`],
/// [`upcast_to_standard_type`]. Побочных эффектов нет.
pub(crate) fn is_subtype_of_common_impl(subtype: ValueType, supertype: ValueType) -> Option<bool> {
    assert!(
        !subtype.is_numeric() && !supertype.is_numeric(),
        "IsSubtypeOf: не числовые типы"
    );
    if subtype.is_bottom() {
        return Some(true);
    }
    if subtype.is_shared() != supertype.is_shared() {
        return Some(false);
    }
    if supertype.has_index() {
        if subtype.has_index() {
            if supertype.is_exact() && !subtype.is_exact() {
                return Some(false);
            }
            return None;
        }
        if !is_generic_subtype_of_indexed_types(subtype) {
            return Some(false);
        }
    }
    Some(subtype_lookup(
        upcast_to_standard_type(subtype),
        upcast_to_standard_type(supertype),
    ))
}

/// Реализация для heap-типов (IsSubtypeOfImpl для HeapType).
///
/// Вход: подтип, надтип и их модули. Выход: является ли подтип подтипом.
/// Зависимости: [`is_subtype_of_common_impl`], [`WasmModule::canonical_type_id`],
/// [`WasmModule::supertype`]. Побочных эффектов нет.
fn is_subtype_of_impl_heap(
    subtype: ValueType,
    supertype: ValueType,
    sub_module: &WasmModule,
    super_module: &WasmModule,
) -> bool {
    assert!(
        (subtype.bits() & HEAP_MASK) != (supertype.bits() & HEAP_MASK)
            || !std::ptr::eq(sub_module, super_module),
        "IsSubtypeOfImpl: разные heap-типы или модули"
    );
    if let Some(result) = is_subtype_of_common_impl(subtype, supertype) {
        return result;
    }
    assert!(
        subtype.has_index() && supertype.has_index(),
        "IsSubtypeOfImpl: оба типа индексированы"
    );
    let mut sub_index = ModuleTypeIndex::from_index(subtype.payload());
    let super_index = ModuleTypeIndex::from_index(supertype.payload());
    let super_canon = super_module.canonical_type_id(super_index);
    if supertype.is_exact() {
        return sub_module.canonical_type_id(sub_index) == super_canon;
    }
    loop {
        if sub_module.canonical_type_id(sub_index) == super_canon {
            return true;
        }
        sub_index = sub_module.supertype(sub_index);
        if !sub_index.valid() {
            return false;
        }
    }
}

/// Реализация для value-типов (IsSubtypeOfImpl для ValueType).
///
/// Вход: подтип, надтип и их модули. Выход: является ли подтип подтипом.
/// Зависимости: [`is_subtype_of_impl_heap`]. Побочных эффектов нет.
fn is_subtype_of_impl_value(
    subtype: ValueType,
    supertype: ValueType,
    sub_module: &WasmModule,
    super_module: &WasmModule,
) -> bool {
    if supertype.is_top() {
        return true;
    }
    if subtype.is_numeric() {
        return subtype == supertype;
    }
    if supertype.is_numeric() {
        return subtype.is_bottom();
    }
    if subtype.is_nullable() && !supertype.is_nullable() {
        return false;
    }
    let same_heap = (subtype.bits() & HEAP_MASK) == (supertype.bits() & HEAP_MASK);
    if same_heap && std::ptr::eq(sub_module, super_module) {
        return true;
    }
    is_subtype_of_impl_heap(subtype, supertype, sub_module, super_module)
}

/// Является ли value-тип подтипом другого в одном модуле (IsSubtypeOf
/// эталона).
///
/// Вход: два ValueType и модуль. Выход: признак подтипа; равные типы дают
/// true сразу. Зависимости: [`is_subtype_of_impl_value`].
/// Побочных эффектов нет.
pub fn is_subtype_of(subtype: ValueType, supertype: ValueType, module: &WasmModule) -> bool {
    if subtype == supertype {
        return true;
    }
    is_subtype_of_impl_value(subtype, supertype, module, module)
}

/// Является ли value-тип подтипом другого с разными модулями (inline-обёртка
/// IsSubtypeOf эталона над IsSubtypeOfImpl).
///
/// Вход: два ValueType и модули подтипа и надтипа. Выход: признак подтипа;
/// равные типы в одном модуле дают true сразу (индексы разных модулей
/// несравнимы напрямую). Зависимости: [`is_subtype_of_impl_value`].
/// Побочных эффектов нет.
pub fn is_subtype_of_in_modules(
    subtype: ValueType,
    supertype: ValueType,
    sub_module: &WasmModule,
    super_module: &WasmModule,
) -> bool {
    if subtype == supertype && std::ptr::eq(sub_module, super_module) {
        return true;
    }
    is_subtype_of_impl_value(subtype, supertype, sub_module, super_module)
}

/// Шов к `TypeCanonicalizer::IsHeapSubtype` эталона: реализация живёт в
/// слое канонизации типов.
pub trait CanonicalHeapSubtypeLookup {
    /// Является ли канонический heap-тип подтипом другого.
    fn is_heap_subtype(&self, subtype: CanonicalTypeIndex, supertype: CanonicalTypeIndex) -> bool;
}

/// Является ли канонический value-тип подтипом другого (IsSubtypeOfImpl для
/// CanonicalValueType эталона).
///
/// Вход: два CanonicalValueType и шов канонизатора. Выход: признак подтипа;
/// равные типы дают true сразу. Зависимости: [`is_subtype_of_common_impl`],
/// [`CanonicalHeapSubtypeLookup`]. Побочных эффектов нет.
pub fn is_subtype_of_canonical(
    subtype: CanonicalValueType,
    supertype: CanonicalValueType,
    canonicalizer: &impl CanonicalHeapSubtypeLookup,
) -> bool {
    if subtype == supertype {
        return true;
    }
    let subtype_value = subtype.value_type();
    let supertype_value = supertype.value_type();
    if supertype_value.is_top() {
        return true;
    }
    if subtype_value.is_numeric() {
        return false;
    }
    if supertype_value.is_numeric() {
        return subtype_value.is_bottom();
    }
    if subtype_value.is_nullable() && !supertype_value.is_nullable() {
        return false;
    }
    if let Some(result) = is_subtype_of_common_impl(subtype_value, supertype_value) {
        return result;
    }
    assert!(
        subtype_value.has_index() && supertype_value.has_index(),
        "IsSubtypeOfImpl: оба канонических типа индексированы"
    );
    let sub_index = subtype.ref_index();
    let super_index = supertype.ref_index();
    if sub_index == super_index {
        return true;
    }
    if supertype_value.is_exact() {
        return false;
    }
    canonicalizer.is_heap_subtype(sub_index, super_index)
}

/// Является ли heap-тип подтипом другого в одном модуле (IsHeapSubtypeOf
/// эталона).
///
/// Вход: два heap-типа и модуль. Выход: признак подтипа; heap-равные типы
/// (без nullable и IsRef) дают true сразу. Зависимости:
/// [`is_subtype_of_impl_heap`].
/// Побочных эффектов нет.
pub fn is_heap_subtype_of(subtype: ValueType, supertype: ValueType, module: &WasmModule) -> bool {
    if (subtype.bits() & HEAP_MASK) == (supertype.bits() & HEAP_MASK) {
        return true;
    }
    is_subtype_of_impl_heap(subtype, supertype, module, module)
}

/// Несвязаны ли два heap-типа (HeapTypesUnrelated эталона).
///
/// Вход: два heap-типа и модуль. Выход: true, если ни один не подтип другого.
/// Зависимости: [`is_heap_subtype_of`]. Побочных эффектов нет.
pub fn heap_types_unrelated(heap1: ValueType, heap2: ValueType, module: &WasmModule) -> bool {
    !is_heap_subtype_of(heap1, heap2, module) && !is_heap_subtype_of(heap2, heap1, module)
}

#[cfg(test)]
mod tests {
    use super::super::wasm_canonical_value_type::CanonicalValueType;
    use super::super::wasm_feature_sets::all_enabled_features;
    use super::super::wasm_function_signature::FunctionSignature;
    use super::super::wasm_heap_type_reader::read_heap_type_of;
    use super::super::wasm_module::WasmModule;
    use super::super::wasm_module_primitives::{CanonicalTypeIndex, ModuleTypeIndex, K_NO_SUPER_TYPE};
    use super::super::wasm_subtyping::*;
    use super::super::wasm_type_definition::TypeDefinition;
    use super::super::wasm_value_type::{
        Exactness, GenericKind, Nullability, RefTypeKind, SharedFlag, ValueType,
    };
    use super::super::wasm_value_type_reader::ValueTypeReaderOptions;
    use super::super::wasm_value_type_validation::populate;

    /// Модуль с цепочкой типов 1 → 0 и разными каноническими id.
    fn module_with_chain() -> WasmModule {
        let mut module = WasmModule::new();
        module.add_type_for_testing(TypeDefinition::function(
            FunctionSignature::build(&[], &[]),
            K_NO_SUPER_TYPE,
            false,
            SharedFlag::Unshared,
        ));
        module.add_type_for_testing(TypeDefinition::function(
            FunctionSignature::build(&[], &[]),
            ModuleTypeIndex::from_index(0),
            false,
            SharedFlag::Unshared,
        ));
        module.isorecursive_canonical_type_ids[0] = CanonicalTypeIndex::from_index(10);
        module.isorecursive_canonical_type_ids[1] = CanonicalTypeIndex::from_index(11);
        module
    }

    /// Индексированный heap-тип по индексу, дополненный модулем.
    fn indexed(index: u32, module: &WasmModule) -> ValueType {
        let mut detected = super::super::wasm_feature_sets::WasmDetectedFeatures::default();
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

    /// Шов канонизатора с фиксированным ответом и счётчиком вызовов.
    struct FixedCanonicalLookup {
        result: bool,
        calls: std::cell::Cell<u32>,
    }

    impl CanonicalHeapSubtypeLookup for FixedCanonicalLookup {
        /// Считает вызов и возвращает фиксированный ответ.
        fn is_heap_subtype(
            &self,
            _subtype: CanonicalTypeIndex,
            _supertype: CanonicalTypeIndex,
        ) -> bool {
            self.calls.set(self.calls.get() + 1);
            self.result
        }
    }

    /// Шов, проверяющий порядок переданных канонических индексов.
    struct OrderedCanonicalLookup {
        result: bool,
        expected_sub: CanonicalTypeIndex,
        expected_sup: CanonicalTypeIndex,
    }

    impl CanonicalHeapSubtypeLookup for OrderedCanonicalLookup {
        /// Сверяет индексы и возвращает фиксированный ответ.
        fn is_heap_subtype(
            &self,
            subtype: CanonicalTypeIndex,
            supertype: CanonicalTypeIndex,
        ) -> bool {
            assert_eq!(subtype, self.expected_sub);
            assert_eq!(supertype, self.expected_sup);
            self.result
        }
    }

    /// Каноническая перегрузка: ранние ветки, равный индекс и шов.
    #[test]
    fn canonical_subtyping() {
        let reference = |index: u32, nullable: bool, exact: bool| {
            let type_of = if nullable {
                CanonicalValueType::ref_null(
                    CanonicalTypeIndex::from_index(index),
                    SharedFlag::Unshared,
                    RefTypeKind::Struct,
                )
            } else {
                CanonicalValueType::ref_(
                    CanonicalTypeIndex::from_index(index),
                    SharedFlag::Unshared,
                    RefTypeKind::Struct,
                )
            };
            if exact {
                type_of.as_exact(Exactness::Exact)
            } else {
                type_of
            }
        };
        let lookup = FixedCanonicalLookup {
            result: true,
            calls: std::cell::Cell::new(0),
        };
        let same = reference(0, true, false);
        assert!(is_subtype_of_canonical(same, same, &lookup));
        assert_eq!(lookup.calls.get(), 0);
        assert!(is_subtype_of_canonical(
            CanonicalValueType::primitive(super::super::wasm_value_type::NumericKind::K_I32),
            CanonicalValueType::from_raw_bit_field(GenericKind::K_TOP.raw()),
            &lookup
        ));
        assert!(!is_subtype_of_canonical(
            CanonicalValueType::primitive(super::super::wasm_value_type::NumericKind::K_I32),
            CanonicalValueType::primitive(super::super::wasm_value_type::NumericKind::K_I64),
            &lookup
        ));
        let bottom = CanonicalValueType::from_raw_bit_field(GenericKind::K_BOTTOM.raw());
        assert!(is_subtype_of_canonical(
            bottom,
            CanonicalValueType::primitive(super::super::wasm_value_type::NumericKind::K_I32),
            &lookup
        ));
        let shared = CanonicalValueType::ref_(
            CanonicalTypeIndex::from_index(0),
            SharedFlag::Shared,
            RefTypeKind::Struct,
        );
        assert!(!is_subtype_of_canonical(
            shared,
            reference(0, false, false),
            &lookup
        ));
        assert!(!is_subtype_of_canonical(
            reference(0, true, false),
            reference(0, false, false),
            &lookup
        ));
        assert!(is_subtype_of_canonical(
            reference(0, false, false),
            reference(0, true, false),
            &lookup
        ));
        assert_eq!(lookup.calls.get(), 0);

        let lookup = OrderedCanonicalLookup {
            result: true,
            expected_sub: CanonicalTypeIndex::from_index(1),
            expected_sup: CanonicalTypeIndex::from_index(0),
        };
        assert!(is_subtype_of_canonical(
            reference(1, false, false),
            reference(0, false, false),
            &lookup
        ));
        let lookup = OrderedCanonicalLookup {
            result: false,
            expected_sub: CanonicalTypeIndex::from_index(1),
            expected_sup: CanonicalTypeIndex::from_index(0),
        };
        assert!(!is_subtype_of_canonical(
            reference(1, false, false),
            reference(0, false, false),
            &lookup
        ));
        let both_exact_lookup = FixedCanonicalLookup {
            result: true,
            calls: std::cell::Cell::new(0),
        };
        assert!(!is_subtype_of_canonical(
            reference(1, false, true),
            reference(0, false, true),
            &both_exact_lookup
        ));
        assert_eq!(both_exact_lookup.calls.get(), 0);
        let lookup = FixedCanonicalLookup {
            result: true,
            calls: std::cell::Cell::new(0),
        };
        assert!(!is_subtype_of_canonical(
            reference(1, false, false),
            reference(0, false, true),
            &lookup
        ));
        assert_eq!(lookup.calls.get(), 0);
    }

    /// Цепочка надтипов и exact-правило для heap-типов.
    #[test]
    fn heap_subtyping_chain() {
        let module = module_with_chain();
        assert!(is_heap_subtype_of(indexed(1, &module), indexed(0, &module), &module));
        assert!(is_heap_subtype_of(
            indexed(0, &module).as_non_null(),
            indexed(0, &module),
            &module
        ));
        let exact_super = indexed(0, &module).as_exact(Exactness::Exact);
        assert!(!is_heap_subtype_of(indexed(1, &module), exact_super, &module));
        assert!(!heap_types_unrelated(
            indexed(0, &module),
            indexed(1, &module),
            &module
        ));
    }

    /// Shared-несовпадение, top и числовой надтип.
    #[test]
    fn shared_top_and_numeric() {
        let module = WasmModule::new();
        let unshared = super::super::wasm_heap_type::heap_type_from_code_of(
            super::super::wasm_constants::K_FUNC_REF_CODE,
            SharedFlag::Unshared,
        );
        let shared = super::super::wasm_heap_type::heap_type_from_code_of(
            super::super::wasm_constants::K_FUNC_REF_CODE,
            SharedFlag::Shared,
        );
        assert!(!is_heap_subtype_of(shared, unshared, &module));
        let top = ValueType::generic(
            GenericKind::K_TOP,
            Nullability::Nullable,
            SharedFlag::Unshared,
        );
        assert!(is_subtype_of(
            ValueType::primitive(super::super::wasm_value_type::NumericKind::K_I32),
            top,
            &module
        ));
    }

    /// Цепочка без найденного надтипа и exact при равных канонических id.
    #[test]
    fn chain_miss_and_exact_equal() {
        let mut module = module_with_chain();
        module.add_type_for_testing(TypeDefinition::function(
            FunctionSignature::build(&[], &[]),
            K_NO_SUPER_TYPE,
            false,
            SharedFlag::Unshared,
        ));
        module.isorecursive_canonical_type_ids[2] = CanonicalTypeIndex::from_index(99);
        assert!(!is_heap_subtype_of(
            indexed(2, &module),
            indexed(0, &module),
            &module
        ));
        module.add_type_for_testing(TypeDefinition::function(
            FunctionSignature::build(&[], &[]),
            K_NO_SUPER_TYPE,
            false,
            SharedFlag::Unshared,
        ));
        module.isorecursive_canonical_type_ids[3] = CanonicalTypeIndex::from_index(10);
        let exact_super = indexed(0, &module).as_exact(Exactness::Exact);
        let exact_sub = indexed(3, &module).as_exact(Exactness::Exact);
        assert!(is_heap_subtype_of(exact_sub, exact_super, &module));
    }

    /// Двухмодульная перегрузка сравнивает канонические id разных модулей.
    #[test]
    fn cross_module_subtyping() {
        let mut sub_module = WasmModule::new();
        sub_module.add_type_for_testing(TypeDefinition::function(
            FunctionSignature::build(&[], &[]),
            K_NO_SUPER_TYPE,
            false,
            SharedFlag::Unshared,
        ));
        sub_module.isorecursive_canonical_type_ids[0] = CanonicalTypeIndex::from_index(42);
        let mut super_module = WasmModule::new();
        super_module.add_type_for_testing(TypeDefinition::function(
            FunctionSignature::build(&[], &[]),
            K_NO_SUPER_TYPE,
            false,
            SharedFlag::Unshared,
        ));
        super_module.isorecursive_canonical_type_ids[0] = CanonicalTypeIndex::from_index(43);
        assert!(!is_subtype_of_in_modules(
            indexed(0, &sub_module),
            indexed(0, &super_module),
            &sub_module,
            &super_module
        ));
        super_module.isorecursive_canonical_type_ids[0] = CanonicalTypeIndex::from_index(42);
        assert!(is_subtype_of_in_modules(
            indexed(0, &sub_module),
            indexed(0, &super_module),
            &sub_module,
            &super_module
        ));
    }

    /// Generic none-тип может быть подтипом индексированного struct-типа.
    #[test]
    fn generic_subtype_of_indexed() {
        let mut module = WasmModule::new();
        module.add_type_for_testing(TypeDefinition::struct_type(ModuleTypeIndex::from_index(0)));
        let none = ValueType::generic(
            GenericKind::K_NONE,
            Nullability::Nullable,
            SharedFlag::Unshared,
        );
        assert!(is_heap_subtype_of(none, indexed(0, &module), &module));
    }

    /// Числовые типы, nullable-правило и bottom.
    #[test]
    fn value_subtyping() {
        let module = WasmModule::new();
        assert!(is_subtype_of(
            ValueType::primitive(super::super::wasm_value_type::NumericKind::K_I32),
            ValueType::primitive(super::super::wasm_value_type::NumericKind::K_I32),
            &module
        ));
        assert!(!is_subtype_of(
            ValueType::primitive(super::super::wasm_value_type::NumericKind::K_I32),
            ValueType::primitive(super::super::wasm_value_type::NumericKind::K_I64),
            &module
        ));
        let nullable_func = CanonicalValueType::ref_null(
            CanonicalTypeIndex::from_index(0),
            SharedFlag::Unshared,
            RefTypeKind::Function,
        )
        .value_type();
        let non_null_func = CanonicalValueType::ref_(
            CanonicalTypeIndex::from_index(0),
            SharedFlag::Unshared,
            RefTypeKind::Function,
        )
        .value_type();
        assert!(!is_subtype_of(nullable_func, non_null_func, &module));
        assert!(is_subtype_of(non_null_func, nullable_func, &module));
        let bottom = ValueType::generic(
            GenericKind::K_BOTTOM,
            Nullability::Nullable,
            SharedFlag::Unshared,
        );
        assert!(is_subtype_of(
            bottom,
            ValueType::primitive(super::super::wasm_value_type::NumericKind::K_I32),
            &module
        ));
    }
}
