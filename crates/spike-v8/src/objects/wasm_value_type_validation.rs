//! Проверка и дополнение `ValueType` по модулю
//! (`value_type_reader::ValidateHeapType`, `ValidateValueType`, `Populate` в
//! `function-body-decoder-impl.h`) эталона R0.
//!
//! Вход: значение `ValueType`, модуль (может отсутствовать) и флаг валидации.
//! Выход: Ok или ошибка; `populate` обновляет тип на месте.
//! Зависимости: [`super::wasm_module`], [`super::wasm_module_primitives`],
//! [`super::wasm_value_type`] и [`super::wasm_value_type_reader`].
//! Побочные эффекты: `populate` изменяет переданный тип.
//! Без валидации проверки эталона ничего не отклоняют (VALIDATE = true).
//! Безопасности: unsafe нет.

use super::wasm_module::WasmModule;
use super::wasm_module_primitives::ModuleTypeIndex;
use super::wasm_value_type::{
    ValueType, K_IS_SHARED_MASK, K_REF_TYPE_KIND_MASK, K_REF_TYPE_KIND_SHIFT,
};
use super::wasm_value_type_reader::ValueTypeReadError;

/// Проверяет heap-тип по модулю (ValidateHeapType эталона).
///
/// Вход: тип, модуль (может отсутствовать) и флаг валидации. Выход: Ok или
/// ошибка. Зависимости: [`WasmModule::has_type`]. Побочных эффектов нет.
pub fn validate_heap_type_of(
    type_of: ValueType,
    module: Option<&WasmModule>,
    validate: bool,
) -> Result<(), ValueTypeReadError> {
    if !validate {
        return Ok(());
    }
    if type_of.is_bottom() {
        return Err(ValueTypeReadError::BottomType);
    }
    if !type_of.has_index() {
        return Ok(());
    }
    let module = module.ok_or(ValueTypeReadError::MissingModule)?;
    let index = type_of.payload();
    if !module.has_type(ModuleTypeIndex::from_index(index)) {
        return Err(ValueTypeReadError::TypeIndexOutOfBounds(index));
    }
    Ok(())
}

/// Проверяет value-тип по модулю (ValidateValueType эталона).
///
/// Вход: тип, модуль и флаг валидации. Выход: Ok или ошибка. Зависимости:
/// [`validate_heap_type_of`]. Побочных эффектов нет.
pub fn validate_value_type_of(
    type_of: ValueType,
    module: Option<&WasmModule>,
    validate: bool,
) -> Result<(), ValueTypeReadError> {
    if !validate {
        return Ok(());
    }
    if type_of.is_bottom() {
        return Err(ValueTypeReadError::BottomType);
    }
    if !type_of.is_ref() {
        return Ok(());
    }
    validate_heap_type_of(type_of, module, validate)
}

/// Дополняет индексированный тип сведениями определения модуля (Populate
/// эталона для HeapType и ValueType: тела совпадают).
///
/// Вход: тип и модуль. Выход: тип обновлён на месте (shared и RefTypeKind).
/// Зависимости: [`WasmModule::has_type`], [`WasmModule::type_of`].
/// Побочные эффекты: изменяет `type_of`; паникует, если индекса нет в модуле
/// (DCHECK эталона).
pub fn populate(type_of: &mut ValueType, module: &WasmModule) {
    if !type_of.has_index() {
        return;
    }
    let index = ModuleTypeIndex::from_index(type_of.payload());
    assert!(module.has_type(index), "Populate: тип есть в модуле");
    let definition = module.type_of(index);
    let bits = (type_of.bits() & !(K_IS_SHARED_MASK | K_REF_TYPE_KIND_MASK))
        | ((definition.is_shared as u32) << K_IS_SHARED_MASK.trailing_zeros())
        | ((definition.kind() as u32) << K_REF_TYPE_KIND_SHIFT);
    *type_of = ValueType::from_bits(bits);
}

#[cfg(test)]
mod tests {
    use super::super::wasm_feature_sets::{all_enabled_features, WasmDetectedFeatures};
    use super::super::wasm_function_signature::FunctionSignature;
    use super::super::wasm_module::WasmModule;
    use super::super::wasm_module_primitives::K_NO_SUPER_TYPE;
    use super::super::wasm_type_definition::TypeDefinition;
    use super::super::wasm_value_type::{
        GenericKind, Nullability, RefTypeKind, SharedFlag, ValueType,
    };
    use super::super::wasm_heap_type_reader::read_heap_type_of;
    use super::super::wasm_value_type_reader::{
        ValueTypeReadError, ValueTypeReaderOptions,
    };
    use super::super::wasm_value_type_validation::*;

    /// Пустой набор обнаруженных возможностей.
    fn detected() -> WasmDetectedFeatures {
        WasmDetectedFeatures::default()
    }

    /// Опции по умолчанию (валидация, SIMD есть).
    fn options() -> ValueTypeReaderOptions {
        ValueTypeReaderOptions::default()
    }

    /// Проверка heap-типа: bottom, границы модуля и отсутствие модуля.
    #[test]
    fn validates_heap_types() {
        let bottom = ValueType::generic(
            GenericKind::K_BOTTOM,
            Nullability::Nullable,
            SharedFlag::Unshared,
        );
        assert_eq!(
            validate_heap_type_of(bottom, None, true).unwrap_err(),
            ValueTypeReadError::BottomType
        );
        let (indexed, _) = read_heap_type_of(
            &[5],
            0,
            all_enabled_features(),
            &mut detected(),
            options(),
        )
        .unwrap();
        let module = WasmModule::new();
        assert_eq!(
            validate_heap_type_of(indexed, Some(&module), true).unwrap_err(),
            ValueTypeReadError::TypeIndexOutOfBounds(5)
        );
        assert_eq!(
            validate_heap_type_of(indexed, None, true).unwrap_err(),
            ValueTypeReadError::MissingModule
        );
        assert!(validate_heap_type_of(indexed, None, false).is_ok());
        assert!(validate_heap_type_of(indexed, Some(&module), false).is_ok());
        assert!(validate_heap_type_of(bottom, None, false).is_ok());
    }


    /// Populate переносит shared и вид ссылки из определения типа модуля.
    #[test]
    fn populates_from_module() {
        let mut module = WasmModule::new();
        module.add_type_for_testing(TypeDefinition::function(
            FunctionSignature::build(&[], &[]),
            K_NO_SUPER_TYPE,
            true,
            SharedFlag::Shared,
        ));
        let (mut type_of, _) = read_heap_type_of(
            &[0],
            0,
            all_enabled_features(),
            &mut detected(),
            options(),
        )
        .unwrap();
        populate(&mut type_of, &module);
        assert_eq!(type_of.is_shared(), SharedFlag::Shared);
        assert_eq!(type_of.ref_type_kind(), RefTypeKind::Function);
        assert!(validate_value_type_of(type_of, Some(&module), true).is_ok());
    }
}
