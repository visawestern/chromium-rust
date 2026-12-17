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

    /// Значение-ссылка из непрозрачного адреса слота handle вызывающего
    /// слоя (IndirectHandle<Object> эталона; разыменование остаётся
    /// вызывающему).
    pub fn from_ref(handle_address: usize, type_of: ValueType) -> Self {
        assert!(type_of.is_ref(), "WasmValue: ссылочный тип для from_ref");
        Self::from_bytes_of(type_of, &handle_address.to_ne_bytes())
    }

    /// Адрес слота handle ссылочного значения (to_ref эталона без
    /// разыменования).
    pub fn to_ref_address(&self) -> usize {
        assert!(self.type_of.is_ref(), "WasmValue: to_ref только для ссылки");
        let mut bytes = [0u8; std::mem::size_of::<usize>()];
        bytes.copy_from_slice(&self.bit_pattern[..std::mem::size_of::<usize>()]);
        usize::from_ne_bytes(bytes)
    }

    /// Значение указателя: u64 на 64-битной цели, u32 иначе (ForUintPtr).
    pub fn for_uint_ptr(value: usize) -> Self {
        if std::mem::size_of::<usize>() == 8 {
            Self::from_u64(value as u64)
        } else {
            Self::from_u32(value as u32)
        }
    }

    /// Текстовое представление значения (to_string эталона): десятичные
    /// целые, float-формат %f, f16 через конверсию в f32, hex SIMD;
    /// ссылки и sentinel остаются вызывающему слою.
    fn text(&self) -> std::string::String {
        if self.type_of.is_numeric() {
            let kind = self.type_of.numeric_kind();
            if kind.raw() == NumericKind::K_I8.raw() {
                return self.to_i8().to_string();
            }
            if kind.raw() == NumericKind::K_I16.raw() {
                return self.to_i16().to_string();
            }
            if kind.raw() == NumericKind::K_I32.raw() {
                return self.to_i32().to_string();
            }
            if kind.raw() == NumericKind::K_I64.raw() {
                return self.to_i64().to_string();
            }
            if kind.raw() == NumericKind::K_F16.raw() {
                return format!("{:.6}", fp16_to_fp32(self.to_f16()));
            }
            if kind.raw() == NumericKind::K_F32.raw() {
                return format!("{:.6}", self.to_f32());
            }
            if kind.raw() == NumericKind::K_F64.raw() {
                return format!("{:.6}", self.to_f64());
            }
            assert!(
                kind.raw() == NumericKind::K_S128.raw(),
                "WasmValue: известный числовой вид"
            );
            // Эталон печатает байты от старшего к младшему (на little-endian
            // разворачивает шаблон) как hex.
            let mut result = std::string::String::from("0x");
            for step in 0..Self::BIT_PATTERN_SIZE {
                let index = if cfg!(target_endian = "little") {
                    Self::BIT_PATTERN_SIZE - 1 - step
                } else {
                    step
                };
                result.push_str(&format!("{:02x}", self.bit_pattern[index]));
            }
            return result;
        }
        assert!(
            !self.type_of.is_ref(),
            "WasmValue: to_string ссылки у вызывающего слоя"
        );
        panic!("WasmValue: to_string sentinel-типа")
    }

    /// Все байты представления нулевые (zero_byte_representation эталона).
    pub fn zero_byte_representation(&self) -> bool {
        assert!(self.type_of.is_numeric(), "WasmValue: нулевые байты для numeric");
        let byte_count = super::wasm_struct_type::numeric_value_kind_size_of(self.type_of);
        let zero_count = self.bit_pattern[..byte_count as usize]
            .iter()
            .filter(|byte| **byte == 0)
            .count();
        zero_count as u32 == byte_count
    }

    /// Записывает хвостовой байт шаблона (только для тестов).
    #[doc(hidden)]
    pub fn set_tail_for_testing(&mut self, value: u8) {
        self.bit_pattern[Self::BIT_PATTERN_SIZE - 1] = value;
    }
}

impl std::fmt::Display for WasmValue {
    /// Текстовое представление (to_string эталона через Display).
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str(&self.text())
    }
}

impl Default for WasmValue {
    /// Значение void.
    fn default() -> Self {
        Self::void()
    }
}

impl PartialEq for WasmValue {
    /// Равенство типа и битового шаблона: для ссылок сравнивается
    /// представление handle, для числовых — байты размера типа.
    fn eq(&self, other: &Self) -> bool {
        if self.type_of != other.type_of {
            return false;
        }
        let size = if self.type_of.is_ref() {
            std::mem::size_of::<usize>()
        } else {
            value_kind_size(self.type_of)
        };
        self.bit_pattern[..size] == other.bit_pattern[..size]
    }
}

impl Eq for WasmValue {}

/// IEEE half (fp16) в f32: классический алгоритм нормализации и
/// денормализации.
fn fp16_to_fp32(h: u16) -> f32 {
    let w = u32::from(h) << 16;
    let sign = w & 0x8000_0000;
    let two_w = w + w;
    let exp_offset = 0xE0u32 << 23;
    // 0x1.0p-112f.
    let exp_scale = f32::from_bits(0x0780_0000);
    let normalized_value = f32::from_bits((two_w >> 4) + exp_offset) * exp_scale;
    let magic_mask = 126u32 << 23;
    let magic_bias = 0.5f32;
    let denormalized_value = f32::from_bits((two_w >> 17) | magic_mask) - magic_bias;
    let denormalized_cutoff = 1u32 << 27;
    let result = sign
        | if two_w < denormalized_cutoff {
            denormalized_value.to_bits()
        } else {
            normalized_value.to_bits()
        };
    f32::from_bits(result)
}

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

    /// Проверяет ForUintPtr: тип по ширине указателя.
    #[test]
    fn for_uint_ptr() {
        let value = WasmValue::for_uint_ptr(0x1234);
        if std::mem::size_of::<usize>() == 8 {
            assert_eq!(value.type_of(), ValueType::primitive(NumericKind::K_I64));
            assert_eq!(value.to_u64(), 0x1234);
        } else {
            assert_eq!(value.type_of(), ValueType::primitive(NumericKind::K_I32));
            assert_eq!(value.to_u32(), 0x1234);
        }
    }

    /// Проверяет to_string: десятичные числа, float-формат %f, f16 и hex
    /// SIMD.
    #[test]
    fn to_string_values() {
        assert_eq!(WasmValue::from_i32(-5).to_string(), "-5");
        assert_eq!(WasmValue::from_i64(12).to_string(), "12");
        assert_eq!(WasmValue::from_f32(1.5).to_string(), "1.500000");
        assert_eq!(WasmValue::from_f64(-2.0).to_string(), "-2.000000");
        // f16 0x3C00 = 1.0.
        assert_eq!(WasmValue::from_f16(0x3C00).to_string(), "1.000000");
        assert_eq!(WasmValue::from_f16(0x0000).to_string(), "0.000000");
        let mut pattern = [0u8; 16];
        pattern[0] = 0xAB;
        pattern[1] = 0x0F;
        let expected = format!(
            "0x{}",
            pattern
                .iter()
                .rev()
                .map(|byte| format!("{byte:02x}"))
                .collect::<String>()
        );
        assert_eq!(WasmValue::from_s128(pattern).to_string(), expected);
    }

    /// Проверяет панику to_string для ссылки (handle у вызывающего слоя).
    #[test]
    #[should_panic]
    fn to_string_ref_panics() {
        let reference = WasmValue::from_raw_bytes(
            &[0u8; 4],
            ValueType::generic(
                super::super::wasm_value_type::GenericKind::K_ANY,
                super::super::wasm_value_type::Nullability::Nullable,
                super::super::wasm_value_type::SharedFlag::Unshared,
            ),
        );
        let _ = reference.to_string();
    }

    /// Проверяет нулевое байтовое представление.
    #[test]
    fn zero_bytes() {
        assert!(WasmValue::from_i32(0).zero_byte_representation());
        assert!(!WasmValue::from_i32(1).zero_byte_representation());
        assert!(WasmValue::from_f64(0.0).zero_byte_representation());
        // -0.0 имеет знаковый бит: не все байты нулевые.
        assert!(!WasmValue::from_f64(-0.0).zero_byte_representation());
    }

    /// Проверяет ссылочное значение: адрес слота handle, равенство по нему.
    #[test]
    fn reference_values() {
        let any_ref = ValueType::generic(
            super::super::wasm_value_type::GenericKind::K_ANY,
            super::super::wasm_value_type::Nullability::Nullable,
            super::super::wasm_value_type::SharedFlag::Unshared,
        );
        let value = WasmValue::from_ref(0x1000, any_ref);
        assert_eq!(value.type_of(), any_ref);
        assert_eq!(value.to_ref_address(), 0x1000);
        assert_eq!(value, WasmValue::from_ref(0x1000, any_ref));
        assert_ne!(value, WasmValue::from_ref(0x2000, any_ref));
        // Тип отличается: не равны даже при совпадении байтов.
        let eq_ref = ValueType::generic(
            super::super::wasm_value_type::GenericKind::K_EQ,
            super::super::wasm_value_type::Nullability::Nullable,
            super::super::wasm_value_type::SharedFlag::Unshared,
        );
        assert_ne!(value, WasmValue::from_ref(0x1000, eq_ref));
    }

    /// DCHECK: from_ref только для ссылочного типа.
    #[test]
    #[should_panic]
    fn from_ref_numeric_panics() {
        let _ = WasmValue::from_ref(0x1000, ValueType::primitive(NumericKind::K_I32));
    }

    /// DCHECK: адрес ссылки только у ссылочного значения.
    #[test]
    #[should_panic]
    fn to_ref_address_numeric_panics() {
        let _ = WasmValue::from_i32(1).to_ref_address();
    }

    /// Проверяет умолчание: void с нулевым шаблоном.
    #[test]
    fn default_void() {
        let value = WasmValue::default();
        assert!(value.type_of().is_void());
        assert_eq!(WasmValue::BIT_PATTERN_SIZE, 16);
    }
}
