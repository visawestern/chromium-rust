//! Порт `v8/src/objects/tagged-index.h` эталона R0: целое со сдвигом
//! тега Smi (1 бит) и 31-битным полезным значением на обеих схемах.

use super::tagged::{Address, Tagged, TaggedIndex, K_SMI_TAG, K_SMI_TAG_SIZE};

/// Размер полезного значения TaggedIndex (`kTaggedValueSize` = 31).
pub const K_TAGGED_VALUE_SIZE: u32 = 31;
/// Минимальное значение TaggedIndex на 64-битной цели: -(2^62).
pub const K_MIN_VALUE: i64 = -(1i64 << 62);
/// Максимальное значение TaggedIndex на 64-битной цели: 2^62 - 1.
pub const K_MAX_VALUE: i64 = (1i64 << 62) - 1;

/// Можно ли представить значение как TaggedIndex.
///
/// Вход: `value` — проверяемое значение.
/// Выход: true в диапазоне [K_MIN_VALUE, K_MAX_VALUE].
/// Зависимости: нет. Побочные эффекты: нет.
pub const fn is_valid(value: i64) -> bool {
    value >= K_MIN_VALUE && value <= K_MAX_VALUE
}

/// Создаёт TaggedIndex из intptr (`TaggedIndex::FromIntptr` в эталоне).
///
/// Вход: `value` — значение вне диапазона вызывает панику (строже DCHECK).
/// Выход: тегированный TaggedIndex со сдвигом на 1 бит.
/// Зависимости: [`Tagged::from_raw`]. Побочные эффекты: паника при недопустимом значении.
pub fn from_intptr(value: i64) -> Tagged<TaggedIndex> {
    assert!(is_valid(value), "значение вне диапазона TaggedIndex");
    Tagged::from_raw(((value as Address) << K_SMI_TAG_SIZE) | K_SMI_TAG)
}

#[cfg(test)]
mod tests {
    use super::super::tagged_index::*;

    /// Проверяет кодирование TaggedIndex сдвигом на 1 и границы диапазона.
    #[test]
    fn tagged_index_roundtrip() {
        assert_eq!(from_intptr(0).ptr(), 0);
        assert_eq!(from_intptr(1).ptr(), 2);
        assert_eq!(from_intptr(-1).ptr(), usize::MAX - 1);
        for value in [K_MIN_VALUE, -1000, -1, 0, 1, 1000, K_MAX_VALUE] {
            assert_eq!(from_intptr(value).value(), value);
        }
        assert!(is_valid(K_MAX_VALUE));
        assert!(!is_valid(K_MAX_VALUE + 1));
        assert!(!is_valid(K_MIN_VALUE - 1));
    }
}
