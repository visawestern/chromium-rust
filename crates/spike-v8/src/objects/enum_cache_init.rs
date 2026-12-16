//! План инициализации enum cache карты из
//! `FastKeyAccumulator::InitializeFastPropertyEnumCache` (keys.cc) и
//! `Map::NumberOfEnumerableProperties` (map.cc) эталона R0.
//!
//! Вход: карта и дескрипторы вызывающего слоя, длина перечисления,
//! длина уже кэшированных ключей, предикат символа и признак
//! dictionary карты через map_bits.
//! Выход: ключи перечислимых не-символьных свойств и опциональные
//! индексы загрузки полей.
//! Зависимости: DescriptorArray get_details/get_key, map_bits
//! (enum_length/is_dictionary_map), план хранилища раунда 197 и
//! константы заголовков JSObject/PropertyArray порта.
//! Побочные эффекты: нет; паника при нарушении DCHECK оригинала.
//! Безопасности: unsafe функции требуют валидные Map/DescriptorArray.


use super::descriptor_array::{get_details, get_key};
use super::js_object::K_JS_OBJECT_HEADER_SIZE;
use super::map_bits::{enum_length as map_enum_length, is_dictionary_map};
use super::name_dictionary::{FieldStoragePlan, K_PROPERTY_ARRAY_DATA_START};
use super::property_details::K_INVALID_ENUM_CACHE_SENTINEL;
use super::tagged::{DescriptorArray, Map, Tagged};

/// Число перечислимых не-символьных собственных свойств
/// (NumberOfEnumerableProperties эталона).
///
/// Вход: `descriptors`; `nof`; `is_symbol`. Выход: счётчик.
/// Зависимости: [`get_details`]. Побочные эффекты: нет.
///
/// # Safety
/// Дескрипторы обязаны быть валидным DescriptorArray; требование безопасности.
pub unsafe fn number_of_enumerable_properties_of<S: Fn(usize) -> bool>(
    descriptors: Tagged<DescriptorArray>,
    nof: i32,
    is_symbol: &S,
) -> i32 {
    // SAFETY: контракт функции — валидный массив вызывающего.
    unsafe {
        let mut result = 0;
        for i in 0..nof {
            let details = get_details(descriptors, i);
            if !details.is_dont_enum() && !is_symbol(get_key(descriptors, i).ptr()) {
                result += 1;
            }
        }
        result
    }
}

/// LoadByFieldIndex эталона: смещение в словах минус заголовок хранилища
/// (JSObject или PropertyArray), out-of-object кодируется отрицанием,
/// результат сдвигается на бит и помечается double.
///
/// Вход: `plan` плана хранилища раунда 197. Выход: кодированный индекс.
/// Зависимости: [`K_JS_OBJECT_HEADER_SIZE`], [`K_PROPERTY_ARRAY_DATA_START`].
/// Побочные эффекты: нет.
pub fn load_by_field_index_of(plan: FieldStoragePlan) -> i32 {
    let mut result = plan.offset_in_words;
    if plan.is_in_object {
        result -= (K_JS_OBJECT_HEADER_SIZE / 8) as i32;
    } else {
        result -= (K_PROPERTY_ARRAY_DATA_START / 8) as i32;
        result = -result - 1;
    }
    let shifted = (result as u32) << 1;
    if plan.is_double {
        (shifted | 1) as i32
    } else {
        shifted as i32
    }
}

/// План enum cache: ключи и индексы загрузки (Some при fields_only).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct EnumCacheKeysPlan {
    /// Ключи в порядке дескрипторов.
    pub keys: Vec<usize>,
    /// Индексы загрузки полей при fields_only.
    pub indices: Option<Vec<i32>>,
}

/// План InitializeFastPropertyEnumCache без фабрики: проверки DCHECK
/// оригинала, отбор ключей перечислимых не-символьных свойств и
/// индексов при fields_only. Аллокация массивов, InitializeOrChangeEnumCache
/// и SetEnumLength остаются слоями фабрики/карты вызывающего.
///
/// Вход: `map`; `descriptors`; `enum_length`; `cached_keys_length`;
/// `is_symbol`. Выход: план ключей/индексов.
/// Зависимости: [`number_of_enumerable_properties_of`], [`load_by_field_index_of`],
/// `field_storage_of` раунда 197, [`enum_length`], [`is_dictionary_map`].
/// Побочные эффекты: паника при нарушении DCHECK оригинала.
///
/// # Safety
/// Карта и дескрипторы обязаны быть валидными; требование безопасности.
pub unsafe fn initialize_fast_property_enum_cache_plan_of<S: Fn(usize) -> bool>(
    map: Tagged<Map>,
    descriptors: Tagged<DescriptorArray>,
    enum_length: i32,
    cached_keys_length: u32,
    is_symbol: &S,
) -> EnumCacheKeysPlan {
    // SAFETY: контракт функции — валидные объекты вызывающего.
    unsafe {
        assert_eq!(map_enum_length(map), K_INVALID_ENUM_CACHE_SENTINEL, "enum cache: длина карты обязана быть сентинелом");
        assert!(enum_length > 0, "enum cache: длина обязана быть положительной");
        let nof = super::map_bits::number_of_own_descriptors(map);
        assert_eq!(
            enum_length,
            number_of_enumerable_properties_of(descriptors, nof, is_symbol),
            "enum cache: длина обязана равняться числу перечислимых свойств"
        );
        assert!(!is_dictionary_map(map), "enum cache: карта обязана быть не dictionary");
        assert!((cached_keys_length as i32) < enum_length, "enum cache: кэш обязан быть меньше запрошенной длины");
        let mut keys = Vec::with_capacity(enum_length as usize);
        let mut fields_only = true;
        for i in 0..nof {
            let details = get_details(descriptors, i);
            if details.is_dont_enum() {
                continue;
            }
            let key = get_key(descriptors, i);
            if is_symbol(key.ptr()) {
                continue;
            }
            keys.push(key.ptr());
            if details.location() != super::property_details::PropertyLocation::Field {
                fields_only = false;
            }
        }
        assert_eq!(keys.len() as i32, enum_length, "enum cache: число ключей обязано совпасть с длиной");
        let indices = if fields_only {
            let mut indices = Vec::with_capacity(enum_length as usize);
            for i in 0..nof {
                let details = get_details(descriptors, i);
                if details.is_dont_enum() {
                    continue;
                }
                if is_symbol(get_key(descriptors, i).ptr()) {
                    continue;
                }
                assert_eq!(details.kind(), super::property_details::PropertyKind::Data, "enum cache indices: только Data");
                assert_eq!(
                    details.location(),
                    super::property_details::PropertyLocation::Field,
                    "enum cache indices: только Field"
                );
                indices.push(load_by_field_index_of(super::name_dictionary::field_storage_of(map, details)));
            }
            assert_eq!(indices.len() as i32, enum_length, "enum cache indices: длина обязана совпасть");
            Some(indices)
        } else {
            None
        };
        EnumCacheKeysPlan { keys, indices }
    }
}

#[cfg(test)]
mod tests {
    use super::super::enum_cache_init::*;
    use super::super::map::{set_inobject_properties_start_or_constructor_function_index, set_instance_size_in_words};
    use super::super::map_bits::{set_enum_length, set_is_dictionary_map};
    use super::super::name_dictionary::FieldStoragePlan;
    use super::super::property_details::{PropertyDetails, PropertyKind, PropertyConstness, PropertyLocation, K_INVALID_ENUM_CACHE_SENTINEL, NONE};
    use super::super::representation::Representation;
    use super::super::tagged::{Map, Tagged};

    /// Буфер карты на 72 байта.
    #[repr(align(8))]
    struct MapBuffer([u8; 72]);

    /// Дескрипторные слова фикстуры: (ключ, детали).
    type EntrySpec = (usize, PropertyKind, PropertyLocation);

    /// Создаёт дескрипторы из спецификаций (буфер 128 байт под 4 записи).
    ///
    /// # Safety
    /// Буфер обязан быть валидным; требование безопасности.
    unsafe fn make_descriptors(desc_buf: &mut DescriptorBuffer, specs: &[EntrySpec]) -> Tagged<DescriptorArray> {
        // SAFETY: контракт помощника — валидный буфер вызывающего.
        unsafe {
            use super::super::descriptor_array::{set_details, set_key};
            use super::super::tagged_field::{NoWriteBarrier, WriteBarrierMode};
            let descriptors = Tagged::<DescriptorArray>::from_heap_address(std::ptr::addr_of_mut!(desc_buf.0) as usize);
            std::ptr::write((std::ptr::addr_of_mut!(desc_buf.0) as usize + 10) as *mut u16, specs.len() as u16);
            for (i, (key, kind, location)) in specs.iter().enumerate() {
                let details = PropertyDetails::for_fast_without_index(*kind, NONE, *location, PropertyConstness::Mutable, Representation::tagged());
                set_key(descriptors, i as i32, Tagged::<Name>::from_raw(*key), WriteBarrierMode::SkipWriteBarrier, &mut NoWriteBarrier);
                set_details(descriptors, i as i32, details, WriteBarrierMode::SkipWriteBarrier, &mut NoWriteBarrier);
            }
            descriptors
        }
    }

    #[repr(align(8))]
    struct DescriptorBuffer([u8; 128]);

    use super::super::tagged::{DescriptorArray, Name};

    /// Проверяет счётчик перечислимых не-символьных свойств.
    #[test]
    fn enumerable_properties_count() {
        let mut desc_buf = DescriptorBuffer([0u8; 128]);
        // SAFETY: буфер валиден.
        unsafe {
            let descriptors = make_descriptors(&mut desc_buf, &[
                (0xA1, PropertyKind::Data, PropertyLocation::Field),
                (0xA3, PropertyKind::Data, PropertyLocation::Field),
                (0xA5, PropertyKind::Data, PropertyLocation::Field),
                (0xA7, PropertyKind::Data, PropertyLocation::Field),
            ]);
            let is_symbol = |word: usize| word == 0xA5 || word == 0xA7;
            assert_eq!(number_of_enumerable_properties_of(descriptors, 4, &is_symbol), 2);
            // dont-enum исключается: переписываем детали записи 1.
            let details = PropertyDetails::for_fast_without_index(PropertyKind::Data, super::super::property_details::DONT_ENUM, PropertyLocation::Field, PropertyConstness::Mutable, Representation::tagged());
            super::super::descriptor_array::set_details(descriptors, 1, details, super::super::tagged_field::WriteBarrierMode::SkipWriteBarrier, &mut super::super::tagged_field::NoWriteBarrier);
            assert_eq!(number_of_enumerable_properties_of(descriptors, 4, &is_symbol), 1);
        }
    }

    /// Проверяет кодировку LoadByFieldIndex.
    #[test]
    fn load_by_field_index_encoding() {
        let in_object_double = FieldStoragePlan { offset_in_words: 5, is_in_object: true, is_double: true, inobject_property_count: 4, first_field_offset_in_storage: 64, storage_offset_bytes: 104 };
        // (5 − 24/8) << 1 | 1 = 5.
        assert_eq!(load_by_field_index_of(in_object_double), 5);
        let in_object_smi = FieldStoragePlan { offset_in_words: 3, is_in_object: true, is_double: false, inobject_property_count: 4, first_field_offset_in_storage: 64, storage_offset_bytes: 88 };
        assert_eq!(load_by_field_index_of(in_object_smi), 0);
        let out_object = FieldStoragePlan { offset_in_words: 2, is_in_object: false, is_double: false, inobject_property_count: 4, first_field_offset_in_storage: 16, storage_offset_bytes: 32 };
        // 2−2=0; −0−1=−1; u32 <<1 = −2.
        assert_eq!(load_by_field_index_of(out_object), -2);
        let out_object_double = FieldStoragePlan { offset_in_words: 2, is_in_object: false, is_double: true, inobject_property_count: 4, first_field_offset_in_storage: 16, storage_offset_bytes: 32 };
        assert_eq!(load_by_field_index_of(out_object_double), -1);
    }

    /// Проверяет план ключей без indices при accessor-записи.
    #[test]
    fn plan_keys_with_accessor() {
        let mut map_buf = MapBuffer([0u8; 72]);
        let mut desc_buf = DescriptorBuffer([0u8; 128]);
        // SAFETY: объекты внутри валидных буферов.
        unsafe {
            let map = Tagged::<Map>::from_heap_address(std::ptr::addr_of_mut!(map_buf.0) as usize);
            set_enum_length(map, K_INVALID_ENUM_CACHE_SENTINEL);
            let descriptors = make_descriptors(&mut desc_buf, &[
                (0xB1, PropertyKind::Data, PropertyLocation::Field),
                (0xB3, PropertyKind::Data, PropertyLocation::Field),
                (0xB5, PropertyKind::Data, PropertyLocation::Field),
                (0xB7, PropertyKind::Accessor, PropertyLocation::Descriptor),
            ]);
            super::super::map_bits::set_number_of_own_descriptors(map, 4);
            let is_symbol = |word: usize| word == 0xB5;
            let plan = initialize_fast_property_enum_cache_plan_of(map, descriptors, 3, 1, &is_symbol);
            assert_eq!(plan.keys, vec![0xB1, 0xB3, 0xB7]);
            assert_eq!(plan.indices, None);
        }
    }

    /// Проверяет план с indices при fields_only.
    #[test]
    fn plan_indices_when_fields_only() {
        let mut map_buf = MapBuffer([0u8; 72]);
        let mut desc_buf = DescriptorBuffer([0u8; 128]);
        // SAFETY: объекты внутри валидных буферов.
        unsafe {
            let map = Tagged::<Map>::from_heap_address(std::ptr::addr_of_mut!(map_buf.0) as usize);
            set_enum_length(map, K_INVALID_ENUM_CACHE_SENTINEL);
            set_instance_size_in_words(map, 8);
            set_inobject_properties_start_or_constructor_function_index(map, 4);
            let descriptors = make_descriptors(&mut desc_buf, &[
                (0xC1, PropertyKind::Data, PropertyLocation::Field),
                (0xC3, PropertyKind::Data, PropertyLocation::Field),
            ]);
            super::super::map_bits::set_number_of_own_descriptors(map, 2);
            let is_symbol = |_word: usize| false;
            let plan = initialize_fast_property_enum_cache_plan_of(map, descriptors, 2, 0, &is_symbol);
            assert_eq!(plan.keys, vec![0xC1, 0xC3]);
            assert_eq!(plan.indices, Some(vec![2, 2]));
        }
    }

    /// Проверяет панику при нулевой длине (DCHECK_GT оригинала).
    #[test]
    #[should_panic]
    fn zero_enum_length_panics() {
        let mut map_buf = MapBuffer([0u8; 72]);
        let mut desc_buf = DescriptorBuffer([0u8; 128]);
        // SAFETY: объекты валидны; паника ожидаема.
        unsafe {
            let map = Tagged::<Map>::from_heap_address(std::ptr::addr_of_mut!(map_buf.0) as usize);
            set_enum_length(map, K_INVALID_ENUM_CACHE_SENTINEL);
            let descriptors = make_descriptors(&mut desc_buf, &[(0xD1, PropertyKind::Data, PropertyLocation::Field)]);
            let is_symbol = |_word: usize| false;
            let _ = initialize_fast_property_enum_cache_plan_of(map, descriptors, 0, 0, &is_symbol);
        }
    }

    /// Проверяет панику при dictionary карте (DCHECK оригинала).
    #[test]
    #[should_panic]
    fn dictionary_map_panics() {
        let mut map_buf = MapBuffer([0u8; 72]);
        let mut desc_buf = DescriptorBuffer([0u8; 128]);
        // SAFETY: объекты валидны; паника ожидаема.
        unsafe {
            let map = Tagged::<Map>::from_heap_address(std::ptr::addr_of_mut!(map_buf.0) as usize);
            set_enum_length(map, K_INVALID_ENUM_CACHE_SENTINEL);
            set_is_dictionary_map(map, true);
            super::super::map_bits::set_number_of_own_descriptors(map, 1);
            let descriptors = make_descriptors(&mut desc_buf, &[(0xE1, PropertyKind::Data, PropertyLocation::Field)]);
            let is_symbol = |_word: usize| false;
            let _ = initialize_fast_property_enum_cache_plan_of(map, descriptors, 1, 0, &is_symbol);
        }
    }

    /// Проверяет панику при невалидном enum length карты (DCHECK_EQ оригинала).
    #[test]
    #[should_panic]
    fn non_sentinel_map_enum_length_panics() {
        let mut map_buf = MapBuffer([0u8; 72]);
        let mut desc_buf = DescriptorBuffer([0u8; 128]);
        // SAFETY: объекты валидны; паника ожидаема.
        unsafe {
            let map = Tagged::<Map>::from_heap_address(std::ptr::addr_of_mut!(map_buf.0) as usize);
            set_enum_length(map, 3);
            let descriptors = make_descriptors(&mut desc_buf, &[(0xF1, PropertyKind::Data, PropertyLocation::Field)]);
            let is_symbol = |_word: usize| false;
            let _ = initialize_fast_property_enum_cache_plan_of(map, descriptors, 1, 0, &is_symbol);
        }
    }
}
