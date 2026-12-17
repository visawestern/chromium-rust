//! Вспомогательные чистые функции `wasm-subtyping.cc` эталона R0:
//! эквивалентность индексов, приведение типа к StandardType и проверка
//! generic-подтипа индексированных типов.
//!
//! Вход: модуль с каноническими индексами или ValueType.
//! Выход: булево значение либо StandardType.
//! Зависимости: [`super::wasm_module`], [`super::wasm_standard_type`],
//! [`super::wasm_value_type`], [`super::wasm_value_type_encoding`].
//! Побочные эффекты: нет.
//! Безопасности: unsafe нет.

use super::wasm_module::WasmModule;
use super::wasm_module_primitives::ModuleTypeIndex;
use super::wasm_standard_type::StandardType;
use super::wasm_value_type::{GenericKind, RefTypeKind, ValueType};
use super::wasm_value_type_encoding::is_null_kind;

/// Эквивалентность индексов по равенству или каноническому id
/// (EquivalentIndices эталона).
///
/// Вход: модуль и два индекса типа. Выход: эквивалентны ли они.
/// Зависимости: [`WasmModule::canonical_type_id`]. Побочных эффектов нет.
pub fn equivalent_indices(
    module: &WasmModule,
    index1: ModuleTypeIndex,
    index2: ModuleTypeIndex,
) -> bool {
    if index1 == index2 {
        return true;
    }
    module.canonical_type_id(index1) == module.canonical_type_id(index2)
}

/// Приводит тип к StandardType, трактуя индексированные ссылки как родовые
/// (UpcastToStandardType эталона).
///
/// Вход: ValueType. Выход: StandardType. Зависимости:
/// [`ValueType::standard_type`], [`ValueType::ref_type_kind`].
/// Побочные эффекты: нет; паникует для индексированной ссылки прочего вида
/// (UNREACHABLE эталона).
pub fn upcast_to_standard_type(type_of: ValueType) -> StandardType {
    if !type_of.has_index() {
        return type_of.standard_type();
    }
    match type_of.ref_type_kind() {
        RefTypeKind::Struct => StandardType::K_STRUCT,
        RefTypeKind::Array => StandardType::K_ARRAY,
        RefTypeKind::Function => StandardType::K_FUNC,
        RefTypeKind::Cont => StandardType::K_CONT,
        RefTypeKind::Other => panic!("UpcastToStandardType: индекс без родового вида"),
    }
}

/// Является ли generic-тип подтипом индексированных типов
/// (IsGenericSubtypeOfIndexedTypes эталона).
///
/// Вход: generic ValueType. Выход: true для null-вида или bottom.
/// Зависимости: [`is_null_kind`]. Побочные эффекты: нет; паникует на
/// не-generic (DCHECK эталона).
pub fn is_generic_subtype_of_indexed_types(type_of: ValueType) -> bool {
    assert!(
        type_of.is_generic(),
        "IsGenericSubtypeOfIndexedTypes: тип generic"
    );
    let kind = type_of.generic_kind();
    is_null_kind(kind) || kind == GenericKind::K_BOTTOM
}

#[cfg(test)]
mod tests {
    use super::super::wasm_canonical_value_type::CanonicalValueType;
    use super::super::wasm_module::WasmModule;
    use super::super::wasm_module_primitives::{CanonicalTypeIndex, ModuleTypeIndex};
    use super::super::wasm_standard_type::StandardType;
    use super::super::wasm_subtyping_helpers::*;
    use super::super::wasm_type_definition::TypeDefinition;
    use super::super::wasm_value_type::{
        GenericKind, Nullability, NumericKind, RefTypeKind, SharedFlag, ValueType,
    };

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

    /// Равные индексы или одинаковые канонические id эквивалентны.
    #[test]
    fn index_equivalence() {
        let module = module();
        let first = ModuleTypeIndex::from_index(0);
        let second = ModuleTypeIndex::from_index(1);
        let third = ModuleTypeIndex::from_index(2);
        assert!(equivalent_indices(&module, first, first));
        assert!(equivalent_indices(&module, first, second));
        assert!(!equivalent_indices(&module, first, third));
    }

    /// Числовой тип остаётся своим StandardType, индексированные ссылки
    /// приводятся к родовому виду.
    #[test]
    fn upcast_variants() {
        assert_eq!(
            upcast_to_standard_type(ValueType::primitive(NumericKind::K_I32)),
            StandardType::K_I32
        );
        let struct_ref = CanonicalValueType::ref_(
            CanonicalTypeIndex::from_index(0),
            SharedFlag::Unshared,
            RefTypeKind::Struct,
        )
        .value_type();
        assert_eq!(upcast_to_standard_type(struct_ref), StandardType::K_STRUCT);
        let function_ref = CanonicalValueType::ref_null(
            CanonicalTypeIndex::from_index(0),
            SharedFlag::Unshared,
            RefTypeKind::Function,
        )
        .value_type();
        assert_eq!(upcast_to_standard_type(function_ref), StandardType::K_FUNC);
    }

    /// Индексированная ссылка прочего вида не имеет StandardType.
    #[test]
    #[should_panic]
    fn upcast_other_indexed_panics() {
        let other = CanonicalValueType::ref_(
            CanonicalTypeIndex::from_index(0),
            SharedFlag::Unshared,
            RefTypeKind::Other,
        )
        .value_type();
        let _ = upcast_to_standard_type(other);
    }

    /// Nullable generic и bottom являются подтипами индексированных типов,
    /// обычный generic — нет.
    #[test]
    fn generic_subtype_of_indexed_types() {
        let none = ValueType::generic(
            GenericKind::K_NONE,
            Nullability::Nullable,
            SharedFlag::Unshared,
        );
        assert!(is_generic_subtype_of_indexed_types(none));
        let bottom = ValueType::generic(
            GenericKind::K_BOTTOM,
            Nullability::Nullable,
            SharedFlag::Unshared,
        );
        assert!(is_generic_subtype_of_indexed_types(bottom));
        let function = ValueType::generic(
            GenericKind::K_FUNC,
            Nullability::Nullable,
            SharedFlag::Unshared,
        );
        assert!(!is_generic_subtype_of_indexed_types(function));
    }
}
