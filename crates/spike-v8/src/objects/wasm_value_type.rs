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

/// Extra-биты numeric-вида: numeric-типы считаются shared.
pub const K_NUMERIC_EXTRA_BITS: u32 = K_IS_SHARED_MASK;

/// Вид обобщённого типа (GenericKind эталона): номер StandardType в payload
/// плюс extra-биты.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct GenericKind(u32);

impl GenericKind {
    /// Вид из сырого поля.
    pub const fn from_raw(raw: u32) -> Self {
        Self(raw)
    }

    /// Сырое значение.
    pub const fn raw(self) -> u32 {
        self.0
    }

    /// Значение вида: стандартный индекс в payload и extra-биты.
    const fn new(standard_index: u32, extra_bits: u32) -> Self {
        Self((standard_index << K_PAYLOAD_SHIFT) | extra_bits)
    }

    /// void (sentinel).
    pub const K_VOID: Self = Self::new(0, K_HAS_INDEX_OR_SENTINEL_MASK);
    /// top (sentinel).
    pub const K_TOP: Self = Self::new(1, K_HAS_INDEX_OR_SENTINEL_MASK);
    /// bottom (sentinel).
    pub const K_BOTTOM: Self = Self::new(2, K_HAS_INDEX_OR_SENTINEL_MASK);
    /// extern string.
    pub const K_EXTERN_STRING: Self = Self::new(3, K_IS_REF_MASK);
    /// nocont.
    pub const K_NO_CONT: Self = Self::new(4, K_IS_REF_MASK | (RefTypeKind::Cont.as_raw() << K_REF_TYPE_KIND_SHIFT));
    /// noexn.
    pub const K_NO_EXN: Self = Self::new(5, K_IS_REF_MASK);
    /// noextern.
    pub const K_NO_EXTERN: Self = Self::new(6, K_IS_REF_MASK);
    /// nofunc.
    pub const K_NO_FUNC: Self = Self::new(7, K_IS_REF_MASK | (RefTypeKind::Function.as_raw() << K_REF_TYPE_KIND_SHIFT));
    /// nowaitqueue.
    pub const K_NO_WAITQUEUE: Self = Self::new(8, K_IS_REF_MASK);
    /// none.
    pub const K_NONE: Self = Self::new(9, K_IS_REF_MASK);
    /// func.
    pub const K_FUNC: Self = Self::new(10, K_IS_REF_MASK | (RefTypeKind::Function.as_raw() << K_REF_TYPE_KIND_SHIFT));
    /// any.
    pub const K_ANY: Self = Self::new(11, K_IS_REF_MASK);
    /// extern.
    pub const K_EXTERN: Self = Self::new(12, K_IS_REF_MASK);
    /// exn.
    pub const K_EXN: Self = Self::new(13, K_IS_REF_MASK);
    /// cont.
    pub const K_CONT: Self = Self::new(14, K_IS_REF_MASK | (RefTypeKind::Cont.as_raw() << K_REF_TYPE_KIND_SHIFT));
    /// waitqueue.
    pub const K_WAITQUEUE: Self = Self::new(15, K_IS_REF_MASK);
    /// eq.
    pub const K_EQ: Self = Self::new(16, K_IS_REF_MASK);
    /// i31.
    pub const K_I31: Self = Self::new(17, K_IS_REF_MASK);
    /// struct.
    pub const K_STRUCT: Self = Self::new(18, K_IS_REF_MASK | (RefTypeKind::Struct.as_raw() << K_REF_TYPE_KIND_SHIFT));
    /// array.
    pub const K_ARRAY: Self = Self::new(19, K_IS_REF_MASK | (RefTypeKind::Array.as_raw() << K_REF_TYPE_KIND_SHIFT));
    /// string.
    pub const K_STRING: Self = Self::new(20, K_IS_REF_MASK);
    /// stringview_wtf8.
    pub const K_STRING_VIEW_WTF8: Self = Self::new(21, K_IS_REF_MASK);
    /// stringview_wtf16.
    pub const K_STRING_VIEW_WTF16: Self = Self::new(22, K_IS_REF_MASK);
    /// stringview_iter.
    pub const K_STRING_VIEW_ITER: Self = Self::new(23, K_IS_REF_MASK);
}

/// Числовой вид (NumericKind эталона): StandardType в payload плюс
/// shared-бит.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct NumericKind(u32);

impl NumericKind {
    /// Вид из сырого поля.
    pub const fn from_raw(raw: u32) -> Self {
        Self(raw)
    }

    /// Сырое значение.
    pub const fn raw(self) -> u32 {
        self.0
    }

    /// Значение вида: стандартный индекс и shared-extra-бит.
    const fn new(standard_index: u32) -> Self {
        Self((standard_index << K_PAYLOAD_SHIFT) | K_NUMERIC_EXTRA_BITS)
    }

    /// i32.
    pub const K_I32: Self = Self::new(24);
    /// i64.
    pub const K_I64: Self = Self::new(25);
    /// f32.
    pub const K_F32: Self = Self::new(26);
    /// f64.
    pub const K_F64: Self = Self::new(27);
    /// v128.
    pub const K_S128: Self = Self::new(28);
    /// i8.
    pub const K_I8: Self = Self::new(29);
    /// i16.
    pub const K_I16: Self = Self::new(30);
    /// f16.
    pub const K_F16: Self = Self::new(31);
}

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

    /// Обобщённый вид (DCHECK is_generic как assert).
    pub const fn generic_kind(self) -> GenericKind {
        assert!(self.is_generic(), "ValueType: generic_kind только для generic");
        GenericKind::from_raw(self.bit_field & K_GENERIC_KIND_MASK)
    }

    /// Числовой вид (DCHECK is_numeric как assert).
    pub const fn numeric_kind(self) -> NumericKind {
        assert!(self.is_numeric(), "ValueType: numeric_kind только для numeric");
        NumericKind::from_raw(self.bit_field & K_NUMERIC_KIND_MASK)
    }

    /// bottom ли тип.
    pub const fn is_bottom(self) -> bool {
        (self.bit_field & K_GENERIC_KIND_MASK) == GenericKind::K_BOTTOM.raw()
    }

    /// top ли тип.
    pub const fn is_top(self) -> bool {
        (self.bit_field & K_GENERIC_KIND_MASK) == GenericKind::K_TOP.raw()
    }

    /// void ли тип.
    pub const fn is_void(self) -> bool {
        (self.bit_field & K_GENERIC_KIND_MASK) == GenericKind::K_VOID.raw()
    }

    /// none или bottom ли тип.
    pub const fn is_none_or_bottom(self) -> bool {
        let bits = self.bit_field & K_GENERIC_KIND_MASK;
        bits == GenericKind::K_NONE.raw() || bits == GenericKind::K_BOTTOM.raw()
    }

    /// Один из string view-типов.
    pub const fn is_string_view(self) -> bool {
        let bits = self.bit_field & K_GENERIC_KIND_MASK;
        bits == GenericKind::K_STRING_VIEW_WTF8.raw()
            || bits == GenericKind::K_STRING_VIEW_WTF16.raw()
            || bits == GenericKind::K_STRING_VIEW_ITER.raw()
    }

    /// Упакованный числовой тип (i8/i16/f16).
    pub const fn is_packed(self) -> bool {
        self.bit_field == NumericKind::K_I8.raw()
            || self.bit_field == NumericKind::K_I16.raw()
            || self.bit_field == NumericKind::K_F16.raw()
    }

    /// Ссылка ровно на данный обобщённый вид.
    pub const fn is_reference_to(self, type_kind: GenericKind) -> bool {
        self.is_abstract_ref() && self.generic_kind().raw() == type_kind.raw()
    }

    /// Номер стандартного типа (payload; DCHECK без индекса как assert).
    pub const fn standard_type(self) -> super::wasm_standard_type::StandardType {
        assert!(!self.has_index(), "ValueType: standard_type без индекса");
        super::wasm_standard_type::StandardType::from_index(self.payload() as u8)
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

    /// Проверяет таблицу GenericKind: порядок StandardType и extra-биты.
    #[test]
    fn generic_kind_table() {
        assert_eq!(GenericKind::K_VOID.raw(), 0x002);
        assert_eq!(GenericKind::K_TOP.raw(), 0x102);
        assert_eq!(GenericKind::K_BOTTOM.raw(), 0x202);
        assert_eq!(GenericKind::K_FUNC.raw(), 0xA21);
        assert_eq!(GenericKind::K_STRUCT.raw(), 0x1241);
        assert_eq!(GenericKind::K_ARRAY.raw(), 0x1361);
        assert_eq!(GenericKind::K_CONT.raw(), 0xE81);
        assert_eq!(GenericKind::K_STRING.raw(), 0x1401);
        let struct_ref = ValueType::from_bits(GenericKind::K_STRUCT.raw());
        assert!(struct_ref.is_reference_to(GenericKind::K_STRUCT));
        assert!(!struct_ref.is_reference_to(GenericKind::K_ARRAY));
        assert_eq!(struct_ref.generic_kind(), GenericKind::K_STRUCT);
    }

    /// Проверяет предикаты обобщённых видов.
    #[test]
    fn generic_predicates() {
        assert!(ValueType::from_bits(GenericKind::K_VOID.raw()).is_void());
        assert!(ValueType::from_bits(GenericKind::K_TOP.raw()).is_top());
        assert!(ValueType::from_bits(GenericKind::K_BOTTOM.raw()).is_bottom());
        assert!(ValueType::from_bits(GenericKind::K_BOTTOM.raw()).is_none_or_bottom());
        assert!(!ValueType::from_bits(GenericKind::K_TOP.raw()).is_none_or_bottom());
        for kind in [
            GenericKind::K_STRING_VIEW_WTF8,
            GenericKind::K_STRING_VIEW_WTF16,
            GenericKind::K_STRING_VIEW_ITER,
        ] {
            assert!(ValueType::from_bits(kind.raw()).is_string_view());
        }
        assert!(!ValueType::from_bits(GenericKind::K_STRING.raw()).is_string_view());
    }

    /// Проверяет таблицу NumericKind и packed-предикат.
    #[test]
    fn numeric_kind_table() {
        assert_eq!(NumericKind::K_I32.raw(), 0x1810);
        assert_eq!(NumericKind::K_I64.raw(), 0x1910);
        assert_eq!(NumericKind::K_F16.raw(), 0x1F10);
        assert_eq!(ValueType::from_bits(NumericKind::K_I32.raw()).numeric_kind(), NumericKind::K_I32);
        for kind in [NumericKind::K_I8, NumericKind::K_I16, NumericKind::K_F16] {
            assert!(ValueType::from_bits(kind.raw()).is_packed());
        }
        assert!(!ValueType::from_bits(NumericKind::K_I32.raw()).is_packed());
    }

    /// Проверяет standard_type по payload.
    #[test]
    fn standard_type_of_value() {
        use super::super::wasm_standard_type::StandardType;
        assert_eq!(
            ValueType::from_bits(GenericKind::K_STRUCT.raw()).standard_type(),
            StandardType::K_STRUCT
        );
        assert_eq!(
            ValueType::from_bits(NumericKind::K_F16.raw()).standard_type(),
            StandardType::K_F16
        );
    }

    /// Проверяет DCHECK: standard_type не для индекса.
    #[test]
    #[should_panic]
    fn standard_type_indexed_panics() {
        let _ = ValueType::from_bits(K_TYPE_KIND_MASK).standard_type();
    }

    /// Проверяет DCHECK: nullability требует is_ref.
    #[test]
    #[should_panic]
    fn nullability_requires_ref() {
        let _ = ValueType::from_bits(K_IS_NULLABLE_MASK).nullability();
    }
}
