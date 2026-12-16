//! Структурный слой `wasm::ValueType` (`value-type.h`) эталона R0:
//! битовая раскладка и предикаты.
//!
//! Вход: 32-битное поле ValueType.
//! Выход: классификация, nullable/exact/shared/refkind-поля, payload.
//! Зависимости: нет.
//! Побочные эффекты: нет.
//! Таблицы GenericKind/NumericKind/StandardType (генерируемые макросами
//! FOREACH_*) остаются следующему слою; здесь только раскладка и
//! структурные предикаты.
//! Безопасности: unsafe нет.


/// Бит ссылочности (IsRefField).
pub const K_IS_REF_MASK: u32 = 1 << 0;
/// Бит индекса или sentinel (HasIndexOrSentinelField).
pub const K_HAS_INDEX_OR_SENTINEL_MASK: u32 = 1 << 1;
/// Маска TypeKind (два младших бита).
pub const K_TYPE_KIND_MASK: u32 = K_IS_REF_MASK | K_HAS_INDEX_OR_SENTINEL_MASK;
/// Бит nullable (IsNullableField).
pub const K_IS_NULLABLE_MASK: u32 = 1 << 2;
/// Бит exact (IsExactField).
pub const K_IS_EXACT_MASK: u32 = 1 << 3;
/// Бит shared (IsSharedField).
pub const K_IS_SHARED_MASK: u32 = 1 << 4;
/// Сдвиг RefTypeKind.
pub const K_REF_TYPE_KIND_SHIFT: u32 = 5;
/// Маска RefTypeKind.
pub const K_REF_TYPE_KIND_MASK: u32 = 0b111 << K_REF_TYPE_KIND_SHIFT;
/// Сдвиг payload.
pub const K_PAYLOAD_SHIFT: u32 = 8;
/// Размер payload.
pub const K_PAYLOAD_SIZE: u32 = 21;
/// Маска payload.
pub const K_PAYLOAD_MASK: u32 = ((1u32 << K_PAYLOAD_SIZE) - 1) << K_PAYLOAD_SHIFT;
/// Сдвиг зарезервированного поля.
pub const K_RESERVED_SHIFT: u32 = 29;
/// Маска зарезервированного поля.
pub const K_RESERVED_MASK: u32 = 0b111 << K_RESERVED_SHIFT;
/// Маска обобщённого вида (payload, refkind, typekind).
pub const K_GENERIC_KIND_MASK: u32 = K_PAYLOAD_MASK | K_REF_TYPE_KIND_MASK | K_TYPE_KIND_MASK;
/// Маска числового вида (обобщённый вид и shared).
pub const K_NUMERIC_KIND_MASK: u32 = K_GENERIC_KIND_MASK | K_IS_SHARED_MASK;

/// Грубая классификация ValueType (TypeKind эталона).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum TypeKind {
    /// Числовой тип.
    Numeric = 0b00,
    /// Ссылка на абстрактный тип.
    AbstractRef = 0b01,
    /// Sentinel (void/top/bottom).
    Sentinel = 0b10,
    /// Ссылка с индексом.
    IndexedRef = 0b11,
}

/// Вид ссылки (RefTypeKind эталона).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum RefTypeKind {
    /// Прочий.
    Other = 0,
    /// Функция.
    Function = 1,
    /// Структура.
    Struct = 2,
    /// Массив.
    Array = 3,
    /// Продолжение.
    Cont = 4,
}

impl RefTypeKind {
    /// Сырое значение поля.
    pub const fn as_raw(self) -> u32 {
        self as u32
    }

    /// Вид из сырого значения; вне диапазона — прочий.
    pub const fn from_raw(raw: u32) -> Self {
        match raw {
            1 => Self::Function,
            2 => Self::Struct,
            3 => Self::Array,
            4 => Self::Cont,
            _ => Self::Other,
        }
    }
}

/// Nullability ссылки.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Nullability {
    /// Не nullable.
    NonNullable = 0,
    /// Nullable.
    Nullable = 1,
}

/// Exactness ссылки.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Exactness {
    /// Неточная.
    Inexact = 0,
    /// Точная.
    Exact = 1,
}

/// Флаг shared.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SharedFlag {
    /// Не shared.
    Unshared = 0,
    /// Shared.
    Shared = 1,
}

/// Значение поля из битовой раскладки.
const fn decode_field(bits: u32, shift: u32, size: u32) -> u32 {
    (bits >> shift) & ((1u32 << size) - 1)
}

/// Структурная модель ValueType: 32-битное поле.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct ValueType {
    bit_field: u32,
}

impl ValueType {
    /// Значение из сырых битов.
    pub const fn from_bits(bits: u32) -> Self {
        Self { bit_field: bits }
    }

    /// Сырые биты.
    pub const fn bits(self) -> u32 {
        self.bit_field
    }

    /// Классификация (TypeKindField::decode).
    pub const fn type_kind(self) -> TypeKind {
        match self.bit_field & K_TYPE_KIND_MASK {
            0b00 => TypeKind::Numeric,
            0b01 => TypeKind::AbstractRef,
            0b10 => TypeKind::Sentinel,
            _ => TypeKind::IndexedRef,
        }
    }

    /// Есть ли индекс (type kind indexed ref).
    pub const fn has_index(self) -> bool {
        matches!(self.type_kind(), TypeKind::IndexedRef)
    }

    /// Sentinel ли тип.
    pub const fn is_sentinel(self) -> bool {
        matches!(self.type_kind(), TypeKind::Sentinel)
    }

    /// Числовой ли тип.
    pub const fn is_numeric(self) -> bool {
        matches!(self.type_kind(), TypeKind::Numeric)
    }

    /// Ссылка на абстрактный тип.
    pub const fn is_abstract_ref(self) -> bool {
        matches!(self.type_kind(), TypeKind::AbstractRef)
    }

    /// Любая ссылка: абстрактная или индексированная (IsRefField).
    pub const fn is_ref(self) -> bool {
        self.bit_field & K_IS_REF_MASK != 0
    }

    /// Любой обобщённый вид: абстрактная ссылка или sentinel.
    pub const fn is_generic(self) -> bool {
        matches!(self.type_kind(), TypeKind::AbstractRef | TypeKind::Sentinel)
    }

    /// Nullability (DCHECK is_ref как assert).
    pub const fn nullability(self) -> Nullability {
        assert!(self.is_ref(), "ValueType: nullability только для ссылки");
        if self.bit_field & K_IS_NULLABLE_MASK != 0 {
            Nullability::Nullable
        } else {
            Nullability::NonNullable
        }
    }

    /// Nullable ли ссылка.
    pub const fn is_nullable(self) -> bool {
        self.is_ref() && matches!(self.nullability(), Nullability::Nullable)
    }

    /// Non-nullable ли ссылка.
    pub const fn is_non_nullable(self) -> bool {
        self.is_ref() && matches!(self.nullability(), Nullability::NonNullable)
    }

    /// Exactness.
    pub const fn exactness(self) -> Exactness {
        if self.bit_field & K_IS_EXACT_MASK != 0 {
            Exactness::Exact
        } else {
            Exactness::Inexact
        }
    }

    /// Точная ли ссылка.
    pub const fn is_exact(self) -> bool {
        matches!(self.exactness(), Exactness::Exact)
    }

    /// Флаг shared.
    pub const fn is_shared(self) -> SharedFlag {
        if self.bit_field & K_IS_SHARED_MASK != 0 {
            SharedFlag::Shared
        } else {
            SharedFlag::Unshared
        }
    }

    /// Вид ссылки (RefTypeKindField::decode).
    pub const fn ref_type_kind(self) -> RefTypeKind {
        RefTypeKind::from_raw(decode_field(
            self.bit_field,
            K_REF_TYPE_KIND_SHIFT,
            3,
        ))
    }

    /// Значение payload (DCHECK без индекса как assert для standard_type).
    pub const fn payload(self) -> u32 {
        decode_field(self.bit_field, K_PAYLOAD_SHIFT, K_PAYLOAD_SIZE)
    }
}

#[cfg(test)]
mod tests {
    use super::super::wasm_value_type::*;

    /// Позиция/маска полей совпадает с раскладкой эталона и покрывает
    /// 32 бита без пересечений.
    #[test]
    fn layout() {
        assert_eq!(K_IS_REF_MASK, 0b01);
        assert_eq!(K_HAS_INDEX_OR_SENTINEL_MASK, 0b10);
        assert_eq!(K_TYPE_KIND_MASK, 0b11);
        assert_eq!(K_IS_NULLABLE_MASK, 0b100);
        assert_eq!(K_IS_EXACT_MASK, 0b1000);
        assert_eq!(K_IS_SHARED_MASK, 0b10000);
        assert_eq!(K_REF_TYPE_KIND_SHIFT, 5);
        assert_eq!(K_REF_TYPE_KIND_MASK, 0b111 << 5);
        assert_eq!(K_PAYLOAD_SHIFT, 8);
        assert_eq!(K_PAYLOAD_MASK, ((1u32 << 21) - 1) << 8);
        assert_eq!(K_RESERVED_SHIFT + 3, 32);
        assert_eq!(K_GENERIC_KIND_MASK, K_PAYLOAD_MASK | K_REF_TYPE_KIND_MASK | K_TYPE_KIND_MASK);
        assert_eq!(K_NUMERIC_KIND_MASK, K_GENERIC_KIND_MASK | K_IS_SHARED_MASK);
    }

    /// Проверяет классификацию по TypeKind: numeric, abstract ref,
    /// sentinel и indexed ref.
    #[test]
    fn type_kinds() {
        let numeric = ValueType::from_bits(0);
        assert!(numeric.is_numeric());
        assert!(!numeric.is_ref());
        assert_eq!(numeric.type_kind(), TypeKind::Numeric);
        let reference = ValueType::from_bits(K_IS_REF_MASK);
        assert!(reference.is_ref());
        assert!(reference.is_abstract_ref());
        assert!(!reference.has_index());
        assert!(reference.is_generic());
        assert_eq!(reference.type_kind(), TypeKind::AbstractRef);
        let sentinel = ValueType::from_bits(K_HAS_INDEX_OR_SENTINEL_MASK);
        assert!(sentinel.is_sentinel());
        assert!(!sentinel.is_ref());
        assert!(sentinel.is_generic());
        let indexed = ValueType::from_bits(K_TYPE_KIND_MASK);
        assert!(indexed.has_index());
        assert!(indexed.is_ref());
        assert!(!indexed.is_abstract_ref());
        assert!(!indexed.is_generic());
    }

    /// Проверяет nullable/exact/shared/refkind-поля для ссылок.
    #[test]
    fn reference_fields() {
        let bits = K_IS_REF_MASK
            | K_IS_NULLABLE_MASK
            | K_IS_EXACT_MASK
            | K_IS_SHARED_MASK
            | (RefTypeKind::Struct.as_raw() << K_REF_TYPE_KIND_SHIFT)
            | (0x1234 << K_PAYLOAD_SHIFT);
        let value = ValueType::from_bits(bits);
        assert!(value.is_ref());
        assert!(value.is_nullable());
        assert!(!value.is_non_nullable());
        assert_eq!(value.nullability(), Nullability::Nullable);
        assert!(value.is_exact());
        assert_eq!(value.exactness(), Exactness::Exact);
        assert_eq!(value.is_shared(), SharedFlag::Shared);
        assert_eq!(value.ref_type_kind(), RefTypeKind::Struct);
        assert_eq!(value.payload(), 0x1234);
        let non_nullable = ValueType::from_bits(K_IS_REF_MASK);
        assert!(non_nullable.is_non_nullable());
        assert_eq!(non_nullable.nullability(), Nullability::NonNullable);
        assert_eq!(non_nullable.exactness(), Exactness::Inexact);
        assert_eq!(non_nullable.is_shared(), SharedFlag::Unshared);
        assert_eq!(non_nullable.ref_type_kind(), RefTypeKind::Other);
    }

    /// Проверяет DCHECK: nullability требует is_ref.
    #[test]
    #[should_panic]
    fn nullability_requires_ref() {
        let _ = ValueType::from_bits(K_IS_NULLABLE_MASK).nullability();
    }
}
