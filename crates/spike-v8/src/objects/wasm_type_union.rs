//! Операции над wasm-типами (`Union`, `Intersection` и `TypeInModule` в
//! `wasm-subtyping.cc`) эталона R0.
//!
//! Вход: два ValueType и модуль.
//! Выход: тип-объединение или пересечение вместе с модулем.
//! Зависимости: [`super::wasm_heap_common_ancestor`],
//! [`super::wasm_module`], [`super::wasm_null_sentinel`],
//! [`super::wasm_subtyping`], [`super::wasm_subtyping_helpers`],
//! [`super::wasm_value_type`], [`super::wasm_value_type_encoding`],
//! [`super::wasm_value_type_reader`].
//! Побочные эффекты: нет.
//! DCHECK эталона сохранены как assert.
//! Безопасности: unsafe нет.

use super::wasm_heap_common_ancestor::{common_ancestor, common_ancestor_with_abstract};
use super::wasm_module::WasmModule;
use super::wasm_null_sentinel::to_null_sentinel;
use super::wasm_subtyping::is_heap_subtype_of;
use super::wasm_subtyping_helpers::union_exactness;
use super::wasm_value_type_encoding::is_none_type_of;
use super::wasm_value_type::{
    GenericKind, Nullability, SharedFlag, ValueType, K_IS_NULLABLE_MASK, K_IS_REF_MASK,
};
use super::wasm_value_type_reader::bottom_type;

/// Тип вместе с модулем, в котором он определён (TypeInModule эталона).
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct TypeInModule<'a> {
    /// Тип значения.
    pub type_of: ValueType,
    /// Модуль типа.
    pub module: &'a WasmModule,
}

/// Top-значение (kWasmTop эталона).
fn top_type() -> ValueType {
    ValueType::generic(
        GenericKind::K_TOP,
        Nullability::Nullable,
        SharedFlag::Unshared,
    )
}

/// Маска равенства HeapType эталона: без nullable и IsRef-бита.
const HEAP_MASK: u32 = !(K_IS_NULLABLE_MASK | K_IS_REF_MASK);

/// Объединение двух типов (Union эталона).
///
/// Вход: два ValueType и модуль. Выход: наименьший общий тип (top для
/// несвязанных). Зависимости: [`union_exactness`], [`common_ancestor`],
/// [`common_ancestor_with_abstract`], [`bottom_type`].
/// Побочных эффектов нет; паникует при нарушении DCHECK эталона.
pub fn union<'a>(
    type1: ValueType,
    type2: ValueType,
    module: &'a WasmModule,
) -> TypeInModule<'a> {
    if type1 == top_type() || type2 == top_type() {
        return TypeInModule {
            type_of: top_type(),
            module,
        };
    }
    if type1 == bottom_type() {
        return TypeInModule {
            type_of: type2,
            module,
        };
    }
    if type2 == bottom_type() {
        return TypeInModule {
            type_of: type1,
            module,
        };
    }
    if !type1.is_ref() || !type2.is_ref() {
        return TypeInModule {
            type_of: if type1 == type2 { type1 } else { top_type() },
            module,
        };
    }
    let nullability = if type1.is_nullable() || type2.is_nullable() {
        Nullability::Nullable
    } else {
        Nullability::NonNullable
    };
    let exactness = union_exactness(module, type1, type2);
    if (type1.bits() & HEAP_MASK) == (type2.bits() & HEAP_MASK) {
        return TypeInModule {
            type_of: type1
                .as_nullable(nullability)
                .as_exact_if_indexed(exactness),
            module,
        };
    }
    let result_type = if type1.is_abstract_ref() {
        common_ancestor_with_abstract(type1, type2)
    } else if type2.is_abstract_ref() {
        common_ancestor_with_abstract(type2, type1)
    } else {
        common_ancestor(type1, type2, module)
    };
    assert!(
        !result_type.is_bottom(),
        "Union: результат не bottom (вход не bottom)"
    );
    if result_type.is_top() {
        return TypeInModule {
            type_of: top_type(),
            module,
        };
    }
    TypeInModule {
        type_of: result_type
            .as_nullable(nullability)
            .as_exact(exactness),
        module,
    }
}

/// Пересечение двух типов (Intersection эталона).
///
/// Вход: два ValueType и модуль. Выход: наибольший общий подтип (bottom для
/// несовместимых). Зависимости: [`top_type`], [`is_heap_subtype_of`],
/// [`to_null_sentinel`], [`is_none_type_of`], [`bottom_type`].
/// Побочных эффектов нет; паникует при нарушении DCHECK эталона в
/// to_null_sentinel/is_heap_subtype_of.
pub fn intersection<'a>(
    type1: ValueType,
    type2: ValueType,
    module: &'a WasmModule,
) -> TypeInModule<'a> {
    if type1 == top_type() {
        return TypeInModule {
            type_of: type2,
            module,
        };
    }
    if type2 == top_type() {
        return TypeInModule {
            type_of: type1,
            module,
        };
    }
    if !type1.is_ref() || !type2.is_ref() {
        return TypeInModule {
            type_of: if type1 == type2 { type1 } else { bottom_type() },
            module,
        };
    }
    let nullability = if type1.is_nullable() && type2.is_nullable() {
        Nullability::Nullable
    } else {
        Nullability::NonNullable
    };
    if nullability == Nullability::NonNullable
        && (is_none_type_of(type1) || is_none_type_of(type2))
    {
        return TypeInModule {
            type_of: bottom_type(),
            module,
        };
    }
    if is_heap_subtype_of(type1, type2, module) {
        return TypeInModule {
            type_of: type1.as_nullable(nullability),
            module,
        };
    }
    if is_heap_subtype_of(type2, type1, module) {
        return TypeInModule {
            type_of: type2.as_nullable(nullability),
            module,
        };
    }
    if nullability == Nullability::NonNullable {
        return TypeInModule {
            type_of: bottom_type(),
            module,
        };
    }
    let null_type1 = to_null_sentinel(type1, module);
    if null_type1 == to_null_sentinel(type2, module) {
        return TypeInModule {
            type_of: null_type1,
            module,
        };
    }
    TypeInModule {
        type_of: bottom_type(),
        module,
    }
}

#[cfg(test)]
mod tests {
    use super::super::wasm_canonical_value_type::CanonicalValueType;
    use super::super::wasm_constants::K_FUNC_REF_CODE;
    use super::super::wasm_feature_sets::{all_enabled_features, WasmDetectedFeatures};
    use super::super::wasm_heap_type::heap_type_from_code_of;
    use super::super::wasm_heap_type_reader::read_heap_type_of;
    use super::super::wasm_module::WasmModule;
    use super::super::wasm_module_primitives::CanonicalTypeIndex;
    use super::super::wasm_type_definition::TypeDefinition;
    use super::super::wasm_type_union::*;
    use super::super::wasm_value_type::{
        Exactness, GenericKind, Nullability, NumericKind, RefTypeKind, SharedFlag, ValueType,
    };
    use super::super::wasm_value_type_reader::ValueTypeReaderOptions;
    use super::super::wasm_value_type_validation::populate;

    /// i32-тип.
    fn i32_type() -> ValueType {
        ValueType::primitive(NumericKind::K_I32)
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

    /// Числовые типы и bottom/top.
    #[test]
    fn numeric_union() {
        let module = WasmModule::new();
        assert_eq!(union(i32_type(), i32_type(), &module).type_of, i32_type());
        assert!(union(
            i32_type(),
            ValueType::primitive(NumericKind::K_I64),
            &module
        )
        .type_of
        .is_top());
        let bottom = ValueType::from_bits(GenericKind::K_BOTTOM.raw());
        assert_eq!(union(bottom, i32_type(), &module).type_of, i32_type());
        assert_eq!(union(i32_type(), bottom, &module).type_of, i32_type());
        let top = super::top_type();
        assert!(union(top, i32_type(), &module).type_of.is_top());
    }

    /// Ссылки: одинаковая heap-часть, разные семейства и exact+none.
    #[test]
    fn reference_union() {
        let mut module = WasmModule::new();
        module.add_type_for_testing(TypeDefinition::struct_type(
            super::super::wasm_module_primitives::ModuleTypeIndex::from_index(0),
        ));
        let func = heap_type_from_code_of(K_FUNC_REF_CODE, SharedFlag::Unshared);
        let nullable_func = func;
        let non_null_func = func.as_non_null();
        let merged = union(nullable_func, non_null_func, &module).type_of;
        assert!(merged.is_nullable());
        assert_eq!(merged.generic_kind(), GenericKind::K_FUNC);

        let extern_ref = heap_type_from_code_of(
            super::super::wasm_constants::K_EXTERN_REF_CODE,
            SharedFlag::Unshared,
        );
        assert!(union(func, extern_ref, &module).type_of.is_top());
        let shared_func = ValueType::from_bits(
            func.bits() | super::super::wasm_value_type::K_IS_SHARED_MASK,
        );
        assert!(union(func, shared_func, &module).type_of.is_top());

        let mut chain = WasmModule::new();
        for _ in 0..2 {
            chain.add_type_for_testing(TypeDefinition::function(
                super::super::wasm_function_signature::FunctionSignature::build(&[], &[]),
                super::super::wasm_module_primitives::K_NO_SUPER_TYPE,
                false,
                SharedFlag::Unshared,
            ));
        }
        assert!(!union(indexed(0, &chain), indexed(1, &chain), &chain)
            .type_of
            .is_bottom());
        let none = ValueType::generic(
            GenericKind::K_NONE,
            Nullability::Nullable,
            SharedFlag::Unshared,
        );
        let struct_indexed = indexed(0, &module);
        let exact_struct = CanonicalValueType::ref_null(
            CanonicalTypeIndex::from_index(0),
            SharedFlag::Unshared,
            RefTypeKind::Struct,
        )
        .as_exact(Exactness::Exact)
        .value_type();
        let result = union(none, exact_struct, &module).type_of;
        assert!(result.has_index());
        assert_eq!(result.exactness(), Exactness::Exact);
        assert_eq!(
            union(none, struct_indexed, &module).type_of.payload(),
            struct_indexed.payload()
        );
    }

    /// Пересечение: числа, top, подтип, non-null none и общий null.
    #[test]
    fn intersection_cases() {
        let module = WasmModule::new();
        assert_eq!(
            intersection(i32_type(), i32_type(), &module).type_of,
            i32_type()
        );
        assert!(intersection(
            i32_type(),
            ValueType::primitive(NumericKind::K_I64),
            &module
        )
        .type_of
        .is_bottom());

        let func = heap_type_from_code_of(K_FUNC_REF_CODE, SharedFlag::Unshared);
        let top = super::top_type();
        assert_eq!(intersection(top, func, &module).type_of, func);
        assert_eq!(intersection(func, top, &module).type_of, func);

        let nofunc = heap_type_from_code_of(
            super::super::wasm_constants::K_NO_FUNC_CODE,
            SharedFlag::Unshared,
        );
        assert_eq!(
            intersection(nofunc, func, &module).type_of.generic_kind(),
            GenericKind::K_NO_FUNC
        );

        let none = ValueType::generic(
            GenericKind::K_NONE,
            Nullability::Nullable,
            SharedFlag::Unshared,
        );
        let mut structs = WasmModule::new();
        structs.add_type_for_testing(TypeDefinition::struct_type(
            super::super::wasm_module_primitives::ModuleTypeIndex::from_index(0),
        ));
        structs.add_type_for_testing(TypeDefinition::array_type(
            super::super::wasm_module_primitives::ModuleTypeIndex::from_index(0),
        ));
        structs.isorecursive_canonical_type_ids[0] = CanonicalTypeIndex::from_index(10);
        structs.isorecursive_canonical_type_ids[1] = CanonicalTypeIndex::from_index(11);
        assert!(intersection(indexed(0, &structs), none.as_non_null(), &structs)
            .type_of
            .is_bottom());
        let common_null = intersection(
            indexed(0, &structs).as_nullable(Nullability::Nullable),
            indexed(1, &structs).as_nullable(Nullability::Nullable),
            &structs,
        );
        assert_eq!(common_null.type_of.generic_kind(), GenericKind::K_NONE);
        let extern_ref = heap_type_from_code_of(
            super::super::wasm_constants::K_EXTERN_REF_CODE,
            SharedFlag::Unshared,
        );
        assert!(intersection(func, extern_ref, &module)
            .type_of
            .is_bottom());
    }
}
