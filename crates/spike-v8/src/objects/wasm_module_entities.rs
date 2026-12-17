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

/// Статическое представление таблицы модуля (WasmTable эталона).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct WasmTable {
    /// Тип элемента.
    pub type_of: ValueType,
    /// Начальный размер.
    pub initial_size: u32,
    /// Объявленный максимум (во время выполнения ограничен 32 битами).
    pub maximum_size: u64,
    /// Задан ли максимум.
    pub has_maximum_size: bool,
    /// Тип адреса.
    pub address_type: super::wasm_memory::AddressType,
    /// Разделяемая ли таблица.
    pub shared: SharedFlag,
    /// Импортирована ли.
    pub imported: bool,
    /// Экспортирована ли.
    pub exported: bool,
    /// Начальное значение элемента.
    pub initial_value: ConstantExpression,
}

impl WasmTable {
    /// Значения по умолчанию полей эталона.
    pub const fn default_fields() -> Self {
        Self {
            type_of: ValueType::from_bits(super::wasm_value_type::GenericKind::K_VOID.raw()),
            initial_size: 0,
            maximum_size: 0,
            has_maximum_size: false,
            address_type: super::wasm_memory::AddressType::I32,
            shared: SharedFlag::Unshared,
            imported: false,
            exported: false,
            initial_value: ConstantExpression::empty(),
        }
    }

    /// 64-битная ли адресация таблицы (is_table64).
    pub const fn is_table64(&self) -> bool {
        matches!(self.address_type, super::wasm_memory::AddressType::I64)
    }
}

impl Default for WasmTable {
    /// Значения по умолчанию.
    fn default() -> Self {
        Self::default_fields()
    }
}

/// Статическое представление тега (WasmTag эталона): сигнатура по индексу.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct WasmTag {
    /// Индекс сигнатуры в таблице сигнатур.
    pub sig_index: ModuleTypeIndex,
}

impl WasmTag {
    /// Сигнатура тега по таблице (ToFunctionSig эталона).
    pub fn to_function_sig<'a>(
        &self,
        signatures: &'a [FunctionSignature],
    ) -> Option<&'a FunctionSignature> {
        signatures.get(self.sig_index.index() as usize)
    }
}

/// Вид импорта/экспорта (ImportExportKindCode эталона).
pub type ImportExportKindCode = u8;

/// Статическое представление импорта (WasmImport эталона).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct WasmImport {
    /// Имя модуля.
    pub module_name: WireBytesRef,
    /// Имя импорта.
    pub field_name: WireBytesRef,
    /// Вид импорта.
    pub kind: ImportExportKindCode,
    /// Индекс в соответствующем пространстве.
    pub index: u32,
}

impl WasmImport {
    /// Значения по умолчанию полей эталона.
    pub const fn default_fields() -> Self {
        Self {
            module_name: WireBytesRef::empty(),
            field_name: WireBytesRef::empty(),
            kind: super::wasm_constants::K_EXTERNAL_FUNCTION,
            index: 0,
        }
    }
}

impl Default for WasmImport {
    /// Значения по умолчанию.
    fn default() -> Self {
        Self::default_fields()
    }
}

/// Статическое представление экспорта (WasmExport эталона).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct WasmExport {
    /// Экспортируемое имя.
    pub name: WireBytesRef,
    /// Вид экспорта.
    pub kind: ImportExportKindCode,
    /// Индекс в соответствующем пространстве.
    pub index: u32,
}

impl WasmExport {
    /// Значения по умолчанию полей эталона.
    pub const fn default_fields() -> Self {
        Self {
            name: WireBytesRef::empty(),
            kind: super::wasm_constants::K_EXTERNAL_FUNCTION,
            index: 0,
        }
    }
}

impl Default for WasmExport {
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
    use super::super::wasm_constants::{K_EXTERNAL_FUNCTION, K_EXTERNAL_TABLE};
    use super::super::wasm_memory::AddressType;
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

    /// Проверяет импорт и экспорт: умолчания и поля.
    #[test]
    fn import_export_fields() {
        let import = WasmImport::default_fields();
        assert!(import.module_name.is_empty());
        assert!(import.field_name.is_empty());
        assert_eq!(import.kind, K_EXTERNAL_FUNCTION);
        assert_eq!(import.index, 0);
        let import = WasmImport {
            module_name: WireBytesRef::new(1, 2),
            field_name: WireBytesRef::new(3, 4),
            kind: K_EXTERNAL_TABLE,
            index: 7,
        };
        assert_eq!(import.module_name.end_offset(), 3);
        assert_eq!(import.field_name.end_offset(), 7);
        assert_eq!(import.kind, K_EXTERNAL_TABLE);
        assert_eq!(import.index, 7);
        let export = WasmExport::default_fields();
        assert!(export.name.is_empty());
        assert_eq!(export.kind, K_EXTERNAL_FUNCTION);
        assert_eq!(export.index, 0);
        let export = WasmExport {
            name: WireBytesRef::new(5, 6),
            kind: K_EXTERNAL_TABLE,
            index: 9,
        };
        assert_eq!(export.name.length(), 6);
        assert_eq!(export.index, 9);
    }

    /// Проверяет поля таблицы модуля и предикат 64-битности.
    #[test]
    fn table_fields() {
        let table = WasmTable::default_fields();
        assert_eq!(table.type_of, ValueType::from_bits(GenericKind::K_VOID.raw()));
        assert_eq!(table.initial_size, 0);
        assert_eq!(table.maximum_size, 0);
        assert!(!table.has_maximum_size);
        assert_eq!(table.address_type, AddressType::I32);
        assert_eq!(table.shared, SharedFlag::Unshared);
        assert!(!table.imported);
        assert!(!table.exported);
        assert!(!table.initial_value.is_set());
        assert!(!table.is_table64());
        let table64 = WasmTable {
            address_type: AddressType::I64,
            has_maximum_size: true,
            maximum_size: u64::from(u32::MAX) + 1,
            ..table
        };
        assert!(table64.is_table64());
        assert_eq!(table64.maximum_size, u64::from(u32::MAX) + 1);
    }

    /// Проверяет тег: разрешение сигнатуры по индексу и отсутствие.
    #[test]
    fn tag_fields() {
        let signatures = [FunctionSignature::new(0, 1, vec![ValueType::primitive(NumericKind::K_I32)])];
        let tag = WasmTag {
            sig_index: ModuleTypeIndex::from_index(0),
        };
        assert_eq!(tag.to_function_sig(&signatures), Some(&signatures[0]));
        let missing = WasmTag {
            sig_index: ModuleTypeIndex::from_index(2),
        };
        assert_eq!(missing.to_function_sig(&signatures), None);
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
