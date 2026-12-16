//! Чистые шаги перехода на словарные свойства из `map-inl.h`
//! эталона R0: `Map::UnusedPropertyFields`, `UnusedInObjectProperties`,
//! `TooManyFastProperties` и подсчёт `NumberOfFields`.
//!
//! Вход: карта вызывающего слоя (валидная Map), дескрипторы, режим
//! записи и порог мягкого лимита из реестра настроек.
//! Выход: числа неиспользуемых полей, решение о словарной
//! нормализации и выбор режима PropertyNormalizationMode.
//! Зависимости: `used_or_unused_instance_size_in_words`,
//! `instance_size_in_words`, `get_in_object_properties` и
//! `get_details`/`instance_descriptors` существующего порта.
//! Побочные эффекты: чтение полей; паника при DCHECK нарушениях.
//! Безопасности: функции с unsafe требуют валидную Map/массив; см. SAFETY.


use super::descriptor_array::get_details;
use super::map::{get_in_object_properties, instance_size_in_words, used_or_unused_instance_size_in_words, K_JS_OBJECT_FIELDS_ADDED};
use super::map_bits::{is_prototype_map, number_of_own_descriptors};
use super::map_fields::instance_descriptors;
use super::map_normalize::PropertyNormalizationMode;
use super::property_details::PropertyLocation;
use super::tagged::{DescriptorArray, Map, Tagged};

/// Порядок значений StoreOrigin эталона (globals.h).
#[repr(i32)]
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum StoreOrigin {
    /// Возможен ключевой store.
    MaybeKeyed = 0,
    /// Именованный store.
    Named = 1,
}

impl StoreOrigin {
    /// Числовое значение.
    pub const fn value(self) -> i32 {
        self as i32
    }
}

/// UnusedPropertyFields эталона: при used >= kFieldsAdded slack равен
/// размеру минус used, иначе used кодирует slack property array.
///
/// Вход: `map`; `is_js_object_map`. Выход: число неиспользуемых полей.
/// Зависимости: [`used_or_unused_instance_size_in_words`], [`instance_size_in_words`].
/// Побочные эффекты: паника при не-JSObject карте с ненулевым used
/// (DCHECK_IMPLIES оригинала как assert).
///
/// # Safety
/// Карта обязана быть валидным Map; требование безопасности.
pub unsafe fn unused_property_fields_of(map: Tagged<Map>, is_js_object_map: bool) -> i32 {
    // SAFETY: контракт функции — валидная карта.
    unsafe {
        let value = used_or_unused_instance_size_in_words(map);
        assert!(is_js_object_map || value == 0, "UnusedPropertyFields: не-JSObject карта обязана иметь used 0");
        if value >= K_JS_OBJECT_FIELDS_ADDED {
            instance_size_in_words(map) - value
        } else {
            value
        }
    }
}

/// UnusedInObjectProperties эталона: как UnusedPropertyFields, но 0
/// для out-of-object свойств.
///
/// Вход: `map`; `is_js_object_map`. Выход: неиспользуемые in-object поля.
/// Зависимости: [`used_or_unused_instance_size_in_words`], [`instance_size_in_words`].
/// Побочные эффекты: паника при не-JSObject карте с ненулевым used.
///
/// # Safety
/// Карта обязана быть валидным Map; требование безопасности.
pub unsafe fn unused_in_object_properties_of(map: Tagged<Map>, is_js_object_map: bool) -> i32 {
    // SAFETY: контракт функции — валидная карта.
    unsafe {
        let value = used_or_unused_instance_size_in_words(map);
        assert!(is_js_object_map || value == 0, "UnusedInObjectProperties: не-JSObject карта обязана иметь used 0");
        if value >= K_JS_OBJECT_FIELDS_ADDED {
            instance_size_in_words(map) - value
        } else {
            0
        }
    }
}

/// NumberOfFields эталона: число собственных дескрипторов Field-локации.
///
/// Вход: `descriptors`; `nof` (собственное число записей). Выход: счётчик.
/// Зависимости: [`get_details`]. Побочные эффекты: нет.
///
/// # Safety
/// Дескрипторы обязаны быть валидным DescriptorArray; требование безопасности.
pub unsafe fn number_of_fields_of(descriptors: Tagged<DescriptorArray>, nof: i32) -> i32 {
    // SAFETY: контракт функции — валидный массив вызывающего.
    unsafe {
        let mut result = 0;
        for i in 0..nof {
            if get_details(descriptors, i).location() == PropertyLocation::Field {
                result += 1;
            }
        }
        result
    }
}

/// TooManyFastProperties эталона: решение о словарной нормализации
/// при отсутствии неиспользуемых полей, ключевом store, не-prototype
/// карте и внешних полях сверх лимита max(soft limit, in-object).
///
/// Вход: `map`; `store_origin`; `fast_properties_soft_limit` (значение
/// флага реестра вызывающего); `is_js_object_map`. Выход: признак.
/// Зависимости: [`unused_property_fields_of`], [`number_of_fields_of`],
/// [`instance_descriptors`], [`number_of_own_descriptors`], [`get_in_object_properties`].
/// Побочные эффекты: паника при не-JSObject карте с ненулевым used.
///
/// # Safety
/// Карта обязана быть валидным Map с валидными дескрипторами; требование безопасности.
pub unsafe fn too_many_fast_properties_of(
    map: Tagged<Map>,
    store_origin: StoreOrigin,
    fast_properties_soft_limit: i32,
    is_js_object_map: bool,
) -> bool {
    // SAFETY: контракт функции — валидная карта вызывающего.
    unsafe {
        if unused_property_fields_of(map, is_js_object_map) != 0 {
            return false;
        }
        if store_origin != StoreOrigin::MaybeKeyed {
            return false;
        }
        if is_prototype_map(map) {
            return false;
        }
        let in_object = get_in_object_properties(map);
        let limit = if fast_properties_soft_limit > in_object { fast_properties_soft_limit } else { in_object };
        let external = number_of_fields_of(instance_descriptors(map), number_of_own_descriptors(map)) - in_object;
        external > limit
    }
}

/// Режим нормализации по prototype-признаку карты как у вызывающих
/// TransitionToAccessorProperty эталона: prototype сохраняет
/// in-object свойства, обычная карта очищает.
///
/// Вход: `is_prototype_map`. Выход: режим.
/// Зависимости: нет. Побочные эффекты: нет.
pub const fn normalization_mode_for(is_prototype_map: bool) -> PropertyNormalizationMode {
    if is_prototype_map {
        PropertyNormalizationMode::KeepInobjectProperties
    } else {
        PropertyNormalizationMode::ClearInobjectProperties
    }
}

#[cfg(test)]
mod tests {
    use super::super::descriptor_array::{set_details as descriptor_set_details, set_key as descriptor_set_key};
    use super::super::map::{set_instance_size_in_words, set_inobject_properties_start_or_constructor_function_index, set_used_or_unused_instance_size_in_words};
    use super::super::map_bits::set_is_prototype_map;
    use super::super::map_normalize::PropertyNormalizationMode;
    use super::super::map_slow_properties::*;
    use super::super::name::{create_hash_field_value, HashFieldType};
    use super::super::property_details::{PropertyConstness, PropertyDetails, PropertyKind, PropertyLocation, NONE};
    use super::super::representation::Representation;
    use super::super::tagged::{DescriptorArray, Map, MaybeObject, Name, Object, Tagged};
    use super::super::tagged_field::{NoWriteBarrier, WriteBarrierMode};

    /// Буферы фаз: карта (72), дескрипторы (128), имя (16).
    #[repr(align(8))]
    struct MapBuffer([u8; 72]);
    #[repr(align(8))]
    struct DescriptorBuffer([u8; 128]);
    #[repr(align(8))]
    struct NameBuffer([u8; 16]);

    /// Создаёт карту с размером в словах, стартом in-object и used-байтом.
    ///
    /// # Safety
    /// Буфер обязан быть валидным выровненным объектом; требование безопасности.
    unsafe fn make_map(buf: &mut MapBuffer, size_in_words: i32, inobject_start: u8, used: i32) -> Tagged<Map> {
        // SAFETY: контракт помощника — валидный буфер вызывающего.
        unsafe {
            let map = Tagged::<Map>::from_heap_address(std::ptr::addr_of_mut!(buf.0) as usize);
            set_instance_size_in_words(map, size_in_words);
            set_inobject_properties_start_or_constructor_function_index(map, inobject_start);
            set_used_or_unused_instance_size_in_words(map, used);
            map
        }
    }

    /// Создаёт дескрипторы из списка локаций.
    ///
    /// # Safety
    /// Буферы обязаны быть валидными; требование безопасности.
    unsafe fn make_descriptors(desc_buf: &mut DescriptorBuffer, name_buf: &mut NameBuffer, locations: &[PropertyLocation]) -> Tagged<DescriptorArray> {
        // SAFETY: контракт помощника — валидные буферы вызывающего.
        unsafe {
            let field = create_hash_field_value(7, HashFieldType::Hash);
            name_buf.0[8..12].copy_from_slice(&field.to_le_bytes());
            let name = Tagged::<Name>::from_heap_address(std::ptr::addr_of!(name_buf.0) as usize);
            let descriptors = Tagged::<DescriptorArray>::from_heap_address(std::ptr::addr_of_mut!(desc_buf.0) as usize);
            std::ptr::write((std::ptr::addr_of_mut!(desc_buf.0) as usize + 10) as *mut u16, locations.len() as u16);
            let hole = Tagged::<Object>::from_raw(0x5701);
            for (i, location) in locations.iter().enumerate() {
                let details = PropertyDetails::for_fast_without_index(PropertyKind::Data, NONE, *location, PropertyConstness::Mutable, Representation::tagged());
                descriptor_set_key(descriptors, i as i32, name, WriteBarrierMode::SkipWriteBarrier, &mut NoWriteBarrier);
                descriptor_set_details(descriptors, i as i32, details, WriteBarrierMode::SkipWriteBarrier, &mut NoWriteBarrier);
                super::super::descriptor_array::set_value(
                    descriptors,
                    i as i32,
                    hole.unchecked_cast::<MaybeObject>(),
                    WriteBarrierMode::SkipWriteBarrier,
                    &mut NoWriteBarrier,
                );
            }
            descriptors
        }
    }

    /// Проверяет порядок значений StoreOrigin эталона.
    #[test]
    fn store_origin_values() {
        assert_eq!(StoreOrigin::MaybeKeyed.value(), 0);
        assert_eq!(StoreOrigin::Named.value(), 1);
    }

    /// Проверяет UnusedPropertyFields и UnusedInObjectProperties.
    #[test]
    fn unused_fields_formulas() {
        let mut buf = MapBuffer([0u8; 72]);
        // SAFETY: карта внутри валидного буфера.
        unsafe {
            // used >= kFieldsAdded(3): in-object ветка.
            let map = make_map(&mut buf, 12, 8, 5);
            assert_eq!(unused_property_fields_of(map, true), 7);
            assert_eq!(unused_in_object_properties_of(map, true), 7);
            // used < 3: out-of-object slack.
            set_used_or_unused_instance_size_in_words(map, 2);
            assert_eq!(unused_property_fields_of(map, true), 2);
            assert_eq!(unused_in_object_properties_of(map, true), 0);
            // Не-JSObject несёт 0.
            set_used_or_unused_instance_size_in_words(map, 0);
            assert_eq!(unused_property_fields_of(map, false), 0);
        }
    }

    /// Проверяет панику DCHECK_IMPLIES не-JSObject с ненулевым used.
    #[test]
    #[should_panic]
    fn unused_fields_non_js_object_panics() {
        let mut buf = MapBuffer([0u8; 72]);
        // SAFETY: карта валидна; паника ожидаема по DCHECK оригинала.
        unsafe {
            let map = make_map(&mut buf, 12, 8, 5);
            let _ = unused_property_fields_of(map, false);
        }
    }

    /// Проверяет подсчёт Field-записей среди собственных дескрипторов.
    #[test]
    fn number_of_fields_count() {
        let mut desc_buf = DescriptorBuffer([0u8; 128]);
        let mut name_buf = NameBuffer([0u8; 16]);
        // SAFETY: буферы валидны.
        unsafe {
            let descriptors = make_descriptors(
                &mut desc_buf,
                &mut name_buf,
                &[
                    PropertyLocation::Field,
                    PropertyLocation::Descriptor,
                    PropertyLocation::Field,
                    PropertyLocation::Field,
                ],
            );
            assert_eq!(number_of_fields_of(descriptors, 4), 3);
            assert_eq!(number_of_fields_of(descriptors, 2), 1);
            assert_eq!(number_of_fields_of(descriptors, 0), 0);
        }
    }

    /// Проверяет решение TooManyFastProperties.
    #[test]
    fn too_many_fast_properties_decision() {
        let mut buf = MapBuffer([0u8; 72]);
        let mut desc_buf = DescriptorBuffer([0u8; 128]);
        let mut name_buf = NameBuffer([0u8; 16]);
        // SAFETY: все объекты внутри валидных буферов теста.
        unsafe {
            // Неиспользуемые поля есть — рано.
            let map = make_map(&mut buf, 12, 8, 5);
            assert!(!too_many_fast_properties_of(map, StoreOrigin::MaybeKeyed, 10, true));
            // used = instance_size_in_words → unused 0; named origin не срабатывает.
            set_used_or_unused_instance_size_in_words(map, 12);
            assert!(!too_many_fast_properties_of(map, StoreOrigin::Named, 10, true));
            // prototype-карта не срабатывает.
            set_is_prototype_map(map, true);
            assert!(!too_many_fast_properties_of(map, StoreOrigin::MaybeKeyed, 10, true));
            set_is_prototype_map(map, false);
            // external = 10 полей − 4 in-object = 6; limit = max(soft, 4).
            let locations = [PropertyLocation::Field; 10];
            let descriptors = make_descriptors(&mut desc_buf, &mut name_buf, &locations);
            super::super::map_fields::set_instance_descriptors(map, descriptors);
            super::super::map_bits::set_number_of_own_descriptors(map, 10);
            assert!(too_many_fast_properties_of(map, StoreOrigin::MaybeKeyed, 0, true));
            assert!(too_many_fast_properties_of(map, StoreOrigin::MaybeKeyed, 5, true));
            // external == limit при limit 6.
            assert!(!too_many_fast_properties_of(map, StoreOrigin::MaybeKeyed, 6, true));
        }
    }

    /// Проверяет выбор режима нормализации для prototype и обычной карты.
    #[test]
    fn mode_for_prototype() {
        assert_eq!(normalization_mode_for(true), PropertyNormalizationMode::KeepInobjectProperties);
        assert_eq!(normalization_mode_for(false), PropertyNormalizationMode::ClearInobjectProperties);
    }
}
