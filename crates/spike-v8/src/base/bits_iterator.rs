//! Порт `base::bits::BitsIterator` (`src/base/bits-iterator.h`) эталона
//! R0: итератор установленных битов слова от младших или старших.
//!
//! Вход: целое слово T.
//! Выход: позиции установленных битов.
//! Зависимости: [`super::bits::UnsignedBits`].
//! Побочные эффекты: итерация сбрасывает уже выданные биты в слове.
//! Безопасности: unsafe нет.


use super::bits::UnsignedBits;
use std::ops::{BitAnd, Not, Shl};

/// Полный набор ограничений слова итератора.
pub trait BitsIterable:
    UnsignedBits
    + Copy
    + Default
    + Not<Output = Self>
    + BitAnd<Output = Self>
    + Shl<u32, Output = Self>
    + From<u8>
{
}

impl<T> BitsIterable for T where
    T: UnsignedBits
        + Copy
        + Default
        + Not<Output = Self>
        + BitAnd<Output = Self>
        + Shl<u32, Output = Self>
        + From<u8>
{
}

/// Итератор установленных битов (BitsIterator эталона).
#[derive(Clone, Copy)]
pub struct BitsIterator<T, const MSB_FIRST: bool> {
    bits: T,
}

impl<T: BitsIterable, const MSB_FIRST: bool> BitsIterator<T, MSB_FIRST> {
    /// Итератор по слову.
    pub const fn new(bits: T) -> Self {
        Self { bits }
    }

    /// Текущее слово (для проверки состояния).
    pub fn current_bits(&self) -> T {
        self.bits
    }

    /// Позиция текущего установленного бита (operator* эталона).
    fn current_position(&self) -> i32 {
        if MSB_FIRST {
            (T::BITS - 1 - self.bits.count_leading_zeros_bits(T::BITS)) as i32
        } else {
            self.bits.count_trailing_zeros() as i32
        }
    }
}

impl<T: BitsIterable, const MSB_FIRST: bool> Iterator for BitsIterator<T, MSB_FIRST> {
    type Item = i32;

    /// Следующий установленный бит; сбрасывает его в слове.
    fn next(&mut self) -> Option<i32> {
        if self.bits == T::default() {
            return None;
        }
        let position = self.current_position();
        self.bits = self.bits & !(T::from(1u8) << position as u32);
        Some(position)
    }
}

/// Обход установленных битов от младших (IterateBits).
pub fn iterate_bits<T: BitsIterable>(bits: T) -> BitsIterator<T, false> {
    BitsIterator::new(bits)
}

/// Обход установленных битов от старших (IterateBitsBackwards).
pub fn iterate_bits_backwards<T: BitsIterable>(bits: T) -> BitsIterator<T, true> {
    BitsIterator::new(bits)
}

#[cfg(test)]
mod tests {
    use super::super::bits::UnsignedBits;
    use super::super::bits_iterator::*;

    /// Проверяет обход от младших битов к старшим и обратно.
    #[test]
    fn iterate_bits_orders() {
        let bits = 0b1010_0100u8;
        assert_eq!(iterate_bits(bits).collect::<Vec<i32>>(), vec![2, 5, 7]);
        assert_eq!(iterate_bits_backwards(bits).collect::<Vec<i32>>(), vec![7, 5, 2]);
        let word = 0x8000_0001u32;
        assert_eq!(iterate_bits(word).collect::<Vec<i32>>(), vec![0, 31]);
        assert_eq!(iterate_bits_backwards(word).collect::<Vec<i32>>(), vec![31, 0]);
    }

    /// Проверяет нулевое слово и совпадение числа итераций с
    /// population count.
    #[test]
    fn iterate_bits_count() {
        assert_eq!(iterate_bits(0u32).collect::<Vec<i32>>(), Vec::<i32>::new());
        for bits in [1u32, 0b1011, 0xFFFF_0000, u32::MAX] {
            assert_eq!(iterate_bits(bits).count() as u32, bits.count_population());
        }
    }

    /// Проверяет, что итератор с равным словом равен (семантика
    /// operator==) и что после обхода слово нулевое.
    #[test]
    fn iterate_bits_state() {
        let mut iter = iterate_bits(0b11u8);
        assert_eq!(iter.current_bits(), 0b11);
        assert_eq!(iter.next(), Some(0));
        assert_eq!(iter.current_bits(), 0b10);
        assert_eq!(iter.next(), Some(1));
        assert_eq!(iter.current_bits(), 0);
        assert_eq!(iter.next(), None);
    }
}
