//! Запись построенного `DescriptorArray` вызывающим слоем
//! (`MapUpdater::BuildDescriptorArray` эталона, запись и Sort):
//! корневой диапазон копируется с сохранением исходных деталей
//! и accumulative current_field_index с проверкой in-object бита
//! (DCHECK оригинала как assert), средний и хвостовой диапазоны
//! пишутся планами раунда 189 с реконструкцией деталей
//! ([`details_of_merged`]: Field через for_fast со смещением поля
//! в байтах, Descriptor через for_fast_without_index) и смещением
//! по [`super::map_updater_construct::field_offset_of`], в конце
//! существующий sort порта. Аллокация нового массива вызывающим
//! слоем кучи: [`new_slack_of`] — чистый расчёт slack эталона
//! (max(old_nof, old number_of_descriptors) − old_nof).


use super::descriptor_array::{get_details, get_key, set};
use super::descriptor_array_sort::sort;
use super::map_updater_construct::{field_offset_of, MergedEntry};
use super::map_updater_merge::{merge_middle_descriptor_of, merge_tail_descriptor_of, root_entry_of, MergeMiddleParams, MergeTailParams};
use super::property_details::{PropertyDetails, PropertyLocation};
use super::tagged::{DescriptorArray, Map, Name, Object, Tagged};
use super::tagged_field::{WriteBarrierHook, WriteBarrierMode};

/// Расчёт slack нового DescriptorArray (BuildDescriptorArray эталона):
/// минимум тот же размер, что у старого массива дескрипторов.
///
/// Вход: `old_nof`; `old_number_of_descriptors`. Выход: slack записей.
/// Зависимости: нет. Побочные эффекты: нет.
pub const fn new_slack_of(old_nof: i32, old_number_of_descriptors: i32) -> i32 {
    let total = if old_nof > old_number_of_descriptors { old_nof } else { old_number_of_descriptors };
    total - old_nof
}

/// Реконструирует детали слитой записи: Field — for_fast со
/// смещением поля в байтах и in-object признаком вызывающего слоя;
/// Descriptor — for_fast_without_index без смещения.
///
/// Вход: `entry`; `field_offset_in_words`; `is_in_object`. Выход: детали.
/// Зависимости: нет. Побочные эффекты: нет.
pub fn details_of_merged(entry: &MergedEntry, field_offset_in_words: i32, is_in_object: bool) -> PropertyDetails {
    if entry.location == PropertyLocation::Field {
        PropertyDetails::for_fast(entry.kind, entry.attributes, PropertyLocation::Field, entry.constness, entry.representation, field_offset_in_words * 8, is_in_object)
    } else {
        PropertyDetails::for_fast_without_index(entry.kind, entry.attributes, PropertyLocation::Descriptor, entry.constness, entry.representation)
    }
}

/// Параметры сборки: целевой новый массив вызывающего слоя, старые
/// и целевые дескрипторы, границы диапазонов, раскладка полей целевой
/// карты, флаги трекинга/transitionable и предикаты map-слоя.
#[allow(clippy::type_complexity)]
pub struct BuildParams<
    'a,
    V: Fn(Tagged<Object>) -> Option<Tagged<Map>>,
    S: Fn(Tagged<Map>) -> bool,
    J: Fn(Tagged<Map>) -> bool,
    M: Fn(Tagged<Object>) -> bool,
    E: Fn(Tagged<Object>, Tagged<Object>) -> bool,
    B: WriteBarrierHook,
> {
    /// Предоставленный вызывающим новый DescriptorArray (count = old_nof).
    pub new_descriptors: Tagged<DescriptorArray>,
    /// Дескрипторы старой карты.
    pub old_descriptors: Tagged<DescriptorArray>,
    /// Дескрипторы целевой карты.
    pub target_descriptors: Tagged<DescriptorArray>,
    /// Число корневых дескрипторов.
    pub root_nof: i32,
    /// Число дескрипторов целевой карты.
    pub target_nof: i32,
    /// Число дескрипторов старой карты (итог сборки).
    pub old_nof: i32,
    /// In-object полей в целевой карте.
    pub in_object_field_count: i32,
    /// Начало in-object полей целевой карты в словах.
    pub target_in_object_start: i32,
    /// Трекинг field type вызывающего слоя.
    pub track_field_types: bool,
    /// Instance type может иметь transitionable быстрый вид.
    pub can_have_transitionable: bool,
    /// Запрошенный вид transitionable.
    pub is_transitionable_fast_elements_kind: bool,
    /// Карта heap-значения вызывающего слоя.
    pub heap_object_map: &'a V,
    /// Стабильность карты вызывающего слоя.
    pub map_is_stable: &'a S,
    /// JSReceiver карта вызывающего слоя.
    pub map_is_js_receiver_map: &'a J,
    /// Предикат IsMap вызывающего слоя.
    pub is_map: &'a M,
    /// Равенство immutable-значений вызывающего слоя.
    pub equal_immutable_values: &'a E,
    /// Режим барьера записи Set эталона.
    pub mode: WriteBarrierMode,
    /// Хук барьеров записи.
    pub barrier: &'a mut B,
}

/// Записывает одну собранную запись в новый массив (Set эталона).
///
/// Вход: `descriptors`; `index`; `key`; `slot_word`; `details`;
/// `mode`; `barrier`. Выход: нет.
/// Зависимости: [`set`]. Побочные эффекты: записывает запись.
///
/// # Safety
/// Массив обязан быть валидным DescriptorArray с count > index; требование безопасности.
unsafe fn write_entry_of<B: WriteBarrierHook>(
    descriptors: Tagged<DescriptorArray>,
    index: i32,
    key: Tagged<Name>,
    slot_word: Tagged<super::tagged::MaybeObject>,
    details: PropertyDetails,
    mode: WriteBarrierMode,
    barrier: &mut B,
) {
    // SAFETY: контракт помощника — валидный массив вызывающего.
    unsafe {
        set(descriptors, index, key, slot_word, details, mode, barrier);
    }
}

/// Собирает новый DescriptorArray эталона в предоставленном вызывающим
/// массиве: корень как есть, средняя зона слиянием раунда 189,
/// хвостовая зона хвостовым слиянием, финал — sort порта.
///
/// Вход: `params`. Выход: число записанных записей (old_nof).
/// Зависимости: [`root_entry_of`], [`merge_middle_descriptor_of`],
/// [`merge_tail_descriptor_of`], [`details_of_merged`], [`sort`].
/// Побочные эффекты: записывает массив; паника при undersized массиве
/// (assert слота DescriptorArray) и нарушении in-object DCHECK корня.
///
/// # Safety
/// Массивы обязаны быть валидными DescriptorArray; требование безопасности.
pub unsafe fn build_descriptor_array_of<
    V: Fn(Tagged<Object>) -> Option<Tagged<Map>>,
    S: Fn(Tagged<Map>) -> bool,
    J: Fn(Tagged<Map>) -> bool,
    M: Fn(Tagged<Object>) -> bool,
    E: Fn(Tagged<Object>, Tagged<Object>) -> bool,
    B: WriteBarrierHook,
>(
    params: BuildParams<'_, V, S, J, M, E, B>,
) -> i32 {
    // SAFETY: контракт функции — валидные массивы вызывающего.
    unsafe {
        let BuildParams {
            new_descriptors,
            old_descriptors,
            target_descriptors,
            root_nof,
            target_nof,
            old_nof,
            in_object_field_count,
            target_in_object_start,
            track_field_types,
            can_have_transitionable,
            is_transitionable_fast_elements_kind,
            heap_object_map,
            map_is_stable,
            map_is_js_receiver_map,
            is_map,
            equal_immutable_values,
            mode,
            barrier,
        } = params;
        let mut current_field_index: i32 = 0;
        for i in 0..root_nof {
            let root = root_entry_of(old_descriptors, i);
            let details = get_details(old_descriptors, i);
            if details.location() == PropertyLocation::Field {
                assert_eq!(
                    details.is_in_object(),
                    current_field_index < in_object_field_count,
                    "BuildDescriptorArray корень: in-object бит не совпал с раскладкой"
                );
                current_field_index += details.field_width_in_words();
            }
            write_entry_of(new_descriptors, i, get_key(old_descriptors, i), root.slot_word, details, mode, barrier);
        }
        for i in root_nof..target_nof {
            let merged = merge_middle_descriptor_of(MergeMiddleParams {
                old_descriptors,
                target_descriptors,
                index: i,
                track_field_types,
                can_have_transitionable,
                is_transitionable_fast_elements_kind,
                heap_object_map,
                map_is_stable,
                map_is_js_receiver_map,
                is_map,
                equal_immutable_values,
            });
            let (details, offset) = details_for_entry(&merged.entry, current_field_index, in_object_field_count, target_in_object_start);
            if merged.entry.location == PropertyLocation::Field {
                current_field_index += details.field_width_in_words();
            }
            let _ = offset;
            write_entry_of(new_descriptors, i, get_key(old_descriptors, i), merged.slot_word, details, mode, barrier);
        }
        for i in target_nof..old_nof {
            let merged = merge_tail_descriptor_of(MergeTailParams {
                old_descriptors,
                index: i,
                track_field_types,
                is_transitionable_fast_elements_kind,
                heap_object_map,
                map_is_stable,
                map_is_js_receiver_map,
                is_map,
            });
            let (details, offset) = details_for_entry(&merged.entry, current_field_index, in_object_field_count, target_in_object_start);
            if merged.entry.location == PropertyLocation::Field {
                current_field_index += details.field_width_in_words();
            }
            let _ = offset;
            write_entry_of(new_descriptors, i, get_key(old_descriptors, i), merged.slot_word, details, mode, barrier);
        }
        sort(new_descriptors);
        old_nof
    }
}

/// Детали записи со смещением поля по текущей раскладке вызывающего слоя.
///
/// Вход: `entry`; `current_field_index`; `in_object_field_count`;
/// `target_in_object_start`. Выход: детали и смещение поля.
/// Зависимости: [`details_of_merged`], [`field_offset_of`]. Побочные эффекты: нет.
fn details_for_entry(entry: &MergedEntry, current_field_index: i32, in_object_field_count: i32, target_in_object_start: i32) -> (PropertyDetails, super::map_updater_construct::FieldOffset) {
    let offset = field_offset_of(current_field_index, in_object_field_count, target_in_object_start);
    (details_of_merged(entry, offset.offset_in_words, offset.is_in_object), offset)
}

#[cfg(test)]
mod tests {
    use super::super::descriptor_array::{get_details, get_key, get_value, set_details as descriptor_set_details, set_key as descriptor_set_key};
    use super::super::field_type::{field_type_class_of, wrap_field_type_of};
    use super::super::map_bits::set_number_of_own_descriptors;
    use super::super::map_fields::set_instance_descriptors;
    use super::super::map_updater_build::*;
    use super::super::map_updater_construct::MergedEntry;
    use super::super::name::{create_hash_field_value, HashFieldType};
    use super::super::property_details::{PropertyConstness, PropertyDetails, PropertyKind, PropertyLocation, NONE};
    use super::super::representation::Representation;
    use super::super::tagged::{DescriptorArray, Map, MaybeObject, Name, Object, Tagged};
    use super::super::tagged_field::{NoWriteBarrier, RecordingBarrier, WriteBarrierMode};

    /// Буферы фаз: имя (16), карта (72), дескрипторы (128).
    #[repr(align(8))]
    struct NameBuffer([u8; 16]);
    #[repr(align(8))]
    struct MapBuffer([u8; 72]);
    #[repr(align(8))]
    struct DescriptorBuffer([u8; 128]);

    /// Создаёт имя с заданным хешем.
    fn make_name(buf: &mut NameBuffer, hash: u32) -> Tagged<Name> {
        let field = create_hash_field_value(hash, HashFieldType::Hash);
        buf.0[8..12].copy_from_slice(&field.to_le_bytes());
        Tagged::<Name>::from_heap_address(std::ptr::addr_of!(buf.0) as usize)
    }

    /// Запись фикстуры: ключ, вид, локация, constness, представление, слово слота.
    type Entry = (Tagged<Name>, PropertyKind, PropertyLocation, PropertyConstness, Representation, Tagged<Object>);

    /// Создаёт карту с дескрипторами из записей.
    ///
    /// # Safety
    /// Буферы обязаны быть валидными выровненными объектами; требование безопасности.
    unsafe fn make_descriptors(map_buf: &mut MapBuffer, desc_buf: &mut DescriptorBuffer, entries: &[Entry]) -> Tagged<DescriptorArray> {
        // SAFETY: контракт помощника — валидные буферы вызывающего.
        unsafe {
            let map = Tagged::<Map>::from_heap_address(std::ptr::addr_of_mut!(map_buf.0) as usize);
            let descriptors = Tagged::<DescriptorArray>::from_heap_address(std::ptr::addr_of_mut!(desc_buf.0) as usize);
            std::ptr::write((std::ptr::addr_of_mut!(desc_buf.0) as usize + 10) as *mut u16, entries.len() as u16);
            for (i, (key, kind, location, constness, representation, slot)) in entries.iter().enumerate() {
                let details = PropertyDetails::for_fast_without_index(*kind, NONE, *location, *constness, *representation);
                descriptor_set_key(descriptors, i as i32, *key, WriteBarrierMode::SkipWriteBarrier, &mut NoWriteBarrier);
                descriptor_set_details(descriptors, i as i32, details, WriteBarrierMode::SkipWriteBarrier, &mut NoWriteBarrier);
                super::super::descriptor_array::set_value(
                    descriptors,
                    i as i32,
                    slot.unchecked_cast::<MaybeObject>(),
                    WriteBarrierMode::SkipWriteBarrier,
                    &mut NoWriteBarrier,
                );
            }
            set_instance_descriptors(map, descriptors);
            set_number_of_own_descriptors(map, entries.len() as i32);
            descriptors
        }
    }

    /// Создаёт пустой массив под count записей для записи сборки.
    ///
    /// # Safety
    /// Буфер обязан быть валидным выровненным объектом; требование безопасности.
    unsafe fn make_empty_descriptors(desc_buf: &mut DescriptorBuffer, count: u16) -> Tagged<DescriptorArray> {
        // SAFETY: контракт помощника — валидный буфер вызывающего.
        unsafe {
            let descriptors = Tagged::<DescriptorArray>::from_heap_address(std::ptr::addr_of_mut!(desc_buf.0) as usize);
            std::ptr::write((std::ptr::addr_of_mut!(desc_buf.0) as usize + 10) as *mut u16, count);
            descriptors
        }
    }

    /// Проверяет slack расчёт BuildDescriptorArray эталона.
    #[test]
    fn slack_calculation() {
        assert_eq!(new_slack_of(3, 5), 2);
        assert_eq!(new_slack_of(3, 3), 0);
        assert_eq!(new_slack_of(3, 2), 0);
        assert_eq!(new_slack_of(0, 0), 0);
    }

    /// Проверяет реконструкцию деталей слитой записи.
    #[test]
    fn merged_details_reconstruction() {
        let field_entry = MergedEntry {
            kind: PropertyKind::Data,
            attributes: NONE,
            constness: PropertyConstness::Mutable,
            location: PropertyLocation::Field,
            representation: Representation::smi(),
        };
        let details = details_of_merged(&field_entry, 5, true);
        assert_eq!(details.location(), PropertyLocation::Field);
        assert_eq!(details.representation(), Representation::smi());
        assert_eq!(details.field_offset(), 5);
        assert!(details.is_in_object());
        let desc_entry = MergedEntry {
            kind: PropertyKind::Accessor,
            attributes: NONE,
            constness: PropertyConstness::Const,
            location: PropertyLocation::Descriptor,
            representation: Representation::tagged(),
        };
        let desc_details = details_of_merged(&desc_entry, 9, true);
        assert_eq!(desc_details.location(), PropertyLocation::Descriptor);
        assert_eq!(desc_details.field_offset(), 0);
        assert!(!desc_details.is_in_object());
    }

    /// Проверяет полную сборку новых дескрипторов по диапазонам.
    #[test]
    fn build_writes_all_ranges() {
        use PropertyConstness::{Const, Mutable};
        let mut k0_buf = NameBuffer([0u8; 16]);
        let mut k1_buf = NameBuffer([0u8; 16]);
        let mut k2_buf = NameBuffer([0u8; 16]);
        let mut class_a_buf = MapBuffer([0u8; 72]);
        let mut old_map_buf = MapBuffer([0u8; 72]);
        let mut old_desc_buf = DescriptorBuffer([0u8; 128]);
        let mut target_map_buf = MapBuffer([0u8; 72]);
        let mut target_desc_buf = DescriptorBuffer([0u8; 128]);
        let mut new_desc_buf = DescriptorBuffer([0u8; 128]);
        let k0 = make_name(&mut k0_buf, 10);
        let k1 = make_name(&mut k1_buf, 20);
        let k2 = make_name(&mut k2_buf, 30);
        let class_a = Tagged::<Map>::from_heap_address(std::ptr::addr_of_mut!(class_a_buf.0) as usize);
        let is_map = |word: Tagged<Object>| word.ptr() == class_a.ptr();
        let wrapped_a = wrap_field_type_of(field_type_class_of(class_a), &is_map);
        let constant_value = Tagged::<Object>::from_raw(0x5507);
        // SAFETY: все объекты внутри валидных буферов теста.
        unsafe {
            let old_descriptors = make_descriptors(
                &mut old_map_buf,
                &mut old_desc_buf,
                &[
                    (k0, PropertyKind::Data, PropertyLocation::Field, Mutable, Representation::tagged(), Tagged::<Object>::from_raw(wrapped_a.ptr())),
                    (k1, PropertyKind::Data, PropertyLocation::Field, Mutable, Representation::tagged(), Tagged::<Object>::from_raw(wrapped_a.ptr())),
                    (k2, PropertyKind::Data, PropertyLocation::Descriptor, Const, Representation::tagged(), constant_value),
                ],
            );
            let target_descriptors = make_descriptors(
                &mut target_map_buf,
                &mut target_desc_buf,
                &[
                    (k0, PropertyKind::Data, PropertyLocation::Field, Mutable, Representation::tagged(), Tagged::<Object>::from_raw(wrapped_a.ptr())),
                    (k1, PropertyKind::Data, PropertyLocation::Field, Mutable, Representation::smi(), Tagged::<Object>::from_raw(wrapped_a.ptr())),
                ],
            );
            descriptor_set_details(
                old_descriptors,
                0,
                PropertyDetails::for_fast(PropertyKind::Data, NONE, PropertyLocation::Field, Mutable, Representation::tagged(), 24, true),
                WriteBarrierMode::SkipWriteBarrier,
                &mut NoWriteBarrier,
            );
            let new_descriptors = make_empty_descriptors(&mut new_desc_buf, 3);
            let no_heap_map = |_value: Tagged<Object>| None;
            let stable = |_map: Tagged<Map>| true;
            let js_receiver = |_map: Tagged<Map>| true;
            let equal = |a: Tagged<Object>, b: Tagged<Object>| a.ptr() == b.ptr();
            let mut barrier = RecordingBarrier::default();
            let written = build_descriptor_array_of(BuildParams {
                new_descriptors,
                old_descriptors,
                target_descriptors,
                root_nof: 1,
                target_nof: 2,
                old_nof: 3,
                in_object_field_count: 2,
                target_in_object_start: 3,
                track_field_types: true,
                can_have_transitionable: false,
                is_transitionable_fast_elements_kind: false,
                heap_object_map: &no_heap_map,
                map_is_stable: &stable,
                map_is_js_receiver_map: &js_receiver,
                is_map: &is_map,
                equal_immutable_values: &equal,
                mode: WriteBarrierMode::UpdateWriteBarrier,
                barrier: &mut barrier,
            });
            assert_eq!(written, 3);
            assert!(barrier.calls >= 1);
            // Корень как есть.
            assert_eq!(get_key(new_descriptors, 0), k0);
            assert_eq!(get_value(new_descriptors, 0), wrapped_a);
            assert_eq!(get_details(new_descriptors, 0).location(), PropertyLocation::Field);
            // Средняя запись: представление обобщено до tagged, слот — wrapped ClassA.
            assert_eq!(get_key(new_descriptors, 1), k1);
            let middle_details = get_details(new_descriptors, 1);
            assert_eq!(middle_details.location(), PropertyLocation::Field);
            assert_eq!(middle_details.representation(), Representation::tagged());
            assert_eq!(i32::from(middle_details.field_offset()), 4);
            assert!(middle_details.is_in_object());
            assert_eq!(get_value(new_descriptors, 1), wrapped_a);
            // Хвостовая Descriptor запись как есть.
            assert_eq!(get_key(new_descriptors, 2), k2);
            assert_eq!(get_details(new_descriptors, 2).location(), PropertyLocation::Descriptor);
            assert_eq!(get_value(new_descriptors, 2).ptr(), constant_value.ptr());
        }
    }

    /// Проверяет панику записи за пределы предустановленного числа дескрипторов нового массива.
    #[test]
    #[should_panic]
    fn build_into_undersized_array_panics() {
        use PropertyConstness::Mutable;
        let mut k0_buf = NameBuffer([0u8; 16]);
        let mut old_map_buf = MapBuffer([0u8; 72]);
        let mut old_desc_buf = DescriptorBuffer([0u8; 128]);
        let mut target_map_buf = MapBuffer([0u8; 72]);
        let mut target_desc_buf = DescriptorBuffer([0u8; 128]);
        let mut new_desc_buf = DescriptorBuffer([0u8; 128]);
        let k0 = make_name(&mut k0_buf, 10);
        let slot = Tagged::<Object>::from_raw(0x5501);
        let is_map = |_word: Tagged<Object>| false;
        let no_heap_map = |_value: Tagged<Object>| None;
        let stable = |_map: Tagged<Map>| false;
        let js_receiver = |_map: Tagged<Map>| false;
        let equal = |a: Tagged<Object>, b: Tagged<Object>| a.ptr() == b.ptr();
        // SAFETY: буферы валидны; паника ожидаема по assert DescriptorArray слота.
        unsafe {
            let old_descriptors = make_descriptors(
                &mut old_map_buf,
                &mut old_desc_buf,
                &[(k0, PropertyKind::Data, PropertyLocation::Field, Mutable, Representation::tagged(), slot)],
            );
            let target_descriptors = make_descriptors(
                &mut target_map_buf,
                &mut target_desc_buf,
                &[(k0, PropertyKind::Data, PropertyLocation::Field, Mutable, Representation::tagged(), slot)],
            );
            let new_descriptors = make_empty_descriptors(&mut new_desc_buf, 0);
            let _ = build_descriptor_array_of(BuildParams {
                new_descriptors,
                old_descriptors,
                target_descriptors,
                root_nof: 1,
                target_nof: 1,
                old_nof: 1,
                in_object_field_count: 1,
                target_in_object_start: 0,
                track_field_types: true,
                can_have_transitionable: false,
                is_transitionable_fast_elements_kind: false,
                heap_object_map: &no_heap_map,
                map_is_stable: &stable,
                map_is_js_receiver_map: &js_receiver,
                is_map: &is_map,
                equal_immutable_values: &equal,
                mode: WriteBarrierMode::SkipWriteBarrier,
                barrier: &mut NoWriteBarrier,
            });
        }
    }
}
