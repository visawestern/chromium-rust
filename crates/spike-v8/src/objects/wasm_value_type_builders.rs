//! Конструкторы и обновления `wasm::ValueType` (`value-type.h`) эталона
//! R0 поверх раскладки и таблиц раундов 323–325.
//!
//! Вход: виды NumericKind/GenericKind, nullable/shared/exact.
//! Выход: новое 32-битное значение ValueType.
//! Зависимости: [`super::wasm_value_type`].
//! Побочные эффекты: нет.
//! Canonicalize и AsExactIfEnabled (флаги/канонизация) остаются
//! вызывающему слою.
//! Безопасности: unsafe нет.


use super::wasm_value_type::{
    Exactness, GenericKind, Nullability, NumericKind, SharedFlag, ValueType, K_IS_EXACT_MASK,
    K_IS_NULLABLE_MASK, K_IS_SHARED_MASK,
};

/// Обновляет битовое поле маски значением (BitField::update).
const fn update_field(bits: u32, mask: u32, value: u32) -> u32 {
    let shift = mask.trailing_zeros();
    (bits & !mask) | ((value << shift) & mask)
}

impl ValueType {
    /// Конструктор из сырых битов (FromRawBitField эталона).
    pub const fn from_raw_bit_field(bits: u32) -> Self {
        Self::from_bits(bits)
    }

    /// Числовой тип (Primitive).
    pub const fn primitive(kind: NumericKind) -> Self {
        Self::from_bits(kind.raw())
    }

    /// Обобщённый вид с nullable и shared (Generic эталона).
    pub const fn generic(
        kind: GenericKind,
        nullable: Nullability,
        shared: SharedFlag,
    ) -> Self {
        let bits = update_field(kind.raw(), K_IS_NULLABLE_MASK, nullable as u32);
        Self::from_bits(update_field(bits, K_IS_SHARED_MASK, shared as u32))
    }

    /// Устанавливает nullable-бит (AsNullable; DCHECK не numeric).
    pub const fn as_nullable(self, nullable: Nullability) -> Self {
        assert!(!self.is_numeric(), "ValueType: nullable не для numeric");
        Self::from_bits(update_field(
            self.bits(),
            K_IS_NULLABLE_MASK,
            nullable as u32,
        ))
    }

    /// Снимает nullable (AsNonNull).
    pub const fn as_non_null(self) -> Self {
        self.as_nullable(Nullability::NonNullable)
    }

    /// Устанавливает exact-бит (AsExact): только Inexact или при индексе.
    pub const fn as_exact(self, exact: Exactness) -> Self {
        assert!(
            matches!(exact, Exactness::Inexact) || self.has_index(),
            "ValueType: exact только для индекса"
        );
        Self::from_bits(update_field(self.bits(), K_IS_EXACT_MASK, exact as u32))
    }

    /// Exact только для индексированного типа (AsExactIfIndexed).
    pub const fn as_exact_if_indexed(self, exact: Exactness) -> Self {
        if !self.has_index() {
            return self;
        }
        self.as_exact(exact)
    }

    /// Снимает shared-бит у ссылки (AsNonShared).
    pub const fn as_non_shared(self) -> Self {
        if !self.is_ref() {
            return self;
        }
        Self::from_bits(self.bits() & !K_IS_SHARED_MASK)
    }

    /// Распаковывает i8/i16 в i32, f16 в f32 (Unpacked).
    pub const fn unpacked(self) -> Self {
        if self.bits() == NumericKind::K_I8.raw() || self.bits() == NumericKind::K_I16.raw() {
            return Self::primitive(NumericKind::K_I32);
        }
        if self.bits() == NumericKind::K_F16.raw() {
            return Self::primitive(NumericKind::K_F32);
        }
        self
    }
}

#[cfg(test)]
mod tests {
    use super::super::wasm_standard_type::StandardType;
    use super::super::wasm_value_type::{
        GenericKind, NumericKind, ValueType,
    };

    /// Проверяет примитивные и обобщённые конструкторы.
    #[test]
    fn constructors() {
        assert_eq!(
            ValueType::primitive(NumericKind::K_I32),
            ValueType::from_bits(NumericKind::K_I32.raw())
        );
        assert_eq!(
            ValueType::from_bits(NumericKind::K_I32.raw()).standard_type(),
            StandardType::K_I32
        );
        let nullable_shared = ValueType::generic(
            GenericKind::K_STRUCT,
            super::super::wasm_value_type::Nullability::Nullable,
            super::super::wasm_value_type::SharedFlag::Shared,
        );
        assert!(nullable_shared.is_nullable());
        assert_eq!(
            nullable_shared.is_shared(),
            super::super::wasm_value_type::SharedFlag::Shared
        );
        assert_eq!(
            nullable_shared.ref_type_kind(),
            super::super::wasm_value_type::RefTypeKind::Struct
        );
        assert_eq!(nullable_shared.generic_kind(), GenericKind::K_STRUCT);
    }

    /// Проверяет обновление nullable-бита.
    #[test]
    fn nullable_updates() {
        let reference = ValueType::from_bits(GenericKind::K_ANY.raw());
        assert!(reference.as_nullable(super::super::wasm_value_type::Nullability::Nullable).is_nullable());
        assert!(reference.as_non_null().is_non_nullable());
        assert!(reference.as_non_null().as_nullable(super::super::wasm_value_type::Nullability::Nullable).is_nullable());
    }

    /// Проверяет DCHECK: nullable не для numeric.
    #[test]
    #[should_panic]
    fn nullable_numeric_panics() {
        let _ = ValueType::primitive(NumericKind::K_I32)
            .as_nullable(super::super::wasm_value_type::Nullability::Nullable);
    }

    /// Проверяет exact-обновления: для индекса и только при индексе.
    #[test]
    fn exact_updates() {
        use super::super::wasm_value_type::{Exactness, K_PAYLOAD_MASK, K_TYPE_KIND_MASK};
        let indexed = ValueType::from_bits(K_TYPE_KIND_MASK | (5 << 8));
        assert!(indexed.as_exact(Exactness::Exact).is_exact());
        assert!(!indexed.as_exact(Exactness::Inexact).is_exact());
        let abstract_ref = ValueType::from_bits(GenericKind::K_ANY.raw());
        assert_eq!(abstract_ref.as_exact_if_indexed(Exactness::Exact), abstract_ref);
        assert!(indexed.as_exact_if_indexed(Exactness::Exact).is_exact());
        assert_eq!(indexed.as_exact_if_indexed(Exactness::Exact).bits() & K_PAYLOAD_MASK, 5 << 8);
    }

    /// Проверяет DCHECK: exact для абстрактной ссылки паникует.
    #[test]
    #[should_panic]
    fn exact_abstract_panics() {
        let _ = ValueType::from_bits(GenericKind::K_ANY.raw())
            .as_exact(super::super::wasm_value_type::Exactness::Exact);
    }

    /// Проверяет снятие shared-бита и распаковку числовых типов.
    #[test]
    fn shared_and_unpacked() {
        use super::super::wasm_value_type::SharedFlag;
        let shared_ref = ValueType::from_bits(GenericKind::K_ANY.raw())
            .as_nullable(super::super::wasm_value_type::Nullability::Nullable);
        let shared = ValueType::from_bits(shared_ref.bits() | super::super::wasm_value_type::K_IS_SHARED_MASK);
        assert_eq!(shared.is_shared(), SharedFlag::Shared);
        assert_eq!(shared.as_non_shared().is_shared(), SharedFlag::Unshared);
        // Numeric: shared-бит не снимается (is_ref ложно).
        let numeric = ValueType::primitive(NumericKind::K_I32);
        assert_eq!(numeric.as_non_shared(), numeric);
        assert_eq!(ValueType::primitive(NumericKind::K_I8).unpacked(), ValueType::primitive(NumericKind::K_I32));
        assert_eq!(ValueType::primitive(NumericKind::K_I16).unpacked(), ValueType::primitive(NumericKind::K_I32));
        assert_eq!(ValueType::primitive(NumericKind::K_F16).unpacked(), ValueType::primitive(NumericKind::K_F32));
        assert_eq!(ValueType::primitive(NumericKind::K_I32).unpacked(), numeric);
    }
}
