//! Чистые шаги `Map::Normalize` и `Map::CopyNormalized` из
//! `objects/map.cc`/`map-inl.h` эталона R0.
//!
//! Вход: карты вызывающего слоя (валидные Map в буферах теста),
//! значения режима нормализации и предикаты кэша.
//! Выход: решение пути кэш/копия, раскладка нормализованной карты,
//! обновлённый bit_field3 и записанные поля результата.
//! Зависимости: битовые поля Map и `used_or_unused_instance_size_in_words`
//! существующего порта; `notify_leaf_map_layout_change_of` раунда 191.
//! Побочные эффекты: записывает поля предоставленной карты результата;
//! паника при DCHECK/CHECK нарушениях оригинала.
//! Безопасности: функции с unsafe требуют валидную Map; см. их SAFETY.


use super::map::{
    bit_field3, get_in_object_properties, instance_size, set_used_or_unused_instance_size_in_words,
};
use super::map_bits::{
    set_construction_counter, set_is_dictionary_map, set_is_migration_target, set_may_have_interesting_properties,
    ConstructionCounterBits, EnumLengthBits, IsDeprecatedBit, IsInRetainedMapListBit, IsUnstableBit, NumberOfOwnDescriptorsBits,
    OwnsDescriptorsBit,
};
use super::property_details::K_INVALID_ENUM_CACHE_SENTINEL;
use super::tagged::{Map, Tagged};

/// kNoSlackTracking эталона: счётчик конструкции нормализованной карты.
pub const K_NO_SLACK_TRACKING: i32 = 0;

/// Режим нормализации свойств (PropertyNormalizationMode objects.h эталона).
#[repr(i32)]
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PropertyNormalizationMode {
    /// Очистить in-object свойства.
    ClearInobjectProperties = 0,
    /// Сохранить in-object свойства.
    KeepInobjectProperties = 1,
}

impl PropertyNormalizationMode {
    /// Числовое значение режима.
    pub const fn value(self) -> i32 {
        self as i32
    }
}

/// План раскладки результата CopyNormalized (RawCopy аргументы эталона).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct NormalizedLayout {
    /// Размер экземпляра результата в байтах.
    pub new_instance_size: i32,
    /// Число in-object свойств результата.
    pub inobject_properties: i32,
}

/// Раскладка CopyNormalized эталона: при очистке размер уменьшается на
/// in-object свойства в байтах и in-object счётчик нулевой, иначе
/// сохраняются (kTaggedSize = 8).
///
/// Вход: `instance_size`; `in_object_properties`; `mode`.
/// Выход: план раскладки. Зависимости: нет. Побочные эффекты: нет.
pub const fn copy_normalized_layout_of(instance_size: i32, in_object_properties: i32, mode: PropertyNormalizationMode) -> NormalizedLayout {
    match mode {
        PropertyNormalizationMode::ClearInobjectProperties => NormalizedLayout {
            new_instance_size: instance_size - in_object_properties * 8,
            inobject_properties: 0,
        },
        PropertyNormalizationMode::KeepInobjectProperties => NormalizedLayout {
            new_instance_size: instance_size,
            inobject_properties: in_object_properties,
        },
    }
}

/// Цепочка решений use_cache эталона: prototype-карта и смена instance type
/// отключают кэш; при оставшемся кэше native context обязан быть, а
/// undefined normalized_map_cache отключает кэш.
///
/// Вход: `use_cache` (параметр); `is_prototype_map`; `instance_type_matches`;
/// `native_context_present`; `cache_is_undefined`. Выход: итоговое решение.
/// Зависимости: нет. Побочные эффекты: паника при чтении кэша без контекста
/// (DCHECK !IsNull оригинала как assert).
pub fn normalize_use_cache_of(
    use_cache: bool,
    is_prototype_map: bool,
    instance_type_matches: bool,
    native_context_present: bool,
    cache_is_undefined: bool,
) -> bool {
    let mut use_cache = use_cache;
    if is_prototype_map {
        use_cache = false;
    }
    if !instance_type_matches {
        use_cache = false;
    }
    if use_cache {
        assert!(native_context_present, "Normalize: native context обязан присутствовать при чтении кэша");
        use_cache = !cache_is_undefined;
    }
    use_cache
}

/// Путь Normalize эталона после решения кэша.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum NormalizePath {
    /// Карта получена из NormalizedMapCache (Get попал).
    Cached,
    /// Копия CopyNormalized вызывающего слоя.
    Copied,
}

/// Выбор пути эталона: кэш используется и Get попал.
///
/// Вход: `use_cache`; `cache_hit`. Выход: путь.
/// Зависимости: нет. Побочные эффекты: нет.
pub const fn normalize_path_of(use_cache: bool, cache_hit: bool) -> NormalizePath {
    if use_cache && cache_hit {
        NormalizePath::Cached
    } else {
        NormalizePath::Copied
    }
}

/// Обновление bit_field3 в RawCopy эталона поверх исходного значения:
/// owns true, own descriptors 0, enum length сентинел, deprecated и
/// retained-list false, unstable false только для не-dictionary
/// источника; прочие биты сохраняются.
///
/// Вход: `src_bit_field3`; `src_is_dictionary_map`. Выход: новое значение.
/// Зависимости: битовые типы Map порта. Побочные эффекты: нет.
pub fn copy_normalized_bit_field3_of(src_bit_field3: u32, src_is_dictionary_map: bool) -> u32 {
    let mut bits = src_bit_field3;
    bits = OwnsDescriptorsBit::update(bits, true);
    bits = NumberOfOwnDescriptorsBits::update(bits, 0);
    bits = EnumLengthBits::update(bits, K_INVALID_ENUM_CACHE_SENTINEL);
    bits = IsDeprecatedBit::update(bits, false);
    bits = IsInRetainedMapListBit::update(bits, false);
    if !src_is_dictionary_map {
        bits = IsUnstableBit::update(bits, false);
    }
    bits
}

/// Явные записи CopyNormalized эталона на карте результата после RawCopy:
/// SetInObjectUnusedPropertyFields(0) (для JSObject map поле равен
/// числу in-object свойств плана, иначе CHECK_EQ(0) и ноль), dictionary
/// true, migration target false, interesting true, construction counter
/// kNoSlackTracking.
///
/// Вход: `result` (карта после RawCopy), `src` (размеры для плана),
/// `mode`, `is_js_object_map`. Выход: план раскладки.
/// Зависимости: [`copy_normalized_layout_of`], [`get_in_object_properties`],
/// [`set_used_or_unused_instance_size_in_words`].
/// Побочные эффекты: записывает поля результата.
///
/// # Safety
/// Обе карты обязаны быть валидными Map; требование безопасности.
pub unsafe fn copy_normalized_fields_of(
    result: Tagged<Map>,
    src: Tagged<Map>,
    mode: PropertyNormalizationMode,
    is_js_object_map: bool,
) -> NormalizedLayout {
    // SAFETY: контракт функции — валидные карты вызывающего.
    unsafe {
        let layout = copy_normalized_layout_of(instance_size(src), get_in_object_properties(src), mode);
        if is_js_object_map {
            set_used_or_unused_instance_size_in_words(result, layout.inobject_properties);
        } else {
            set_used_or_unused_instance_size_in_words(result, 0);
        }
        set_is_dictionary_map(result, true);
        set_is_migration_target(result, false);
        set_may_have_interesting_properties(result, true);
        set_construction_counter(result, K_NO_SLACK_TRACKING);
        let _ = ConstructionCounterBits::decode(bit_field3(result));
        layout
    }
}

#[cfg(test)]
mod tests {
    use super::super::map::{bit_field3, set_bit_field3, set_instance_size_in_words, set_inobject_properties_start_or_constructor_function_index};
    use super::super::map_bits::{
        construction_counter, is_dictionary_map, is_migration_target, is_unstable, may_have_interesting_properties,
        set_construction_counter, set_is_deprecated, set_is_dictionary_map, set_is_extensible, set_is_in_retained_map_list,
        set_is_migration_target, set_is_prototype_map, set_is_unstable, set_may_have_interesting_properties, set_number_of_own_descriptors,
        set_owns_descriptors, enum_length,
    };
    use super::super::map_normalize::*;
    use super::super::map_updater_finish::notify_leaf_map_layout_change_of;
    use super::super::property_details::K_INVALID_ENUM_CACHE_SENTINEL;
    use super::super::tagged::{Map, Tagged};

    /// Буфер карты на 72 байта.
    #[repr(align(8))]
    struct MapBuffer([u8; 72]);

    /// Создаёт карту с размером в словах и стартом in-object свойств.
    ///
    /// # Safety
    /// Буфер обязан быть валидным выровненным объектом; требование безопасности.
    unsafe fn make_map(buf: &mut MapBuffer, size_in_words: i32, inobject_start: u8) -> Tagged<Map> {
        // SAFETY: контракт помощника — валидный буфер вызывающего.
        unsafe {
            let map = Tagged::<Map>::from_heap_address(std::ptr::addr_of_mut!(buf.0) as usize);
            set_instance_size_in_words(map, size_in_words);
            set_inobject_properties_start_or_constructor_function_index(map, inobject_start);
            map
        }
    }

    /// Проверяет порядок значений режима нормализации.
    #[test]
    fn mode_values() {
        assert_eq!(PropertyNormalizationMode::ClearInobjectProperties.value(), 0);
        assert_eq!(PropertyNormalizationMode::KeepInobjectProperties.value(), 1);
        assert_eq!(K_NO_SLACK_TRACKING, 0);
    }

    /// Проверяет цепочку решений use_cache эталона.
    #[test]
    fn use_cache_chain() {
        assert!(normalize_use_cache_of(true, false, true, true, false));
        assert!(!normalize_use_cache_of(true, true, true, true, false));
        assert!(!normalize_use_cache_of(true, false, false, true, false));
        assert!(!normalize_use_cache_of(true, false, true, true, true));
        // Выключенный изначально кэш не читает контекст.
        assert!(!normalize_use_cache_of(false, false, true, false, true));
    }

    /// Проверяет панику при чтении кэша без native context (DCHECK оригинала).
    #[test]
    #[should_panic]
    fn use_cache_without_context_panics() {
        let _ = normalize_use_cache_of(true, false, true, false, false);
    }

    /// Проверяет расчёт раскладки CopyNormalized.
    #[test]
    fn normalized_layout() {
        let clear = copy_normalized_layout_of(96, 4, PropertyNormalizationMode::ClearInobjectProperties);
        assert_eq!(clear.new_instance_size, 64);
        assert_eq!(clear.inobject_properties, 0);
        let keep = copy_normalized_layout_of(96, 4, PropertyNormalizationMode::KeepInobjectProperties);
        assert_eq!(keep.new_instance_size, 96);
        assert_eq!(keep.inobject_properties, 4);
        assert_eq!(copy_normalized_layout_of(32, 0, PropertyNormalizationMode::ClearInobjectProperties).new_instance_size, 32);
    }

    /// Проверяет обновление bit_field3 как в RawCopy.
    #[test]
    fn normalized_bit_field3() {
        let mut buf = MapBuffer([0u8; 72]);
        let map = Tagged::<Map>::from_heap_address(std::ptr::addr_of_mut!(buf.0) as usize);
        // SAFETY: карта внутри валидного буфера.
        unsafe {
            set_is_prototype_map(map, true);
            set_is_extensible(map, true);
            set_is_unstable(map, true);
            set_is_deprecated(map, true);
            set_is_in_retained_map_list(map, true);
            set_owns_descriptors(map, false);
            set_number_of_own_descriptors(map, 5);
            let src = bit_field3(map);
            let updated = copy_normalized_bit_field3_of(src, false);
            let map2 = MapBuffer([0u8; 72]);
            let result = Tagged::<Map>::from_heap_address(std::ptr::addr_of!(map2.0) as usize);
            set_bit_field3(result, updated);
            assert!(super::super::map_bits::is_prototype_map(result));
            assert!(super::super::map_bits::is_extensible(result));
            assert!(super::super::map_bits::owns_descriptors(result));
            assert_eq!(super::super::map_bits::number_of_own_descriptors(result), 0);
            assert_eq!(enum_length(result), K_INVALID_ENUM_CACHE_SENTINEL);
            assert!(!super::super::map_bits::is_deprecated(result));
            assert!(!super::super::map_bits::is_in_retained_map_list(result));
            assert!(!is_unstable(result));
            // Dictionary source сохраняет unstable бит.
            set_is_dictionary_map(map, true);
            let updated = copy_normalized_bit_field3_of(bit_field3(map), true);
            let map3 = MapBuffer([0u8; 72]);
            let result3 = Tagged::<Map>::from_heap_address(std::ptr::addr_of!(map3.0) as usize);
            set_bit_field3(result3, updated);
            assert!(is_unstable(result3));
        }
    }

    /// Проверяет явные записи полей CopyNormalized.
    #[test]
    fn normalized_field_writes() {
        let mut src_buf = MapBuffer([0u8; 72]);
        let mut result_buf = MapBuffer([0u8; 72]);
        // SAFETY: карты внутри валидных буферов теста.
        unsafe {
            let src = make_map(&mut src_buf, 12, 8);
            let result = make_map(&mut result_buf, 8, 4);
            set_is_migration_target(result, true);
            set_may_have_interesting_properties(result, false);
            set_construction_counter(result, 7);
            let layout = copy_normalized_fields_of(result, src, PropertyNormalizationMode::ClearInobjectProperties, true);
            assert_eq!(layout.new_instance_size, 96 - 4 * 8);
            assert_eq!(layout.inobject_properties, 0);
            assert!(is_dictionary_map(result));
            assert!(!is_migration_target(result));
            assert!(may_have_interesting_properties(result));
            assert_eq!(construction_counter(result), K_NO_SLACK_TRACKING);
            // SetInObjectUnusedPropertyFields(0) для JSObject пишет план in-object.
            assert_eq!(super::super::map::used_or_unused_instance_size_in_words(result), 0);
            let mut result_keep_buf = MapBuffer([0u8; 72]);
            let result_keep = make_map(&mut result_keep_buf, 12, 8);
            let keep = copy_normalized_fields_of(result_keep, src, PropertyNormalizationMode::KeepInobjectProperties, true);
            assert_eq!(keep.inobject_properties, 4);
            assert_eq!(super::super::map::used_or_unused_instance_size_in_words(result_keep), 4);
            // Не-JSObject: CHECK_EQ(0, value) и запись нуля.
            let mut result2_buf = MapBuffer([0u8; 72]);
            let result2 = make_map(&mut result2_buf, 8, 4);
            let _ = copy_normalized_fields_of(result2, src, PropertyNormalizationMode::KeepInobjectProperties, false);
            assert_eq!(super::super::map::used_or_unused_instance_size_in_words(result2), 0);
        }
    }

    /// Проверяет путь кэша/копии и финальное уведомление Normalize.
    #[test]
    fn path_and_epilogue() {
        assert_eq!(normalize_path_of(true, true), NormalizePath::Cached);
        assert_eq!(normalize_path_of(true, false), NormalizePath::Copied);
        assert_eq!(normalize_path_of(false, true), NormalizePath::Copied);
        let mut buf = MapBuffer([0u8; 72]);
        // SAFETY: карта внутри валидного буфера.
        unsafe {
            let map = make_map(&mut buf, 8, 4);
            assert!(notify_leaf_map_layout_change_of(map));
            assert!(is_unstable(map));
        }
    }
}
