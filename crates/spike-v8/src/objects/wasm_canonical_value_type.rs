//! `wasm::CanonicalValueType` (`value-type.h`) эталона R0: тип значения
//! с каноническим индексом в payload.
//!
//! Вход: числовой вид, канонический индекс, nullable/exact/shared/refkind
//! или сырые биты.
//! Выход: обёрнутое значение ValueType и его свойства.
//! Зависимости: [`super::wasm_value_type`],
//! [`super::wasm_module_primitives`], [`super::wasm_feature_sets`].
//! Побочные эффекты: нет.
//! Равенство эталона по bit field моделируется derive(PartialEq).
//! Безопасности: unsafe нет.


use super::wasm_feature_sets::{WasmEnabledFeature, WasmEnabledFeatures};
use super::wasm_module_primitives::CanonicalTypeIndex;
use super::wasm_value_kind::short_name_of;
use super::wasm_value_type::{
    Exactness, Nullability, NumericKind, RefTypeKind, SharedFlag, ValueType, K_IS_EXACT_MASK,
    K_IS_NULLABLE_MASK, K_IS_SHARED_MASK, K_PAYLOAD_MASK, K_PAYLOAD_SHIFT, K_REF_TYPE_KIND_SHIFT,
    K_TYPE_KIND_MASK,
};

/// Канонический тип значения (CanonicalValueType эталона): тот же bit field,
/// но payload хранит CanonicalTypeIndex.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct CanonicalValueType(ValueType);

impl CanonicalValueType {
    /// Числовой примитив.
    pub const fn primitive(kind: NumericKind) -> Self {
        Self(ValueType::primitive(kind))
    }

    /// Биты индексированной ссылки.
    const fn index_bits(
        index: CanonicalTypeIndex,
        nullable: Nullability,
        exact: Exactness,
        shared: SharedFlag,
        kind: RefTypeKind,
    ) -> u32 {
        K_TYPE_KIND_MASK
            | if matches!(nullable, Nullability::Nullable) {
                K_IS_NULLABLE_MASK
            } else {
                0
            }
            | if matches!(exact, Exactness::Exact) {
                K_IS_EXACT_MASK
            } else {
                0
            }
            | if matches!(shared, SharedFlag::Shared) {
                K_IS_SHARED_MASK
            } else {
                0
            }
            | (kind.as_raw() << K_REF_TYPE_KIND_SHIFT)
            | (index.index() << K_PAYLOAD_SHIFT)
    }

    /// Не-nullable ссылка (Ref эталона).
    pub const fn ref_(
        index: CanonicalTypeIndex,
        shared: SharedFlag,
        kind: RefTypeKind,
    ) -> Self {
        Self(ValueType::from_bits(Self::index_bits(
            index,
            Nullability::NonNullable,
            Exactness::Inexact,
            shared,
            kind,
        )))
    }

    /// Nullable-ссылка (RefNull эталона).
    pub const fn ref_null(
        index: CanonicalTypeIndex,
        shared: SharedFlag,
        kind: RefTypeKind,
    ) -> Self {
        Self(ValueType::from_bits(Self::index_bits(
            index,
            Nullability::Nullable,
            Exactness::Inexact,
            shared,
            kind,
        )))
    }

    /// Обновляет nullable-бит (RefMaybeNull эталона).
    pub const fn ref_maybe_null(type_: Self, nullable: Nullability) -> Self {
        let bits = if matches!(nullable, Nullability::Nullable) {
            type_.0.bits() | K_IS_NULLABLE_MASK
        } else {
            type_.0.bits() & !K_IS_NULLABLE_MASK
        };
        Self(ValueType::from_bits(bits))
    }

    /// Из сырого bit field (FromRawBitField эталона).
    pub const fn from_raw_bit_field(bits: u32) -> Self {
        Self(ValueType::from_bits(bits))
    }

    /// Обновляет exact-бит (AsExact; DCHECK exact только при индексе).
    pub const fn as_exact(self, exact: Exactness) -> Self {
        assert!(
            matches!(exact, Exactness::Inexact) || self.0.has_index(),
            "CanonicalValueType: exact только для индекса"
        );
        let bits = if matches!(exact, Exactness::Exact) {
            self.0.bits() | K_IS_EXACT_MASK
        } else {
            self.0.bits() & !K_IS_EXACT_MASK
        };
        Self(ValueType::from_bits(bits))
    }

    /// AsExact только при включённом CustomDescriptors (AsExactIfEnabled).
    pub fn as_exact_if_enabled(self, enabled: WasmEnabledFeatures, exact: Exactness) -> Self {
        if !enabled.contains(WasmEnabledFeature::CustomDescriptors) {
            return self;
        }
        self.as_exact(exact)
    }

    /// Канонический индекс (RefIndex эталона; DCHECK индекса).
    pub const fn ref_index(self) -> CanonicalTypeIndex {
        assert!(self.0.has_index(), "CanonicalValueType: индекс");
        CanonicalTypeIndex::from_index(self.0.payload())
    }

    /// Все биты, кроме индекса (AllBitsWithoutIndex).
    pub const fn all_bits_without_index(self) -> u32 {
        self.0.bits() & !K_PAYLOAD_MASK
    }

    /// Равенство, кроме индекса (IsEqualExceptIndex).
    pub const fn is_equal_except_index(self, other: Self) -> bool {
        self.all_bits_without_index() == other.all_bits_without_index()
    }

    /// Функциональный ли вид ссылки (IsFunctionType).
    pub const fn is_function_type(self) -> bool {
        matches!(self.0.ref_type_kind(), RefTypeKind::Function)
    }

    /// Короткое имя типа (short_name эталона): 'i', 'n', 'r', '*' и т.п.
    pub fn short_name(self) -> char {
        short_name_of(self.0)
    }

    /// Как обычный ValueType.
    pub const fn value_type(self) -> ValueType {
        self.0
    }
}

#[cfg(test)]
mod tests {
    use super::super::wasm_canonical_value_type::*;
    use super::super::wasm_feature_sets::{none_enabled_features, WasmEnabledFeature};
    use super::super::wasm_module_primitives::CanonicalTypeIndex;
    use super::super::wasm_value_type::{
        Exactness, GenericKind, Nullability, NumericKind, RefTypeKind, SharedFlag, ValueType,
        K_PAYLOAD_MASK,
    };

    /// Короткое имя: примитив, ссылки и sentinel.
    #[test]
    fn short_names() {
        assert_eq!(
            CanonicalValueType::primitive(NumericKind::K_I32).short_name(),
            'i'
        );
        assert_eq!(
            CanonicalValueType::ref_null(
                CanonicalTypeIndex::from_index(0),
                SharedFlag::Unshared,
                RefTypeKind::Other
            )
            .short_name(),
            'n'
        );
        assert_eq!(
            CanonicalValueType::ref_(
                CanonicalTypeIndex::from_index(0),
                SharedFlag::Unshared,
                RefTypeKind::Other
            )
            .short_name(),
            'r'
        );
        assert_eq!(
            CanonicalValueType::from_raw_bit_field(GenericKind::K_BOTTOM.raw()).short_name(),
            '*'
        );
    }

    /// Примитив и ref-конструкторы: биты nullable/shared/refkind/индекса.
    #[test]
    fn constructors() {
        let primitive = CanonicalValueType::primitive(NumericKind::K_I32);
        assert_eq!(primitive.value_type(), ValueType::primitive(NumericKind::K_I32));
        let reference = CanonicalValueType::ref_(
            CanonicalTypeIndex::from_index(5),
            SharedFlag::Shared,
            RefTypeKind::Struct,
        );
        let type_of = reference.value_type();
        assert!(type_of.has_index());
        assert!(!type_of.is_nullable());
        assert_eq!(type_of.ref_type_kind(), RefTypeKind::Struct);
        assert_eq!(type_of.is_shared(), SharedFlag::Shared);
        assert_eq!(reference.ref_index(), CanonicalTypeIndex::from_index(5));
        let nullable = CanonicalValueType::ref_null(
            CanonicalTypeIndex::from_index(7),
            SharedFlag::Unshared,
            RefTypeKind::Array,
        );
        assert!(nullable.value_type().is_nullable());
        assert_eq!(nullable.ref_index(), CanonicalTypeIndex::from_index(7));
        let maybe = CanonicalValueType::ref_maybe_null(nullable, Nullability::NonNullable);
        assert!(!maybe.value_type().is_nullable());
        assert_eq!(maybe.ref_index(), CanonicalTypeIndex::from_index(7));
    }

    /// from_raw_bit_field и равенство по bit_field.
    #[test]
    fn raw_and_equality() {
        let raw = CanonicalValueType::from_raw_bit_field(0x1234);
        assert_eq!(raw.value_type().bits(), 0x1234);
        assert_eq!(raw, CanonicalValueType::from_raw_bit_field(0x1234));
        assert_ne!(raw, CanonicalValueType::from_raw_bit_field(0x1235));
    }

    /// as_exact для индексированного типа и флаг enabled.
    #[test]
    fn exact_updates() {
        let indexed = CanonicalValueType::ref_(
            CanonicalTypeIndex::from_index(1),
            SharedFlag::Unshared,
            RefTypeKind::Function,
        );
        assert!(indexed.as_exact(Exactness::Exact).value_type().is_exact());
        assert!(!indexed.as_exact(Exactness::Inexact).value_type().is_exact());
        let mut features = none_enabled_features();
        assert_eq!(
            indexed.as_exact_if_enabled(features, Exactness::Exact),
            indexed
        );
        features.add(WasmEnabledFeature::CustomDescriptors);
        assert!(indexed
            .as_exact_if_enabled(features, Exactness::Exact)
            .value_type()
            .is_exact());
    }

    /// DCHECK: exact для абстрактной ссылки паникует.
    #[test]
    #[should_panic]
    fn exact_abstract_panics() {
        let abstract_ref = CanonicalValueType::from_raw_bit_field(GenericKind::K_ANY.raw());
        let _ = abstract_ref.as_exact(Exactness::Exact);
    }

    /// Сравнение без индекса и предикат функции.
    #[test]
    fn index_agnostic_comparison() {
        let a = CanonicalValueType::ref_null(
            CanonicalTypeIndex::from_index(1),
            SharedFlag::Unshared,
            RefTypeKind::Function,
        );
        let b = CanonicalValueType::ref_null(
            CanonicalTypeIndex::from_index(2),
            SharedFlag::Unshared,
            RefTypeKind::Function,
        );
        let c = CanonicalValueType::ref_null(
            CanonicalTypeIndex::from_index(1),
            SharedFlag::Unshared,
            RefTypeKind::Array,
        );
        assert_ne!(a, b);
        assert!(a.is_equal_except_index(b));
        assert!(!a.is_equal_except_index(c));
        assert_eq!(a.all_bits_without_index() & K_PAYLOAD_MASK, 0);
        assert!(a.is_function_type());
        assert!(!c.is_function_type());
    }
}
