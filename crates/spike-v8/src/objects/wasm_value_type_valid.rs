//! `ValueType::is_valid` (`value-type.h`) эталона R0: проверка
//! корректности 32-битного поля ValueType.
//!
//! Вход: ValueType.
//! Выход: корректно ли поле.
//! Зависимости: [`super::wasm_value_type`].
//! Побочные эффекты: нет.
//! Числа стандартных видов (24 обобщённых, 32 всего) взяты из таблиц
//! раундов 323–325.
//! Безопасности: unsafe нет.


use super::wasm_value_type::{
    RefTypeKind, ValueType, K_NUMERIC_EXTRA_BITS, K_PAYLOAD_MASK, K_PAYLOAD_SHIFT,
    K_RESERVED_MASK,
};

/// Число обобщённых стандартных видов (kNumberOfGenericKinds).
pub const K_NUMBER_OF_GENERIC_KINDS: u32 = 24;
/// Число всех стандартных видов (kNumberOfStandardTypes).
pub const K_NUMBER_OF_STANDARD_TYPES: u32 = 32;

/// is_valid эталона: numeric обязан иметь только shared-бит вне payload и
/// payload в числовом диапазоне; ссылка обязана иметь допустимый refkind,
/// обобщённая — payload из таблицы и без exact; reserved-биты нулевые.
pub fn is_valid_of(value: ValueType) -> bool {
    let bits = value.bits();
    let payload = (bits & K_PAYLOAD_MASK) >> K_PAYLOAD_SHIFT;
    if value.is_numeric() {
        if bits & !K_PAYLOAD_MASK != K_NUMERIC_EXTRA_BITS {
            return false;
        }
        return (K_NUMBER_OF_GENERIC_KINDS..K_NUMBER_OF_STANDARD_TYPES).contains(&payload);
    }
    // Сырое поле refkind: RefTypeKind::from_raw сворачивает неизвестные
    // значения, а is_valid обязан их отвергать.
    let refkind_raw = (bits >> super::wasm_value_type::K_REF_TYPE_KIND_SHIFT) & 0b111;
    if refkind_raw > RefTypeKind::Cont.as_raw() {
        return false;
    }
    if !value.has_index() {
        if payload >= K_NUMBER_OF_GENERIC_KINDS {
            return false;
        }
        if value.is_exact() {
            return false;
        }
    }
    (bits & K_RESERVED_MASK) == 0
}

#[cfg(test)]
mod tests {
    use super::super::wasm_value_type::{
        GenericKind, Nullability, SharedFlag, ValueType, K_IS_EXACT_MASK, K_IS_NULLABLE_MASK,
        K_IS_SHARED_MASK, K_PAYLOAD_MASK, K_RESERVED_MASK, K_TYPE_KIND_MASK,
    };
    use super::super::wasm_value_type_valid::*;

    /// Проверяет числовые виды: корректный, с лишними битами вне payload и
    /// с payload меньше обобщённого диапазона.
    #[test]
    fn numeric_validity() {
        assert!(is_valid_of(ValueType::primitive(super::super::wasm_value_type::NumericKind::K_I32)));
        // Лишний бит nullable у numeric.
        let bad_extra = ValueType::from_bits(
            super::super::wasm_value_type::NumericKind::K_I32.raw() | K_IS_NULLABLE_MASK,
        );
        assert!(!is_valid_of(bad_extra));
        // Payload ниже числа обобщённых видов.
        let small_payload = ValueType::from_bits(K_IS_SHARED_MASK);
        assert!(!is_valid_of(small_payload));
    }

    /// Проверяет обобщённые виды: корректный, exact запрещён, payload сверх
    /// таблицы и reserved-биты.
    #[test]
    fn generic_validity() {
        let any = ValueType::generic(GenericKind::K_ANY, Nullability::Nullable, SharedFlag::Unshared);
        assert!(is_valid_of(any));
        let exact = ValueType::from_bits(any.bits() | K_IS_EXACT_MASK);
        assert!(!is_valid_of(exact));
        let large_payload =
            ValueType::from_bits(super::super::wasm_value_type::K_IS_REF_MASK | K_IS_NULLABLE_MASK | (24 << 8));
        assert!(!is_valid_of(large_payload));
        let reserved = ValueType::from_bits(any.bits() | K_RESERVED_MASK);
        assert!(!is_valid_of(reserved));
    }

    /// Проверяет индексированные ссылки: корректная с exact, запрет
    /// refkind сверх таблицы и reserved-битов.
    #[test]
    fn indexed_validity() {
        let indexed = ValueType::from_bits(K_TYPE_KIND_MASK | (5 << 8) | K_IS_EXACT_MASK);
        assert!(is_valid_of(indexed));
        let bad_refkind = ValueType::from_bits(K_TYPE_KIND_MASK | (5 << 8) | (5 << 5));
        assert!(!is_valid_of(bad_refkind));
        let reserved = ValueType::from_bits(K_TYPE_KIND_MASK | (5 << 8) | K_RESERVED_MASK);
        assert!(!is_valid_of(reserved));
        // Маска payload не задевает служебные поля.
        assert_eq!(K_PAYLOAD_MASK & K_RESERVED_MASK, 0);
    }
}
