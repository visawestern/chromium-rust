//! Проверка функции-подтипа (`ValidFunctionSubtypeDefinition` в
//! `wasm-subtyping.cc`) эталона R0.
//!
//! Вход: индексы подтипа и надтипа, модуль.
//! Выход: совместимы ли сигнатуры по контра/ковариантности.
//! Зависимости: [`super::wasm_module`], [`super::wasm_module_primitives`],
//! [`super::wasm_subtyping`].
//! Побочные эффекты: нет.
//! DCHECK «тип — функция» сохранён как expect.
//! Безопасности: unsafe нет.

use super::wasm_module::WasmModule;
use super::wasm_module_primitives::ModuleTypeIndex;
use super::wasm_subtyping::is_subtype_of;

/// Совместима ли функция-подтип с функцией-надтипом
/// (ValidFunctionSubtypeDefinition эталона).
///
/// Вход: индексы подтипа и надтипа, модуль. Выход: совпадают счётчики,
/// параметры контравариантны, возвраты ковариантны. Зависимости:
/// [`WasmModule::type_of`], [`is_subtype_of`]. Побочных эффектов нет;
/// паникует, если тип не функция (DCHECK эталона).
pub fn valid_function_subtype_definition(
    subtype_index: ModuleTypeIndex,
    supertype_index: ModuleTypeIndex,
    module: &WasmModule,
) -> bool {
    let sub_func = module
        .type_of(subtype_index)
        .as_function_sig()
        .expect("ValidFunctionSubtypeDefinition: подтип — функция");
    let super_func = module
        .type_of(supertype_index)
        .as_function_sig()
        .expect("ValidFunctionSubtypeDefinition: надтип — функция");
    if sub_func.parameter_count() != super_func.parameter_count()
        || sub_func.return_count() != super_func.return_count()
    {
        return false;
    }
    for index in 0..sub_func.parameter_count() {
        // Контравариантность параметров.
        if !is_subtype_of(
            super_func.get_param(index),
            sub_func.get_param(index),
            module,
        ) {
            return false;
        }
    }
    for index in 0..sub_func.return_count() {
        // Ковариантность возвратов.
        if !is_subtype_of(
            sub_func.get_return(index),
            super_func.get_return(index),
            module,
        ) {
            return false;
        }
    }
    true
}

#[cfg(test)]
mod tests {
    use super::super::wasm_function_signature::FunctionSignature;
    use super::super::wasm_module::WasmModule;
    use super::super::wasm_module_primitives::{ModuleTypeIndex, K_NO_SUPER_TYPE};
    use super::super::wasm_type_definition::TypeDefinition;
    use super::super::wasm_valid_subtype::*;
    use super::super::wasm_value_type::{GenericKind, Nullability, SharedFlag, ValueType};

    /// Проверка функции-подтипа: контра/ковариантность и счётчики.
    #[test]
    fn valid_function_subtype() {
        let mut module = WasmModule::new();
        let i32_type = ValueType::primitive(super::super::wasm_value_type::NumericKind::K_I32);
        let i64_type = ValueType::primitive(super::super::wasm_value_type::NumericKind::K_I64);
        let top = ValueType::generic(
            GenericKind::K_TOP,
            Nullability::Nullable,
            SharedFlag::Unshared,
        );
        let base = FunctionSignature::build(&[i32_type], &[i32_type]);
        let wider_param = FunctionSignature::build(&[i32_type], &[top]);
        let narrower_param = FunctionSignature::build(&[i32_type], &[i64_type]);
        let wider_return = FunctionSignature::build(&[top], &[i32_type]);
        let narrower_return = FunctionSignature::build(&[i64_type], &[i32_type]);
        let fewer_returns = FunctionSignature::build(&[], &[i32_type]);
        let fewer_params = FunctionSignature::build(&[i32_type], &[]);
        for signature in [
            base,
            wider_param,
            narrower_param,
            wider_return,
            narrower_return,
            fewer_returns,
            fewer_params,
        ] {
            module.add_type_for_testing(TypeDefinition::function(
                signature,
                K_NO_SUPER_TYPE,
                false,
                SharedFlag::Unshared,
            ));
        }
        let index = ModuleTypeIndex::from_index;
        assert!(valid_function_subtype_definition(index(0), index(0), &module));
        // Контравариантность параметров: base-параметр <: wider-параметр.
        assert!(valid_function_subtype_definition(index(1), index(0), &module));
        // Ковариантность возвратов: base-возврат <: wider-возврат.
        assert!(valid_function_subtype_definition(index(0), index(3), &module));
        assert!(!valid_function_subtype_definition(index(3), index(0), &module));
        assert!(!valid_function_subtype_definition(index(2), index(0), &module));
        assert!(!valid_function_subtype_definition(index(4), index(0), &module));
        assert!(!valid_function_subtype_definition(index(5), index(0), &module));
        assert!(!valid_function_subtype_definition(index(6), index(0), &module));
    }

    /// Не функция в индексе нарушает DCHECK эталона.
    #[test]
    #[should_panic]
    fn valid_function_subtype_non_function_panics() {
        let mut module = WasmModule::new();
        module.add_type_for_testing(TypeDefinition::struct_type(
            ModuleTypeIndex::from_index(0),
        ));
        let index = ModuleTypeIndex::from_index(0);
        let _ = valid_function_subtype_definition(index, index, &module);
    }
}
