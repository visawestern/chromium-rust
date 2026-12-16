//! Чистые шаги `MapUpdater::BuildDescriptorArray` (слияние записей),
//! `MapUpdater::FindSplitMap` и решения `MapUpdater::ConstructNewMap`
//! из `objects/map-updater.cc` эталона R0 без фабрики карт.
//!
//! BuildDescriptorArray: корневой диапазон копируется как есть
//! вызывающим слоем; средний диапазон root_nof..target_nof сливается
//! [`merge_middle_entry_of`] (kind/attributes обязаны совпасть —
//! DCHECK оригинала как assert; constness через GeneralizeConstness;
//! локация Field при любой Field или неравенстве immutable значений,
//! иначе Descriptor; представление generalize существующего
//! Representation порта); хвостовой диапазон target_nof..old_nof
//! берётся из старой карты без изменений ([`tail_entry_of`]).
//! FieldType обобщение (GetOrComputeFieldType/GeneralizeFieldType/
//! WrapFieldType) и DescriptorArray::Allocate/Set/Sort — слои
//! FieldType/фабрики: здесь портирован только план слияния записей.
//! FindSplitMap обход по root_nof..old_nof поверх новых дескрипторов:
//! поиск перехода параметром вызывающего слоя, обрыв по расхождению
//! constness/location/representation (Representation::Equals порта —
//! структурное равенство), по NowIs field type вызывающего
//! (слоя FieldType в порте пока нет) и по равенству immutable
//! значений. ConstructNewMap без фабрики: split_nof == old_nof
//! требует integrity транзиции (CHECK оригинала),
//! Normalize_CantHaveMoreTransitions при отсутствии существующего
//! перехода и невозможности добавить новый; DeprecateTransitionTree,
//! NotifyLeafMapLayoutChange, AddMissingTransitions,
//! ReplaceDescriptors и enum cache — слои Map/фабрики вызывающего.


use super::descriptor_array::{get_details, get_key, get_strong_value};
use super::map_fields::instance_descriptors;
use super::property_array::offset_of_element_at;
use super::property_details::{PropertyConstness, PropertyDetails, PropertyKind, PropertyLocation};
use super::representation::Representation;
use super::tagged::{DescriptorArray, Map, Name, Object, Tagged};


/// Обобщение constness (GeneralizeConstness эталона):
/// Mutable любой стороны даёт Mutable, иначе второе значение.
///
/// Вход: `a`; `b`. Выход: обобщённая constness.
/// Зависимости: нет. Побочные эффекты: нет.
pub fn generalize_constness_of(a: PropertyConstness, b: PropertyConstness) -> PropertyConstness {
    if a == PropertyConstness::Mutable {
        PropertyConstness::Mutable
    } else {
        b
    }
}

/// Слитая запись дескриптора для Descriptor DataField/AccessorConstant
/// радиуса BuildDescriptorArray (поля FieldType вызывающего слоя).
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct MergedEntry {
    /// Вид свойства итоговой записи.
    pub kind: PropertyKind,
    /// Атрибуты (биты NONE и далее) итоговой записи.
    pub attributes: u32,
    /// Обобщённая constness.
    pub constness: PropertyConstness,
    /// Итоговая локация Field/Descriptor.
    pub location: PropertyLocation,
    /// Обобщённое представление.
    pub representation: Representation,
}

/// Сливает записи среднего диапазона BuildDescriptorArray эталона:
/// kind/attributes старой и целевой обязаны совпасть (DCHECK как
/// assert), constness обобщается, локация Field при любой Field или
/// неравных immutable значениях, представление generalize; mutable
/// constness с Descriptor локацией и Descriptor accessor-проверка —
/// DCHECK веток оригинала как assert.
///
/// Вход: `old_details`; `target_details`; `immutable_values_equal`.
/// Выход: слитая запись. Зависимости: [`generalize_constness_of`].
/// Побочные эффекты: паника при нарушении DCHECK оригинала.
pub fn merge_middle_entry_of(
    old_details: PropertyDetails,
    target_details: PropertyDetails,
    immutable_values_equal: bool,
) -> MergedEntry {
    assert_eq!(old_details.kind(), target_details.kind(), "BuildDescriptorArray: kind не совпал с целевым");
    assert_eq!(
        old_details.attributes(),
        target_details.attributes(),
        "BuildDescriptorArray: attributes не совпали с целевыми"
    );
    let constness = generalize_constness_of(old_details.constness(), target_details.constness());
    let location = if old_details.location() == PropertyLocation::Field
        || target_details.location() == PropertyLocation::Field
        || !immutable_values_equal
    {
        PropertyLocation::Field
    } else {
        PropertyLocation::Descriptor
    };
    assert!(
        constness != PropertyConstness::Mutable || location == PropertyLocation::Field,
        "BuildDescriptorArray: mutable значения обязаны быть в полях"
    );
    if location == PropertyLocation::Descriptor {
        assert_eq!(constness, PropertyConstness::Const, "BuildDescriptorArray: Descriptor обязан быть const");
        assert_eq!(old_details.kind(), PropertyKind::Accessor, "BuildDescriptorArray: Descriptor равен accessor");
    }
    MergedEntry {
        kind: old_details.kind(),
        attributes: old_details.attributes(),
        constness,
        location,
        representation: old_details.representation().generalize(target_details.representation()),
    }
}

/// Запись хвостового диапазона BuildDescriptorArray: все поля
/// старой записи без изменений эталона.
///
/// Вход: `old_details`. Выход: запись как есть.
/// Зависимости: нет. Побочные эффекты: нет.
pub fn tail_entry_of(old_details: PropertyDetails) -> MergedEntry {
    MergedEntry {
        kind: old_details.kind(),
        attributes: old_details.attributes(),
        constness: old_details.constness(),
        location: old_details.location(),
        representation: old_details.representation(),
    }
}

/// План смещения поля записи в словах (ветки in-object и property
/// array BuildDescriptorArray эталона): in-object от
/// target_in_object_start, вне объектности — OffsetOfElementAt
/// в байтах Porter / kTaggedSize (8).
///
/// Вход: `current_field_index`; `in_object_field_count`;
/// `target_in_object_start`. Выход: смещение и признак in-object.
/// Зависимости: [`offset_of_element_at`]. Побочные эффекты: нет.
pub const fn field_offset_of(current_field_index: i32, in_object_field_count: i32, target_in_object_start: i32) -> FieldOffset {
    if current_field_index < in_object_field_count {
        FieldOffset {
            offset_in_words: target_in_object_start + current_field_index,
            is_in_object: true,
        }
    } else {
        FieldOffset {
            offset_in_words: offset_of_element_at(current_field_index - in_object_field_count) / 8,
            is_in_object: false,
        }
    }
}

/// Смещение поля в словах и признак in-object хранения.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct FieldOffset {
    /// Смещение в словах от начала объекта или от начала elements.
    pub offset_in_words: i32,
    /// Поле внутри объекта (in-object).
    pub is_in_object: bool,
}

/// Параметры обхода FindSplitMap: корневая карта, новые дескрипторы,
/// границы индексов и предикаты поиска/NowIs/equality вызывающего.
pub struct FindSplitParams<
    'a,
    S: Fn(Tagged<Map>, Tagged<Name>, PropertyKind, u32) -> Option<Tagged<Map>>,
    F: Fn(Tagged<DescriptorArray>, Tagged<DescriptorArray>, i32) -> bool,
    E: Fn(Tagged<Object>, Tagged<Object>) -> bool,
> {
    /// Корневая карта начала обхода.
    pub root_map: Tagged<Map>,
    /// Построенные BuildDescriptorArray дескрипторы.
    pub new_descriptors: Tagged<DescriptorArray>,
    /// Число дескрипторов корня.
    pub root_nof: i32,
    /// Число дескрипторов старой карты.
    pub old_nof: i32,
    /// Поиск перехода вызывающего слоя (SearchTransition эталона).
    pub search_transition: &'a S,
    /// NowIs field type вызывающего слоя FieldType по паре дескрипторов.
    pub now_is_field_type: &'a F,
    /// Равенство immutable-значений Descriptor ветки.
    pub equal_immutable_values: &'a E,
}

/// Обход FindSplitMap эталона без фабрики карт: поиск перехода
/// параметром вызывающего, DCHECK kind/attributes как assert,
/// обрыв по constness/location/representation, NowIs field type
/// (Field ветка) или равенству immutable значений (Descriptor ветка).
///
/// Вход: `params`. Выход: split карта (последняя совпавшая).
/// Зависимости: DescriptorArray get_*. Побочные эффекты: паника при
/// расхождении kind/attributes с поиском.
///
/// # Safety
/// Карты и дескрипторы обязаны быть валидными; требование безопасности.
pub unsafe fn find_split_map_of<
    S: Fn(Tagged<Map>, Tagged<Name>, PropertyKind, u32) -> Option<Tagged<Map>>,
    F: Fn(Tagged<DescriptorArray>, Tagged<DescriptorArray>, i32) -> bool,
    E: Fn(Tagged<Object>, Tagged<Object>) -> bool,
>(
    params: FindSplitParams<'_, S, F, E>,
) -> Tagged<Map> {
    // SAFETY: контракт функции — валидные карты вызывающего.
    unsafe {
        let FindSplitParams {
            root_map,
            new_descriptors,
            root_nof,
            old_nof,
            search_transition,
            now_is_field_type,
            equal_immutable_values,
        } = params;
        let mut current = root_map;
        let mut i = root_nof;
        while i < old_nof {
            let details = get_details(new_descriptors, i);
            let Some(next) = search_transition(current, get_key(new_descriptors, i), details.kind(), details.attributes()) else {
                break;
            };
            let next_descriptors = instance_descriptors(next);
            let next_details = get_details(next_descriptors, i);
            assert_eq!(details.kind(), next_details.kind(), "FindSplitMap: kind не совпал с поиском");
            assert_eq!(details.attributes(), next_details.attributes(), "FindSplitMap: attributes не совпали с поиском");
            if details.constness() != next_details.constness()
                || details.location() != next_details.location()
                || details.representation() != next_details.representation()
            {
                break;
            }
            if next_details.location() == PropertyLocation::Field {
                if !now_is_field_type(new_descriptors, next_descriptors, i) {
                    break;
                }
            } else if !equal_immutable_values(get_strong_value(new_descriptors, i), get_strong_value(next_descriptors, i)) {
                break;
            }
            current = next;
            i += 1;
        }
        current
    }
}

/// Исход решения ConstructNewMap без фабричных шагов эталона.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ConstructOutcome {
    /// Split покрыл все old_nof: требуется integrity транзиция.
    AtIntegrityLevelSource,
    /// Split карта не может иметь больше переходов и перехода нет.
    NormalizeCantHaveMoreTransitions,
    /// Готовы AddMissingTransitions вызывающего слоя от split индекса.
    ReadyToAddMissingTransitions {
        /// Индекс расхождения (split_nof).
        split_index: i32,
    },
}

/// Решение ConstructNewMap эталона поверх split карты:
/// полное покрытие при CHECK integrity транзиции, иначе
/// Normalize_CantHaveMoreTransitions без существующего перехода
/// при полном массиве переходов, иначе готовность к фабричному
/// AddMissingTransitions вызывающего слоя.
///
/// Вход: `old_nof`; `split_nof`; `has_integrity_level_transition`;
/// `maybe_transition_exists`; `can_have_more_transitions`.
/// Выход: исход решения. Зависимости: нет.
/// Побочные эффекты: паника при полном split без integrity (CHECK).
pub const fn construct_decision_of(
    old_nof: i32,
    split_nof: i32,
    has_integrity_level_transition: bool,
    maybe_transition_exists: bool,
    can_have_more_transitions: bool,
) -> ConstructOutcome {
    if old_nof == split_nof {
        assert!(has_integrity_level_transition, "ConstructNewMap: полный split требует integrity транзиции");
        return ConstructOutcome::AtIntegrityLevelSource;
    }
    if !maybe_transition_exists && !can_have_more_transitions {
        return ConstructOutcome::NormalizeCantHaveMoreTransitions;
    }
    ConstructOutcome::ReadyToAddMissingTransitions { split_index: split_nof }
}

#[cfg(test)]
mod tests {
    use super::super::descriptor_array::{set_details as descriptor_set_details, set_key as descriptor_set_key};
    use super::super::map_bits::set_number_of_own_descriptors;
    use super::super::map_fields::set_instance_descriptors;
    use super::super::map_updater_construct::*;
    use super::super::name::{create_hash_field_value, HashFieldType};
    use super::super::property_details::{PropertyConstness, PropertyDetails, PropertyKind, PropertyLocation, NONE};
    use super::super::representation::Representation;
    use super::super::tagged::{DescriptorArray, Map, Name, Object, Tagged};
    use super::super::tagged_field::{NoWriteBarrier, WriteBarrierMode};

    /// Буферы фаз: имя (16), карта (72), дескрипторы (128).
    #[repr(align(8))]
    struct NameBuffer([u8; 16]);
    #[repr(align(8))]
    struct MapBuffer([u8; 72]);
    #[repr(align(8))]
    struct DescriptorBuffer([u8; 128]);

    /// Создаёт имя с заданным хешем.
    ///
    /// Вход: `buf`; `hash`. Выход: имя.
    /// Зависимости: нет. Побочные эффекты: нет.
    fn make_name(buf: &mut NameBuffer, hash: u32) -> Tagged<Name> {
        let field = create_hash_field_value(hash, HashFieldType::Hash);
        buf.0[8..12].copy_from_slice(&field.to_le_bytes());
        Tagged::<Name>::from_heap_address(std::ptr::addr_of!(buf.0) as usize)
    }

    /// Запись фикстуры: ключ, вид, атрибуты, локация, constness, представление, значение.
    type Entry = (
        Tagged<Name>,
        PropertyKind,
        u32,
        PropertyLocation,
        PropertyConstness,
        Representation,
        Tagged<Object>,
    );

    /// Создаёт карту с дескрипторами из списка записей.
    ///
    /// Вход: буферы карты и дескрипторов, записи. Выход: карта.
    /// Зависимости: нет. Побочные эффекты: нет.
    ///
    /// # Safety
    /// Буферы обязаны быть валидными выровненными объектами; требование безопасности.
    unsafe fn make_map(map_buf: &mut MapBuffer, desc_buf: &mut DescriptorBuffer, entries: &[Entry]) -> Tagged<Map> {
        // SAFETY: контракт помощника — валидные буферы вызывающего.
        unsafe {
            let map = Tagged::<Map>::from_heap_address(std::ptr::addr_of_mut!(map_buf.0) as usize);
            let descriptors = Tagged::<DescriptorArray>::from_heap_address(std::ptr::addr_of_mut!(desc_buf.0) as usize);
            std::ptr::write((std::ptr::addr_of_mut!(desc_buf.0) as usize + 10) as *mut u16, entries.len() as u16);
            for (i, (key, kind, attrs, location, constness, representation, value)) in entries.iter().enumerate() {
                let details = PropertyDetails::for_fast_without_index(*kind, *attrs, *location, *constness, *representation);
                descriptor_set_key(descriptors, i as i32, *key, WriteBarrierMode::SkipWriteBarrier, &mut NoWriteBarrier);
                descriptor_set_details(descriptors, i as i32, details, WriteBarrierMode::SkipWriteBarrier, &mut NoWriteBarrier);
                super::super::descriptor_array::set_value(
                    descriptors,
                    i as i32,
                    value.unchecked_cast::<super::super::tagged::MaybeObject>(),
                    WriteBarrierMode::SkipWriteBarrier,
                    &mut NoWriteBarrier,
                );
            }
            set_instance_descriptors(map, descriptors);
            set_number_of_own_descriptors(map, entries.len() as i32);
            map
        }
    }

    /// Дескрипторы карты фикстуры.
    ///
    /// Вход: `map`. Выход: дескрипторы.
    /// Зависимости: нет. Побочные эффекты: нет.
    ///
    /// # Safety
    /// Карта обязана быть валидной; требование безопасности.
    unsafe fn descriptors_of(map: Tagged<Map>) -> Tagged<DescriptorArray> {
        // SAFETY: контракт помощника — валидная карта вызывающего.
        unsafe { super::super::map_fields::instance_descriptors(map) }
    }

    /// Проверяет GeneralizeConstness и слияние средней записи.
    #[test]
    fn generalize_constness_and_merge_middle() {
        use PropertyConstness::{Const, Mutable};
        assert_eq!(generalize_constness_of(Mutable, Const), Mutable);
        assert_eq!(generalize_constness_of(Const, Mutable), Mutable);
        assert_eq!(generalize_constness_of(Const, Const), Const);
        assert_eq!(generalize_constness_of(Mutable, Mutable), Mutable);
        let old_field = PropertyDetails::for_fast_without_index(
            PropertyKind::Data,
            NONE,
            PropertyLocation::Field,
            Mutable,
            Representation::tagged(),
        );
        let target_field = PropertyDetails::for_fast_without_index(
            PropertyKind::Data,
            NONE,
            PropertyLocation::Field,
            Mutable,
            Representation::smi(),
        );
        let merged = merge_middle_entry_of(old_field, target_field, true);
        assert_eq!(merged.location, PropertyLocation::Field);
        assert_eq!(merged.constness, Mutable);
        assert_eq!(merged.representation, Representation::tagged());
        assert_eq!(merged.kind, PropertyKind::Data);
        let old_desc = PropertyDetails::for_fast_without_index(
            PropertyKind::Accessor,
            NONE,
            PropertyLocation::Descriptor,
            Const,
            Representation::tagged(),
        );
        let target_desc = old_desc;
        // Неравенство immutable значений форсит Field.
        let unequal = merge_middle_entry_of(old_desc, target_desc, false);
        assert_eq!(unequal.location, PropertyLocation::Field);
        assert_eq!(unequal.constness, Const);
        // Равные значения сохраняют Descriptor.
        let equal = merge_middle_entry_of(old_desc, target_desc, true);
        assert_eq!(equal.location, PropertyLocation::Descriptor);
        assert_eq!(equal.constness, Const);
        // Хвостовая запись берётся как есть.
        let tail = tail_entry_of(old_field);
        assert_eq!(tail.location, PropertyLocation::Field);
        assert_eq!(tail.representation, Representation::tagged());
        assert_eq!(tail.constness, Mutable);
    }

    /// Проверяет панику слияния при mutable constness с Descriptor локацией (DCHECK оригинала).
    #[test]
    #[should_panic]
    fn merge_middle_mutable_descriptor_panics() {
        let old = PropertyDetails::for_fast_without_index(
            PropertyKind::Accessor,
            NONE,
            PropertyLocation::Descriptor,
            PropertyConstness::Mutable,
            Representation::tagged(),
        );
        let _ = merge_middle_entry_of(old, old, true);
    }

    /// Проверяет смещение поля в словах для in-object и property array веток.
    #[test]
    fn field_offset_plan() {
        let in_object = field_offset_of(2, 5, 3);
        assert!(in_object.is_in_object);
        assert_eq!(in_object.offset_in_words, 5);
        let out_of_object = field_offset_of(4, 2, 3);
        assert!(!out_of_object.is_in_object);
        assert_eq!(out_of_object.offset_in_words, 4);
    }

    /// Проверяет обход FindSplitMap по новым дескрипторам.
    #[test]
    fn find_split_map_walk() {
        use PropertyConstness::{Const, Mutable};
        let mut k0_buf = NameBuffer([0u8; 16]);
        let mut k1_buf = NameBuffer([0u8; 16]);
        let mut k2_buf = NameBuffer([0u8; 16]);
        let k0 = make_name(&mut k0_buf, 10);
        let k1 = make_name(&mut k1_buf, 20);
        let k2 = make_name(&mut k2_buf, 30);
        let hole = Tagged::<Object>::from_raw(0x5301);
        let accessor_value = Tagged::<Object>::from_raw(0x5303);
        let mut root_map_buf = MapBuffer([0u8; 72]);
        let mut root_desc_buf = DescriptorBuffer([0u8; 128]);
        let mut mid_map_buf = MapBuffer([0u8; 72]);
        let mut mid_desc_buf = DescriptorBuffer([0u8; 128]);
        let mut leaf_map_buf = MapBuffer([0u8; 72]);
        let mut leaf_desc_buf = DescriptorBuffer([0u8; 128]);
        let mut new_map_buf = MapBuffer([0u8; 72]);
        let mut new_desc_buf = DescriptorBuffer([0u8; 128]);
        // SAFETY: все объекты внутри валидных буферов теста.
        unsafe {
            let root = make_map(
                &mut root_map_buf,
                &mut root_desc_buf,
                &[(k0, PropertyKind::Data, NONE, PropertyLocation::Field, Mutable, Representation::tagged(), hole)],
            );
            let mid = make_map(
                &mut mid_map_buf,
                &mut mid_desc_buf,
                &[
                    (k0, PropertyKind::Data, NONE, PropertyLocation::Field, Mutable, Representation::tagged(), hole),
                    (k1, PropertyKind::Data, NONE, PropertyLocation::Field, Mutable, Representation::smi(), hole),
                ],
            );
            let leaf = make_map(
                &mut leaf_map_buf,
                &mut leaf_desc_buf,
                &[
                    (k0, PropertyKind::Data, NONE, PropertyLocation::Field, Mutable, Representation::tagged(), hole),
                    (k1, PropertyKind::Data, NONE, PropertyLocation::Field, Mutable, Representation::smi(), hole),
                    (k2, PropertyKind::Accessor, NONE, PropertyLocation::Descriptor, Const, Representation::tagged(), accessor_value),
                ],
            );
            let new_map = make_map(
                &mut new_map_buf,
                &mut new_desc_buf,
                &[
                    (k0, PropertyKind::Data, NONE, PropertyLocation::Field, Mutable, Representation::tagged(), hole),
                    (k1, PropertyKind::Data, NONE, PropertyLocation::Field, Mutable, Representation::smi(), hole),
                    (k2, PropertyKind::Accessor, NONE, PropertyLocation::Descriptor, Const, Representation::tagged(), accessor_value),
                ],
            );
            let new_descriptors = descriptors_of(new_map);
            let search = |from: Tagged<Map>, name: Tagged<Name>, _kind: PropertyKind, _attrs: u32| -> Option<Tagged<Map>> {
                if from.ptr() == root.ptr() && name == k1 {
                    Some(mid)
                } else if from.ptr() == mid.ptr() && name == k2 {
                    Some(leaf)
                } else {
                    None
                }
            };
            let now_is = |_new: Tagged<DescriptorArray>, _next: Tagged<DescriptorArray>, _i: i32| true;
            let equal = |a: Tagged<Object>, b: Tagged<Object>| a.ptr() == b.ptr();
            let split = find_split_map_of(FindSplitParams {
                root_map: root,
                new_descriptors,
                root_nof: 1,
                old_nof: 3,
                search_transition: &search,
                now_is_field_type: &now_is,
                equal_immutable_values: &equal,
            });
            assert_eq!(split, leaf);
            // NowIs(field type) ложен — обрыв на индексе 1, остаётся корень.
            let now_is_false = |_new: Tagged<DescriptorArray>, _next: Tagged<DescriptorArray>, _i: i32| false;
            let split = find_split_map_of(FindSplitParams {
                root_map: root,
                new_descriptors,
                root_nof: 1,
                old_nof: 3,
                search_transition: &search,
                now_is_field_type: &now_is_false,
                equal_immutable_values: &equal,
            });
            assert_eq!(split, root);
            // Другое accessor-значение в leaf — обрыв на индексе 2, остаётся mid.
            let other_value = Tagged::<Object>::from_raw(0x5305);
            let mut bad_leaf_buf = MapBuffer([0u8; 72]);
            let mut bad_leaf_desc = DescriptorBuffer([0u8; 128]);
            let bad_leaf = make_map(
                &mut bad_leaf_buf,
                &mut bad_leaf_desc,
                &[
                    (k0, PropertyKind::Data, NONE, PropertyLocation::Field, Mutable, Representation::tagged(), hole),
                    (k1, PropertyKind::Data, NONE, PropertyLocation::Field, Mutable, Representation::smi(), hole),
                    (k2, PropertyKind::Accessor, NONE, PropertyLocation::Descriptor, Const, Representation::tagged(), other_value),
                ],
            );
            let search_bad = |from: Tagged<Map>, name: Tagged<Name>, _kind: PropertyKind, _attrs: u32| -> Option<Tagged<Map>> {
                if from.ptr() == root.ptr() && name == k1 {
                    Some(mid)
                } else if from.ptr() == mid.ptr() && name == k2 {
                    Some(bad_leaf)
                } else {
                    None
                }
            };
            let split = find_split_map_of(FindSplitParams {
                root_map: root,
                new_descriptors,
                root_nof: 1,
                old_nof: 3,
                search_transition: &search_bad,
                now_is_field_type: &now_is,
                equal_immutable_values: &equal,
            });
            assert_eq!(split, mid);
        }
    }

    /// Проверяет решения ConstructNewMap без фабричных шагов.
    #[test]
    fn construct_decisions() {
        assert_eq!(
            construct_decision_of(3, 3, true, false, false),
            ConstructOutcome::AtIntegrityLevelSource
        );
        assert_eq!(
            construct_decision_of(3, 1, true, false, false),
            ConstructOutcome::NormalizeCantHaveMoreTransitions
        );
        assert_eq!(
            construct_decision_of(3, 1, false, true, false),
            ConstructOutcome::ReadyToAddMissingTransitions { split_index: 1 }
        );
        assert_eq!(
            construct_decision_of(3, 2, false, false, true),
            ConstructOutcome::ReadyToAddMissingTransitions { split_index: 2 }
        );
    }

    /// Проверяет панику ConstructNewMap при split_nof == old_nof без integrity транзиции (CHECK оригинала).
    #[test]
    #[should_panic]
    fn construct_full_split_without_integrity_panics() {
        let _ = construct_decision_of(3, 3, false, true, true);
    }
}
