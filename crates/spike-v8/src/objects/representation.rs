//! Порт `Representation` и `FieldStorageLocation` из
//! `v8/src/objects/property-details.h` эталона R0 (вынесены из
//! property_details.rs по пределу 600 строк файла; реэкспорт оттуда).

use super::property_details::{PropertyConstness, PropertyLocation};

/// Вид представления поля (Representation::Kind в эталоне).
#[repr(i8)]
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum RepresentationKind {
    /// Представления ещё нет.
    None = 0,
    /// Smi представление.
    Smi = 1,
    /// Double представление.
    Double = 2,
    /// HeapObject представление.
    HeapObject = 3,
    /// Тегированное представление.
    Tagged = 4,
    /// Wasm представление из RTT.
    WasmValue = 5,
    /// Число представлений (граница).
    NumRepresentations = 6,
}

impl RepresentationKind {
    /// Числовое значение вида.
    pub const fn value(self) -> u32 {
        self as u32
    }
}

/// Представление значения поля (Representation в эталоне).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct Representation {
    kind_: RepresentationKind,
}

impl Representation {
    /// Создаёт представление из вида.
    pub const fn from_kind(kind_: RepresentationKind) -> Self {
        Representation { kind_ }
    }

    /// Представление отсутствует.
    pub const fn none() -> Self {
        Representation { kind_: RepresentationKind::None }
    }

    /// Smi представление.
    pub const fn smi() -> Self {
        Representation { kind_: RepresentationKind::Smi }
    }

    /// Double представление.
    pub const fn double() -> Self {
        Representation { kind_: RepresentationKind::Double }
    }

    /// HeapObject представление.
    pub const fn heap_object() -> Self {
        Representation { kind_: RepresentationKind::HeapObject }
    }

    /// Тегированное представление.
    pub const fn tagged() -> Self {
        Representation { kind_: RepresentationKind::Tagged }
    }

    /// Wasm представление.
    pub const fn wasm_value() -> Self {
        Representation { kind_: RepresentationKind::WasmValue }
    }

    /// Вид представления.
    pub const fn kind(self) -> RepresentationKind {
        self.kind_
    }

    /// Нет ли представления.
    pub const fn is_none(self) -> bool {
        matches!(self.kind_, RepresentationKind::None)
    }

    /// Wasm_value ли представление.
    pub const fn is_wasm_value(self) -> bool {
        matches!(self.kind_, RepresentationKind::WasmValue)
    }

    /// Тегированное ли представление.
    pub const fn is_tagged(self) -> bool {
        matches!(self.kind_, RepresentationKind::Tagged)
    }

    /// Smi ли представление.
    pub const fn is_smi(self) -> bool {
        matches!(self.kind_, RepresentationKind::Smi)
    }

    /// Smi или тегированное ли представление.
    pub const fn is_smi_or_tagged(self) -> bool {
        self.is_smi() || self.is_tagged()
    }

    /// Double ли представление.
    pub const fn is_double(self) -> bool {
        matches!(self.kind_, RepresentationKind::Double)
    }

    /// HeapObject ли представление.
    pub const fn is_heap_object(self) -> bool {
        matches!(self.kind_, RepresentationKind::HeapObject)
    }

    /// Совместимы ли представления для загрузки (одинаковость double-сти).
    pub const fn is_compatible_for_load(self, other: Representation) -> bool {
        self.is_double() == other.is_double()
    }

    /// Совместимы ли представления для записи (полное равенство).
    pub const fn is_compatible_for_store(self, other: Representation) -> bool {
        (self.kind_ as i32) == (other.kind_ as i32)
    }

    /// Может ли смена представления потребовать deprecated карты (формула эталона).
    pub const fn might_cause_map_deprecation(self) -> bool {
        if self.is_tagged() || self.is_heap_object() || self.is_double() || self.is_wasm_value() {
            return false;
        }
        debug_assert!(self.is_none() || self.is_smi());
        true
    }

    /// Можно ли сменить представление на месте (формулы эталона).
    pub const fn can_be_in_place_changed_to(self, other: Representation) -> bool {
        if (self.kind_ as i32) == (other.kind_ as i32) {
            return true;
        }
        if self.is_wasm_value() || other.is_wasm_value() {
            return false;
        }
        if self.is_none() {
            return !other.is_double();
        }
        if !other.is_tagged() {
            return false;
        }
        true
    }

    /// Наиболее общее представление для смены на месте или текущее.
    pub const fn most_generic_in_place_change(self) -> Representation {
        if self.is_wasm_value() {
            Representation::wasm_value()
        } else {
            Representation::tagged()
        }
    }

    /// Обобщает ли это представление другое (формула эталона).
    pub const fn is_more_general_than(self, other: Representation) -> bool {
        if self.is_wasm_value() {
            return false;
        }
        if self.is_heap_object() {
            return other.is_none();
        }
        (self.kind_ as i32) > (other.kind_ as i32)
    }

    /// Помещается ли представление в другое (обобщение или равенство).
    pub const fn fits_into(self, other: Representation) -> bool {
        other.is_more_general_than(self) || (other.kind_ as i32) == (self.kind_ as i32)
    }

    /// Обобщение двух представлений как в эталоне.
    pub const fn generalize(self, other: Representation) -> Representation {
        if other.fits_into(self) {
            return self;
        }
        if other.is_more_general_than(self) {
            return other;
        }
        Representation::tagged()
    }

    /// Размер представления в байтах; None недостижим по DCHECK эталона.
    pub const fn size(self) -> i32 {
        assert!(!self.is_none(), "Representation::size для None недостижим");
        match self.kind_ {
            RepresentationKind::Double => 8,
            RepresentationKind::Tagged | RepresentationKind::Smi | RepresentationKind::HeapObject => 8,
            RepresentationKind::None | RepresentationKind::WasmValue | RepresentationKind::NumRepresentations => {
                panic!("Representation::size недостижим для этого вида")
            }
        }
    }

    /// Мнемоника представления одной буквой (Mnemonic эталона).
    pub const fn mnemonic(self) -> &'static str {
        match self.kind_ {
            RepresentationKind::None => "v",
            RepresentationKind::Tagged => "t",
            RepresentationKind::Smi => "s",
            RepresentationKind::Double => "d",
            RepresentationKind::HeapObject => "h",
            RepresentationKind::WasmValue => "w",
            RepresentationKind::NumRepresentations => panic!("Representation::mnemonic недостижим"),
        }
    }
}

/// Расположение хранения поля (FieldStorageLocation в эталоне).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct FieldStorageLocation {
    /// Смещение в словах от начала хранилища.
    pub offset_in_words: u16,
    /// В объекте ли поле.
    pub is_in_object: bool,
}

impl FieldStorageLocation {
    /// Первое хранилище поля (формула эталона).
    pub const fn first(in_object_start_in_words: u8, instance_size_in_words: i32) -> Self {
        if (in_object_start_in_words as i32) < instance_size_in_words {
            FieldStorageLocation { offset_in_words: in_object_start_in_words as u16, is_in_object: true }
        } else {
            FieldStorageLocation { offset_in_words: 2, is_in_object: false }
        }
    }

    /// Следующее хранилище после поля заданной ширины (формула эталона).
    pub const fn next(self, instance_size_in_words: i32, field_width_in_words: i32) -> Self {
        let next_offset = self.offset_in_words.wrapping_add(field_width_in_words as u16);
        if !self.is_in_object {
            return FieldStorageLocation { offset_in_words: next_offset, is_in_object: false };
        }
        if next_offset as i32 == instance_size_in_words {
            return FieldStorageLocation { offset_in_words: 2, is_in_object: false };
        }
        FieldStorageLocation { offset_in_words: next_offset, is_in_object: true }
    }
}

/// Можно ли обобщить расположение a до b (kField обобщает всё).
pub const fn is_generalizable_to_location(a: PropertyLocation, b: PropertyLocation) -> bool {
    matches!(b, PropertyLocation::Field) || matches!(a, PropertyLocation::Descriptor)
}

/// Можно ли обобщить константность a до b (Mutable обобщает всё).
pub const fn is_generalizable_to_constness(a: PropertyConstness, b: PropertyConstness) -> bool {
    matches!(b, PropertyConstness::Mutable) || matches!(a, PropertyConstness::Const)
}

/// Обобщение константности пары как в эталоне.
pub const fn generalize_constness(a: PropertyConstness, b: PropertyConstness) -> PropertyConstness {
    if matches!(a, PropertyConstness::Mutable) {
        PropertyConstness::Mutable
    } else {
        b
    }
}

#[cfg(test)]
mod tests {
    use super::super::representation::*;

    /// Проверяет Representation предикаты и обобщения из заголовка эталона.
    #[test]
    fn representation_rules() {
        assert_eq!(Representation::none().kind(), RepresentationKind::None);
        assert_eq!(Representation::smi().kind(), RepresentationKind::Smi);
        assert_eq!(Representation::double().size(), 8);
        assert_eq!(Representation::tagged().size(), 8);
        assert_eq!(Representation::smi().mnemonic(), "s");
        assert_eq!(Representation::none().mnemonic(), "v");
        assert!(Representation::none().can_be_in_place_changed_to(Representation::smi()));
        assert!(!Representation::none().can_be_in_place_changed_to(Representation::double()));
        assert!(Representation::smi().can_be_in_place_changed_to(Representation::tagged()));
        assert!(!Representation::smi().can_be_in_place_changed_to(Representation::double()));
        assert!(!Representation::wasm_value().can_be_in_place_changed_to(Representation::tagged()));
        assert!(Representation::none().might_cause_map_deprecation());
        assert!(!Representation::tagged().might_cause_map_deprecation());
        assert!(!Representation::heap_object().might_cause_map_deprecation());
        assert_eq!(Representation::smi().most_generic_in_place_change(), Representation::tagged());
        assert_eq!(Representation::wasm_value().most_generic_in_place_change(), Representation::wasm_value());
        assert!(Representation::heap_object().is_more_general_than(Representation::none()));
        assert!(Representation::tagged().is_more_general_than(Representation::smi()));
        assert!(!Representation::wasm_value().is_more_general_than(Representation::tagged()));
        assert!(Representation::double().fits_into(Representation::tagged()));
        assert_eq!(Representation::smi().generalize(Representation::double()), Representation::double());
        assert_eq!(Representation::heap_object().generalize(Representation::smi()), Representation::tagged());
        assert_eq!(Representation::smi().generalize(Representation::none()), Representation::smi());
        assert!(Representation::double().is_compatible_for_load(Representation::double()));
        assert!(!Representation::double().is_compatible_for_load(Representation::tagged()));
        assert!(Representation::smi().is_compatible_for_store(Representation::smi()));
        assert!(Representation::smi().is_smi_or_tagged());
    }

    /// Проверяет FieldStorageLocation формулы и обобщения локации/константности.
    #[test]
    fn storage_location_and_generalize() {
        assert_eq!(
            FieldStorageLocation::first(2, 5),
            FieldStorageLocation { offset_in_words: 2, is_in_object: true }
        );
        assert_eq!(
            FieldStorageLocation::first(5, 5),
            FieldStorageLocation { offset_in_words: 2, is_in_object: false }
        );
        let mid = FieldStorageLocation { offset_in_words: 4, is_in_object: true };
        assert_eq!(
            mid.next(5, 1),
            FieldStorageLocation { offset_in_words: 2, is_in_object: false }
        );
        assert_eq!(
            mid.next(6, 1),
            FieldStorageLocation { offset_in_words: 5, is_in_object: true }
        );
        let out = FieldStorageLocation { offset_in_words: 2, is_in_object: false };
        assert_eq!(
            out.next(6, 3),
            FieldStorageLocation { offset_in_words: 5, is_in_object: false }
        );
        assert!(is_generalizable_to_location(PropertyLocation::Descriptor, PropertyLocation::Field));
        assert!(is_generalizable_to_location(PropertyLocation::Descriptor, PropertyLocation::Descriptor));
        assert!(!is_generalizable_to_location(PropertyLocation::Field, PropertyLocation::Descriptor));
        assert!(is_generalizable_to_constness(PropertyConstness::Const, PropertyConstness::Mutable));
        assert!(!is_generalizable_to_constness(PropertyConstness::Mutable, PropertyConstness::Const));
        assert_eq!(
            generalize_constness(PropertyConstness::Mutable, PropertyConstness::Const),
            PropertyConstness::Mutable
        );
        assert_eq!(
            generalize_constness(PropertyConstness::Const, PropertyConstness::Mutable),
            PropertyConstness::Mutable
        );
    }

}
