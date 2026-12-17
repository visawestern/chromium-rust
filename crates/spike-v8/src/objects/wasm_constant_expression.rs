//! `wasm::ConstantExpression` (`constant-expression.h`) эталона R0:
//! упакованное 64-битное константное выражение.
//!
//! Вход: значения i32/ref.func/ref.null или смещение и длина wire-байтов.
//! Выход: вид, флаг задания и значение по виду.
//! Зависимости: [`super::wasm_module_primitives`].
//! Побочные эффекты: нет.
//! Оценка выражения (EvaluateConstantExpression) остаётся вызывающему
//! слою; HeapType моделируется сырым 32-битным значением.
//! Безопасности: unsafe нет.


use super::wasm_module_primitives::WireBytesRef;

/// Сдвиг поля значения.
const K_VALUE_SHIFT: u32 = 0;
/// Биты поля значения.
const K_VALUE_BITS: u32 = 32;
/// Сдвиг поля смещения.
const K_OFFSET_SHIFT: u32 = 0;
/// Биты поля смещения.
const K_OFFSET_BITS: u32 = 30;
/// Сдвиг поля длины.
const K_LENGTH_SHIFT: u32 = 30;
/// Биты поля длины.
const K_LENGTH_BITS: u32 = 30;
/// Сдвиг поля вида.
const K_KIND_SHIFT: u32 = 60;
/// Биты поля вида.
const K_KIND_BITS: u32 = 3;

/// Вид константного выражения (ConstantExpression::Kind эталона).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[repr(u64)]
pub enum ConstantExpressionKind {
    /// Пусто.
    Empty = 0,
    /// i32-константа.
    I32Const = 1,
    /// ref.null heap-типа.
    RefNull = 2,
    /// ref.func индекса.
    RefFunc = 3,
    /// Wire-байты выражения.
    WireBytesRef = 4,
}

impl ConstantExpressionKind {
    /// Вид из сырого поля; неизвестное значение паникует.
    const fn from_raw(raw: u64) -> Self {
        match raw {
            0 => Self::Empty,
            1 => Self::I32Const,
            2 => Self::RefNull,
            3 => Self::RefFunc,
            4 => Self::WireBytesRef,
            _ => panic!("ConstantExpression: неизвестный вид"),
        }
    }
}

/// Кодирует значение в поле заданного сдвига/размера.
const fn encode(value: u64, shift: u32, bits: u32) -> u64 {
    (value & ((1u64 << bits) - 1)) << shift
}

/// Декодирует поле.
const fn decode(field: u64, shift: u32, bits: u32) -> u64 {
    (field >> shift) & ((1u64 << bits) - 1)
}

/// Константное выражение (ConstantExpression эталона): 8 байт.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct ConstantExpression {
    bit_field: u64,
}

impl ConstantExpression {
    /// Пустое выражение.
    pub const fn empty() -> Self {
        Self { bit_field: 0 }
    }

    /// Значение из готового поля.
    const fn from_bits(bit_field: u64) -> Self {
        Self { bit_field }
    }

    /// i32-константа (I32Const эталона).
    pub const fn i32_const(value: i32) -> Self {
        Self::from_bits(
            encode(value as u32 as u64, K_VALUE_SHIFT, K_VALUE_BITS)
                | encode(ConstantExpressionKind::I32Const as u64, K_KIND_SHIFT, K_KIND_BITS),
        )
    }

    /// ref.func по индексу (RefFunc эталона).
    pub const fn ref_func(index: u32) -> Self {
        Self::from_bits(
            encode(index as u64, K_VALUE_SHIFT, K_VALUE_BITS)
                | encode(ConstantExpressionKind::RefFunc as u64, K_KIND_SHIFT, K_KIND_BITS),
        )
    }

    /// ref.null по сырым битам heap-типа (RefNull эталона).
    pub const fn ref_null(type_raw: u32) -> Self {
        Self::from_bits(
            encode(type_raw as u64, K_VALUE_SHIFT, K_VALUE_BITS)
                | encode(ConstantExpressionKind::RefNull as u64, K_KIND_SHIFT, K_KIND_BITS),
        )
    }

    /// Wire-байты выражения (WireBytes эталона): смещение и длина по 30 бит.
    pub const fn wire_bytes(offset: u32, length: u32) -> Self {
        assert!(
            (offset as u64) < (1u64 << K_OFFSET_BITS),
            "ConstantExpression: смещение в 30 битах"
        );
        assert!(
            (length as u64) < (1u64 << K_LENGTH_BITS),
            "ConstantExpression: длина в 30 битах"
        );
        Self::from_bits(
            encode(offset as u64, K_OFFSET_SHIFT, K_OFFSET_BITS)
                | encode(length as u64, K_LENGTH_SHIFT, K_LENGTH_BITS)
                | encode(ConstantExpressionKind::WireBytesRef as u64, K_KIND_SHIFT, K_KIND_BITS),
        )
    }

    /// Вид выражения.
    pub const fn kind(&self) -> ConstantExpressionKind {
        ConstantExpressionKind::from_raw(decode(self.bit_field, K_KIND_SHIFT, K_KIND_BITS))
    }

    /// Задано ли выражение (вид не пустой).
    pub const fn is_set(&self) -> bool {
        !matches!(self.kind(), ConstantExpressionKind::Empty)
    }

    /// Индекс ref.func (DCHECK вида как assert).
    pub const fn index(&self) -> u32 {
        assert!(
            matches!(self.kind(), ConstantExpressionKind::RefFunc),
            "ConstantExpression: index только для ref.func"
        );
        decode(self.bit_field, K_VALUE_SHIFT, K_VALUE_BITS) as u32
    }

    /// Сырые биты heap-типа ref.null (DCHECK вида как assert).
    pub const fn type_raw(&self) -> u32 {
        assert!(
            matches!(self.kind(), ConstantExpressionKind::RefNull),
            "ConstantExpression: type только для ref.null"
        );
        decode(self.bit_field, K_VALUE_SHIFT, K_VALUE_BITS) as u32
    }

    /// Значение i32-константы (DCHECK вида как assert).
    pub const fn i32_value(&self) -> i32 {
        assert!(
            matches!(self.kind(), ConstantExpressionKind::I32Const),
            "ConstantExpression: i32_value только для i32.const"
        );
        decode(self.bit_field, K_VALUE_SHIFT, K_VALUE_BITS) as u32 as i32
    }

    /// Ссылка на wire-байты (DCHECK вида как assert).
    pub const fn wire_bytes_ref(&self) -> WireBytesRef {
        assert!(
            matches!(self.kind(), ConstantExpressionKind::WireBytesRef),
            "ConstantExpression: wire_bytes_ref только для wire-байтов"
        );
        WireBytesRef::new(
            decode(self.bit_field, K_OFFSET_SHIFT, K_OFFSET_BITS) as u32,
            decode(self.bit_field, K_LENGTH_SHIFT, K_LENGTH_BITS) as u32,
        )
    }
}

#[cfg(test)]
mod tests {
    use super::super::wasm_constant_expression::*;
    use super::super::wasm_module_primitives::WireBytesRef;

    /// Проверяет пустое выражение и i32-константу.
    #[test]
    fn i32_constant() {
        let empty = ConstantExpression::empty();
        assert_eq!(empty.kind(), ConstantExpressionKind::Empty);
        assert!(!empty.is_set());
        let value = ConstantExpression::i32_const(-7);
        assert_eq!(value.kind(), ConstantExpressionKind::I32Const);
        assert!(value.is_set());
        assert_eq!(value.i32_value(), -7);
    }

    /// Проверяет ссылочные варианты: ref.func и ref.null.
    #[test]
    fn reference_constants() {
        let function = ConstantExpression::ref_func(42);
        assert_eq!(function.kind(), ConstantExpressionKind::RefFunc);
        assert_eq!(function.index(), 42);
        let null = ConstantExpression::ref_null(0x1234);
        assert_eq!(null.kind(), ConstantExpressionKind::RefNull);
        assert_eq!(null.type_raw(), 0x1234);
    }

    /// Проверяет wire-bytes вариант: смещение и длина.
    #[test]
    fn wire_bytes_constant() {
        let wire = ConstantExpression::wire_bytes(5, 9);
        assert_eq!(wire.kind(), ConstantExpressionKind::WireBytesRef);
        assert_eq!(wire.wire_bytes_ref(), WireBytesRef::new(5, 9));
    }

    /// Проверяет DCHECK поля кодировки в wire-bytes.
    #[test]
    #[should_panic]
    fn wire_bytes_too_large_panics() {
        let _ = ConstantExpression::wire_bytes(1 << 30, 1);
    }

    /// Проверяет DCHECK вида у несоответствующего аксессора.
    #[test]
    #[should_panic]
    fn wrong_kind_accessor_panics() {
        let _ = ConstantExpression::empty().index();
    }

    /// Проверяет компактность представления (не больше 8 байт).
    #[test]
    fn compact() {
        assert_eq!(std::mem::size_of::<ConstantExpression>(), 8);
    }
}
