//! Битовые поля карты эталона (Bits1/Bits2/Bits3 из map.h; вынесены из
//! map.rs по пределу 600 строк файла, реэкспорт оттуда).

use super::elements_kind::ElementsKind;
use super::map::{bit_field, bit_field2, bit_field3, set_bit_field, set_bit_field2, set_bit_field3};
use super::tagged::{Map, Tagged};
use crate::base::bit_field::BitField;

/// Бит IsCallable поля bit_field (Bits1, сдвиг 0 размер 1).
pub type IsCallableBit = BitField<bool, u8, 0, 1>;
/// Бит HasNamedInterceptor поля bit_field (сдвиг 1 размер 1).
pub type HasNamedInterceptorBit = BitField<bool, u8, 1, 1>;
/// Бит HasIndexedInterceptor поля bit_field (сдвиг 2 размер 1).
pub type HasIndexedInterceptorBit = BitField<bool, u8, 2, 1>;
/// Бит IsUndetectable поля bit_field (сдвиг 3 размер 1).
pub type IsUndetectableBit = BitField<bool, u8, 3, 1>;
/// Бит IsAccessCheckNeeded поля bit_field (сдвиг 4 размер 1).
pub type IsAccessCheckNeededBit = BitField<bool, u8, 4, 1>;
/// Бит IsConstructor поля bit_field (сдвиг 5 размер 1).
pub type IsConstructorBit = BitField<bool, u8, 5, 1>;
/// Бит IsExtendedMap поля bit_field (сдвиг 6 размер 1).
pub type IsExtendedMapBit = BitField<bool, u8, 6, 1>;
/// Бит NewTargetIsBase поля bit_field2 (сдвиг 0 размер 1).
pub type NewTargetIsBaseBit = BitField<bool, u8, 0, 1>;
/// Бит IsImmutablePrototype поля bit_field2 (сдвиг 1 размер 1).
pub type IsImmutablePrototypeBit = BitField<bool, u8, 1, 1>;
/// Поле ElementsKind поля bit_field2 (сдвиг 2 размер 6).
pub type ElementsKindBits = BitField<ElementsKind, u8, 2, 6>;
/// Поле EnumLength поля bit_field3 (сдвиг 0 размер 10).
pub type EnumLengthBits = BitField<i32, u32, 0, 10>;
/// Поле NumberOfOwnDescriptors поля bit_field3 (сдвиг 10 размер 10).
pub type NumberOfOwnDescriptorsBits = BitField<i32, u32, 10, 10>;
/// Бит IsPrototypeMap поля bit_field3 (сдвиг 20 размер 1).
pub type IsPrototypeMapBit = BitField<bool, u32, 20, 1>;
/// Бит IsDictionaryMap поля bit_field3 (сдвиг 21 размер 1).
pub type IsDictionaryMapBit = BitField<bool, u32, 21, 1>;
/// Бит OwnsDescriptors поля bit_field3 (сдвиг 22 размер 1).
pub type OwnsDescriptorsBit = BitField<bool, u32, 22, 1>;
/// Бит IsInRetainedMapList поля bit_field3 (сдвиг 23 размер 1).
pub type IsInRetainedMapListBit = BitField<bool, u32, 23, 1>;
/// Бит IsDeprecated поля bit_field3 (сдвиг 24 размер 1).
pub type IsDeprecatedBit = BitField<bool, u32, 24, 1>;
/// Бит IsUnstable поля bit_field3 (сдвиг 25 размер 1).
pub type IsUnstableBit = BitField<bool, u32, 25, 1>;
/// Бит IsMigrationTarget поля bit_field3 (сдвиг 26 размер 1).
pub type IsMigrationTargetBit = BitField<bool, u32, 26, 1>;
/// Бит IsExtensible поля bit_field3 (сдвиг 27 размер 1).
pub type IsExtensibleBit = BitField<bool, u32, 27, 1>;
/// Бит MayHaveInterestingProperties поля bit_field3 (сдвиг 28 размер 1).
pub type MayHaveInterestingPropertiesBit = BitField<bool, u32, 28, 1>;
/// Поле ConstructionCounter поля bit_field3 (сдвиг 29 размер 3).
pub type ConstructionCounterBits = BitField<i32, u32, 29, 3>;

macro_rules! bool_bit_u8 {
    ($getter:ident, $setter:ident, $bit:ty, $field_get:ident, $field_set:ident) => {
        /// Читает булев бит поля карты.
        ///
        /// Вход: `map`. Выход: значение бита. Зависимости: [`bit_field`]/[`bit_field3`]. Побочные эффекты: нет.
        ///
        /// # Safety
        /// Карта обязана быть валидным объектом Map; требование безопасности.
        pub unsafe fn $getter(map: Tagged<Map>) -> bool {
            // SAFETY: контракт аксессора — валидная карта.
            unsafe {
                <$bit>::decode($field_get(map))
            }
        }

        /// Записывает булев бит поля карты, сохраняя остальные биты.
        ///
        /// Вход: `map`; `value`. Выход: нет. Зависимости: [`set_bit_field`]/[`set_bit_field3`]. Побочные эффекты: записывает поле.
        ///
        /// # Safety
        /// Карта обязана быть валидным объектом Map; требование безопасности.
        pub unsafe fn $setter(map: Tagged<Map>, value: bool) {
            // SAFETY: контракт аксессора — валидная карта.
            unsafe {
                $field_set(map, <$bit>::update($field_get(map), value));
            }
        }
    };
}

macro_rules! int_field_u32 {
    ($getter:ident, $setter:ident, $bit:ty) => {
        /// Читает целочисленное поле bit_field3.
        ///
        /// Вход: `map`. Выход: значение поля. Зависимости: [`bit_field3`]. Побочные эффекты: нет.
        ///
        /// # Safety
        /// Карта обязана быть валидным объектом Map; требование безопасности.
        pub unsafe fn $getter(map: Tagged<Map>) -> i32 {
            // SAFETY: контракт аксессора — валидная карта.
            unsafe {
                <$bit>::decode(bit_field3(map))
            }
        }

        /// Записывает целочисленное поле bit_field3 с проверкой ширины.
        ///
        /// Вход: `map`; `value`. Выход: нет. Зависимости: [`set_bit_field3`]. Побочные эффекты: записывает поле.
        ///
        /// # Safety
        /// Карта обязана быть валидным объектом Map; требование безопасности.
        pub unsafe fn $setter(map: Tagged<Map>, value: i32) {
            // SAFETY: контракт аксессора — валидная карта.
            unsafe {
                set_bit_field3(map, <$bit>::update(bit_field3(map), value));
            }
        }
    };
}

bool_bit_u8!(is_callable, set_is_callable, IsCallableBit, bit_field, set_bit_field);
bool_bit_u8!(has_named_interceptor, set_has_named_interceptor, HasNamedInterceptorBit, bit_field, set_bit_field);
bool_bit_u8!(has_indexed_interceptor, set_has_indexed_interceptor, HasIndexedInterceptorBit, bit_field, set_bit_field);
bool_bit_u8!(is_undetectable, set_is_undetectable, IsUndetectableBit, bit_field, set_bit_field);
bool_bit_u8!(is_access_check_needed, set_is_access_check_needed, IsAccessCheckNeededBit, bit_field, set_bit_field);
bool_bit_u8!(is_constructor, set_is_constructor, IsConstructorBit, bit_field, set_bit_field);
bool_bit_u8!(is_extended_map, set_is_extended_map, IsExtendedMapBit, bit_field, set_bit_field);
bool_bit_u8!(is_prototype_map, set_is_prototype_map, IsPrototypeMapBit, bit_field3, set_bit_field3);
bool_bit_u8!(is_dictionary_map, set_is_dictionary_map, IsDictionaryMapBit, bit_field3, set_bit_field3);
bool_bit_u8!(owns_descriptors, set_owns_descriptors, OwnsDescriptorsBit, bit_field3, set_bit_field3);
bool_bit_u8!(is_in_retained_map_list, set_is_in_retained_map_list, IsInRetainedMapListBit, bit_field3, set_bit_field3);
bool_bit_u8!(is_deprecated, set_is_deprecated, IsDeprecatedBit, bit_field3, set_bit_field3);
bool_bit_u8!(is_unstable, set_is_unstable, IsUnstableBit, bit_field3, set_bit_field3);
bool_bit_u8!(is_migration_target, set_is_migration_target, IsMigrationTargetBit, bit_field3, set_bit_field3);
bool_bit_u8!(is_extensible, set_is_extensible, IsExtensibleBit, bit_field3, set_bit_field3);
bool_bit_u8!(
    may_have_interesting_properties,
    set_may_have_interesting_properties,
    MayHaveInterestingPropertiesBit,
    bit_field3,
    set_bit_field3
);
int_field_u32!(enum_length, set_enum_length, EnumLengthBits);
int_field_u32!(number_of_own_descriptors, set_number_of_own_descriptors, NumberOfOwnDescriptorsBits);
int_field_u32!(construction_counter, set_construction_counter, ConstructionCounterBits);

/// Читает бит NewTargetIsBase поля bit_field2.
///
/// Вход: `map`. Выход: значение бита.
/// Зависимости: [`bit_field2`]. Побочные эффекты: нет.
///
/// # Safety
/// Карта обязана быть валидным объектом Map; требование безопасности.
pub unsafe fn new_target_is_base(map: Tagged<Map>) -> bool {
    // SAFETY: контракт функции — валидная карта.
    unsafe {
        NewTargetIsBaseBit::decode(bit_field2(map))
    }
}

/// Записывает бит NewTargetIsBase поля bit_field2.
///
/// Вход: `map`; `value`. Выход: нет.
/// Зависимости: [`set_bit_field2`]. Побочные эффекты: записывает поле.
///
/// # Safety
/// Карта обязана быть валидным объектом Map; требование безопасности.
pub unsafe fn set_new_target_is_base(map: Tagged<Map>, value: bool) {
    // SAFETY: контракт функции — валидная карта.
    unsafe {
        set_bit_field2(map, NewTargetIsBaseBit::update(bit_field2(map), value));
    }
}

/// Читает бит IsImmutablePrototype поля bit_field2.
///
/// Вход: `map`. Выход: значение бита.
/// Зависимости: [`bit_field2`]. Побочные эффекты: нет.
///
/// # Safety
/// Карта обязана быть валидным объектом Map; требование безопасности.
pub unsafe fn is_immutable_prototype(map: Tagged<Map>) -> bool {
    // SAFETY: контракт функции — валидная карта.
    unsafe {
        IsImmutablePrototypeBit::decode(bit_field2(map))
    }
}

/// Записывает бит IsImmutablePrototype поля bit_field2.
///
/// Вход: `map`; `value`. Выход: нет.
/// Зависимости: [`set_bit_field2`]. Побочные эффекты: записывает поле.
///
/// # Safety
/// Карта обязана быть валидным объектом Map; требование безопасности.
pub unsafe fn set_is_immutable_prototype(map: Tagged<Map>, value: bool) {
    // SAFETY: контракт функции — валидная карта.
    unsafe {
        set_bit_field2(map, IsImmutablePrototypeBit::update(bit_field2(map), value));
    }
}

/// Читает ElementsKind из bit_field2; недопустимые биты паникуют при декодировании.
///
/// Вход: `map`. Выход: вид элементов.
/// Зависимости: [`bit_field2`]. Побочные эффекты: нет.
///
/// # Safety
/// Карта обязана быть валидным объектом Map; требование безопасности.
pub unsafe fn elements_kind(map: Tagged<Map>) -> ElementsKind {
    // SAFETY: контракт функции — валидная карта.
    unsafe {
        ElementsKindBits::decode(bit_field2(map))
    }
}

/// Записывает ElementsKind в bit_field2, сохраняя остальные биты.
///
/// Вход: `map`; `kind`. Выход: нет.
/// Зависимости: [`set_bit_field2`]. Побочные эффекты: записывает поле.
///
/// # Safety
/// Карта обязана быть валидным объектом Map; требование безопасности.
pub unsafe fn set_elements_kind(map: Tagged<Map>, kind: ElementsKind) {
    // SAFETY: контракт функции — валидная карта.
    unsafe {
        set_bit_field2(map, ElementsKindBits::update(bit_field2(map), kind));
    }
}

