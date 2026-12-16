//! Интеграция FieldType в слияние `MapUpdater::BuildDescriptorArray`
//! эталона R0: средний диапазон сливается с обобщением field type поверх
//! GetOrComputeFieldType сторон, хвостовой пересчитывает тип с
//! most-general проверкой, корневой копируется как есть. Записи — план
//! MergedDescriptor; Descriptor-конструирование и Sort — вызывающий слой.
//! Mutable accessor в Field ветке у оригинала UNIMPLEMENTED — здесь assert.


use super::descriptor_array::{get_details, get_strong_value, get_value};
use super::field_type::{
    generalize_field_type_of, generalize_if_can_have_transitionable_of, get_field_type_of, get_or_compute_field_type_of,
    is_most_general_field_type_of, now_is_of, wrap_field_type_of, FieldTypeWord,
};
use super::map_updater_construct::{merge_middle_entry_of, tail_entry_of, MergedEntry};
use super::property_details::{PropertyConstness, PropertyKind, PropertyLocation};
use super::tagged::{DescriptorArray, Map, MaybeObject, Object, Tagged};

/// Слитая запись дескриптора с сохранённым словом слота:
/// план Descriptor DataField (field type в слоте) или
/// Accessor/DataConstant (значение в слоте) вызывающего слоя.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct MergedDescriptor {
    pub entry: MergedEntry,
    pub field_type: Option<FieldTypeWord>,
    pub slot_word: Tagged<MaybeObject>,
}

/// Параметры слияния средней записи и предикаты map-слоя вызывающего.
#[allow(clippy::type_complexity)]
pub struct MergeMiddleParams<'a, V: Fn(Tagged<Object>) -> Option<Tagged<Map>>, S: Fn(Tagged<Map>) -> bool, J: Fn(Tagged<Map>) -> bool, M: Fn(Tagged<Object>) -> bool, E: Fn(Tagged<Object>, Tagged<Object>) -> bool> {
    pub old_descriptors: Tagged<DescriptorArray>,
    pub target_descriptors: Tagged<DescriptorArray>,
    pub index: i32,
    pub track_field_types: bool,
    pub can_have_transitionable: bool,
    pub is_transitionable_fast_elements_kind: bool,
    pub heap_object_map: &'a V,
    pub map_is_stable: &'a S,
    pub map_is_js_receiver_map: &'a J,
    pub is_map: &'a M,
    pub equal_immutable_values: &'a E,
}

/// Параметры хвостовой записи и предикаты вызывающего.
#[allow(clippy::type_complexity)]
pub struct MergeTailParams<'a, V: Fn(Tagged<Object>) -> Option<Tagged<Map>>, S: Fn(Tagged<Map>) -> bool, J: Fn(Tagged<Map>) -> bool, M: Fn(Tagged<Object>) -> bool> {
    pub old_descriptors: Tagged<DescriptorArray>,
    pub index: i32,
    pub track_field_types: bool,
    pub is_transitionable_fast_elements_kind: bool,
    pub heap_object_map: &'a V,
    pub map_is_stable: &'a S,
    pub map_is_js_receiver_map: &'a J,
    pub is_map: &'a M,
}

/// Сливает среднюю запись BuildDescriptorArray эталона: план полей
/// из [`merge_middle_entry_of`], field type через GetOrCompute обеих
/// сторон и GeneralizeFieldType; Descriptor несёт accessor-значение.
///
/// # Safety
/// Дескрипторы обязаны быть валидными DescriptorArray; требование безопасности.
#[allow(clippy::too_many_arguments)]
pub unsafe fn merge_middle_descriptor_of<V: Fn(Tagged<Object>) -> Option<Tagged<Map>>, S: Fn(Tagged<Map>) -> bool, J: Fn(Tagged<Map>) -> bool, M: Fn(Tagged<Object>) -> bool, E: Fn(Tagged<Object>, Tagged<Object>) -> bool>(
    params: MergeMiddleParams<'_, V, S, J, M, E>,
) -> MergedDescriptor {
    // SAFETY: контракт функции — валидные дескрипторы вызывающего.
    unsafe {
        let MergeMiddleParams {
            old_descriptors,
            target_descriptors,
            index,
            track_field_types,
            can_have_transitionable,
            is_transitionable_fast_elements_kind: _,
            heap_object_map,
            map_is_stable,
            map_is_js_receiver_map,
            is_map,
            equal_immutable_values,
        } = params;
        let old_details = get_details(old_descriptors, index);
        let target_details = get_details(target_descriptors, index);
        let either_field = old_details.location() == PropertyLocation::Field
            || target_details.location() == PropertyLocation::Field;
        let immutable_equal = either_field
            || equal_immutable_values(
                get_strong_value(target_descriptors, index),
                get_value(old_descriptors, index).unchecked_cast::<Object>(),
            );
        let planned = merge_middle_entry_of(old_details, target_details, immutable_equal);
        if planned.location == PropertyLocation::Field {
            assert_eq!(planned.kind, PropertyKind::Data, "BuildDescriptorArray: mutable accessor не реализован у оригинала");
            let old_field_type = get_or_compute_field_type_of(old_descriptors, index, track_field_types, heap_object_map, map_is_stable, map_is_js_receiver_map);
            let target_field_type = get_or_compute_field_type_of(target_descriptors, index, track_field_types, heap_object_map, map_is_stable, map_is_js_receiver_map);
            let generalized = generalize_field_type_of(old_details.representation(), old_field_type, planned.representation, target_field_type, is_map);
            let (representation, field_type) = generalize_if_can_have_transitionable_of(can_have_transitionable, planned.representation, generalized);
            MergedDescriptor {
                entry: MergedEntry {
                    representation,
                    ..planned
                },
                field_type: Some(field_type),
                slot_word: wrap_field_type_of(field_type, is_map),
            }
        } else {
            MergedDescriptor {
                entry: planned,
                field_type: None,
                slot_word: get_value(old_descriptors, index),
            }
        }
    }
}

/// Хвостовая запись BuildDescriptorArray эталона: поля старой записи,
/// field type при Field с most-general проверкой (CHECK_IMPLIES как assert).
///
/// # Safety
/// Дескрипторы обязаны быть валидным DescriptorArray; требование безопасности.
pub unsafe fn merge_tail_descriptor_of<V: Fn(Tagged<Object>) -> Option<Tagged<Map>>, S: Fn(Tagged<Map>) -> bool, J: Fn(Tagged<Map>) -> bool, M: Fn(Tagged<Object>) -> bool>(
    params: MergeTailParams<'_, V, S, J, M>,
) -> MergedDescriptor {
    // SAFETY: контракт функции — валидный массив вызывающего.
    unsafe {
        let MergeTailParams {
            old_descriptors,
            index,
            track_field_types,
            is_transitionable_fast_elements_kind,
            heap_object_map,
            map_is_stable,
            map_is_js_receiver_map,
            is_map,
        } = params;
        let old_details = get_details(old_descriptors, index);
        let entry = tail_entry_of(old_details);
        if entry.location == PropertyLocation::Field {
            assert_eq!(entry.kind, PropertyKind::Data, "BuildDescriptorArray хвост: mutable accessor не реализован у оригинала");
            let field_type = get_or_compute_field_type_of(old_descriptors, index, track_field_types, heap_object_map, map_is_stable, map_is_js_receiver_map);
            assert!(
                !is_transitionable_fast_elements_kind || is_most_general_field_type_of(entry.representation, field_type),
                "BuildDescriptorArray хвост: transitionable вид требует самый общий field type"
            );
            MergedDescriptor {
                entry,
                field_type: Some(field_type),
                slot_word: wrap_field_type_of(field_type, is_map),
            }
        } else {
            assert_eq!(entry.constness, PropertyConstness::Const, "BuildDescriptorArray хвост: Descriptor обязан быть const");
            MergedDescriptor {
                entry,
                field_type: None,
                slot_word: get_value(old_descriptors, index),
            }
        }
    }
}

/// Корневая запись BuildDescriptorArray эталона как есть (без пересчёта).
///
/// # Safety
/// Дескрипторы обязаны быть валидным DescriptorArray; требование безопасности.
pub unsafe fn root_entry_of(descriptors: Tagged<DescriptorArray>, index: i32) -> MergedDescriptor {
    // SAFETY: контракт функции — валидный массив вызывающего.
    unsafe {
        let details = get_details(descriptors, index);
        let entry = tail_entry_of(details);
        let field_type = if entry.location == PropertyLocation::Field {
            Some(get_field_type_of(descriptors, index))
        } else {
            None
        };
        MergedDescriptor {
            entry,
            field_type,
            slot_word: get_value(descriptors, index),
        }
    }
}

/// NowIs сохранённых field type (Field ветка FindSplitMap эталона).
///
/// # Safety
/// Дескрипторы обязаны быть валидными с Field записями; требование безопасности.
pub unsafe fn now_is_stored_field_types_of<M: Fn(Tagged<Object>) -> bool>(
    new_descriptors: Tagged<DescriptorArray>,
    next_descriptors: Tagged<DescriptorArray>,
    index: i32,
    is_map: &M,
) -> bool {
    // SAFETY: контракт функции — валидные массивы вызывающего.
    unsafe { now_is_of(get_field_type_of(new_descriptors, index), get_field_type_of(next_descriptors, index), is_map) }
}

#[cfg(test)]
mod tests {
    use super::super::descriptor_array::{set_details as descriptor_set_details, set_key as descriptor_set_key};
    use super::super::field_type::{field_type_any, field_type_class_of, wrap_field_type_of};
    use super::super::map_bits::set_number_of_own_descriptors;
    use super::super::map_fields::set_instance_descriptors;
    use super::super::map_updater_merge::*;
    use super::super::name::{create_hash_field_value, HashFieldType};
    use super::super::property_details::{PropertyConstness, PropertyDetails, PropertyKind, PropertyLocation, NONE};
    use super::super::representation::Representation;
    use super::super::tagged::{DescriptorArray, Map, MaybeObject, Name, Object, Tagged};
    use super::super::tagged_field::{NoWriteBarrier, WriteBarrierMode};

    /// Буферы фаз.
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

    /// Создаёт дескрипторы карты из записей.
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

    /// Проверяет слияние средней Field записи с обобщением field type.
    #[test]
    fn merge_middle_field_entries() {
        use PropertyConstness::Mutable;
        let mut k0_buf = NameBuffer([0u8; 16]);
        let mut k1_buf = NameBuffer([0u8; 16]);
        let mut class_a_buf = MapBuffer([0u8; 72]);
        let mut class_b_buf = MapBuffer([0u8; 72]);
        let mut old_map_buf = MapBuffer([0u8; 72]);
        let mut old_desc_buf = DescriptorBuffer([0u8; 128]);
        let mut target_map_buf = MapBuffer([0u8; 72]);
        let mut target_desc_buf = DescriptorBuffer([0u8; 128]);
        let k0 = make_name(&mut k0_buf, 10);
        let k1 = make_name(&mut k1_buf, 20);
        let class_a = Tagged::<Map>::from_heap_address(std::ptr::addr_of_mut!(class_a_buf.0) as usize);
        let class_b = Tagged::<Map>::from_heap_address(std::ptr::addr_of_mut!(class_b_buf.0) as usize);
        let is_map = |word: Tagged<Object>| word.ptr() == class_a.ptr() || word.ptr() == class_b.ptr();
        let wrapped_a = wrap_field_type_of(field_type_class_of(class_a), &is_map);
        let wrapped_b = wrap_field_type_of(field_type_class_of(class_b), &is_map);
        let hole = Tagged::<Object>::from_raw(0x5401);
        // SAFETY: все объекты внутри валидных буферов теста.
        unsafe {
            let old_descriptors = make_descriptors(
                &mut old_map_buf,
                &mut old_desc_buf,
                &[
                    (k0, PropertyKind::Data, PropertyLocation::Field, Mutable, Representation::tagged(), hole),
                    (k1, PropertyKind::Data, PropertyLocation::Field, Mutable, Representation::tagged(), Tagged::<Object>::from_raw(wrapped_a.ptr())),
                ],
            );
            let target_descriptors = make_descriptors(
                &mut target_map_buf,
                &mut target_desc_buf,
                &[
                    (k0, PropertyKind::Data, PropertyLocation::Field, Mutable, Representation::tagged(), hole),
                    (k1, PropertyKind::Data, PropertyLocation::Field, Mutable, Representation::smi(), Tagged::<Object>::from_raw(wrapped_a.ptr())),
                ],
            );
            let no_heap_map = |_value: Tagged<Object>| None;
            let stable = |_map: Tagged<Map>| true;
            let js_receiver = |_map: Tagged<Map>| true;
            let equal = |a: Tagged<Object>, b: Tagged<Object>| a.ptr() == b.ptr();
            let merged = merge_middle_descriptor_of(MergeMiddleParams {
                old_descriptors,
                target_descriptors,
                index: 1,
                track_field_types: true,
                can_have_transitionable: false,
                is_transitionable_fast_elements_kind: false,
                heap_object_map: &no_heap_map,
                map_is_stable: &stable,
                map_is_js_receiver_map: &js_receiver,
                is_map: &is_map,
                equal_immutable_values: &equal,
            });
            assert_eq!(merged.entry.location, PropertyLocation::Field);
            assert_eq!(merged.entry.representation, Representation::tagged());
            assert_eq!(merged.field_type, Some(field_type_class_of(class_a)));
            assert_eq!(merged.slot_word, wrapped_a);
            // Другой класс цели обобщается в Any.
            let mut target2_map_buf = MapBuffer([0u8; 72]);
            let mut target2_desc_buf = DescriptorBuffer([0u8; 128]);
            let target2_descriptors = make_descriptors(
                &mut target2_map_buf,
                &mut target2_desc_buf,
                &[
                    (k0, PropertyKind::Data, PropertyLocation::Field, Mutable, Representation::tagged(), hole),
                    (k1, PropertyKind::Data, PropertyLocation::Field, Mutable, Representation::smi(), Tagged::<Object>::from_raw(wrapped_b.ptr())),
                ],
            );
            let merged_any = merge_middle_descriptor_of(MergeMiddleParams {
                old_descriptors,
                target_descriptors: target2_descriptors,
                index: 1,
                track_field_types: true,
                can_have_transitionable: false,
                is_transitionable_fast_elements_kind: false,
                heap_object_map: &no_heap_map,
                map_is_stable: &stable,
                map_is_js_receiver_map: &js_receiver,
                is_map: &is_map,
                equal_immutable_values: &equal,
            });
            assert_eq!(merged_any.field_type, Some(field_type_any()));
            assert_eq!(merged_any.slot_word, field_type_any());
            // Transitionable fast elements форсят тип в Any.
            let merged_forced = merge_middle_descriptor_of(MergeMiddleParams {
                old_descriptors,
                target_descriptors,
                index: 1,
                track_field_types: true,
                can_have_transitionable: true,
                is_transitionable_fast_elements_kind: false,
                heap_object_map: &no_heap_map,
                map_is_stable: &stable,
                map_is_js_receiver_map: &js_receiver,
                is_map: &is_map,
                equal_immutable_values: &equal,
            });
            assert_eq!(merged_forced.field_type, Some(field_type_any()));
            assert_eq!(merged_forced.entry.representation, Representation::tagged());
        }
    }

    /// Проверяет Descriptor/accessor слияние и форсирование Field неравенством.
    #[test]
    fn merge_middle_descriptor_and_forced_field() {
        use PropertyConstness::{Const, Mutable};
        let mut k0_buf = NameBuffer([0u8; 16]);
        let mut k1_buf = NameBuffer([0u8; 16]);
        let mut old_map_buf = MapBuffer([0u8; 72]);
        let mut old_desc_buf = DescriptorBuffer([0u8; 128]);
        let mut target_map_buf = MapBuffer([0u8; 72]);
        let mut target_desc_buf = DescriptorBuffer([0u8; 128]);
        let k0 = make_name(&mut k0_buf, 10);
        let k1 = make_name(&mut k1_buf, 20);
        let accessor_value = Tagged::<Object>::from_raw(0x5403);
        let other_value = Tagged::<Object>::from_raw(0x5405);
        let hole = Tagged::<Object>::from_raw(0x5401);
        let is_map = |_word: Tagged<Object>| false;
        // SAFETY: все объекты внутри валидных буферов теста.
        unsafe {
            let old_descriptors = make_descriptors(
                &mut old_map_buf,
                &mut old_desc_buf,
                &[
                    (k0, PropertyKind::Data, PropertyLocation::Field, Mutable, Representation::tagged(), hole),
                    (k1, PropertyKind::Accessor, PropertyLocation::Descriptor, Const, Representation::tagged(), accessor_value),
                ],
            );
            let target_descriptors = make_descriptors(
                &mut target_map_buf,
                &mut target_desc_buf,
                &[
                    (k0, PropertyKind::Data, PropertyLocation::Field, Mutable, Representation::tagged(), hole),
                    (k1, PropertyKind::Accessor, PropertyLocation::Descriptor, Const, Representation::tagged(), accessor_value),
                ],
            );
            let no_heap_map = |_value: Tagged<Object>| None;
            let stable = |_map: Tagged<Map>| false;
            let js_receiver = |_map: Tagged<Map>| false;
            let equal = |a: Tagged<Object>, b: Tagged<Object>| a.ptr() == b.ptr();
            let merged = merge_middle_descriptor_of(MergeMiddleParams {
                old_descriptors,
                target_descriptors,
                index: 1,
                track_field_types: true,
                can_have_transitionable: false,
                is_transitionable_fast_elements_kind: false,
                heap_object_map: &no_heap_map,
                map_is_stable: &stable,
                map_is_js_receiver_map: &js_receiver,
                is_map: &is_map,
                equal_immutable_values: &equal,
            });
            assert_eq!(merged.entry.location, PropertyLocation::Descriptor);
            assert_eq!(merged.entry.constness, Const);
            assert_eq!(merged.field_type, None);
            assert_eq!(merged.slot_word.ptr(), accessor_value.ptr());
            // Data constant с неравными значениями форсит Field; OptimalType даёт Any.
            let mut old2_map_buf = MapBuffer([0u8; 72]);
            let mut old2_desc_buf = DescriptorBuffer([0u8; 128]);
            let mut target2_map_buf = MapBuffer([0u8; 72]);
            let mut target2_desc_buf = DescriptorBuffer([0u8; 128]);
            let old2 = make_descriptors(
                &mut old2_map_buf,
                &mut old2_desc_buf,
                &[
                    (k0, PropertyKind::Data, PropertyLocation::Field, Mutable, Representation::tagged(), hole),
                    (k1, PropertyKind::Data, PropertyLocation::Descriptor, Const, Representation::tagged(), accessor_value),
                ],
            );
            let target2 = make_descriptors(
                &mut target2_map_buf,
                &mut target2_desc_buf,
                &[
                    (k0, PropertyKind::Data, PropertyLocation::Field, Mutable, Representation::tagged(), hole),
                    (k1, PropertyKind::Data, PropertyLocation::Descriptor, Const, Representation::tagged(), other_value),
                ],
            );
            let forced = merge_middle_descriptor_of(MergeMiddleParams {
                old_descriptors: old2,
                target_descriptors: target2,
                index: 1,
                track_field_types: true,
                can_have_transitionable: false,
                is_transitionable_fast_elements_kind: false,
                heap_object_map: &no_heap_map,
                map_is_stable: &stable,
                map_is_js_receiver_map: &js_receiver,
                is_map: &is_map,
                equal_immutable_values: &equal,
            });
            assert_eq!(forced.entry.location, PropertyLocation::Field);
            assert_eq!(forced.field_type, Some(field_type_any()));
        }
    }

    /// Проверяет хвостовую и корневую записи без слияния.
    #[test]
    fn tail_and_root_entries() {
        use PropertyConstness::{Const, Mutable};
        let mut k0_buf = NameBuffer([0u8; 16]);
        let mut k1_buf = NameBuffer([0u8; 16]);
        let mut class_a_buf = MapBuffer([0u8; 72]);
        let mut map_buf = MapBuffer([0u8; 72]);
        let mut desc_buf = DescriptorBuffer([0u8; 128]);
        let k0 = make_name(&mut k0_buf, 10);
        let k1 = make_name(&mut k1_buf, 20);
        let class_a = Tagged::<Map>::from_heap_address(std::ptr::addr_of_mut!(class_a_buf.0) as usize);
        let is_map = |word: Tagged<Object>| word.ptr() == class_a.ptr();
        let wrapped_a = wrap_field_type_of(field_type_class_of(class_a), &is_map);
        let constant_value = Tagged::<Object>::from_raw(0x5411);
        // SAFETY: все объекты внутри валидных буферов теста.
        unsafe {
            let descriptors = make_descriptors(
                &mut map_buf,
                &mut desc_buf,
                &[
                    (k0, PropertyKind::Data, PropertyLocation::Field, Mutable, Representation::tagged(), Tagged::<Object>::from_raw(wrapped_a.ptr())),
                    (k1, PropertyKind::Data, PropertyLocation::Descriptor, Const, Representation::tagged(), constant_value),
                ],
            );
            let no_heap_map = |_value: Tagged<Object>| None;
            let stable = |_map: Tagged<Map>| true;
            let js_receiver = |_map: Tagged<Map>| true;
            let root = root_entry_of(descriptors, 0);
            assert_eq!(root.slot_word, wrapped_a);
            assert_eq!(root.field_type, Some(field_type_class_of(class_a)));
            let tail_field_params = MergeTailParams {
                old_descriptors: descriptors,
                index: 0,
                track_field_types: true,
                is_transitionable_fast_elements_kind: false,
                heap_object_map: &no_heap_map,
                map_is_stable: &stable,
                map_is_js_receiver_map: &js_receiver,
                is_map: &is_map,
            };
            let tail_field = merge_tail_descriptor_of(tail_field_params);
            assert_eq!(tail_field.field_type, Some(field_type_class_of(class_a)));
            assert_eq!(tail_field.slot_word, wrapped_a);
            let tail_const = merge_tail_descriptor_of(MergeTailParams {
                old_descriptors: descriptors,
                index: 1,
                track_field_types: true,
                is_transitionable_fast_elements_kind: false,
                heap_object_map: &no_heap_map,
                map_is_stable: &stable,
                map_is_js_receiver_map: &js_receiver,
                is_map: &is_map,
            });
            assert_eq!(tail_const.entry.location, PropertyLocation::Descriptor);
            assert_eq!(tail_const.field_type, None);
            assert_eq!(tail_const.slot_word.ptr(), constant_value.ptr());
        }
    }

    /// Проверяет панику хвостовой проверки most-general при transitionable виде (CHECK_IMPLIES оригинала).
    #[test]
    #[should_panic]
    fn tail_transitionable_most_general_panics() {
        use PropertyConstness::Mutable;
        let mut k0_buf = NameBuffer([0u8; 16]);
        let mut class_a_buf = MapBuffer([0u8; 72]);
        let mut map_buf = MapBuffer([0u8; 72]);
        let mut desc_buf = DescriptorBuffer([0u8; 128]);
        let k0 = make_name(&mut k0_buf, 10);
        let class_a = Tagged::<Map>::from_heap_address(std::ptr::addr_of_mut!(class_a_buf.0) as usize);
        let is_map = |word: Tagged<Object>| word.ptr() == class_a.ptr();
        let wrapped_a = wrap_field_type_of(field_type_class_of(class_a), &is_map);
        let no_heap_map = |_value: Tagged<Object>| None;
        let stable = |_map: Tagged<Map>| true;
        let js_receiver = |_map: Tagged<Map>| true;
        // SAFETY: все объекты внутри валидных буферов теста; паника ожидаема.
        unsafe {
            let descriptors = make_descriptors(
                &mut map_buf,
                &mut desc_buf,
                &[(k0, PropertyKind::Data, PropertyLocation::Field, Mutable, Representation::heap_object(), Tagged::<Object>::from_raw(wrapped_a.ptr()))],
            );
            let _ = merge_tail_descriptor_of(MergeTailParams {
                old_descriptors: descriptors,
                index: 0,
                track_field_types: true,
                is_transitionable_fast_elements_kind: true,
                heap_object_map: &no_heap_map,
                map_is_stable: &stable,
                map_is_js_receiver_map: &js_receiver,
                is_map: &is_map,
            });
        }
    }

    /// Проверяет NowIs сохранённых field type для FindSplitMap адаптера.
    #[test]
    fn now_is_stored_field_types() {
        use PropertyConstness::Mutable;
        let mut k0_buf = NameBuffer([0u8; 16]);
        let mut class_a_buf = MapBuffer([0u8; 72]);
        let mut new_map_buf = MapBuffer([0u8; 72]);
        let mut new_desc_buf = DescriptorBuffer([0u8; 128]);
        let mut next_map_buf = MapBuffer([0u8; 72]);
        let mut next_desc_buf = DescriptorBuffer([0u8; 128]);
        let mut next2_map_buf = MapBuffer([0u8; 72]);
        let mut next2_desc_buf = DescriptorBuffer([0u8; 128]);
        let k0 = make_name(&mut k0_buf, 10);
        let class_a = Tagged::<Map>::from_heap_address(std::ptr::addr_of_mut!(class_a_buf.0) as usize);
        let is_map = |word: Tagged<Object>| word.ptr() == class_a.ptr();
        let wrapped_a = wrap_field_type_of(field_type_class_of(class_a), &is_map);
        // SAFETY: все объекты внутри валидных буферов теста.
        unsafe {
            let new_descriptors = make_descriptors(
                &mut new_map_buf,
                &mut new_desc_buf,
                &[(k0, PropertyKind::Data, PropertyLocation::Field, Mutable, Representation::tagged(), Tagged::<Object>::from_raw(wrapped_a.ptr()))],
            );
            let next_descriptors = make_descriptors(
                &mut next_map_buf,
                &mut next_desc_buf,
                &[(k0, PropertyKind::Data, PropertyLocation::Field, Mutable, Representation::tagged(), Tagged::<Object>::from_raw(field_type_any().ptr()))],
            );
            // new ClassA, next Any: NowIs(ClassA, Any) истинен.
            assert!(now_is_stored_field_types_of(new_descriptors, next_descriptors, 0, &is_map));
            let next2_descriptors = make_descriptors(
                &mut next2_map_buf,
                &mut next2_desc_buf,
                &[(k0, PropertyKind::Data, PropertyLocation::Field, Mutable, Representation::tagged(), Tagged::<Object>::from_raw(wrapped_a.ptr()))],
            );
            // new Any не является next ClassA.
            assert!(!now_is_stored_field_types_of(next_descriptors, next2_descriptors, 0, &is_map));
        }
    }
}
