//! `wasm::TypeDefinition` (`wasm-module.h`) эталона R0: определение типа
//! модуля с полезной нагрузкой, надтипом и дескриптором.
//!
//! Вход: сигнатура или индекс типа, надтип, дескриптор, флаги.
//! Выход: доступ к виду и нагрузке.
//! Зависимости: [`super::wasm_function_signature`],
//! [`super::wasm_module_primitives`], [`super::wasm_value_type`].
//! Побочные эффекты: нет.
//! Union указателей эталона моделируется перечислением: функциональная
//! сигнатура во владении, struct/array/cont как индексы таблицы типов
//! (сами классы StructType/ArrayType/ContType остаются слою типов).
//! Безопасности: unsafe нет.


use super::wasm_function_signature::FunctionSignature;
use super::wasm_module_primitives::ModuleTypeIndex;
use super::wasm_value_type::SharedFlag;

/// Вид определения типа (TypeDefinition::Kind эталона): значения совпадают
/// с RefTypeKind.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[repr(i8)]
pub enum TypeDefinitionKind {
    /// Функциональный тип.
    Function = 1,
    /// Структурный тип.
    Struct = 2,
    /// Массивный тип.
    Array = 3,
    /// Тип продолжения.
    Cont = 4,
}

/// Полезная нагрузка определения (union указателей эталона): сигнатура
/// или ссылка на тип в таблице модуля.
#[derive(Debug, Clone, PartialEq)]
pub enum TypeDefinitionPayload {
    /// Не задана (default-конструктор).
    Unset,
    /// Функциональная сигнатура.
    Function(FunctionSignature),
    /// Структурный тип (индекс таблицы).
    Struct(ModuleTypeIndex),
    /// Массивный тип (индекс таблицы).
    Array(ModuleTypeIndex),
    /// Тип продолжения (индекс таблицы).
    Cont(ModuleTypeIndex),
}

/// Определение типа модуля (TypeDefinition эталона).
#[derive(Debug, Clone, PartialEq)]
pub struct TypeDefinition {
    /// Полезная нагрузка.
    pub payload: TypeDefinitionPayload,
    /// Надтип.
    pub supertype: ModuleTypeIndex,
    /// Дескриптор (kNoType по умолчанию).
    pub descriptor: ModuleTypeIndex,
    /// Описываемый тип (kNoType по умолчанию).
    pub describes: ModuleTypeIndex,
    kind: TypeDefinitionKind,
    /// Финальный ли тип.
    pub is_final: bool,
    /// Разделяемый ли тип.
    pub is_shared: SharedFlag,
    /// Глубина подтипизации.
    pub subtyping_depth: u8,
}

impl TypeDefinition {
    /// Значения по умолчанию эталонного конструктора.
    pub fn invalid() -> Self {
        Self {
            payload: TypeDefinitionPayload::Unset,
            supertype: super::wasm_module_primitives::K_NO_SUPER_TYPE,
            descriptor: super::wasm_module_primitives::K_NO_TYPE,
            describes: super::wasm_module_primitives::K_NO_TYPE,
            kind: TypeDefinitionKind::Function,
            is_final: false,
            is_shared: SharedFlag::Unshared,
            subtyping_depth: 0,
        }
    }

    /// Определение функционального типа.
    pub fn function(
        signature: FunctionSignature,
        supertype: ModuleTypeIndex,
        is_final: bool,
        is_shared: SharedFlag,
    ) -> Self {
        Self {
            payload: TypeDefinitionPayload::Function(signature),
            supertype,
            kind: TypeDefinitionKind::Function,
            is_final,
            is_shared,
            ..Self::invalid()
        }
    }

    /// Определение структурного типа по индексу таблицы.
    pub fn struct_type(index: ModuleTypeIndex) -> Self {
        Self {
            payload: TypeDefinitionPayload::Struct(index),
            kind: TypeDefinitionKind::Struct,
            ..Self::invalid()
        }
    }

    /// Определение массивного типа по индексу таблицы.
    pub fn array_type(index: ModuleTypeIndex) -> Self {
        Self {
            payload: TypeDefinitionPayload::Array(index),
            kind: TypeDefinitionKind::Array,
            ..Self::invalid()
        }
    }

    /// Определение типа продолжения по индексу таблицы.
    pub fn cont_type(index: ModuleTypeIndex) -> Self {
        Self {
            payload: TypeDefinitionPayload::Cont(index),
            kind: TypeDefinitionKind::Cont,
            ..Self::invalid()
        }
    }

    /// Вид определения.
    pub fn kind(&self) -> TypeDefinitionKind {
        self.kind
    }

    /// Есть ли дескриптор.
    pub fn has_descriptor(&self) -> bool {
        self.descriptor.valid()
    }

    /// Является ли определение дескриптором.
    pub fn is_descriptor(&self) -> bool {
        self.describes.valid()
    }

    /// Функциональная сигнатура, если нагрузка функциональная.
    pub fn as_function_sig(&self) -> Option<&FunctionSignature> {
        match &self.payload {
            TypeDefinitionPayload::Function(signature) => Some(signature),
            _ => None,
        }
    }

    /// Индекс структурного типа, если нагрузка структурная.
    pub fn as_struct_type(&self) -> Option<ModuleTypeIndex> {
        match self.payload {
            TypeDefinitionPayload::Struct(index) => Some(index),
            _ => None,
        }
    }

    /// Индекс массивного типа, если нагрузка массивная.
    pub fn as_array_type(&self) -> Option<ModuleTypeIndex> {
        match self.payload {
            TypeDefinitionPayload::Array(index) => Some(index),
            _ => None,
        }
    }

    /// Индекс типа продолжения, если нагрузка continuation.
    pub fn as_cont_type(&self) -> Option<ModuleTypeIndex> {
        match self.payload {
            TypeDefinitionPayload::Cont(index) => Some(index),
            _ => None,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::super::wasm_function_signature::FunctionSignature;
    use super::super::wasm_module_primitives::{ModuleTypeIndex, K_NO_SUPER_TYPE, K_NO_TYPE};
    use super::super::wasm_type_definition::*;
    use super::super::wasm_value_type::{NumericKind, SharedFlag, ValueType};

    /// Проверяет умолчания эталонного default-конструктора.
    #[test]
    fn defaults() {
        let definition = TypeDefinition::invalid();
        assert_eq!(definition.kind(), TypeDefinitionKind::Function);
        assert_eq!(definition.payload, TypeDefinitionPayload::Unset);
        assert_eq!(definition.supertype, K_NO_SUPER_TYPE);
        assert_eq!(definition.descriptor, K_NO_TYPE);
        assert_eq!(definition.describes, K_NO_TYPE);
        assert!(!definition.has_descriptor());
        assert!(!definition.is_descriptor());
        assert!(!definition.is_final);
        assert_eq!(definition.is_shared, SharedFlag::Unshared);
        assert_eq!(definition.subtyping_depth, 0);
    }

    /// Проверяет функциональное определение и доступ к сигнатуре.
    #[test]
    fn function_definition() {
        let signature = FunctionSignature::new(1, 1, vec![
            ValueType::primitive(NumericKind::K_I32),
            ValueType::primitive(NumericKind::K_F64),
        ]);
        let definition = TypeDefinition::function(
            signature.clone(),
            ModuleTypeIndex::from_index(5),
            true,
            SharedFlag::Shared,
        );
        assert_eq!(definition.kind(), TypeDefinitionKind::Function);
        assert_eq!(definition.as_function_sig(), Some(&signature));
        assert_eq!(definition.supertype.index(), 5);
        assert!(definition.is_final);
        assert_eq!(definition.is_shared, SharedFlag::Shared);
        assert_eq!(definition.as_struct_type(), None);
    }

    /// Проверяет структурное, массивное и continuation-определения как
    /// индексы таблицы типов.
    #[test]
    fn other_definition_kinds() {
        let definition = TypeDefinition::struct_type(ModuleTypeIndex::from_index(3));
        assert_eq!(definition.kind(), TypeDefinitionKind::Struct);
        assert_eq!(definition.as_struct_type(), Some(ModuleTypeIndex::from_index(3)));
        let definition = TypeDefinition::array_type(ModuleTypeIndex::from_index(4));
        assert_eq!(definition.kind(), TypeDefinitionKind::Array);
        assert_eq!(definition.as_array_type(), Some(ModuleTypeIndex::from_index(4)));
        let definition = TypeDefinition::cont_type(ModuleTypeIndex::from_index(6));
        assert_eq!(definition.kind(), TypeDefinitionKind::Cont);
        assert_eq!(definition.as_cont_type(), Some(ModuleTypeIndex::from_index(6)));
    }

    /// Проверяет поля дескриптора и глубину подтипизации.
    #[test]
    fn descriptor_fields() {
        let mut definition = TypeDefinition::function(
            FunctionSignature::new(0, 0, vec![]),
            K_NO_SUPER_TYPE,
            false,
            SharedFlag::Unshared,
        );
        definition.descriptor = ModuleTypeIndex::from_index(9);
        definition.describes = ModuleTypeIndex::from_index(10);
        definition.subtyping_depth = 4;
        assert!(definition.has_descriptor());
        assert!(definition.is_descriptor());
        assert_eq!(definition.subtyping_depth, 4);
    }
}
