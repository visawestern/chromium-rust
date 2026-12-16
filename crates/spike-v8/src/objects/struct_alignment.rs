//! `HeapObject::RequiredAlignment` и `FactoryBase::NewStructInternal`
//! (objects-inl.h, factory-base-inl.h) эталона R0.
//!
//! Вход: флаг выравнивания HeapNumber, общее пространство/wasm_shared,
//! класс instance type, размер Struct и режим инициализации.
//! Выход: вид выравнивания, длина полей Struct и слово инициализации.
//! Зависимости: [`super::lab_alloc`].
//! Побочные эффекты: нет.
//! Безопасности: unsafe нет.


use super::lab_alloc::AllocationAlignment;

/// Класс instance type для RequiredAlignment.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum InstanceTypeClass {
    /// FixedDoubleArray.
    FixedDoubleArray,
    /// HeapNumber.
    HeapNumber,
    /// Wasm struct или custom map.
    WasmStruct,
    /// Wasm array.
    WasmArray,
    /// Прочие типы.
    Other,
}

/// RequiredAlignment эталона: при флаге выравнивания HeapNumber double-виды
/// получают своё выравнивание; общие Wasm-объекты при wasm_shared тоже;
/// иначе tagged.
pub fn required_alignment_of(
    use_allocation_alignment_heap_number: bool,
    in_shared_space: bool,
    wasm_shared: bool,
    instance_type: InstanceTypeClass,
) -> AllocationAlignment {
    if use_allocation_alignment_heap_number {
        if instance_type == InstanceTypeClass::FixedDoubleArray {
            return AllocationAlignment::DoubleAligned;
        }
        if instance_type == InstanceTypeClass::HeapNumber {
            return AllocationAlignment::DoubleUnaligned;
        }
    }
    if in_shared_space && wasm_shared {
        if instance_type == InstanceTypeClass::WasmStruct {
            return AllocationAlignment::DoubleAligned;
        }
        if instance_type == InstanceTypeClass::WasmArray {
            return AllocationAlignment::DoubleUnaligned;
        }
    }
    AllocationAlignment::TaggedAligned
}

/// Длина заполняемых полей Struct: (размер >> 3) − 1 с проверкой кратности.
pub fn struct_field_length_of(size: i32) -> i32 {
    assert!(size >= 8 && size % 8 == 0, "NewStructInternal: размер кратен слову и не меньше заголовка");
    (size >> 3) - 1
}

/// Слово инициализации полей Struct.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum StructFieldInit {
    /// Поля заполняются undefined.
    Undefined {
        /// Слово undefined.
        word: usize,
    },
    /// Debug-режим: поля затираются отладочным значением.
    DebugZap {
        /// Отладочное слово.
        word: usize,
    },
    /// Ничего не пишется (caller инициализирует сам).
    Nothing,
}

/// Режим MemsetTagged полей NewStructInternal: инициализация undefined,
/// иначе debug-zap при DEBUG.
pub fn struct_field_init_of(initialize_fields: bool, debug_bool: bool, undefined_word: usize, debug_zap_word: usize) -> StructFieldInit {
    if initialize_fields {
        StructFieldInit::Undefined { word: undefined_word }
    } else if debug_bool {
        StructFieldInit::DebugZap { word: debug_zap_word }
    } else {
        StructFieldInit::Nothing
    }
}

#[cfg(test)]
mod tests {
    use super::super::lab_alloc::AllocationAlignment;
    use super::super::struct_alignment::*;

    /// Проверяет RequiredAlignment по веткам эталона.
    #[test]
    fn required_alignment_branches() {
        // Флаг выравнивания HeapNumber выключен в R0: обычные типы tagged.
        assert_eq!(
            required_alignment_of(false, false, false, InstanceTypeClass::HeapNumber),
            AllocationAlignment::TaggedAligned
        );
        // При включённом флаге FixedDoubleArray и HeapNumber выравниваются.
        assert_eq!(
            required_alignment_of(true, false, false, InstanceTypeClass::FixedDoubleArray),
            AllocationAlignment::DoubleAligned
        );
        assert_eq!(
            required_alignment_of(true, false, false, InstanceTypeClass::HeapNumber),
            AllocationAlignment::DoubleUnaligned
        );
        // Общие Wasm-объекты при wasm_shared.
        assert_eq!(
            required_alignment_of(false, true, true, InstanceTypeClass::WasmStruct),
            AllocationAlignment::DoubleAligned
        );
        assert_eq!(
            required_alignment_of(false, true, true, InstanceTypeClass::WasmArray),
            AllocationAlignment::DoubleUnaligned
        );
        assert_eq!(
            required_alignment_of(false, true, false, InstanceTypeClass::WasmStruct),
            AllocationAlignment::TaggedAligned
        );
        assert_eq!(
            required_alignment_of(false, false, true, InstanceTypeClass::WasmStruct),
            AllocationAlignment::TaggedAligned
        );
        assert_eq!(
            required_alignment_of(false, true, true, InstanceTypeClass::Other),
            AllocationAlignment::TaggedAligned
        );
    }

    /// Проверяет длину полей Struct и режим инициализации.
    #[test]
    fn struct_layout_and_init() {
        assert_eq!(struct_field_length_of(24), 2);
        assert_eq!(struct_field_length_of(8), 0);
        assert_eq!(
            struct_field_init_of(true, true, 0x4D01, 0xDEAD),
            StructFieldInit::Undefined { word: 0x4D01 }
        );
        assert_eq!(
            struct_field_init_of(false, true, 0x4D01, 0xDEAD),
            StructFieldInit::DebugZap { word: 0xDEAD }
        );
        assert_eq!(struct_field_init_of(false, false, 0x4D01, 0xDEAD), StructFieldInit::Nothing);
    }

    /// Проверяет панику невыровненного размера Struct (граница порта).
    #[test]
    #[should_panic]
    fn unaligned_struct_size_panics() {
        let _ = struct_field_length_of(12);
    }
}
