//! Порт `PropertyDetails` и `Representation` из
//! `v8/src/objects/property-details.h` и `property-details-inl.h`
//! эталона R0: упакованные в Smi-слово детали свойства.
//!
//! Соответствие имён: `PropertyKind` → [`PropertyKind`],
//! `PropertyLocation` → [`PropertyLocation`], `PropertyConstness` →
//! [`PropertyConstness`], `PropertyCellType` → [`PropertyCellType`],
//! `Representation` → [`Representation`], `PropertyDetails` →
//! [`PropertyDetails`] с конструкторами [`PropertyDetails::for_global`]/
//! [`PropertyDetails::for_dictionary`]/[`PropertyDetails::for_fast`]/
//! [`PropertyDetails::for_fast_without_index`]/[`PropertyDetails::empty`],
//! `FieldStorageLocation` → [`FieldStorageLocation`]. Битовые поля
//! поверх перенесённого `BitField`: kind @0(1), constness @1(1),
//! attributes @2(3), cell_type @5(3), dictionary_storage @8(23);
//! быстрый режим перекрывается: location @5(1), representation @6(3),
//! descriptor_pointer @9(10), offset_in_words @19(11), in_object @30(1).

use super::smi::from_int;
use super::tagged::{Smi, Tagged};
use crate::base::bit_field::{BitField, BitFieldValue};

pub use super::representation::*;

/// Атрибуты свойства: нет атрибутов.
pub const NONE: u32 = 0;
/// Атрибут только чтения.
pub const READ_ONLY: u32 = 1;
/// Атрибут неперечислимости.
pub const DONT_ENUM: u32 = 2;
/// Атрибут незаменяемости (неудаляемости).
pub const DONT_DELETE: u32 = 4;
/// Маска всех атрибутов (3 бита).
pub const ALL_ATTRIBUTES_MASK: u32 = READ_ONLY | DONT_ENUM | DONT_DELETE;
/// Запечатанное свойство (DONT_DELETE).
pub const SEALED: u32 = DONT_DELETE;
/// Замороженное свойство (SEALED | READ_ONLY).
pub const FROZEN: u32 = SEALED | READ_ONLY;
/// Сентинел отсутствующего свойства (не хранится в битовом поле).
pub const ABSENT: u32 = 64;
/// Число битов индекса дескриптора.
pub const K_DESCRIPTOR_INDEX_BIT_COUNT: u32 = 10;
/// Максимальное число дескрипторов (2^10 - 4).
pub const K_MAX_NUMBER_OF_DESCRIPTORS: i32 = (1 << 10) - 4;
/// Сентинел недействительного индекса перечисления (2^10 - 1).
pub const K_INVALID_ENUM_CACHE_SENTINEL: i32 = (1 << 10) - 1;
/// Начальный индекс словаря свойств.
pub const K_INITIAL_INDEX: i32 = 1;

macro_rules! impl_enum_bitfield {
    ($name:ident, $(($variant:ident, $val:expr)),+) => {
        impl $name {
            /// Числовое значение перечисления.
            pub const fn value(self) -> u32 {
                self as u32
            }
        }

        impl BitFieldValue<u32> for $name {
            /// Преобразует перечисление в базовое слово приведением.
            fn to_base(self) -> u32 {
                self.value()
            }

            /// Преобразует слово обратно в перечисление; недопустимые значения паникуют.
            fn from_base(value: u32) -> Self {
                match value {
                    $($val => $name::$variant,)+
                    _ => panic!("недопустимое значение перечисления поля"),
                }
            }
        }
    };
}

/// Вид свойства: данные или аксессор (бит 0 поля деталей).
#[repr(u32)]
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum PropertyKind {
    /// Обычное свойство-значение.
    Data = 0,
    /// Свойство-аксессор.
    Accessor = 1,
}

/// Расположение свойства: поле объекта или дескриптор.
#[repr(u32)]
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum PropertyLocation {
    /// Поле в объекте.
    Field = 0,
    /// Дескриптор в массиве дескрипторов.
    Descriptor = 1,
}

/// Константность свойства.
#[repr(u32)]
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum PropertyConstness {
    /// Переменное свойство.
    Mutable = 0,
    /// Константное свойство.
    Const = 1,
}

/// Тип ячейки глобального свойства.
#[repr(u32)]
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum PropertyCellType {
    /// Ячейка больше не отслеживается как константная.
    Mutable = 0,
    /// Premonomorphic состояние ячейки.
    Undefined = 1,
    /// Ячейке присвоено ровно один раз.
    Constant = 2,
    /// Ячейке присвоен ровно один тип.
    ConstantType = 3,
    /// Идёт переход состояния (наблюдаемо только фоновым потоком).
    InTransition = 4,
}

impl PropertyCellType {
    /// Нет ячейки (алиас Mutable равный нулю, как в эталоне).
    pub const NO_CELL: Self = Self::Mutable;
}

impl_enum_bitfield!(PropertyKind, (Data, 0), (Accessor, 1));
impl_enum_bitfield!(PropertyLocation, (Field, 0), (Descriptor, 1));
impl_enum_bitfield!(PropertyConstness, (Mutable, 0), (Const, 1));
impl_enum_bitfield!(
    PropertyCellType,
    (Mutable, 0),
    (Undefined, 1),
    (Constant, 2),
    (ConstantType, 3),
    (InTransition, 4)
);

/// Поле вида свойства (сдвиг 0 размер 1).
pub type KindField = BitField<PropertyKind, u32, 0, 1>;
/// Поле константности (сдвиг 1 размер 1).
pub type ConstnessField = BitField<PropertyConstness, u32, 1, 1>;
/// Поле атрибутов (сдвиг 2 размер 3).
pub type AttributesField = BitField<u32, u32, 2, 3>;
/// Поле типа ячейки (сдвиг 5 размер 3, словарный режим).
pub type PropertyCellTypeField = BitField<PropertyCellType, u32, 5, 3>;
/// Поле словарного хранилища (сдвиг 8 размер 23).
pub type DictionaryStorageField = BitField<u32, u32, 8, 23>;
/// Поле расположения (сдвиг 5 размер 1, быстрый режим).
pub type LocationField = BitField<PropertyLocation, u32, 5, 1>;
/// Поле представления (сдвиг 6 размер 3, быстрый режим).
pub type RepresentationField = BitField<u32, u32, 6, 3>;
/// Поле указателя дескриптора (сдвиг 9 размер 10).
pub type DescriptorPointer = BitField<u32, u32, 9, 10>;
/// Поле смещения в словах (сдвиг 19 размер 11).
pub type OffsetInWordsField = BitField<u16, u32, 19, 11>;
/// Поле in-object флага (сдвиг 30 размер 1).
pub type InObjectField = BitField<bool, u32, 30, 1>;

/// Детали свойства, упакованные в 31-битное Smi-слово (PropertyDetails).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct PropertyDetails {
    value_: u32,
}

impl PropertyDetails {
    /// Сырое упакованное значение полей.
    pub const fn raw_value(self) -> u32 {
        self.value_
    }

    /// Создаёт детали из сырого упакованного значения (явный конструктор эталона).
    pub const fn from_bits(value_: u32) -> Self {
        PropertyDetails { value_ }
    }

    /// Конструктор глобальных словарных свойств (location Field, constness Mutable).
    pub fn for_global(
        kind: PropertyKind,
        attributes: u32,
        cell_type: PropertyCellType,
        dictionary_index: i32,
    ) -> Self {
        PropertyDetails {
            value_: KindField::encode(kind)
                | LocationField::encode(PropertyLocation::Field)
                | AttributesField::encode(attributes)
                | ConstnessField::encode(PropertyConstness::Mutable)
                | DictionaryStorageField::encode(dictionary_index as u32)
                | PropertyCellTypeField::encode(cell_type),
        }
    }

    /// Конструктор словарных свойств без ячейки (cell_type NoCell).
    pub fn for_dictionary(
        kind: PropertyKind,
        attributes: u32,
        constness: PropertyConstness,
        dictionary_index: i32,
    ) -> Self {
        PropertyDetails {
            value_: KindField::encode(kind)
                | LocationField::encode(PropertyLocation::Field)
                | AttributesField::encode(attributes)
                | ConstnessField::encode(constness)
                | DictionaryStorageField::encode(dictionary_index as u32)
                | PropertyCellTypeField::encode(PropertyCellType::NO_CELL),
        }
    }

    /// Конструктор быстрых свойств с полными полями хранения (offset в байтах).
    pub fn for_fast(
        kind: PropertyKind,
        attributes: u32,
        location: PropertyLocation,
        constness: PropertyConstness,
        representation: Representation,
        field_offset: i32,
        in_object: bool,
    ) -> Self {
        assert!(field_offset % 8 == 0, "for_fast: смещение не кратно слову");
        PropertyDetails {
            value_: KindField::encode(kind)
                | AttributesField::encode(attributes)
                | LocationField::encode(location)
                | ConstnessField::encode(constness)
                | RepresentationField::encode(Self::encode_representation(representation) as u32)
                | OffsetInWordsField::encode((field_offset / 8) as u16)
                | InObjectField::encode(in_object),
        }
    }

    /// Конструктор быстрых свойств без указания индекса поля.
    pub fn for_fast_without_index(
        kind: PropertyKind,
        attributes: u32,
        location: PropertyLocation,
        constness: PropertyConstness,
        representation: Representation,
    ) -> Self {
        PropertyDetails {
            value_: KindField::encode(kind)
                | AttributesField::encode(attributes)
                | LocationField::encode(location)
                | ConstnessField::encode(constness)
                | RepresentationField::encode(Self::encode_representation(representation) as u32),
        }
    }

    /// Пустые детали свойства с заданным типом ячейки.
    pub fn empty_with_cell(cell_type: PropertyCellType) -> Self {
        Self::for_global(PropertyKind::Data, NONE, cell_type, 0)
    }

    /// Пустые детали свойства без ячейки.
    pub fn empty() -> Self {
        Self::empty_with_cell(PropertyCellType::NO_CELL)
    }

    /// Создаёт детали из Smi-значения (value_ равно значению Smi).
    pub fn from_smi(smi: Tagged<Smi>) -> Self {
        PropertyDetails { value_: smi.value() as u32 }
    }

    /// Преобразует в Smi со знаковым расширением как AsSmi эталона.
    pub fn as_smi(self) -> Tagged<Smi> {
        assert!(self.value_ < (1 << 31), "PropertyDetails::AsSmi требует 31-битное значение");
        from_int(self.value_ as i32)
    }

    /// Кодирует представление в биты поля (EncodeRepresentation).
    pub const fn encode_representation(representation: Representation) -> u8 {
        representation.kind().value() as u8
    }

    /// Декодирует представление из битов поля с паникой на недопустимом виде.
    pub fn decode_representation(bits: u32) -> Representation {
        match bits {
            0 => Representation::none(),
            1 => Representation::smi(),
            2 => Representation::double(),
            3 => Representation::heap_object(),
            4 => Representation::tagged(),
            5 => Representation::wasm_value(),
            _ => panic!("DecodeRepresentation: недопустимый вид {bits}"),
        }
    }

    /// Вид свойства из поля kind.
    pub fn kind(self) -> PropertyKind {
        KindField::decode(self.value_)
    }

    /// Расположение свойства из поля location.
    pub fn location(self) -> PropertyLocation {
        LocationField::decode(self.value_)
    }

    /// Константность из поля constness.
    pub fn constness(self) -> PropertyConstness {
        ConstnessField::decode(self.value_)
    }

    /// Атрибуты из поля attributes.
    pub fn attributes(self) -> u32 {
        AttributesField::decode(self.value_)
    }

    /// Совпадение вида и атрибутов одновременно (HasKindAndAttributes).
    pub fn has_kind_and_attributes(self, kind: PropertyKind, attributes: u32) -> bool {
        (self.value_ & (KindField::MASK | AttributesField::MASK))
            == (KindField::encode(kind) | AttributesField::encode(attributes))
    }

    /// Словарный индекс из поля dictionary_storage.
    pub fn dictionary_index(self) -> i32 {
        DictionaryStorageField::decode(self.value_) as i32
    }

    /// Представление из поля representation.
    pub fn representation(self) -> Representation {
        Self::decode_representation(RepresentationField::decode(self.value_))
    }

    /// Смещение поля в словах из поля offset_in_words.
    pub fn field_offset(self) -> u16 {
        OffsetInWordsField::decode(self.value_)
    }

    /// Ширина поля в словах; расположение обязано быть Field (DCHECK эталона).
    pub fn field_width_in_words(self) -> i32 {
        assert!(matches!(self.location(), PropertyLocation::Field), "field_width_in_words требует kField");
        1
    }

    /// Можно ли задать словарный индекс (is_valid поля хранилища).
    pub fn can_set_index(index: i32) -> bool {
        DictionaryStorageField::is_valid(index as u32)
    }

    /// Алиас проверки индекса (IsValidIndex эталона).
    pub fn is_valid_index(index: i32) -> bool {
        Self::can_set_index(index)
    }

    /// Только чтение ли свойство.
    pub fn is_read_only(self) -> bool {
        (self.attributes() & READ_ONLY) != 0
    }

    /// Конфигурируемо ли свойство (без DONT_DELETE).
    pub fn is_configurable(self) -> bool {
        (self.attributes() & DONT_DELETE) == 0
    }

    /// Неперечислимо ли свойство.
    pub fn is_dont_enum(self) -> bool {
        (self.attributes() & DONT_ENUM) != 0
    }

    /// Перечислимо ли свойство.
    pub fn is_enumerable(self) -> bool {
        !self.is_dont_enum()
    }

    /// Тип ячейки из поля cell_type.
    pub fn cell_type(self) -> PropertyCellType {
        PropertyCellTypeField::decode(self.value_)
    }

    /// В объекте ли поле.
    pub fn is_in_object(self) -> bool {
        InObjectField::decode(self.value_)
    }

    /// Расположение хранения поля.
    pub fn storage_location(self) -> FieldStorageLocation {
        FieldStorageLocation { offset_in_words: self.field_offset(), is_in_object: self.is_in_object() }
    }

    /// Указатель дескриптора из поля descriptor_pointer.
    pub fn pointer(self) -> i32 {
        DescriptorPointer::decode(self.value_) as i32
    }

    /// Копия с новым указателем дескриптора.
    pub fn set_pointer(self, i: i32) -> Self {
        PropertyDetails { value_: DescriptorPointer::update(self.value_, i as u32) }
    }

    /// Копия с новым типом ячейки.
    pub fn set_cell_type(self, cell_type: PropertyCellType) -> Self {
        PropertyDetails { value_: PropertyCellTypeField::update(self.value_, cell_type) }
    }

    /// Копия с новым словарным индексом.
    pub fn set_index(self, index: i32) -> Self {
        PropertyDetails { value_: DictionaryStorageField::update(self.value_, index as u32) }
    }

    /// Копия с новым представлением.
    pub fn copy_with_representation(self, representation: Representation) -> Self {
        PropertyDetails {
            value_: RepresentationField::update(self.value_, Self::encode_representation(representation) as u32),
        }
    }

    /// Копия с новой константностью.
    pub fn copy_with_constness(self, constness: PropertyConstness) -> Self {
        PropertyDetails { value_: ConstnessField::update(self.value_, constness) }
    }

    /// Копия с добавленными атрибутами (объединение масок).
    pub fn copy_add_attributes(self, new_attributes: u32) -> Self {
        PropertyDetails {
            value_: AttributesField::update(self.value_, self.attributes() | new_attributes),
        }
    }

    /// Байтовая форма для словарных свойств без ведения индекса (ToByte эталона).
    pub fn to_byte(self) -> u8 {
        assert!(matches!(self.location(), PropertyLocation::Field), "ToByte требует kField");
        assert!(matches!(self.cell_type(), PropertyCellType::NO_CELL), "ToByte требует NoCell");
        assert!(self.dictionary_index() == 0, "ToByte требует нулевой индекс");
        assert!(self.value_ <= 0xff, "ToByte требует помещаемость в байт");
        self.value_ as u8
    }

    /// Детали из байтовой формы с нулевым расширением (FromByte эталона).
    pub const fn from_byte(encoded_details: u8) -> Self {
        PropertyDetails { value_: encoded_details as u32 }
    }
}

#[cfg(test)]
mod tests {
    use super::super::property_details::*;
    use super::super::smi::from_int;

    /// Проверяет конструкторы PropertyDetails и доступы полей по заголовку эталона.
    #[test]
    fn property_details_constructors_and_fields() {
        assert_eq!(K_DESCRIPTOR_INDEX_BIT_COUNT, 10);
        assert_eq!(K_MAX_NUMBER_OF_DESCRIPTORS, 1020);
        assert_eq!(PropertyCellType::NO_CELL.value(), 0);
        let global = PropertyDetails::for_global(
            PropertyKind::Data,
            READ_ONLY | DONT_ENUM,
            PropertyCellType::Constant,
            5,
        );
        assert_eq!(global.raw_value(), 1356);
        assert_eq!(global.kind(), PropertyKind::Data);
        assert_eq!(global.constness(), PropertyConstness::Mutable);
        assert_eq!(global.attributes(), READ_ONLY | DONT_ENUM);
        assert_eq!(global.cell_type(), PropertyCellType::Constant);
        assert_eq!(global.dictionary_index(), 5);
        assert!(global.is_read_only());
        assert!(global.is_configurable());
        assert!(global.is_dont_enum());
        assert!(!global.is_enumerable());
        assert_eq!(PropertyDetails::empty().raw_value(), 0);
        assert_eq!(PropertyDetails::empty_with_cell(PropertyCellType::Undefined).raw_value(), 32);
        let dict = PropertyDetails::for_dictionary(
            PropertyKind::Accessor,
            DONT_DELETE,
            PropertyConstness::Const,
            7,
        );
        assert_eq!(dict.raw_value(), 1811);
        assert_eq!(dict.kind(), PropertyKind::Accessor);
        assert_eq!(dict.constness(), PropertyConstness::Const);
        assert_eq!(dict.cell_type(), PropertyCellType::NO_CELL);
        assert!(!dict.is_configurable());
        let fast = PropertyDetails::for_fast(
            PropertyKind::Data,
            NONE,
            PropertyLocation::Descriptor,
            PropertyConstness::Mutable,
            Representation::double(),
            16,
            true,
        );
        assert_eq!(fast.raw_value(), 1_074_790_560);
        assert_eq!(fast.location(), PropertyLocation::Descriptor);
        assert_eq!(fast.representation(), Representation::double());
        assert_eq!(fast.field_offset(), 2);
        assert!(fast.is_in_object());
        assert_eq!(fast.storage_location(), FieldStorageLocation { offset_in_words: 2, is_in_object: true });
        let fast_no_index = PropertyDetails::for_fast_without_index(
            PropertyKind::Data,
            READ_ONLY,
            PropertyLocation::Field,
            PropertyConstness::Mutable,
            Representation::tagged(),
        );
        assert_eq!(fast_no_index.set_pointer(42).pointer(), 42);
        assert_eq!(fast_no_index.field_width_in_words(), 1);
        assert_eq!(PropertyDetails::from_smi(from_int(1356)), global);
        assert_eq!(global.as_smi().value(), 1356);
        assert!(PropertyDetails::can_set_index(8_388_607));
        assert!(!PropertyDetails::can_set_index(8_388_608));
    }

    /// Проверяет обновляющие копии, байтовую форму и Smi-конверсию.
    #[test]
    fn property_details_updates_and_byte() {
        let base = PropertyDetails::for_dictionary(PropertyKind::Accessor, READ_ONLY, PropertyConstness::Const, 0);
        assert_eq!(base.to_byte(), 7);
        assert_eq!(PropertyDetails::from_byte(7), base);
        let moved = base
            .set_index(9)
            .set_cell_type(PropertyCellType::ConstantType)
            .copy_with_constness(PropertyConstness::Mutable)
            .copy_add_attributes(DONT_ENUM);
        assert_eq!(moved.dictionary_index(), 9);
        assert_eq!(moved.cell_type(), PropertyCellType::ConstantType);
        assert_eq!(moved.constness(), PropertyConstness::Mutable);
        assert_eq!(moved.attributes(), READ_ONLY | DONT_ENUM);
        assert!(moved.has_kind_and_attributes(PropertyKind::Accessor, READ_ONLY | DONT_ENUM));
        assert!(!moved.has_kind_and_attributes(PropertyKind::Data, READ_ONLY));
        let copied = moved.copy_with_representation(Representation::smi());
        assert_eq!(copied.representation(), Representation::smi());
    }

}
