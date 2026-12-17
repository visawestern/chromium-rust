//! `wasm::WasmFunction` и `wasm::WasmGlobal` (`wasm-module.h`) эталона
//! R0: статические представления функции и глобальной переменной модуля.
//!
//! Вход: поля из декодера модуля.
//! Выход: структуры с доступом к сигнатуре по индексу.
//! Зависимости: [`super::wasm_module_primitives`],
//! [`super::wasm_constant_expression`], [`super::wasm_value_type`],
//! [`super::wasm_function_signature`].
//! Побочные эффекты: нет.
//! Указатель `const FunctionSig* sig` эталона моделируется индексом
//! сигнатуры с разрешением по таблице; union индексов глобальной
//! переменной моделируется перечислением.
//! Безопасности: unsafe нет.


use super::wasm_constant_expression::ConstantExpression;
use super::wasm_function_signature::FunctionSignature;
use super::wasm_module_primitives::{ModuleTypeIndex, WireBytesRef};
use super::wasm_value_type::{SharedFlag, ValueType};

/// Статическое представление функции модуля (WasmFunction эталона).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct WasmFunction {
    /// Индекс сигнатуры в таблице сигнатур (указатель FunctionSig
    /// эталона разрешается через таблицу).
    pub sig_index: ModuleTypeIndex,
    /// Индекс в таблице функций.
    pub func_index: u32,
    /// Байты кода функции.
    pub code: WireBytesRef,
    /// Импортирована ли функция.
    pub imported: bool,
    /// Экспортирована ли функция.
    pub exported: bool,
    /// Объявлена ли функция.
    pub declared: bool,
    /// Точная ли сигнатура (только для импортированных).
    pub exact: bool,
}

impl WasmFunction {
    /// Значения по умолчанию полей эталона.
    pub const fn default_fields() -> Self {
        Self {
            sig_index: ModuleTypeIndex::from_index(0),
            func_index: 0,
            code: WireBytesRef::empty(),
            imported: false,
            exported: false,
            declared: false,
            exact: false,
        }
    }

    /// Сигнатура по индексу в таблице сигнатур (разрешение указателя
    /// эталона).
    pub fn signature_of<'a>(
        &self,
        signatures: &'a [FunctionSignature],
    ) -> Option<&'a FunctionSignature> {
        signatures.get(self.sig_index.index() as usize)
    }
}

impl Default for WasmFunction {
    /// Значения по умолчанию.
    fn default() -> Self {
        Self::default_fields()
    }
}

/// Индекс глобальной переменной в буферах инстанса (union WasmGlobal
/// эталона).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum GlobalBufferIndex {
    /// Изменяемая импортированная глобальная: индекс в буферах импортов.
    MutableImported(u32),
    /// Иначе: индекс в tagged/untagged буферах.
    InBuffer(u32),
}

/// Статическое представление глобальной переменной (WasmGlobal эталона).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct WasmGlobal {
    /// Тип глобальной.
    pub type_of: ValueType,
    /// Изменяемая ли.
    pub mutability: bool,
    /// Инициализирующее выражение.
    pub init: ConstantExpression,
    /// Индекс в буферах инстанса.
    pub buffer_index: GlobalBufferIndex,
    /// Разделяемая ли.
    pub shared: SharedFlag,
    /// Импортирована ли.
    pub imported: bool,
    /// Экспортирована ли.
    pub exported: bool,
    /// Заканчивается ли инициализатор struct.new.
    pub initializer_ends_with_struct_new: bool,
}

impl WasmGlobal {
    /// Значения по умолчанию полей эталона.
    pub const fn default_fields() -> Self {
        Self {
            type_of: ValueType::from_bits(super::wasm_value_type::GenericKind::K_VOID.raw()),
            mutability: false,
            init: ConstantExpression::empty(),
            buffer_index: GlobalBufferIndex::InBuffer(0),
            shared: SharedFlag::Unshared,
            imported: false,
            exported: false,
            initializer_ends_with_struct_new: false,
        }
    }
}

impl Default for WasmGlobal {
    /// Значения по умолчанию.
    fn default() -> Self {
        Self::default_fields()
    }
}

#[cfg(test)]
mod tests {
    use super::super::wasm_constant_expression::ConstantExpression;
    use super::super::wasm_function_signature::FunctionSignature;
    use super::super::wasm_module_entities::*;
    use super::super::wasm_module_primitives::{ModuleTypeIndex, WireBytesRef};
    use super::super::wasm_value_type::{GenericKind, NumericKind, SharedFlag, ValueType};

    /// Проверяет поля функции по умолчанию и разрешение сигнатуры по
    /// индексу таблицы (указатель эталона моделируется индексом).
    #[test]
    fn function_fields() {
        let default_function = WasmFunction::default_fields();
        assert_eq!(default_function.func_index, 0);
        assert_eq!(default_function.sig_index, ModuleTypeIndex::from_index(0));
        assert!(default_function.code.is_empty());
        assert!(!default_function.imported);
        assert!(!default_function.exported);
        assert!(!default_function.declared);
        assert!(!default_function.exact);
        let signatures = [
            FunctionSignature::new(0, 0, vec![]),
            FunctionSignature::new(1, 0, vec![ValueType::primitive(NumericKind::K_I32)]),
        ];
        let function = WasmFunction {
            sig_index: ModuleTypeIndex::from_index(1),
            code: WireBytesRef::new(4, 8),
            ..default_function
        };
        assert_eq!(
            function.signature_of(&signatures),
            Some(&signatures[1])
        );
        assert_eq!(function.code.end_offset(), 12);
        let missing = WasmFunction {
            sig_index: ModuleTypeIndex::from_index(5),
            ..default_function
        };
        assert!(missing.signature_of(&signatures).is_none());
    }

    /// Проверяет поля глобальной переменной по умолчанию и индекс буфера.
    #[test]
    fn global_fields() {
        let global = WasmGlobal::default_fields();
        assert_eq!(global.type_of, ValueType::from_bits(GenericKind::K_VOID.raw()));
        assert!(!global.mutability);
        assert!(!global.init.is_set());
        assert_eq!(global.buffer_index, GlobalBufferIndex::InBuffer(0));
        assert_eq!(global.shared, SharedFlag::Unshared);
        assert!(!global.imported);
        assert!(!global.exported);
        assert!(!global.initializer_ends_with_struct_new);
        let imported = WasmGlobal {
            type_of: ValueType::primitive(NumericKind::K_I32),
            mutability: true,
            buffer_index: GlobalBufferIndex::MutableImported(3),
            init: ConstantExpression::i32_const(7),
            ..global
        };
        assert!(imported.mutability);
        assert_eq!(imported.type_of, ValueType::primitive(NumericKind::K_I32));
        assert!(matches!(
            imported.buffer_index,
            GlobalBufferIndex::MutableImported(3)
        ));
        assert_eq!(imported.init.i32_value(), 7);
    }
}
