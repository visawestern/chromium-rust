//! Порт `v8/src/base/bit-field.h` эталона R0: битовые поля целых и перечислений.
//!
//! Соответствие имён: `BitField` → [`BitField`], `BitFieldUnion` →
//! [`BitFieldUnion`], алиасы `BitField8/16/64` → [`BitField8`] и другие.
//! Проверка допустимости в `encode` всегда активна (в C++ для перечислений
//! это DCHECK; для валидных значений Rust разницы нет).

use std::marker::PhantomData;

/// Значение поля, кодируемое в базовый беззнаковый тип.
pub trait BitFieldValue<U>: Copy {
    /// Преобразует значение поля в базовый тип как static_cast в C++.
    fn to_base(self) -> U;
    /// Преобразует базовое значение обратно в тип поля.
    fn from_base(value: U) -> Self;
}

macro_rules! impl_bitfield_value_int {
    ($t:ty, $u:ty) => {
        impl BitFieldValue<$u> for $t {
            /// Преобразует значение поля в базовый тип приведением.
            fn to_base(self) -> $u {
                self as $u
            }
            /// Преобразует базовое значение обратно в тип поля приведением.
            fn from_base(value: $u) -> Self {
                value as $t
            }
        }
    };
}

impl_bitfield_value_int!(u8, u8);

macro_rules! impl_bitfield_value_bool {
    ($u:ty) => {
        impl BitFieldValue<$u> for bool {
            /// Преобразует bool в базовый тип как 0 или 1.
            fn to_base(self) -> $u {
                if self { 1 } else { 0 }
            }
            /// Преобразует базовое значение обратно в bool по nonzero.
            fn from_base(value: $u) -> Self {
                value != 0
            }
        }
    };
}

impl_bitfield_value_bool!(u8);
impl_bitfield_value_bool!(u16);
impl_bitfield_value_bool!(u32);
impl_bitfield_value_bool!(u64);
impl_bitfield_value_int!(u8, u16);
impl_bitfield_value_int!(u8, u32);
impl_bitfield_value_int!(u8, u64);
impl_bitfield_value_int!(u16, u8);
impl_bitfield_value_int!(u16, u16);
impl_bitfield_value_int!(u16, u32);
impl_bitfield_value_int!(u16, u64);
impl_bitfield_value_int!(u32, u8);
impl_bitfield_value_int!(u32, u16);
impl_bitfield_value_int!(u32, u32);
impl_bitfield_value_int!(u32, u64);
impl_bitfield_value_int!(u64, u8);
impl_bitfield_value_int!(u64, u16);
impl_bitfield_value_int!(u64, u32);
impl_bitfield_value_int!(u64, u64);
impl_bitfield_value_int!(i8, u8);
impl_bitfield_value_int!(i8, u16);
impl_bitfield_value_int!(i8, u32);
impl_bitfield_value_int!(i8, u64);
impl_bitfield_value_int!(i16, u8);
impl_bitfield_value_int!(i16, u16);
impl_bitfield_value_int!(i16, u32);
impl_bitfield_value_int!(i16, u64);
impl_bitfield_value_int!(i32, u8);
impl_bitfield_value_int!(i32, u16);
impl_bitfield_value_int!(i32, u32);
impl_bitfield_value_int!(i32, u64);
impl_bitfield_value_int!(i64, u8);
impl_bitfield_value_int!(i64, u16);
impl_bitfield_value_int!(i64, u32);
impl_bitfield_value_int!(i64, u64);
impl_bitfield_value_int!(usize, u32);
impl_bitfield_value_int!(usize, u64);

/// Спецификация битового поля: сдвиг, размер и маска базового типа.
pub trait FieldSpec {
    /// Базовый беззнаковый тип поля.
    type Base;
    /// Сдвиг поля.
    const SHIFT: u32;
    /// Размер поля в битах.
    const SIZE: u32;
    /// Маска поля в базовом типе.
    const MASK: Self::Base;
}

/// Битовое поле типа `T` со сдвигом SHIFT и размером SIZE в базовом `U`.
pub struct BitField<T, U, const SHIFT: u32, const SIZE: u32> {
    _phantom: PhantomData<fn() -> (T, U)>,
}

macro_rules! impl_bit_field {
    ($u:ty, $bits:literal) => {
        impl<T, const SHIFT: u32, const SIZE: u32> BitField<T, $u, SHIFT, SIZE>
        where
            T: BitFieldValue<$u>,
        {
            /// Сдвиг поля.
            pub const SHIFT: u32 = SHIFT;
            /// Размер поля в битах.
            pub const SIZE: u32 = SIZE;
            /// Маска поля.
            pub const MASK: $u = {
                assert!(SHIFT < $bits);
                assert!(SIZE < $bits);
                assert!(SHIFT + SIZE <= $bits);
                assert!(SIZE > 0);
                (((1u128 << SHIFT) << SIZE) - (1u128 << SHIFT)) as $u
            };
            /// Старший использованный бит поля.
            pub const LAST_USED_BIT: u32 = SHIFT + SIZE - 1;
            /// Число значений поля.
            pub const NUM_VALUES: $u = (1u128 << SIZE) as $u;
            /// Максимальное значение поля.
            pub const MAX: $u = Self::NUM_VALUES - 1;

            /// Проверяет, укладывается ли значение в поле.
            pub fn is_valid(value: T) -> bool {
                (value.to_base() & !Self::MAX) == 0
            }

            /// Кодирует значение в базовый тип со сдвигом поля.
            pub fn encode(value: T) -> $u {
                assert!(Self::is_valid(value), "значение не укладывается в битовое поле");
                value.to_base() << SHIFT
            }

            /// Обновляет поле в предыдущем значении, сохраняя остальные биты.
            pub fn update(previous: $u, value: T) -> $u {
                (previous & !Self::MASK) | Self::encode(value)
            }

            /// Извлекает поле из базового значения.
            pub fn decode(value: $u) -> T {
                T::from_base((value & Self::MASK) >> SHIFT)
            }
        }

        impl<T, const SHIFT: u32, const SIZE: u32> FieldSpec for BitField<T, $u, SHIFT, SIZE>
        where
            T: BitFieldValue<$u>,
        {
            type Base = $u;
            const SHIFT: u32 = SHIFT;
            const SIZE: u32 = SIZE;
            const MASK: $u = BitField::<T, $u, SHIFT, SIZE>::MASK;
        }
    };
}

impl_bit_field!(u8, 8);
impl_bit_field!(u16, 16);
impl_bit_field!(u32, 32);
impl_bit_field!(u64, 64);

/// Поле в 8-битном базовом типе.
pub type BitField8<T, const SHIFT: u32, const SIZE: u32> = BitField<T, u8, SHIFT, SIZE>;
/// Поле в 16-битном базовом типе.
pub type BitField16<T, const SHIFT: u32, const SIZE: u32> = BitField<T, u16, SHIFT, SIZE>;
/// Поле в 64-битном базовом типе.
pub type BitField64<T, const SHIFT: u32, const SIZE: u32> = BitField<T, u64, SHIFT, SIZE>;

/// Объединение двух непересекающихся линейных полей (только маски, как в C++).
pub struct BitFieldUnion<A, B>
where
    A: FieldSpec,
    B: FieldSpec<Base = A::Base>,
{
    _phantom: PhantomData<fn() -> (A, B)>,
}

/// База объединения с операцией объединения масок (не const из-за ограничений Rust).
pub trait MaskUnion: Copy {
    /// Объединяет две маски полей.
    fn mask_union(self, other: Self) -> Self;
}

macro_rules! impl_mask_union {
    ($u:ty) => {
        impl MaskUnion for $u {
            /// Объединяет две маски полей побитовым ИЛИ.
            fn mask_union(self, other: Self) -> Self {
                self | other
            }
        }
    };
}

impl_mask_union!(u8);
impl_mask_union!(u16);
impl_mask_union!(u32);
impl_mask_union!(u64);

impl<A, B> BitFieldUnion<A, B>
where
    A: FieldSpec,
    B: FieldSpec<Base = A::Base>,
    A::Base: MaskUnion,
{
    /// Младший сдвиг обоих полей.
    pub const SHIFT: u32 = if A::SHIFT < B::SHIFT { A::SHIFT } else { B::SHIFT };
    /// Полный размер от младшего сдвига до конца полей.
    pub const SIZE: u32 =
        A::SIZE + B::SIZE + ((if A::SHIFT > B::SHIFT { A::SHIFT } else { B::SHIFT }) - Self::SHIFT);

    /// Объединённая маска полей.
    pub fn mask() -> A::Base {
        A::MASK.mask_union(B::MASK)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Проверяет кодирование, извлечение и обновление полей по семантике эталона.
    #[test]
    fn encode_decode_update() {
        type Mode = BitField<u32, u32, 4, 2>;
        assert_eq!(Mode::MASK, 0b110000);
        assert_eq!(Mode::encode(2), 0b10_0000);
        assert_eq!(Mode::decode(0b10_0000), 2);
        assert_eq!(Mode::update(0b1111_0000, 1), 0b1101_0000);
        assert!(Mode::is_valid(3));
        assert!(!Mode::is_valid(4));
        type Flag = BitField<bool, u32, 0, 1>;
        assert!(Flag::decode(Flag::encode(true)));
        assert!(!Flag::decode(Flag::encode(false)));
        type Wide = BitField64<u64, 60, 3>;
        assert_eq!(Wide::decode(Wide::encode(5)), 5);
        type Union = BitFieldUnion<Mode, Flag>;
        assert_eq!(Union::SHIFT, 0);
        assert_eq!(Union::mask(), 0b110001);
        assert_eq!(Union::SIZE, 7);
    }

    /// Проверяет, что encode отклоняет слишком большие значения.
    #[test]
    #[should_panic(expected = "не укладывается в битовое поле")]
    fn encode_rejects_overflow() {
        type Mode = BitField<u32, u32, 4, 2>;
        let _ = Mode::encode(4);
    }
}
