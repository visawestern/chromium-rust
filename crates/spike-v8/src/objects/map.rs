//! Порт раскладки и примитивных аксессоров `Map` из `v8/src/objects/map.h`
//! и `map-inl.h` эталона R0 для 64-битной цели без сжатия указателей.
//!
//! Соответствие имён: поля → константы смещений `K_MAP_*_OFFSET`,
//! `instance_type()`/`set_instance_type` → [`instance_type`]/
//! [`set_instance_type`], размеры → [`instance_size_in_words`] и др.,
//! битовые поля → типы `Bits1`/`Bits2`/`Bits3` и аксессоры `is_*`/`set_*`.
//! Раскладка (TAGGED_SIZE_8_BYTES): map-слово @0, четыре байтовых поля
//! @8..12, instance_type u16 @12, bit_field @14, bit_field2 @15,
//! bit_field3 u32 @16, padding @20, TaggedMember-поля с @24, размер 72.
//! JS-объектные обёртки (GetInObjectPropertiesStartInWords с DCHECK
//! IsJSObjectMap) требуют сгенерированных диапазонов instance type —
//! придут со слоем генератора; здесь только сырые поля и чистые формулы.

use super::tagged::{Map, Tagged, K_HEAP_OBJECT_TAG};
use std::sync::atomic::{AtomicU16, AtomicU32, AtomicU8, Ordering};

/// Смещение instance_size_in_words в карте.
pub const K_MAP_INSTANCE_SIZE_IN_WORDS_OFFSET: usize = 8;
/// Смещение inobject_properties_start_or_constructor_function_index.
pub const K_MAP_INOBJECT_PROPERTIES_START_OFFSET: usize = 9;
/// Смещение used_or_unused_instance_size_in_words.
pub const K_MAP_USED_OR_UNUSED_INSTANCE_SIZE_IN_WORDS_OFFSET: usize = 10;
/// Смещение visitor_id в карте.
pub const K_MAP_VISITOR_ID_OFFSET: usize = 11;
/// Смещение instance_type в карте (kMapInstanceTypeOffset эталона: 8+4).
pub const K_MAP_INSTANCE_TYPE_OFFSET: usize = 12;
/// Смещение bit_field в карте.
pub const K_MAP_BIT_FIELD_OFFSET: usize = 14;
/// Смещение bit_field2 в карте.
pub const K_MAP_BIT_FIELD2_OFFSET: usize = 15;
/// Смещение bit_field3 в карте.
pub const K_MAP_BIT_FIELD3_OFFSET: usize = 16;
/// Смещение prototype в карте (первый TaggedMember после заголовка полей).
pub const K_MAP_PROTOTYPE_OFFSET: usize = 24;
/// Размер объекта Map в байтах (kSize/kHeaderSize эталона).
pub const K_MAP_SIZE: usize = 72;
/// Размер заголовка карты в байтах (kHeaderSize эталона).
pub const K_MAP_HEADER_SIZE: usize = 72;
/// Логарифм размера тегированного слова на 64-битной цели.
pub const K_TAGGED_SIZE_LOG2: u32 = 3;
/// Число добавленных полей JSObject (kFieldsAdded эталона) для формулы ниже.
pub const K_JS_OBJECT_FIELDS_ADDED: i32 = 3;

/// Адрес объекта карты без тега (ptr минус kHeapObjectTag).
///
/// Вход: `map`. Выход: адрес в куче. Зависимости: нет. Побочные эффекты: нет.
pub(super) const fn map_address(map: Tagged<Map>) -> usize {
    map.ptr().wrapping_sub(K_HEAP_OBJECT_TAG)
}

/// Атомарный байт поля карты по смещению.
///
/// Вход: `map`; `offset`. Выход: ссылка на AtomicU8 поля.
/// Зависимости: нет. Побочные эффекты: нет.
///
/// # Safety
/// Смещение обязано указывать на валидное выровненное поле карты; требование безопасности.
unsafe fn atomic_u8_at<'a>(map: Tagged<Map>, offset: usize) -> &'a AtomicU8 {
    // SAFETY: контракт помощника — валидное выровненное поле карты по смещению.
    unsafe {
        &*((map_address(map) + offset) as *const AtomicU8)
    }
}

/// Атомарное слово поля карты по смещению.
///
/// Вход: `map`; `offset`. Выход: ссылка на AtomicU16 поля.
/// Зависимости: нет. Побочные эффекты: нет.
///
/// # Safety
/// Смещение обязано указывать на валидное выровненное поле карты; требование безопасности.
unsafe fn atomic_u16_at<'a>(map: Tagged<Map>, offset: usize) -> &'a AtomicU16 {
    // SAFETY: контракт помощника — валидное выровненное поле карты по смещению.
    unsafe {
        &*((map_address(map) + offset) as *const AtomicU16)
    }
}

/// Атомарное двойное слово поля карты по смещению.
///
/// Вход: `map`; `offset`. Выход: ссылка на AtomicU32 поля.
/// Зависимости: нет. Побочные эффекты: нет.
///
/// # Safety
/// Смещение обязано указывать на валидное выровненное поле карты; требование безопасности.
unsafe fn atomic_u32_at<'a>(map: Tagged<Map>, offset: usize) -> &'a AtomicU32 {
    // SAFETY: контракт помощника — валидное выровненное поле карты по смещению.
    unsafe {
        &*((map_address(map) + offset) as *const AtomicU32)
    }
}

/// Читает instance_type карты relaxed-загрузкой u16.
///
/// Вход: `map`. Выход: сырое значение instance_type.
/// Зависимости: [`atomic_u16_at`]. Побочные эффекты: нет.
///
/// # Safety
/// Карта обязана быть валидным объектом Map; требование безопасности.
pub unsafe fn instance_type(map: Tagged<Map>) -> u16 {
    // SAFETY: контракт функции — валидная карта.
    unsafe {
        atomic_u16_at(map, K_MAP_INSTANCE_TYPE_OFFSET).load(Ordering::Relaxed)
    }
}

/// Записывает instance_type карты relaxed-записью u16.
///
/// Вход: `map`; `value`. Выход: нет.
/// Зависимости: [`atomic_u16_at`]. Побочные эффекты: записывает поле.
///
/// # Safety
/// Карта обязана быть валидным объектом Map; требование безопасности.
pub unsafe fn set_instance_type(map: Tagged<Map>, value: u16) {
    // SAFETY: контракт функции — валидная карта.
    unsafe {
        atomic_u16_at(map, K_MAP_INSTANCE_TYPE_OFFSET).store(value, Ordering::Relaxed);
    }
}

/// Читает размер экземпляра в словах.
///
/// Вход: `map`. Выход: значение поля как i32.
/// Зависимости: [`atomic_u8_at`]. Побочные эффекты: нет.
///
/// # Safety
/// Карта обязана быть валидным объектом Map; требование безопасности.
pub unsafe fn instance_size_in_words(map: Tagged<Map>) -> i32 {
    // SAFETY: контракт функции — валидная карта.
    unsafe {
        i32::from(atomic_u8_at(map, K_MAP_INSTANCE_SIZE_IN_WORDS_OFFSET).load(Ordering::Relaxed))
    }
}

/// Записывает размер экземпляра в словах с проверкой диапазона байта.
///
/// Вход: `map`; `value` в 0..=255 (CHECK эталона как assert).
/// Выход: нет. Зависимости: [`atomic_u8_at`]. Побочные эффекты: записывает поле.
///
/// # Safety
/// Карта обязана быть валидным объектом Map; требование безопасности.
pub unsafe fn set_instance_size_in_words(map: Tagged<Map>, value: i32) {
    assert!((0..=255).contains(&value), "instance_size_in_words вне uint8");
    // SAFETY: контракт функции — валидная карта.
    unsafe {
        atomic_u8_at(map, K_MAP_INSTANCE_SIZE_IN_WORDS_OFFSET).store(value as u8, Ordering::Relaxed);
    }
}

/// Размер экземпляра в байтах (сдвиг слов на kTaggedSizeLog2).
///
/// Вход: `map`. Выход: instance_size_in_words << 3.
/// Зависимости: [`instance_size_in_words`]. Побочные эффекты: нет.
///
/// # Safety
/// Карта обязана быть валидным объектом Map; требование безопасности.
pub unsafe fn instance_size(map: Tagged<Map>) -> i32 {
    // SAFETY: контракт функции — валидная карта.
    unsafe {
        instance_size_in_words(map) << K_TAGGED_SIZE_LOG2
    }
}

/// Записывает размер экземпляра в байтах.
///
/// Вход: `map`; `size_in_bytes`, кратный 8 и не более 255 слов (CHECK эталона).
/// Выход: нет. Зависимости: [`set_instance_size_in_words`]. Побочные эффекты: записывает поле.
///
/// # Safety
/// Карта обязана быть валидным объектом Map; требование безопасности.
pub unsafe fn set_instance_size(map: Tagged<Map>, size_in_bytes: i32) {
    assert!(size_in_bytes & 7 == 0, "размер экземпляра не кратен слову");
    let words = size_in_bytes >> K_TAGGED_SIZE_LOG2;
    assert!((0..=255).contains(&words), "размер экземпляра вне uint8 слов");
    // SAFETY: контракт функции — валидная карта.
    unsafe {
        set_instance_size_in_words(map, words);
    }
}

/// Читает inobject_properties_start_or_constructor_function_index.
///
/// Вход: `map`. Выход: значение байтового поля.
/// Зависимости: [`atomic_u8_at`]. Побочные эффекты: нет.
///
/// # Safety
/// Карта обязана быть валидным объектом Map; требование безопасности.
pub unsafe fn inobject_properties_start_or_constructor_function_index(map: Tagged<Map>) -> u8 {
    // SAFETY: контракт функции — валидная карта.
    unsafe {
        atomic_u8_at(map, K_MAP_INOBJECT_PROPERTIES_START_OFFSET).load(Ordering::Relaxed)
    }
}

/// Записывает inobject_properties_start_or_constructor_function_index.
///
/// Вход: `map`; `value`. Выход: нет.
/// Зависимости: [`atomic_u8_at`]. Побочные эффекты: записывает поле.
///
/// # Safety
/// Карта обязана быть валидным объектом Map; требование безопасности.
pub unsafe fn set_inobject_properties_start_or_constructor_function_index(map: Tagged<Map>, value: u8) {
    // SAFETY: контракт функции — валидная карта.
    unsafe {
        atomic_u8_at(map, K_MAP_INOBJECT_PROPERTIES_START_OFFSET).store(value, Ordering::Relaxed);
    }
}

/// Число in-object свойств: размер в словах минус старт свойств.
///
/// Вход: `map`. Выход: разница как i32 (формула GetInObjectProperties без DCHECK).
/// Зависимости: [`instance_size_in_words`]. Побочные эффекты: нет.
///
/// # Safety
/// Карта обязана быть валидным объектом Map; требование безопасности.
pub unsafe fn get_in_object_properties(map: Tagged<Map>) -> i32 {
    // SAFETY: контракт функции — валидная карта.
    unsafe {
        instance_size_in_words(map) - i32::from(inobject_properties_start_or_constructor_function_index(map))
    }
}

/// Попадает ли индекс поля в in-object область.
///
/// Вход: `map`; `field_index`. Выход: сравнение с числом in-object свойств.
/// Зависимости: [`get_in_object_properties`]. Побочные эффекты: нет.
///
/// # Safety
/// Карта обязана быть валидным объектом Map; требование безопасности.
pub unsafe fn is_field_in_object(map: Tagged<Map>, field_index: i32) -> bool {
    // SAFETY: контракт функции — валидная карта.
    unsafe {
        field_index < get_in_object_properties(map)
    }
}

/// Читает used_or_unused_instance_size_in_words.
///
/// Вход: `map`. Выход: значение поля как i32.
/// Зависимости: [`atomic_u8_at`]. Побочные эффекты: нет.
///
/// # Safety
/// Карта обязана быть валидным объектом Map; требование безопасности.
pub unsafe fn used_or_unused_instance_size_in_words(map: Tagged<Map>) -> i32 {
    // SAFETY: контракт функции — валидная карта.
    unsafe {
        i32::from(atomic_u8_at(map, K_MAP_USED_OR_UNUSED_INSTANCE_SIZE_IN_WORDS_OFFSET).load(Ordering::Relaxed))
    }
}

/// Записывает used_or_unused_instance_size_in_words с проверкой байта.
///
/// Вход: `map`; `value` в 0..=255 (CHECK эталона как assert). Выход: нет.
/// Зависимости: [`atomic_u8_at`]. Побочные эффекты: записывает поле.
///
/// # Safety
/// Карта обязана быть валидным объектом Map; требование безопасности.
pub unsafe fn set_used_or_unused_instance_size_in_words(map: Tagged<Map>, value: i32) {
    assert!((0..=255).contains(&value), "used_or_unused размер вне uint8");
    // SAFETY: контракт функции — валидная карта.
    unsafe {
        atomic_u8_at(map, K_MAP_USED_OR_UNUSED_INSTANCE_SIZE_IN_WORDS_OFFSET)
            .store(value as u8, Ordering::Relaxed);
    }
}

/// Есть ли out-of-object свойства: used_or_unused меньше kFieldsAdded.
///
/// Вход: `map`. Выход: сравнение по формуле HasOutOfObjectProperties.
/// Зависимости: [`used_or_unused_instance_size_in_words`]. Побочные эффекты: нет.
///
/// # Safety
/// Карта обязана быть валидным объектом Map; требование безопасности.
pub unsafe fn has_out_of_object_properties(map: Tagged<Map>) -> bool {
    // SAFETY: контракт функции — валидная карта.
    unsafe {
        used_or_unused_instance_size_in_words(map) < K_JS_OBJECT_FIELDS_ADDED
    }
}

/// Читает visitor_id карты как байт (VisitorId в эталоне до enum-слоя).
///
/// Вход: `map`. Выход: значение поля.
/// Зависимости: [`atomic_u8_at`]. Побочные эффекты: нет.
///
/// # Safety
/// Карта обязана быть валидным объектом Map; требование безопасности.
pub unsafe fn visitor_id(map: Tagged<Map>) -> u8 {
    // SAFETY: контракт функции — валидная карта.
    unsafe {
        atomic_u8_at(map, K_MAP_VISITOR_ID_OFFSET).load(Ordering::Relaxed)
    }
}

/// Записывает visitor_id карты.
///
/// Вход: `map`; `value`. Выход: нет.
/// Зависимости: [`atomic_u8_at`]. Побочные эффекты: записывает поле.
///
/// # Safety
/// Карта обязана быть валидным объектом Map; требование безопасности.
pub unsafe fn set_visitor_id(map: Tagged<Map>, value: u8) {
    // SAFETY: контракт функции — валидная карта.
    unsafe {
        atomic_u8_at(map, K_MAP_VISITOR_ID_OFFSET).store(value, Ordering::Relaxed);
    }
}

/// Читает bit_field карты целиком.
///
/// Вход: `map`. Выход: байт поля.
/// Зависимости: [`atomic_u8_at`]. Побочные эффекты: нет.
///
/// # Safety
/// Карта обязана быть валидным объектом Map; требование безопасности.
pub unsafe fn bit_field(map: Tagged<Map>) -> u8 {
    // SAFETY: контракт функции — валидная карта.
    unsafe {
        atomic_u8_at(map, K_MAP_BIT_FIELD_OFFSET).load(Ordering::Relaxed)
    }
}

/// Записывает bit_field карты целиком.
///
/// Вход: `map`; `value`. Выход: нет.
/// Зависимости: [`atomic_u8_at`]. Побочные эффекты: записывает поле.
///
/// # Safety
/// Карта обязана быть валидным объектом Map; требование безопасности.
pub unsafe fn set_bit_field(map: Tagged<Map>, value: u8) {
    // SAFETY: контракт функции — валидная карта.
    unsafe {
        atomic_u8_at(map, K_MAP_BIT_FIELD_OFFSET).store(value, Ordering::Relaxed);
    }
}

/// Читает неатомарный bit_field2 карты.
///
/// Вход: `map`. Выход: байт поля.
/// Зависимости: нет. Побочные эффекты: нет.
///
/// # Safety
/// Карта обязана быть валидным объектом Map без конкурентных записей поля; требование безопасности.
pub unsafe fn bit_field2(map: Tagged<Map>) -> u8 {
    // SAFETY: контракт функции — валидная карта.
    unsafe {
        std::ptr::read((map_address(map) + K_MAP_BIT_FIELD2_OFFSET) as *const u8)
    }
}

/// Записывает неатомарный bit_field2 карты.
///
/// Вход: `map`; `value`. Выход: нет.
/// Зависимости: нет. Побочные эффекты: записывает поле.
///
/// # Safety
/// Карта обязана быть валидным объектом Map без конкурентных записей поля; требование безопасности.
pub unsafe fn set_bit_field2(map: Tagged<Map>, value: u8) {
    // SAFETY: контракт функции — валидная карта.
    unsafe {
        std::ptr::write((map_address(map) + K_MAP_BIT_FIELD2_OFFSET) as *mut u8, value);
    }
}

/// Читает bit_field3 карты целиком.
///
/// Вход: `map`. Выход: слово поля.
/// Зависимости: [`atomic_u32_at`]. Побочные эффекты: нет.
///
/// # Safety
/// Карта обязана быть валидным объектом Map; требование безопасности.
pub unsafe fn bit_field3(map: Tagged<Map>) -> u32 {
    // SAFETY: контракт функции — валидная карта.
    unsafe {
        atomic_u32_at(map, K_MAP_BIT_FIELD3_OFFSET).load(Ordering::Relaxed)
    }
}

/// Записывает bit_field3 карты целиком.
///
/// Вход: `map`; `value`. Выход: нет.
/// Зависимости: [`atomic_u32_at`]. Побочные эффекты: записывает поле.
///
/// # Safety
/// Карта обязана быть валидным объектом Map; требование безопасности.
pub unsafe fn set_bit_field3(map: Tagged<Map>, value: u32) {
    // SAFETY: контракт функции — валидная карта.
    unsafe {
        atomic_u32_at(map, K_MAP_BIT_FIELD3_OFFSET).store(value, Ordering::Relaxed);
    }
}

/// Реэкспорт битовых полей карты (предел строк файла map.rs).
pub use super::map_bits::*;
pub use super::map_fields::*;

#[cfg(test)]
mod tests {
    use super::super::elements_kind::ElementsKind;
    use super::super::instance_type::{SEQ_ONE_BYTE_STRING_TYPE, SEQ_TWO_BYTE_STRING_TYPE};
    use super::super::map::*;
    use super::super::tagged::{Map, Tagged};

    /// Выровненный буфер карты на 72 байта.
    #[repr(align(8))]
    struct MapBuffer([u8; 72]);

    /// Проверяет раскладку полей карты и relaxed-доступы размеров и типа.
    #[test]
    fn map_layout_accessors() {
        let mut buf = MapBuffer([0u8; 72]);
        let map = Tagged::<Map>::from_heap_address(std::ptr::addr_of_mut!(buf.0) as usize);
        assert_eq!(K_MAP_INSTANCE_TYPE_OFFSET, 12);
        assert_eq!(K_MAP_SIZE, 72);
        // SAFETY: карта внутри валидного выровненного буфера.
        unsafe {
            set_instance_type(map, SEQ_ONE_BYTE_STRING_TYPE);
            assert_eq!(instance_type(map), SEQ_ONE_BYTE_STRING_TYPE);
            assert_eq!(buf.0[12], (SEQ_ONE_BYTE_STRING_TYPE & 0xff) as u8);
            set_instance_size_in_words(map, 3);
            assert_eq!(instance_size_in_words(map), 3);
            assert_eq!(instance_size(map), 24);
            set_instance_size(map, 40);
            assert_eq!(instance_size_in_words(map), 5);
            set_inobject_properties_start_or_constructor_function_index(map, 2);
            assert_eq!(inobject_properties_start_or_constructor_function_index(map), 2);
            assert_eq!(get_in_object_properties(map), 3);
            assert_eq!(bit_field(map), 0);
            set_is_callable(map, true);
            set_is_constructor(map, true);
            assert!(is_callable(map));
            assert!(is_constructor(map));
            assert!(!has_named_interceptor(map));
            set_elements_kind(map, ElementsKind::HoleyDoubleElements);
            assert_eq!(elements_kind(map), ElementsKind::HoleyDoubleElements);
            assert!(!is_immutable_prototype(map));
            set_enum_length(map, 37);
            assert_eq!(enum_length(map), 37);
            set_number_of_own_descriptors(map, 9);
            assert_eq!(number_of_own_descriptors(map), 9);
            set_is_dictionary_map(map, true);
            assert!(is_dictionary_map(map));
            assert!(!is_prototype_map(map));
            set_construction_counter(map, 5);
            assert_eq!(construction_counter(map), 5);
            set_instance_type(map, SEQ_TWO_BYTE_STRING_TYPE);
            assert_eq!(instance_type(map), SEQ_TWO_BYTE_STRING_TYPE);
        }
    }
}
