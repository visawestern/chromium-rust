//! Эквивалентность wasm-типов (`EquivalentTypes` в `wasm-subtyping.cc`)
//! эталона R0.
//!
//! Вход: два ValueType и модуль (или два модуля).
//! Выход: эквивалентны ли типы по каноническим индексам.
//! Зависимости: [`super::wasm_module`], [`super::wasm_module_primitives`],
//! [`super::wasm_subtyping_helpers`], [`super::wasm_value_type`].
//! Побочные эффекты: нет.
//! DCHECK наличия типов в модуле сохранены как assert.
//! Безопасности: unsafe нет.

use super::wasm_module::WasmModule;
use super::wasm_module_primitives::ModuleTypeIndex;
use super::wasm_subtyping_helpers::equivalent_indices;
use super::wasm_value_type::ValueType;

/// Эквивалентны ли типы в одном модуле (EquivalentTypes эталона).
///
/// Вход: два ValueType и модуль. Выход: true для равных типов; для пары
/// индексированных дополнительно сверяются nullability, exact и канонические
/// индексы. Зависимости: [`equivalent_indices`],
/// [`WasmModule::has_type`]. Побочных эффектов нет; паникует при отсутствии
/// индекса в модуле (DCHECK эталона).
pub fn equivalent_types(type1: ValueType, type2: ValueType, module: &WasmModule) -> bool {
    if type1 == type2 {
        return true;
    }
    if !type1.has_index() || !type2.has_index() {
        return type1 == type2;
    }
    if type1.nullability() != type2.nullability() {
        return false;
    }
    if type1.is_exact() != type2.is_exact() {
        return false;
    }
    let index1 = ModuleTypeIndex::from_index(type1.payload());
    let index2 = ModuleTypeIndex::from_index(type2.payload());
    assert!(
        module.has_type(index1) && module.has_type(index2),
        "EquivalentTypes: индексы типов в модуле"
    );
    equivalent_indices(module, index1, index2)
}

/// Эквивалентны ли типы в разных модулях (вторая перегрузка EquivalentTypes
/// эталона).
///
/// Вход: два ValueType и два модуля. Выход: true при равных типах и одном
/// модуле; для индексированных сверяются канонические индексы разных модулей.
/// Зависимости: [`WasmModule::canonical_type_id`],
/// [`WasmModule::has_type`]. Побочных эффектов нет; паникует при отсутствии
/// индекса в модуле (DCHECK эталона).
pub fn equivalent_types_in_modules(
    type1: ValueType,
    type2: ValueType,
    module1: &WasmModule,
    module2: &WasmModule,
) -> bool {
    if type1 == type2 && std::ptr::eq(module1, module2) {
        return true;
    }
    if !type1.has_index() || !type2.has_index() {
        return type1 == type2;
    }
    if type1.nullability() != type2.nullability() {
        return false;
    }
    if type1.is_exact() != type2.is_exact() {
        return false;
    }
    let index1 = ModuleTypeIndex::from_index(type1.payload());
    let index2 = ModuleTypeIndex::from_index(type2.payload());
    assert!(
        module1.has_type(index1) && module2.has_type(index2),
        "EquivalentTypes: индексы типов в своих модулях"
    );
    module1.canonical_type_id(index1) == module2.canonical_type_id(index2)
}

#[cfg(test)]
mod tests {
    use super::super::wasm_canonical_value_type::CanonicalValueType;
    use super::super::wasm_equivalent_types::*;
    use super::super::wasm_module::WasmModule;
    use super::super::wasm_module_primitives::CanonicalTypeIndex;
    use super::super::wasm_type_definition::TypeDefinition;
    use super::super::wasm_value_type::{Exactness, NumericKind, RefTypeKind, SharedFlag, ValueType};

    /// Модуль из трёх типов с каноническими индексами 5, 5 и 6.
    fn module() -> WasmModule {
        let mut module = WasmModule::new();
        for _ in 0..3 {
            module.add_type_for_testing(TypeDefinition::invalid());
        }
        module.isorecursive_canonical_type_ids[0] = CanonicalTypeIndex::from_index(5);
        module.isorecursive_canonical_type_ids[1] = CanonicalTypeIndex::from_index(5);
        module.isorecursive_canonical_type_ids[2] = CanonicalTypeIndex::from_index(6);
        module
    }

    /// Ссылка с индексом, nullable и exact.
    fn reference(index: u32, nullable: bool, exact: bool) -> ValueType {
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
            type_of.as_exact(Exactness::Exact).value_type()
        } else {
            type_of.value_type()
        }
    }

    /// Равные и неиндексированные типы.
    #[test]
    fn trivial_cases() {
        let module = module();
        let i32_type = ValueType::primitive(NumericKind::K_I32);
        assert!(equivalent_types(i32_type, i32_type, &module));
        assert!(!equivalent_types(
            i32_type,
            ValueType::primitive(NumericKind::K_I64),
            &module
        ));
        assert!(equivalent_types(reference(0, true, false), reference(0, true, false), &module));
    }

    /// Nullability, exact и канонические индексы.
    #[test]
    fn indexed_cases() {
        let module = module();
        assert!(!equivalent_types(
            reference(0, true, false),
            reference(0, false, false),
            &module
        ));
        assert!(!equivalent_types(
            reference(0, false, false),
            reference(0, false, true),
            &module
        ));
        assert!(equivalent_types(
            reference(0, false, false),
            reference(1, false, false),
            &module
        ));
        assert!(!equivalent_types(
            reference(0, false, false),
            reference(2, false, false),
            &module
        ));
        assert!(!equivalent_types(
            reference(0, false, false),
            ValueType::primitive(NumericKind::K_I32),
            &module
        ));
        assert!(!equivalent_types(
            ValueType::primitive(NumericKind::K_I32),
            reference(0, false, false),
            &module
        ));
    }

    /// Два модуля: сравнение по каноническим индексам, а не по битам.
    #[test]
    fn cross_module_cases() {
        let module1 = module();
        let mut module2 = module();
        assert!(equivalent_types_in_modules(
            reference(0, false, false),
            reference(0, false, false),
            &module1,
            &module2
        ));
        module2.isorecursive_canonical_type_ids[0] = CanonicalTypeIndex::from_index(7);
        assert!(!equivalent_types_in_modules(
            reference(0, false, false),
            reference(0, false, false),
            &module1,
            &module2
        ));
        assert!(equivalent_types_in_modules(
            reference(0, false, false),
            reference(1, false, false),
            &module1,
            &module2
        ));
        assert!(equivalent_types_in_modules(
            reference(0, false, false),
            reference(0, false, false),
            &module1,
            &module1
        ));
        assert!(equivalent_types_in_modules(
            ValueType::primitive(NumericKind::K_I32),
            ValueType::primitive(NumericKind::K_I32),
            &module1,
            &module2
        ));
        assert!(!equivalent_types_in_modules(
            ValueType::primitive(NumericKind::K_I32),
            ValueType::primitive(NumericKind::K_I64),
            &module1,
            &module2
        ));
    }
}
