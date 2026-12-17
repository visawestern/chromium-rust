//! `WasmStringRefLiteral`, `WasmDataSegment` и `WasmElemSegment`
//! (`wasm-module.h`) эталона R0: статические сегменты модуля.
//!
//! Вход: поля из декодера.
//! Выход: структуры сегментов данных и элементов.
//! Зависимости: [`super::wasm_module_primitives`],
//! [`super::wasm_constant_expression`], [`super::wasm_value_type`].
//! Побочные эффекты: нет.
//! Копирование сегмента элементов в эталоне запрещено, перемещение
//! разрешено; в Rust структура Copy (данные маленькие).
//! Безопасности: unsafe нет.


use super::wasm_constant_expression::ConstantExpression;
use super::wasm_module_primitives::WireBytesRef;
use super::wasm_value_type::{SharedFlag, ValueType};

/// Литерал stringref (WasmStringRefLiteral эталона).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct WasmStringRefLiteral {
    /// Смещение в байтах модуля.
    pub source: WireBytesRef,
}

/// Статическое представление сегмента данных (WasmDataSegment эталона).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct WasmDataSegment {
    /// Копируется автоматически при инстанцировании.
    pub active: bool,
    /// Разделяемый ли.
    pub shared: SharedFlag,
    /// Индекс памяти (для активного).
    pub memory_index: u32,
    /// Адрес назначения (для активного).
    pub dest_addr: ConstantExpression,
    /// Смещение источника в байтах модуля.
    pub source: WireBytesRef,
}

impl WasmDataSegment {
    /// Активный/пассивный сегмент с полями.
    pub const fn new(
        active: bool,
        shared: SharedFlag,
        memory_index: u32,
        dest_addr: ConstantExpression,
        source: WireBytesRef,
    ) -> Self {
        Self {
            active,
            shared,
            memory_index,
            dest_addr,
            source,
        }
    }

    /// Пассивный сегмент для тестов (PassiveForTesting).
    pub const fn passive_for_testing() -> Self {
        Self::new(
            false,
            SharedFlag::Unshared,
            0,
            ConstantExpression::empty(),
            WireBytesRef::empty(),
        )
    }
}

/// Статус сегмента элементов (WasmElemSegment::Status эталона).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ElemSegmentStatus {
    /// Копируется автоматически при инстанцировании.
    Active,
    /// Копируется явно после инстанцирования.
    Passive,
    /// Только декларативный, никогда не копируется.
    Declarative,
}

/// Тип элементов сегмента (WasmElemSegment::ElementType эталона).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ElemElementType {
    /// Индексы функций.
    FunctionIndexElements,
    /// Выражения.
    ExpressionElements,
}

/// Статическое представление сегмента элементов (инициализатора таблицы).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct WasmElemSegment {
    /// Статус.
    pub status: ElemSegmentStatus,
    /// Разделяемый ли.
    pub shared: SharedFlag,
    /// Тип элемента.
    pub type_of: ValueType,
    /// Индекс таблицы (для активного).
    pub table_index: u32,
    /// Смещение (для активного).
    pub offset: ConstantExpression,
    /// Вид элементов.
    pub element_type: ElemElementType,
    /// Число элементов.
    pub element_count: u32,
    /// Смещение байтов элементов в модуле.
    pub elements_wire_bytes_offset: u32,
}

impl WasmElemSegment {
    /// Активный сегмент (конструктор эталона).
    pub const fn new_active(
        shared: SharedFlag,
        type_of: ValueType,
        table_index: u32,
        offset: ConstantExpression,
        element_type: ElemElementType,
        element_count: u32,
        elements_wire_bytes_offset: u32,
    ) -> Self {
        Self {
            status: ElemSegmentStatus::Active,
            shared,
            type_of,
            table_index,
            offset,
            element_type,
            element_count,
            elements_wire_bytes_offset,
        }
    }

    /// Пассивный/декларативный сегмент (DCHECK не Active как assert).
    pub const fn new_passive_or_declarative(
        status: ElemSegmentStatus,
        shared: SharedFlag,
        type_of: ValueType,
        element_type: ElemElementType,
        element_count: u32,
        elements_wire_bytes_offset: u32,
    ) -> Self {
        assert!(
            !matches!(status, ElemSegmentStatus::Active),
            "WasmElemSegment: пассивный конструктор не для Active"
        );
        Self {
            status,
            shared,
            type_of,
            table_index: 0,
            offset: ConstantExpression::empty(),
            element_type,
            element_count,
            elements_wire_bytes_offset,
        }
    }

    /// Недействительный сегмент (конструктор по умолчанию эталона).
    pub const fn invalid() -> Self {
        Self {
            status: ElemSegmentStatus::Active,
            shared: SharedFlag::Unshared,
            type_of: ValueType::from_bits(super::wasm_value_type::GenericKind::K_BOTTOM.raw()),
            table_index: 0,
            offset: ConstantExpression::empty(),
            element_type: ElemElementType::FunctionIndexElements,
            element_count: 0,
            elements_wire_bytes_offset: 0,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::super::wasm_constant_expression::ConstantExpression;
    use super::super::wasm_module_primitives::WireBytesRef;
    use super::super::wasm_segments::*;
    use super::super::wasm_value_type::{GenericKind, SharedFlag, ValueType};

    /// Проверяет сегмент данных: конструктор и пассивный тестовый.
    #[test]
    fn data_segments() {
        let active = WasmDataSegment::new(
            true,
            SharedFlag::Unshared,
            1,
            ConstantExpression::i32_const(16),
            WireBytesRef::new(4, 8),
        );
        assert!(active.active);
        assert_eq!(active.memory_index, 1);
        assert_eq!(active.dest_addr.i32_value(), 16);
        assert_eq!(active.source.end_offset(), 12);
        let passive = WasmDataSegment::passive_for_testing();
        assert!(!passive.active);
        assert_eq!(passive.memory_index, 0);
        assert!(!passive.dest_addr.is_set());
        assert!(passive.source.is_empty());
    }

    /// Проверяет активный сегмент элементов.
    #[test]
    fn elem_segment_active() {
        let segment = WasmElemSegment::new_active(
            SharedFlag::Unshared,
            ValueType::from_bits(GenericKind::K_ANY.raw()),
            2,
            ConstantExpression::i32_const(4),
            ElemElementType::ExpressionElements,
            3,
            40,
        );
        assert_eq!(segment.status, ElemSegmentStatus::Active);
        assert_eq!(segment.table_index, 2);
        assert_eq!(segment.offset.i32_value(), 4);
        assert_eq!(segment.element_type, ElemElementType::ExpressionElements);
        assert_eq!(segment.element_count, 3);
        assert_eq!(segment.elements_wire_bytes_offset, 40);
    }

    /// Проверяет пассивный/декларативный сегмент и DCHECK активного
    /// статуса в этом конструкторе.
    #[test]
    fn elem_segment_passive() {
        let segment = WasmElemSegment::new_passive_or_declarative(
            ElemSegmentStatus::Declarative,
            SharedFlag::Unshared,
            ValueType::from_bits(GenericKind::K_FUNC.raw()),
            ElemElementType::FunctionIndexElements,
            5,
            60,
        );
        assert_eq!(segment.status, ElemSegmentStatus::Declarative);
        assert_eq!(segment.table_index, 0);
        assert!(!segment.offset.is_set());
        assert_eq!(segment.element_count, 5);
    }

    /// Проверяет DCHECK: активный статус недопустим в пассивном
    /// конструкторе.
    #[test]
    #[should_panic]
    fn elem_segment_active_in_passive_ctor_panics() {
        let _ = WasmElemSegment::new_passive_or_declarative(
            ElemSegmentStatus::Active,
            SharedFlag::Unshared,
            ValueType::from_bits(GenericKind::K_FUNC.raw()),
            ElemElementType::FunctionIndexElements,
            1,
            2,
        );
    }

    /// Проверяет недействительный сегмент по умолчанию.
    #[test]
    fn elem_segment_invalid() {
        let segment = WasmElemSegment::invalid();
        assert_eq!(segment.status, ElemSegmentStatus::Active);
        assert_eq!(segment.type_of, ValueType::from_bits(GenericKind::K_BOTTOM.raw()));
        assert_eq!(segment.element_type, ElemElementType::FunctionIndexElements);
        assert_eq!(segment.element_count, 0);
        let literal = WasmStringRefLiteral {
            source: WireBytesRef::new(1, 2),
        };
        assert_eq!(literal.source.length(), 2);
    }
}
