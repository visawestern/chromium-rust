//! `wasm::WasmValue` (`wasm-value.h`) эталона R0: числовое значение wasm
//! с типом и 16-байтным битовым шаблоном.
//!
//! Вход: числовые значения или сырые байты и ValueType.
//! Выход: доступы к значению с DCHECK типа, равенство, Packed, CopyTo.
//! Зависимости: [`super::wasm_value_type`].
//! Побочные эффекты: нет.
//! Handle-форма (ссылки, to_ref, IndirectHandle) остаётся слою кучи;
//! Simd128 моделируется 16 байтами.
//! Безопасности: unsafe нет.


use super::wasm_value_type::{NumericKind, ValueType};

/// Числовая модель WasmValue: тип и битовый шаблон.
#[derive(Debug, Clone, Copy)]
pub struct WasmValue {
    type_of: ValueType,
    bit_pattern: [u8; Self::BIT_PATTERN_SIZE],
}

/// Размер числового значения типа (value_kind_size эталона; ссылки и void
/// не моделируются).
const fn value_kind_size(type_of: ValueType) -> usize {
    let kind = type_of.numeric_kind();
    if kind.raw() == NumericKind::K_I8.raw() {
        1
    } else if kind.raw() == NumericKind::K_I16.raw() {
        2
    } else if kind.raw() == NumericKind::K_I32.raw() {
        4
    } else if kind.raw() == NumericKind::K_I64.raw() {
        8
    } else if kind.raw() == NumericKind::K_F16.raw() {
        2
    } else if kind.raw() == NumericKind::K_F32.raw() {
        4
    } else if kind.raw() == NumericKind::K_F64.raw() {
        8
    } else {
        assert!(kind.raw() == NumericKind::K_S128.raw(), "WasmValue: известный числовой тип");
        16
    }
}

/// Макрос парных конструкторов/доступов по типу.
macro_rules! wasm_value_methods {
    ($( $ctor:ident, $getter:ident, $getter_unchecked:ident, $kind:expr, $ctype:ty ),* $(,)?) => {
        $(
            /// Конструктор значения.
            pub fn $ctor(value: $ctype) -> Self {
                Self::from_bytes_of(ValueType::primitive($kind), &value.to_ne_bytes())
            }

            /// Доступ с DCHECK типа как assert.
            pub fn $getter(&self) -> $ctype {
                assert_eq!(
                    self.type_of,
                    ValueType::primitive($kind),
                    "WasmValue: тип доступа"
                );
                self.$getter_unchecked()
            }

            /// Доступ без проверки типа.
            pub fn $getter_unchecked(&self) -> $ctype {
                let mut bytes = [0u8; std::mem::size_of::<$ctype>()];
                bytes.copy_from_slice(&self.bit_pattern[..std::mem::size_of::<$ctype>()]);
                <$ctype>::from_ne_bytes(bytes)
            }
        )*
    };
}

impl WasmValue {
    /// Размер битового шаблона (bit_pattern_ эталона).
    pub const BIT_PATTERN_SIZE: usize = 16;

    /// Значение void с нулевым шаблоном (конструктор по умолчанию).
    pub const fn void() -> Self {
        Self {
            type_of: ValueType::from_bits(super::wasm_value_type::GenericKind::K_VOID.raw()),
            bit_pattern: [0u8; Self::BIT_PATTERN_SIZE],
        }
    }

    /// Значение из байтов с типом.
    fn from_bytes_of(type_of: ValueType, bytes: &[u8]) -> Self {
        assert!(
            bytes.len() <= Self::BIT_PATTERN_SIZE,
            "WasmValue: значение помещается в шаблон"
        );
        let mut bit_pattern = [0u8; Self::BIT_PATTERN_SIZE];
        bit_pattern[..bytes.len()].copy_from_slice(bytes);
        Self { type_of, bit_pattern }
    }

    /// Значение из сырых байтов и типа (numeric): копируются байты типа.
    pub fn from_raw_bytes(raw_bytes: &[u8], type_of: ValueType) -> Self {
        assert!(type_of.is_numeric(), "WasmValue: raw bytes для numeric");
        let size = value_kind_size(type_of);
        assert!(raw_bytes.len() >= size, "WasmValue: сырых байтов достаточно");
        Self::from_bytes_of(type_of, &raw_bytes[..size])
    }

    wasm_value_methods!(
        from_i8, to_i8, to_i8_unchecked, NumericKind::K_I8, i8,
        from_i16, to_i16, to_i16_unchecked, NumericKind::K_I16, i16,
        from_i32, to_i32, to_i32_unchecked, NumericKind::K_I32, i32,
        from_u32, to_u32, to_u32_unchecked, NumericKind::K_I32, u32,
        from_i64, to_i64, to_i64_unchecked, NumericKind::K_I64, i64,
        from_u64, to_u64, to_u64_unchecked, NumericKind::K_I64, u64,
        from_f16, to_f16, to_f16_unchecked, NumericKind::K_F16, u16,
        from_f32, to_f32, to_f32_unchecked, NumericKind::K_F32, f32,
        from_f64, to_f64, to_f64_unchecked, NumericKind::K_F64, f64,
    );

    /// SIMD-значение (Simd128 моделируется 16 байтами).
    pub fn from_s128(value: [u8; 16]) -> Self {
        Self {
            type_of: ValueType::primitive(NumericKind::K_S128),
            bit_pattern: value,
        }
    }

    /// Доступ к 16 байтам SIMD (DCHECK типа как assert).
    pub fn to_s128(&self) -> [u8; 16] {
        assert_eq!(
            self.type_of,
            ValueType::primitive(NumericKind::K_S128),
            "WasmValue: тип доступа"
        );
        self.bit_pattern
    }

    /// Тип значения.
    pub const fn type_of(&self) -> ValueType {
        self.type_of
    }

    /// Упаковывает i32 в i8/i16 по типу (Packed эталона); иначе копия.
    pub fn packed(&self, packed_type: NumericKind) -> Self {
        if packed_type.raw() == NumericKind::K_I8.raw() {
            assert_eq!(
                self.type_of,
                ValueType::primitive(NumericKind::K_I32),
                "WasmValue: Packed i8 из i32"
            );
            return Self::from_i8(self.to_i32() as i8);
        }
        if packed_type.raw() == NumericKind::K_I16.raw() {
            assert_eq!(
                self.type_of,
                ValueType::primitive(NumericKind::K_I32),
                "WasmValue: Packed i16 из i32"
            );
            return Self::from_i16(self.to_i32() as i16);
        }
        *self
    }

    /// Копирует шаблон значения в выход (CopyTo эталона).
    pub fn copy_to(&self, to: &mut [u8]) {
        assert!(self.type_of.is_numeric(), "WasmValue: CopyTo для numeric");
        let size = value_kind_size(self.type_of);
        assert!(to.len() >= size, "WasmValue: выхода достаточно");
        to[..size].copy_from_slice(&self.bit_pattern[..size]);
    }

    /// Записывает хвостовой байт шаблона (только для тестов).
    #[doc(hidden)]
    pub fn set_tail_for_testing(&mut self, value: u8) {
        self.bit_pattern[Self::BIT_PATTERN_SIZE - 1] = value;
    }
}

impl Default for WasmValue {
    /// Значение void.
    fn default() -> Self {
        Self::void()
    }
}

impl PartialEq for WasmValue {
    /// Равенство типа и битового шаблона (только numeric; ссылки
    /// остаются слою кучи).
    fn eq(&self, other: &Self) -> bool {
        if self.type_of != other.type_of {
            return false;
        }
        assert!(!self.type_of.is_ref(), "WasmValue: сравнение ссылок у вызывающего слоя");
        let size = value_kind_size(self.type_of);
        self.bit_pattern[..size] == other.bit_pattern[..size]
    }
}

impl Eq for WasmValue {}

#[cfg(test)]
mod tests {
    use super::super::wasm_value::*;
    use super::super::wasm_value_type::{NumericKind, ValueType};

    /// Проверяет числовые доступы с проверкой типа.
    #[test]
    fn numeric_accessors() {
        let value = WasmValue::from_i32(42);
        assert_eq!(value.type_of(), ValueType::primitive(NumericKind::K_I32));
        assert_eq!(value.to_i32(), 42);
        assert_eq!(value.to_u32(), 42);
        let value = WasmValue::from_f64(1.5);
        assert_eq!(value.to_f64(), 1.5);
        let value = WasmValue::from_i64(-1);
        assert_eq!(value.to_u64(), u64::MAX);
        let value = WasmValue::from_f16(0x3C00);
        assert_eq!(value.to_f16(), 0x3C00);
    }

    /// Проверяет DCHECK типа у доступа.
    #[test]
    #[should_panic]
    fn wrong_type_accessor_panics() {
        let _ = WasmValue::from_f64(1.5).to_i32();
    }

    /// Проверяет равенство по типу и битовому шаблону.
    #[test]
    fn equality() {
        assert_eq!(WasmValue::from_i32(7), WasmValue::from_u32(7));
        assert_ne!(WasmValue::from_i32(7), WasmValue::from_i32(8));
        assert_ne!(WasmValue::from_i32(7), WasmValue::from_f32(7.0));
        // Разные хвостовые байты за пределами размера типа не влияют.
        let mut raw = WasmValue::from_i32(7);
        raw.set_tail_for_testing(0xFF);
        assert_eq!(raw, WasmValue::from_i32(7));
    }

    /// Проверяет создание из сырых байтов и Packed.
    #[test]
    fn from_bytes_and_packed() {
        let raw = [1u8, 2, 3, 4];
        let value = WasmValue::from_raw_bytes(&raw, ValueType::primitive(NumericKind::K_I32));
        assert_eq!(value.to_i32(), i32::from_ne_bytes(raw));
        let packed = WasmValue::from_i32(0x1234).packed(NumericKind::K_I8);
        assert_eq!(packed.type_of(), ValueType::primitive(NumericKind::K_I8));
        assert_eq!(packed.to_i8(), 0x34);
        let packed16 = WasmValue::from_i32(0x1234).packed(NumericKind::K_I16);
        assert_eq!(packed16.to_i16(), 0x1234);
        assert_eq!(WasmValue::from_i32(1).packed(NumericKind::K_I32), WasmValue::from_i32(1));
    }

    /// Проверяет умолчание: void с нулевым шаблоном.
    #[test]
    fn default_void() {
        let value = WasmValue::default();
        assert!(value.type_of().is_void());
        assert_eq!(WasmValue::BIT_PATTERN_SIZE, 16);
    }
}
