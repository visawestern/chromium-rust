//! Порт `v8/src/base/bounds.h` эталона R0: проверки попадания в диапазоны
//! одним сравнением после вычитания в беззнаковом типе.
//!
//! Соответствие имён: `IsInRange` → [`is_in_range`], `IsInHalfOpenRange` →
//! [`is_in_half_open_range`], `IsInBounds` → [`is_in_bounds`],
//! `ClampToBounds` → [`clamp_to_bounds`]. Смешанные ширины оригинала
//! (`sizeof(U) <= sizeof(T)`) выражаются трейтом [`CastToUnsigned`];
//! перечисления эталона могут реализовать [`BoundsInt`] вручную.

use std::ops::Sub;

/// Беззнаковое целое с вычитанием по модулю 2^n для проверок диапазонов.
pub trait UnsignedSub: Copy + PartialOrd {
    /// Вычитает по модулю ширины типа, как беззнаковая арифметика C++.
    fn sub_wrapping(self, rhs: Self) -> Self;
}

macro_rules! impl_unsigned_sub {
    ($($t:ty),+) => {
        $(
            impl UnsignedSub for $t {
                /// Вычитает по модулю ширины типа.
                fn sub_wrapping(self, rhs: Self) -> Self {
                    self.wrapping_sub(rhs)
                }
            }
        )*
    };
}

impl_unsigned_sub!(u8, u16, u32, u64, u128, usize);

/// Целое значение диапазона с единственным беззнаковым типом той же ширины.
pub trait BoundsInt: Copy + PartialOrd {
    /// Беззнаковый тип той же ширины (`make_unsigned_t` в эталоне).
    type Unsigned: UnsignedSub;
    /// Преобразует значение в беззнаковый тип приведением как static_cast.
    fn to_unsigned(self) -> Self::Unsigned;
}

macro_rules! impl_bounds_int {
    ($($t:ty => $u:ty),+) => {
        $(
            impl BoundsInt for $t {
                /// Беззнаковый тип той же ширины.
                type Unsigned = $u;
                /// Преобразует значение в беззнаковый тип приведением.
                fn to_unsigned(self) -> $u {
                    self as $u
                }
            }
        )*
    };
}

impl_bounds_int!(
    u8 => u8, u16 => u16, u32 => u32, u64 => u64, u128 => u128, usize => usize,
    i8 => u8, i16 => u16, i32 => u32, i64 => u64, i128 => u128, isize => usize
);

/// Приведение значения к беззнаковому типу чужой ширины как static_cast.
pub trait CastToUnsigned<U>: Copy {
    /// Преобразует значение в беззнаковый тип `U` приведением.
    fn cast_to_unsigned(self) -> U;
}

macro_rules! impl_cast_to_unsigned {
    ($u:ty; $($t:ty),+) => {
        $(
            impl CastToUnsigned<$u> for $t {
                /// Преобразует значение в беззнаковый тип приведением.
                fn cast_to_unsigned(self) -> $u {
                    self as $u
                }
            }
        )*
    };
}

impl_cast_to_unsigned!(u8; i8, i16, i32, i64, i128, isize, u8, u16, u32, u64, u128, usize);
impl_cast_to_unsigned!(u16; i8, i16, i32, i64, i128, isize, u8, u16, u32, u64, u128, usize);
impl_cast_to_unsigned!(u32; i8, i16, i32, i64, i128, isize, u8, u16, u32, u64, u128, usize);
impl_cast_to_unsigned!(u64; i8, i16, i32, i64, i128, isize, u8, u16, u32, u64, u128, usize);
impl_cast_to_unsigned!(u128; i8, i16, i32, i64, i128, isize, u8, u16, u32, u64, u128, usize);
impl_cast_to_unsigned!(usize; i8, i16, i32, i64, i128, isize, u8, u16, u32, u64, u128, usize);

/// Проверяет попадание в замкнутый диапазон [lower, higher] одним сравнением.
///
/// Вход: `value`; `lower`; `higher` при нижняя граница не выше верхней
/// (в эталоне DCHECK; здесь debug_assert).
/// Выход: true при lower <= value <= higher в беззнаковом вычитании.
/// Зависимости: [`BoundsInt`], [`CastToUnsigned`]. Побочные эффекты: нет.
pub fn is_in_range<T, U>(value: T, lower: U, higher: U) -> bool
where
    T: BoundsInt,
    U: Copy + PartialOrd + CastToUnsigned<T::Unsigned>,
{
    debug_assert!(lower <= higher);
    let lo = lower.cast_to_unsigned();
    let hi = higher.cast_to_unsigned();
    value.to_unsigned().sub_wrapping(lo) <= hi.sub_wrapping(lo)
}

/// Проверяет попадание в полуоткрытый диапазон [lower, higher).
///
/// Вход: `value`; `lower`; `higher` при lower <= higher (debug_assert).
/// Выход: true при lower <= value < higher.
/// Зависимости: [`BoundsInt`], [`CastToUnsigned`]. Побочные эффекты: нет.
pub fn is_in_half_open_range<T, U>(value: T, lower: U, higher: U) -> bool
where
    T: BoundsInt,
    U: Copy + PartialOrd + CastToUnsigned<T::Unsigned>,
{
    debug_assert!(lower <= higher);
    let lo = lower.cast_to_unsigned();
    let hi = higher.cast_to_unsigned();
    value.to_unsigned().sub_wrapping(lo) < hi.sub_wrapping(lo)
}

/// Адресная форма замкнутого диапазона (перегрузка для указателей в эталоне).
///
/// Вход: `value`; `lower`; `higher` — адреса как числа.
/// Выход: true при попадании в диапазон.
/// Зависимости: [`is_in_range`]. Побочные эффекты: нет.
pub fn is_in_range_address(value: usize, lower: usize, higher: usize) -> bool {
    is_in_range(value, lower, higher)
}

/// Проверяет, что отрезок [index, index+length) лежит в [0, max).
///
/// Вход: `index`; `length`; `max` — беззнаковые значения.
/// Выход: true при укладывании отрезка; работает при переполнении суммы.
/// Зависимости: нет. Побочные эффекты: нет.
pub fn is_in_bounds<T>(index: T, length: T, max: T) -> bool
where
    T: Copy + PartialOrd + Sub<Output = T>,
{
    length <= max && index <= (max - length)
}

/// Проверяет отрезок и при выходе за границу обрезает длину до допустимой.
///
/// Вход: `index`; `length` — изменяемая длина; `max`.
/// Выход: true, если отрезок был в границах; при index > max длина становится 0.
/// Зависимости: нет. Побочные эффекты: изменяет `length` при обрезке.
pub fn clamp_to_bounds<T>(index: T, length: &mut T, max: T) -> bool
where
    T: Copy + PartialOrd + Sub<Output = T> + Default,
{
    if index > max {
        *length = T::default();
        return false;
    }
    let avail = max - index;
    let oob = *length > avail;
    if oob {
        *length = avail;
    }
    !oob
}

#[cfg(test)]
mod tests {
    use super::super::bounds::{clamp_to_bounds, is_in_bounds, is_in_half_open_range, is_in_range, is_in_range_address};

    /// Проверяет замкнутый диапазон, включая отрицательные границы и нижнюю границу.
    #[test]
    fn range_closed() {
        assert!(is_in_range(5i32, 0i32, 10i32));
        assert!(is_in_range(0i32, 0i32, 10i32));
        assert!(is_in_range(10i32, 0i32, 10i32));
        assert!(!is_in_range(11i32, 0i32, 10i32));
        assert!(!is_in_range(-1i32, 0i32, 10i32));
        assert!(is_in_range(-5i32, -5i32, 5i32));
        assert!(!is_in_range(-6i32, -5i32, 5i32));
        assert!(!is_in_range(0u32, 1u32, 10u32));
        assert!(is_in_range(5i64, 0i32, 10i32));
        assert!(is_in_range(5u64, 0u32, 10u32));
        assert!(!is_in_range(50u64, 0u32, 10u32));
    }

    /// Проверяет полуоткрытый диапазон и адресный вариант.
    #[test]
    fn range_half_open_and_address() {
        assert!(is_in_half_open_range(9i32, 0i32, 10i32));
        assert!(!is_in_half_open_range(10i32, 0i32, 10i32));
        assert!(is_in_half_open_range(0i32, 0i32, 10i32));
        assert!(is_in_range_address(0x1005usize, 0x1000, 0x1010));
        // Адресная форма в эталоне делегирует в замкнутый IsInRange.
        assert!(is_in_range_address(0x1010usize, 0x1000, 0x1010));
        assert!(!is_in_range_address(0x1011usize, 0x1000, 0x1010));
    }

    /// Проверяет границы отрезка и обрезку длины, включая переполнение суммы.
    #[test]
    fn bounds_and_clamp() {
        assert!(is_in_bounds(3usize, 4, 10));
        assert!(!is_in_bounds(8usize, 4, 10));
        assert!(!is_in_bounds(usize::MAX - 1, 2, usize::MAX));
        assert!(is_in_bounds(0usize, usize::MAX, usize::MAX));
        assert!(is_in_bounds(5usize, 0, 5));
        let mut len = 4usize;
        assert!(!clamp_to_bounds(8, &mut len, 10));
        assert_eq!(len, 2);
        let mut len2 = 4usize;
        assert!(clamp_to_bounds(3, &mut len2, 10));
        assert_eq!(len2, 4);
        let mut len3 = 4usize;
        assert!(!clamp_to_bounds(11, &mut len3, 10));
        assert_eq!(len3, 0);
    }
}
