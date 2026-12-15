//! Порт `v8/src/objects/elements-kind.h` эталона R0: перечисление
//! ElementsKind, производные границы и предикаты по заголовку.
//!
//! Соответствие имён: `ElementsKind` → [`ElementsKind`], производные
//! константы диапазона → `FIRST_*`/`LAST_*`, `Is*` предикаты →
//! `is_*_elements_kind`, `ElementsKindToShiftSize`/`ByteSize` →
//! [`elements_kind_to_shift_size`]/[`elements_kind_to_byte_size`]
//! (kTaggedSizeLog2 = 3 на целевой 64-битной схеме). WASM_ARRAY и
//! NO_ELEMENTS в оригинале недостижимы (CONSTEXPR_UNREACHABLE) — здесь
//! паника с тем же контрактом вызывающего.

use crate::base::bit_field::BitFieldValue;

/// Вид элементов объекта (ElementsKind в эталоне, значения последовательны).
#[repr(u8)]
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum ElementsKind {
    /// Плотные Smi элементы.
    PackedSmiElements = 0,
    /// Разреженные Smi элементы.
    HoleySmiElements = 1,
    /// Плотные тегированные элементы.
    PackedElements = 2,
    /// Разреженные тегированные элементы.
    HoleyElements = 3,
    /// Плотные double элементы.
    PackedDoubleElements = 4,
    /// Разреженные double элементы.
    HoleyDoubleElements = 5,
    /// Плотные нерасширяемые элементы.
    PackedNonextensibleElements = 6,
    /// Разреженные нерасширяемые элементы.
    HoleyNonextensibleElements = 7,
    /// Плотные запечатанные элементы.
    PackedSealedElements = 8,
    /// Разреженные запечатанные элементы.
    HoleySealedElements = 9,
    /// Плотные замороженные элементы.
    PackedFrozenElements = 10,
    /// Разреженные замороженные элементы.
    HoleyFrozenElements = 11,
    /// Элементы SharedArray.
    SharedArrayElements = 12,
    /// Словарные элементы.
    DictionaryElements = 13,
    /// Быстрые sloppy arguments.
    FastSloppyArgumentsElements = 14,
    /// Медленные sloppy arguments.
    SlowSloppyArgumentsElements = 15,
    /// Быстрая обёртка строки.
    FastStringWrapperElements = 16,
    /// Медленная обёртка строки.
    SlowStringWrapperElements = 17,
    /// Uint8 typed array.
    Uint8Elements = 18,
    /// Int8 typed array.
    Int8Elements = 19,
    /// Uint16 typed array.
    Uint16Elements = 20,
    /// Int16 typed array.
    Int16Elements = 21,
    /// Uint32 typed array.
    Uint32Elements = 22,
    /// Int32 typed array.
    Int32Elements = 23,
    /// BigUint64 typed array.
    BigUint64Elements = 24,
    /// BigInt64 typed array.
    BigInt64Elements = 25,
    /// Uint8Clamped typed array.
    Uint8ClampedElements = 26,
    /// Float32 typed array.
    Float32Elements = 27,
    /// Float64 typed array.
    Float64Elements = 28,
    /// Float16 typed array.
    Float16Elements = 29,
    /// RAB/GSAB Uint8.
    RabGsabUint8Elements = 30,
    /// RAB/GSAB Int8.
    RabGsabInt8Elements = 31,
    /// RAB/GSAB Uint16.
    RabGsabUint16Elements = 32,
    /// RAB/GSAB Int16.
    RabGsabInt16Elements = 33,
    /// RAB/GSAB Uint32.
    RabGsabUint32Elements = 34,
    /// RAB/GSAB Int32.
    RabGsabInt32Elements = 35,
    /// RAB/GSAB BigUint64.
    RabGsabBigUint64Elements = 36,
    /// RAB/GSAB BigInt64.
    RabGsabBigInt64Elements = 37,
    /// RAB/GSAB Uint8Clamped.
    RabGsabUint8ClampedElements = 38,
    /// RAB/GSAB Float32.
    RabGsabFloat32Elements = 39,
    /// RAB/GSAB Float64.
    RabGsabFloat64Elements = 40,
    /// RAB/GSAB Float16.
    RabGsabFloat16Elements = 41,
    /// Wasm массив.
    WasmArrayElements = 42,
    /// Элементов нет (сентинел).
    NoElements = 43,
}

impl ElementsKind {
    /// Числовое значение вида.
    pub const fn value(self) -> u8 {
        self as u8
    }

    /// Строит вид из сырого значения или None вне диапазона.
    pub const fn from_bits(raw: u8) -> Option<Self> {
        const ALL: [ElementsKind; 44] = [
            ElementsKind::PackedSmiElements,
            ElementsKind::HoleySmiElements,
            ElementsKind::PackedElements,
            ElementsKind::HoleyElements,
            ElementsKind::PackedDoubleElements,
            ElementsKind::HoleyDoubleElements,
            ElementsKind::PackedNonextensibleElements,
            ElementsKind::HoleyNonextensibleElements,
            ElementsKind::PackedSealedElements,
            ElementsKind::HoleySealedElements,
            ElementsKind::PackedFrozenElements,
            ElementsKind::HoleyFrozenElements,
            ElementsKind::SharedArrayElements,
            ElementsKind::DictionaryElements,
            ElementsKind::FastSloppyArgumentsElements,
            ElementsKind::SlowSloppyArgumentsElements,
            ElementsKind::FastStringWrapperElements,
            ElementsKind::SlowStringWrapperElements,
            ElementsKind::Uint8Elements,
            ElementsKind::Int8Elements,
            ElementsKind::Uint16Elements,
            ElementsKind::Int16Elements,
            ElementsKind::Uint32Elements,
            ElementsKind::Int32Elements,
            ElementsKind::BigUint64Elements,
            ElementsKind::BigInt64Elements,
            ElementsKind::Uint8ClampedElements,
            ElementsKind::Float32Elements,
            ElementsKind::Float64Elements,
            ElementsKind::Float16Elements,
            ElementsKind::RabGsabUint8Elements,
            ElementsKind::RabGsabInt8Elements,
            ElementsKind::RabGsabUint16Elements,
            ElementsKind::RabGsabInt16Elements,
            ElementsKind::RabGsabUint32Elements,
            ElementsKind::RabGsabInt32Elements,
            ElementsKind::RabGsabBigUint64Elements,
            ElementsKind::RabGsabBigInt64Elements,
            ElementsKind::RabGsabUint8ClampedElements,
            ElementsKind::RabGsabFloat32Elements,
            ElementsKind::RabGsabFloat64Elements,
            ElementsKind::RabGsabFloat16Elements,
            ElementsKind::WasmArrayElements,
            ElementsKind::NoElements,
        ];
        let mut i = 0;
        while i < ALL.len() {
            if ALL[i].value() == raw {
                return Some(ALL[i]);
            }
            i += 1;
        }
        None
    }
}

impl BitFieldValue<u8> for ElementsKind {
    /// Преобразует вид в базовый байт поля как static_cast.
    fn to_base(self) -> u8 {
        self.value()
    }

    /// Преобразует байт поля обратно в вид; недопустимые значения паникуют
    /// (в C++ static_cast перечисления не проверяется).
    fn from_base(value: u8) -> Self {
        match ElementsKind::from_bits(value) {
            Some(kind) => kind,
            None => panic!("недопустимое значение ElementsKind из битового поля: {value}"),
        }
    }
}

/// Первый вид элементов.
pub const FIRST_ELEMENTS_KIND: ElementsKind = ElementsKind::PackedSmiElements;
/// Последний вид элементов по derived-константе заголовка (RAB_GSAB_FLOAT16).
pub const LAST_ELEMENTS_KIND: ElementsKind = ElementsKind::RabGsabFloat16Elements;
/// Первый быстрый вид.
pub const FIRST_FAST_ELEMENTS_KIND: ElementsKind = ElementsKind::PackedSmiElements;
/// Последний быстрый вид.
pub const LAST_FAST_ELEMENTS_KIND: ElementsKind = ElementsKind::HoleyDoubleElements;
/// Первый вид фиксированных typed array.
pub const FIRST_FIXED_TYPED_ARRAY_ELEMENTS_KIND: ElementsKind = ElementsKind::Uint8Elements;
/// Последний вид фиксированных typed array.
pub const LAST_FIXED_TYPED_ARRAY_ELEMENTS_KIND: ElementsKind = ElementsKind::Float16Elements;
/// Первый RAB/GSAB вид.
pub const FIRST_RAB_GSAB_FIXED_TYPED_ARRAY_ELEMENTS_KIND: ElementsKind =
    ElementsKind::RabGsabUint8Elements;
/// Последний RAB/GSAB вид.
pub const LAST_RAB_GSAB_FIXED_TYPED_ARRAY_ELEMENTS_KIND: ElementsKind =
    ElementsKind::RabGsabFloat16Elements;
/// Терминальный быстрый вид (HoleyElements).
pub const TERMINAL_FAST_ELEMENTS_KIND: ElementsKind = ElementsKind::HoleyElements;
/// Первый нерасширяемый вид любого семейства.
pub const FIRST_ANY_NONEXTENSIBLE_ELEMENTS_KIND: ElementsKind =
    ElementsKind::PackedNonextensibleElements;
/// Последний нерасширяемый вид по заголовку (SharedArray).
pub const LAST_ANY_NONEXTENSIBLE_ELEMENTS_KIND: ElementsKind = ElementsKind::SharedArrayElements;
/// Число видов элементов (kElementsKindCount).
pub const K_ELEMENTS_KIND_COUNT: i32 =
    LAST_ELEMENTS_KIND.value() as i32 - FIRST_ELEMENTS_KIND.value() as i32 + 1;
/// Число быстрых видов.
pub const K_FAST_ELEMENTS_KIND_COUNT: i32 =
    LAST_FAST_ELEMENTS_KIND.value() as i32 - FIRST_FAST_ELEMENTS_KIND.value() as i32 + 1;
/// Битов для вида в битовом поле карты.
pub const K_ELEMENTS_KIND_BITS: i32 = 6;
/// Начальный быстрый вид для новых объектов.
pub const fn initial_fast_elements_kind() -> ElementsKind {
    ElementsKind::PackedSmiElements
}

/// Словарный ли вид.
pub const fn is_dictionary_elements_kind(kind: ElementsKind) -> bool {
    kind.value() == ElementsKind::DictionaryElements.value()
}

/// Быстрый ли arguments вид.
pub const fn is_fast_arguments_elements_kind(kind: ElementsKind) -> bool {
    kind.value() == ElementsKind::FastSloppyArgumentsElements.value()
}

/// Медленный ли arguments вид.
pub const fn is_slow_arguments_elements_kind(kind: ElementsKind) -> bool {
    kind.value() == ElementsKind::SlowSloppyArgumentsElements.value()
}

/// Sloppy arguments ли вид (диапазон fast..=slow).
pub const fn is_sloppy_arguments_elements_kind(kind: ElementsKind) -> bool {
    kind.value() >= ElementsKind::FastSloppyArgumentsElements.value()
        && kind.value() <= ElementsKind::SlowSloppyArgumentsElements.value()
}

/// Обёртка строки ли вид.
pub const fn is_string_wrapper_elements_kind(kind: ElementsKind) -> bool {
    kind.value() >= ElementsKind::FastStringWrapperElements.value()
        && kind.value() <= ElementsKind::SlowStringWrapperElements.value()
}

/// Фиксированный typed array вид.
pub const fn is_typed_array_elements_kind(kind: ElementsKind) -> bool {
    kind.value() >= FIRST_FIXED_TYPED_ARRAY_ELEMENTS_KIND.value()
        && kind.value() <= LAST_FIXED_TYPED_ARRAY_ELEMENTS_KIND.value()
}

/// RAB/GSAB typed array вид.
pub const fn is_rab_gsab_typed_array_elements_kind(kind: ElementsKind) -> bool {
    kind.value() >= FIRST_RAB_GSAB_FIXED_TYPED_ARRAY_ELEMENTS_KIND.value()
        && kind.value() <= LAST_RAB_GSAB_FIXED_TYPED_ARRAY_ELEMENTS_KIND.value()
}

/// Typed array или RAB/GSAB вид.
pub const fn is_typed_array_or_rab_gsab_elements_kind(kind: ElementsKind) -> bool {
    kind.value() >= FIRST_FIXED_TYPED_ARRAY_ELEMENTS_KIND.value()
        && kind.value() <= LAST_RAB_GSAB_FIXED_TYPED_ARRAY_ELEMENTS_KIND.value()
}

/// BigInt typed array вид.
pub const fn is_bigint_typed_array_elements_kind(kind: ElementsKind) -> bool {
    matches!(
        kind,
        ElementsKind::BigInt64Elements
            | ElementsKind::BigUint64Elements
            | ElementsKind::RabGsabBigInt64Elements
            | ElementsKind::RabGsabBigUint64Elements
    )
}

/// Float16 typed array вид.
pub const fn is_float16_typed_array_elements_kind(kind: ElementsKind) -> bool {
    matches!(kind, ElementsKind::Float16Elements | ElementsKind::RabGsabFloat16Elements)
}

/// Float typed array вид.
pub const fn is_float_typed_array_elements_kind(kind: ElementsKind) -> bool {
    matches!(
        kind,
        ElementsKind::Float16Elements
            | ElementsKind::RabGsabFloat16Elements
            | ElementsKind::Float32Elements
            | ElementsKind::Float64Elements
            | ElementsKind::RabGsabFloat32Elements
            | ElementsKind::RabGsabFloat64Elements
    )
}

/// Знаковый целочисленный typed array вид.
pub const fn is_signed_int_typed_array_elements_kind(kind: ElementsKind) -> bool {
    matches!(
        kind,
        ElementsKind::Int8Elements
            | ElementsKind::RabGsabInt8Elements
            | ElementsKind::Int16Elements
            | ElementsKind::RabGsabInt16Elements
            | ElementsKind::Int32Elements
            | ElementsKind::RabGsabInt32Elements
    )
}

/// Беззнаковый целочисленный typed array вид.
pub const fn is_unsigned_int_typed_array_elements_kind(kind: ElementsKind) -> bool {
    matches!(
        kind,
        ElementsKind::Uint8ClampedElements
            | ElementsKind::RabGsabUint8ClampedElements
            | ElementsKind::Uint8Elements
            | ElementsKind::RabGsabUint8Elements
            | ElementsKind::Uint16Elements
            | ElementsKind::RabGsabUint16Elements
            | ElementsKind::Uint32Elements
            | ElementsKind::RabGsabUint32Elements
    )
}

/// Wasm массив вид.
pub const fn is_wasm_array_elements_kind(kind: ElementsKind) -> bool {
    kind.value() == ElementsKind::WasmArrayElements.value()
}

/// SharedArray вид.
pub const fn is_shared_array_elements_kind(kind: ElementsKind) -> bool {
    kind.value() == ElementsKind::SharedArrayElements.value()
}

/// Терминальный ли вид (Holey или typed-диапазоны, как в заголовке).
pub const fn is_terminal_elements_kind(kind: ElementsKind) -> bool {
    kind.value() == TERMINAL_FAST_ELEMENTS_KIND.value()
        || is_typed_array_or_rab_gsab_elements_kind(kind)
        || is_rab_gsab_typed_array_elements_kind(kind)
}

/// Быстрый ли вид (значение не выше HoleyDouble; FIRST равен нулю).
pub const fn is_fast_elements_kind(kind: ElementsKind) -> bool {
    kind.value() <= LAST_FAST_ELEMENTS_KIND.value()
}

/// Переходный ли вид для быстрой смены элементов.
pub const fn is_transition_elements_kind(kind: ElementsKind) -> bool {
    is_fast_elements_kind(kind)
        || is_typed_array_or_rab_gsab_elements_kind(kind)
        || kind.value() == ElementsKind::FastSloppyArgumentsElements.value()
        || kind.value() == ElementsKind::FastStringWrapperElements.value()
}

/// Double ли вид (диапазон packed..=holey double).
pub const fn is_double_elements_kind(kind: ElementsKind) -> bool {
    kind.value() >= ElementsKind::PackedDoubleElements.value()
        && kind.value() <= ElementsKind::HoleyDoubleElements.value()
}

/// Любой нерасширяемый вид без исключений по заголовку.
pub const fn is_any_nonextensible_elements_kind_unchecked(kind: ElementsKind) -> bool {
    kind.value() >= FIRST_ANY_NONEXTENSIBLE_ELEMENTS_KIND.value()
        && kind.value() <= LAST_ANY_NONEXTENSIBLE_ELEMENTS_KIND.value()
}

/// Логарифм размера элемента по группам заголовка; Wasm/NoElements недостижимы.
pub const fn elements_kind_to_shift_size(kind: ElementsKind) -> i32 {
    match kind {
        ElementsKind::Uint8Elements
        | ElementsKind::Int8Elements
        | ElementsKind::Uint8ClampedElements
        | ElementsKind::RabGsabUint8Elements
        | ElementsKind::RabGsabInt8Elements
        | ElementsKind::RabGsabUint8ClampedElements => 0,
        ElementsKind::Uint16Elements
        | ElementsKind::Int16Elements
        | ElementsKind::Float16Elements
        | ElementsKind::RabGsabFloat16Elements
        | ElementsKind::RabGsabUint16Elements
        | ElementsKind::RabGsabInt16Elements => 1,
        ElementsKind::Uint32Elements
        | ElementsKind::Int32Elements
        | ElementsKind::Float32Elements
        | ElementsKind::RabGsabUint32Elements
        | ElementsKind::RabGsabInt32Elements
        | ElementsKind::RabGsabFloat32Elements => 2,
        ElementsKind::PackedDoubleElements
        | ElementsKind::HoleyDoubleElements
        | ElementsKind::Float64Elements
        | ElementsKind::BigInt64Elements
        | ElementsKind::BigUint64Elements
        | ElementsKind::RabGsabFloat64Elements
        | ElementsKind::RabGsabBigInt64Elements
        | ElementsKind::RabGsabBigUint64Elements
        | ElementsKind::PackedNonextensibleElements
        | ElementsKind::HoleyNonextensibleElements => 3,
        ElementsKind::PackedSmiElements
        | ElementsKind::PackedElements
        | ElementsKind::PackedFrozenElements
        | ElementsKind::PackedSealedElements
        | ElementsKind::HoleySmiElements
        | ElementsKind::HoleyElements
        | ElementsKind::HoleyFrozenElements
        | ElementsKind::HoleySealedElements
        | ElementsKind::DictionaryElements
        | ElementsKind::FastSloppyArgumentsElements
        | ElementsKind::SlowSloppyArgumentsElements
        | ElementsKind::FastStringWrapperElements
        | ElementsKind::SlowStringWrapperElements
        | ElementsKind::SharedArrayElements => 3,
        ElementsKind::WasmArrayElements | ElementsKind::NoElements => {
            panic!("ElementsKindToShiftSize недостижим для WasmArray/NoElements")
        }
    }
}

/// Размер элемента в байтах (1 << shift), как в заголовке.
pub const fn elements_kind_to_byte_size(kind: ElementsKind) -> i32 {
    1 << elements_kind_to_shift_size(kind)
}

#[cfg(test)]
mod tests {
    use super::super::elements_kind::*;

    /// Проверяет значения и производные границы ElementsKind из заголовка эталона.
    #[test]
    fn elements_kind_values() {
        assert_eq!(ElementsKind::PackedSmiElements.value(), 0);
        assert_eq!(ElementsKind::HoleyDoubleElements.value(), 5);
        assert_eq!(ElementsKind::Uint8Elements.value(), 18);
        assert_eq!(ElementsKind::Float16Elements.value(), 29);
        assert_eq!(ElementsKind::RabGsabUint8Elements.value(), 30);
        assert_eq!(ElementsKind::RabGsabFloat16Elements.value(), 41);
        assert_eq!(ElementsKind::WasmArrayElements.value(), 42);
        assert_eq!(ElementsKind::NoElements.value(), 43);
        assert_eq!(K_ELEMENTS_KIND_COUNT, 42);
        assert_eq!(K_FAST_ELEMENTS_KIND_COUNT, 6);
        assert_eq!(K_ELEMENTS_KIND_BITS, 6);
        assert_eq!(ElementsKind::from_bits(3), Some(ElementsKind::HoleyElements));
        assert_eq!(ElementsKind::from_bits(200), None);
    }

    /// Проверяет предикаты и размеры элементов по формулам заголовка.
    #[test]
    fn elements_kind_predicates_and_sizes() {
        assert!(is_fast_elements_kind(ElementsKind::HoleyDoubleElements));
        assert!(!is_fast_elements_kind(ElementsKind::PackedNonextensibleElements));
        assert!(is_typed_array_elements_kind(ElementsKind::Float16Elements));
        assert!(is_rab_gsab_typed_array_elements_kind(ElementsKind::RabGsabInt32Elements));
        assert!(is_typed_array_or_rab_gsab_elements_kind(ElementsKind::RabGsabUint8Elements));
        assert!(is_bigint_typed_array_elements_kind(ElementsKind::BigUint64Elements));
        assert!(is_float_typed_array_elements_kind(ElementsKind::Float32Elements));
        assert!(is_signed_int_typed_array_elements_kind(ElementsKind::RabGsabInt16Elements));
        assert!(is_unsigned_int_typed_array_elements_kind(ElementsKind::Uint8ClampedElements));
        assert!(is_dictionary_elements_kind(ElementsKind::DictionaryElements));
        assert!(is_sloppy_arguments_elements_kind(ElementsKind::SlowSloppyArgumentsElements));
        assert!(is_string_wrapper_elements_kind(ElementsKind::FastStringWrapperElements));
        assert!(is_double_elements_kind(ElementsKind::PackedDoubleElements));
        assert!(is_terminal_elements_kind(ElementsKind::HoleyElements));
        assert!(is_transition_elements_kind(ElementsKind::FastSloppyArgumentsElements));
        assert!(is_wasm_array_elements_kind(ElementsKind::WasmArrayElements));
        assert!(is_shared_array_elements_kind(ElementsKind::SharedArrayElements));
        assert_eq!(elements_kind_to_shift_size(ElementsKind::Uint8Elements), 0);
        assert_eq!(elements_kind_to_shift_size(ElementsKind::Float16Elements), 1);
        assert_eq!(elements_kind_to_shift_size(ElementsKind::Float32Elements), 2);
        assert_eq!(elements_kind_to_shift_size(ElementsKind::Float64Elements), 3);
        assert_eq!(elements_kind_to_shift_size(ElementsKind::PackedElements), 3);
        assert_eq!(elements_kind_to_byte_size(ElementsKind::Uint16Elements), 2);
        assert_eq!(initial_fast_elements_kind(), ElementsKind::PackedSmiElements);
    }

    /// Проверяет недостижимость сдвига для wasm/no-elements как в эталоне.
    #[test]
    #[should_panic]
    fn wasm_shift_unreachable() {
        elements_kind_to_shift_size(ElementsKind::WasmArrayElements);
    }
}
