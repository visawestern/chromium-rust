//! Порт `v8/src/base/bits.h` эталона R0: битовые операции над целыми.
//!
//! Семантика повторяет C++-шаблоны оригинала; отличия только в форме:
//! `Unsigned`/`Signed` — конкретные функции по парам типов вместо шаблонов.

/// Беззнаковые целые с битовыми операциями уровня V8 bits.h.
pub trait UnsignedBits: Copy + PartialEq + PartialOrd {
    /// Ширина типа в битах.
    const BITS: u32;
    /// Пополнение битов (CountPopulation).
    fn count_population(self) -> u32;
    /// Реверс битов (ReverseBits).
    fn reverse_bits(self) -> Self;
    /// Реверс байтов (ReverseBytes).
    fn reverse_bytes(self) -> Self;
    /// Ведущие нули внутри `bits` младших бит (CountLeadingZeros).
    fn count_leading_zeros_bits(self, bits: u32) -> u32;
    /// Хвостовые нули внутри полной ширины (CountTrailingZeros).
    fn count_trailing_zeros(self) -> u32;
    /// Хвостовые нули ненулевого значения (CountTrailingZerosNonZero).
    fn count_trailing_zeros_nonzero(self) -> u32;
    /// Является ли степень двойки (IsPowerOfTwo): положительное и один бит.
    fn is_power_of_two(self) -> bool;
    /// Показатель степени двойки (WhichPowerOfTwo); вызывающий обязан
    /// гарантировать степень двойки, иначе поведение как в C++ (неопределённое
    /// через DCHECK) — здесь возвращается trailing zeros как есть.
    fn which_power_of_two(self) -> i32;
    /// Сброс младшего бита (ClearLsb).
    fn clear_lsb(self) -> Self;
}

macro_rules! impl_unsigned_bits {
    ($t:ty, $bits:literal) => {
        impl UnsignedBits for $t {
            const BITS: u32 = $bits;

            /// Число установленных битов.
            fn count_population(self) -> u32 {
                self.count_ones()
            }

            /// Реверс порядка битов.
            fn reverse_bits(self) -> Self {
                let mut result: $t = 0;
                let mut value = self;
                for _ in 0..$bits {
                    result = (result << 1) | (value & 1);
                    value >>= 1;
                }
                result
            }

            /// Реверс порядка байтов.
            fn reverse_bytes(self) -> Self {
                let mut result: u64 = 0;
                let mut value = self as u64;
                for _ in 0..($bits / 8) {
                    result = (result << 8) | (value & 0xff);
                    value >>= 8;
                }
                result as $t
            }

            /// Ведущие нули внутри заданной ширины.
            fn count_leading_zeros_bits(self, bits: u32) -> u32 {
                assert!(bits > 0);
                if self == 0 {
                    return bits;
                }
                // Зеро от старшего бита внутри `bits` младших бит; wrapping —
                // как беззнаковая арифметика builtin-пути C++ при переполнении.
                let bit_length = $bits - self.leading_zeros();
                bits.wrapping_sub(bit_length)
            }

            /// Хвостовые нули полной ширины.
            fn count_trailing_zeros(self) -> u32 {
                self.trailing_zeros()
            }

            /// Хвостовые нули ненулевого значения.
            fn count_trailing_zeros_nonzero(self) -> u32 {
                self.trailing_zeros()
            }

            /// Является ли степенью двойки.
            fn is_power_of_two(self) -> bool {
                self > 0 && (self & (self - 1)) == 0
            }

            /// Показатель степени двойки.
            fn which_power_of_two(self) -> i32 {
                self.trailing_zeros() as i32
            }

            /// Сброс младшего установленного бита.
            fn clear_lsb(self) -> Self {
                self & self.wrapping_sub(1)
            }
        }
    };
}

impl_unsigned_bits!(u8, 8);
impl_unsigned_bits!(u16, 16);
impl_unsigned_bits!(u32, 32);
impl_unsigned_bits!(u64, 64);
impl_unsigned_bits!(usize, 64);

/// Преобразование знакового в беззнаковое той же ширины (C++ Unsigned).
pub fn unsigned_i32(value: i32) -> u32 {
    value as u32
}

/// Преобразование беззнакового в знаковое той же ширины (C++ Signed).
pub fn signed_u32(value: u32) -> i32 {
    value as i32
}

/// Преобразование знакового i64 в u64 (C++ Unsigned).
pub fn unsigned_i64(value: i64) -> u64 {
    value as u64
}

/// Преобразование беззнакового u64 в знаковое (C++ Signed).
pub fn signed_u64(value: u64) -> i64 {
    value as i64
}

/// Ведущие знаковые биты (CountLeadingSignBits).
///
/// Вход: `value` — i32 или i64 приводится через вызовы по типам ниже.
pub fn count_leading_sign_bits_i32(value: i32) -> u32 {
    if value < 0 {
        (!unsigned_i32(value)).count_leading_zeros_bits(32)
    } else {
        unsigned_i32(value).count_leading_zeros_bits(32)
    }
}

/// Ведущие знаковые биты для i64.
pub fn count_leading_sign_bits_i64(value: i64) -> u32 {
    if value < 0 {
        (!unsigned_i64(value)).count_leading_zeros_bits(64)
    } else {
        unsigned_i64(value).count_leading_zeros_bits(64)
    }
}

/// Округление вверх до степени двойки для u32 (значение <= 2^31).
///
/// Вход: `value`.
/// Выход: ближайшая степень двойки не меньше значения.
/// Зависимости: нет. Побочные эффекты: нет.
pub fn round_up_to_power_of_two32(mut value: u32) -> u32 {
    debug_assert!(value <= (1u32 << 31));
    value = value.saturating_sub(1);
    1u32 << (32 - value.count_leading_zeros_bits(32))
}

/// Округление вверх до степени двойки для u64 (значение <= 2^63).
///
/// Вход: `value`.
/// Выход: ближайшая степень двойки не меньше значения.
/// Зависимости: нет. Побочные эффекты: нет.
pub fn round_up_to_power_of_two64(mut value: u64) -> u64 {
    debug_assert!(value <= (1u64 << 63));
    value = value.saturating_sub(1);
    1u64 << (64 - value.count_leading_zeros_bits(64))
}

/// Округление вниз до степени двойки для u32.
///
/// Вход: `value`.
/// Выход: ближайшая степень двойки не больше значения.
/// Зависимости: нет. Побочные эффекты: нет.
pub fn round_down_to_power_of_two32(value: u32) -> u32 {
    if value > 0x8000_0000 {
        return 0x8000_0000;
    }
    let mut result = round_up_to_power_of_two32(value);
    if result > value {
        result >>= 1;
    }
    result
}

/// Поворот вправо на `shift` бит (предусловие C++: 0 <= shift < 32).
///
/// Вход: `value`; `shift`.
/// Выход: повёрнутое значение.
/// Зависимости: нет. Побочные эффекты: нет.
pub fn rotate_right32(value: u32, shift: u32) -> u32 {
    (value >> shift) | (value << ((32 - shift) & 31))
}

/// Поворот влево на `shift` бит (предусловие C++: 0 <= shift < 32).
///
/// Вход: `value`; `shift`.
/// Выход: повёрнутое значение.
pub fn rotate_left32(value: u32, shift: u32) -> u32 {
    (value << shift) | (value >> ((32 - shift) & 31))
}

/// Поворот вправо u64 (предусловие: 0 <= shift < 64).
///
/// Вход: `value`; `shift`.
/// Выход: повёрнутое значение.
pub fn rotate_right64(value: u64, shift: u64) -> u64 {
    (value >> shift) | (value << ((64 - shift) & 63))
}

/// Поворот влево u64 (предусловие: 0 <= shift < 64).
///
/// Вход: `value`; `shift`.
/// Выход: повёрнутое значение.
pub fn rotate_left64(value: u64, shift: u64) -> u64 {
    (value << shift) | (value >> ((64 - shift) & 63))
}

/// Знаковое сложение i32 с проверкой переполнения.
///
/// Вход: `lhs`; `rhs`.
/// Выход: Some(результат) или None при переполнении.
pub fn signed_add_overflow32(lhs: i32, rhs: i32) -> Option<i32> {
    lhs.checked_add(rhs)
}

/// Знаковое вычитание i32 с проверкой переполнения.
///
/// Вход: `lhs`; `rhs`.
/// Выход: Some(результат) или None при переполнении.
pub fn signed_sub_overflow32(lhs: i32, rhs: i32) -> Option<i32> {
    lhs.checked_sub(rhs)
}

/// Знаковое умножение i32 с проверкой переполнения.
///
/// Вход: `lhs`; `rhs`.
/// Выход: Some(результат) или None при переполнении.
pub fn signed_mul_overflow32(lhs: i32, rhs: i32) -> Option<i32> {
    lhs.checked_mul(rhs)
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Проверяет базовые операции по случаям из bits-unittest эталона.
    #[test]
    fn bits_match_unittest_cases() {
        assert_eq!(0u8.count_population(), 0);
        assert_eq!(0b1110_0011u8.count_population(), 5);
        assert_eq!(0u16.count_leading_zeros_bits(16), 16);
        assert_eq!(1u32.count_leading_zeros_bits(32), 31);
        assert_eq!(0x8000_0000u32.count_trailing_zeros(), 31);
        assert_eq!(0u32.count_trailing_zeros(), 32);
        assert!(16u32.is_power_of_two());
        assert!(!0u32.is_power_of_two());
        assert_eq!(16u32.which_power_of_two(), 4);
        assert_eq!(round_up_to_power_of_two32(0), 1);
        assert_eq!(round_up_to_power_of_two32(5), 8);
        assert_eq!(round_up_to_power_of_two32(8), 8);
        assert_eq!(round_up_to_power_of_two64(1 << 62), 1 << 62);
        assert_eq!(round_down_to_power_of_two32(0), 0);
        assert_eq!(round_down_to_power_of_two32(9), 8);
        assert_eq!(rotate_right32(0x8000_0000, 1), 0x4000_0000);
        assert_eq!(rotate_left32(1, 31), 0x8000_0000);
        assert_eq!(rotate_right64(1, 1), 1u64 << 63);
        assert_eq!(0b10010u32.clear_lsb(), 0b10000);
        assert_eq!(signed_add_overflow32(i32::MAX, 1), None);
        assert_eq!(signed_sub_overflow32(i32::MIN, 1), None);
        assert_eq!(signed_mul_overflow32(65536, 65536), None);
        assert_eq!(count_leading_sign_bits_i32(-1), 32);
        assert_eq!(count_leading_sign_bits_i32(0x0fff_ffff), 4);
        assert_eq!(0x1234u16.reverse_bytes(), 0x3412);
        assert_eq!(0b1000_0000u8.reverse_bits(), 1);
    }
}
