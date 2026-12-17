//! `wasm::ArrayType` и `wasm::ContType` (`struct-types.h`)
//! эталона R0.
//!
//! Вход: тип элемента/индекс сигнатуры и изменяемость.
//! Выход: доступы, изменяемая ссылка на элемент, равенство.
//! Зависимости: [`super::wasm_value_type`],
//! [`super::wasm_module_primitives`].
//! Побочные эффекты: изменяемый доступ меняет тип элемента.
//! Zone-аллокация моделируется владением; StructType остаётся
//! следующему слою.
//! Безопасности: unsafe нет.


use super::wasm_module_primitives::ModuleTypeIndex;
use super::wasm_value_type::ValueType;

/// База массивного типа (ArrayTypeBase эталона): изменяемость.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct ArrayTypeBase {
    mutability: bool,
}

impl ArrayTypeBase {
    /// Изменяемость элемента.
    pub const fn mutability(&self) -> bool {
        self.mutability
    }
}

/// Массивный тип (ArrayType эталона).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct ArrayType {
    base: ArrayTypeBase,
    element: ValueType,
}

impl ArrayType {
    /// Массивный тип элемента с изменяемостью.
    pub const fn new(element: ValueType, mutability: bool) -> Self {
        Self {
            base: ArrayTypeBase { mutability },
            element,
        }
    }

    /// Тип элемента.
    pub const fn element_type(&self) -> ValueType {
        self.element
    }

    /// Изменяемая ссылка на элемент (element_type_writable_ptr эталона).
    pub fn element_type_mut(&mut self) -> &mut ValueType {
        &mut self.element
    }

    /// Изменяемость элемента.
    pub const fn mutability(&self) -> bool {
        self.base.mutability()
    }
}

/// Тип продолжения (ContType эталона): индекс сигнатуры.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct ContType {
    index: ModuleTypeIndex,
}

impl ContType {
    /// Тип продолжения по индексу сигнатуры.
    pub const fn new(index: ModuleTypeIndex) -> Self {
        Self { index }
    }

    /// Индекс сигнатуры.
    pub const fn index(&self) -> ModuleTypeIndex {
        self.index
    }
}

#[cfg(test)]
mod tests {
    use super::super::wasm_array_cont_type::*;
    use super::super::wasm_module_primitives::ModuleTypeIndex;
    use super::super::wasm_value_type::{NumericKind, ValueType};

    /// Проверяет поля и равенство ArrayType, включая изменяемый элемент.
    #[test]
    fn array_type() {
        let array = ArrayType::new(ValueType::primitive(NumericKind::K_I32), true);
        assert_eq!(array.element_type(), ValueType::primitive(NumericKind::K_I32));
        assert!(array.mutability());
        assert_eq!(array, ArrayType::new(ValueType::primitive(NumericKind::K_I32), true));
        assert_ne!(array, ArrayType::new(ValueType::primitive(NumericKind::K_I32), false));
        let mut writable = array;
        *writable.element_type_mut() = ValueType::primitive(NumericKind::K_F64);
        assert_eq!(writable.element_type(), ValueType::primitive(NumericKind::K_F64));
        assert!(writable.mutability());
    }

    /// Проверяет поля и равенство ContType.
    #[test]
    fn cont_type() {
        let cont = ContType::new(ModuleTypeIndex::from_index(5));
        assert_eq!(cont.index(), ModuleTypeIndex::from_index(5));
        assert_eq!(cont, ContType::new(ModuleTypeIndex::from_index(5)));
        assert_ne!(cont, ContType::new(ModuleTypeIndex::from_index(6)));
    }
}
