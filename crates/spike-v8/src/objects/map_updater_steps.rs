//! Чистые шаги `MapUpdater::FindRootMap` (проверки) и
//! `MapUpdater::FindTargetMap` из `objects/map-updater.cc`
//! эталона R0 поверх портированных TransitionsAccessor-поиска
//! (параметром вызывающего), DescriptorArray и Representation.
//!
//! FindRootMap большой шаг с фабрикой карт (TransitionToUpdatePrototype,
//! AsElementsKind, AsDetachedTypedArray) здесь не переносится;
//! портированы его чистые проверки: валидность перехода видов
//! элементов (Normalize_InvalidElementsTransition) предикатом
//! IsMoreGeneralElementsKindTransition эталона и проверки
//! модификации корня (Normalize_RootModification1/2/4).
//! FindTargetMap обход по индексам root_nof..old_nof: поиск
//! перехода вызывающего слоя, DCHECK равенства kind/attributes,
//! accessor несовместимость в Normalize_Incompatible, location
//! обобщаемость IsGeneralizableTo, representation fits/generalize/
//! in-place предикаты существующего Representation порта.
//! GeneralizeField записи в карты — слой вызывающего: обход
//! возвращает список фактических смен представлений на индексах.


pub use super::map_updater::K_NOT_FOUND_DESCRIPTOR;

use super::descriptor_array::{get_details, get_key, get_strong_value, get_value};
use super::elements_kind::{is_fast_elements_kind, ElementsKind};
use super::map_fields::instance_descriptors;
use super::property_details::{PropertyDetails, PropertyKind, PropertyLocation};
use super::representation::Representation;
use super::tagged::{Map, Name, Object, Tagged};

/// Более общий ли переход вида элементов (IsMoreGeneralElementsKindTransition
/// эталона: from обязан быть быстрым, to — быстрым переходным целью
/// (fast или dictionary), далее switch по from-kind).
///
/// Вход: `from_kind`; `to_kind`. Выход: признак более общего перехода.
/// Зависимости: нет. Побочные эффекты: нет.
pub fn more_general_elements_kind_transition_of(from_kind: ElementsKind, to_kind: ElementsKind) -> bool {
    if !is_fast_elements_kind(from_kind) {
        return false;
    }
    if !(is_fast_elements_kind(to_kind) || to_kind == ElementsKind::DictionaryElements) {
        return false;
    }
    match from_kind {
        ElementsKind::PackedSmiElements => to_kind != ElementsKind::PackedSmiElements,
        ElementsKind::HoleySmiElements => {
            to_kind != ElementsKind::PackedSmiElements && to_kind != ElementsKind::HoleySmiElements
        }
        ElementsKind::PackedDoubleElements => {
            to_kind != ElementsKind::PackedSmiElements
                && to_kind != ElementsKind::HoleySmiElements
                && to_kind != ElementsKind::PackedDoubleElements
        }
        ElementsKind::HoleyDoubleElements => {
            to_kind == ElementsKind::PackedElements || to_kind == ElementsKind::HoleyElements
        }
        ElementsKind::PackedElements => to_kind == ElementsKind::HoleyElements,
        ElementsKind::HoleyElements => false,
        _ => false,
    }
}

/// Валиден ли переход видов элементов для FindRootMap эталона:
/// отказ (Normalize_InvalidElementsTransition) только при смене вида
/// на не-dictionary/slow-wrapper/sloppy цель без более общего перехода.
///
/// Вход: `from_kind`; `to_kind`. Выход: признак валидности.
/// Зависимости: [`more_general_elements_kind_transition_of`]. Побочные эффекты: нет.
pub fn elements_kind_transition_valid_of(from_kind: ElementsKind, to_kind: ElementsKind) -> bool {
    if from_kind == to_kind {
        return true;
    }
    if to_kind == ElementsKind::DictionaryElements
        || to_kind == ElementsKind::SlowStringWrapperElements
        || to_kind == ElementsKind::SlowSloppyArgumentsElements
    {
        return true;
    }
    super::map_updater::is_transitionable_fast_elements_kind_of(from_kind)
        && more_general_elements_kind_transition_of(from_kind, to_kind)
}

/// Исход проверки модификации корня FindRootMap эталона
/// (Normalize_RootModification1/2/4 ветки).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum RootModificationOutcome {
    /// Проверки пройдены или модификация вне корня.
    Ok,
    /// Kind/attributes не совпали (Normalize_RootModification1).
    NormalizeRootModification1,
    /// Старая локация не Field (Normalize_RootModification2).
    NormalizeRootModification2,
    /// Новое представление не помещается в старое (Normalize_RootModification4).
    NormalizeRootModification4,
}

/// Проверяет модификацию корня по веткам FindRootMap эталона:
/// modified внутри root_nof обязан совпадать по kind/attributes,
/// быть Field и принимать новое представление.
///
/// Вход: `old_details`; `new_kind`; `new_attributes`; `new_representation`;
/// `modified_descriptor`; `root_nof`. Выход: исход проверки.
/// Зависимости: нет. Побочные эффекты: нет.
pub fn check_root_modification_of(
    old_details: PropertyDetails,
    new_kind: PropertyKind,
    new_attributes: u32,
    new_representation: Representation,
    modified_descriptor: i32,
    root_nof: i32,
) -> RootModificationOutcome {
    if modified_descriptor == K_NOT_FOUND_DESCRIPTOR || modified_descriptor >= root_nof {
        return RootModificationOutcome::Ok;
    }
    if old_details.kind() != new_kind || old_details.attributes() != new_attributes {
        return RootModificationOutcome::NormalizeRootModification1;
    }
    if old_details.location() != PropertyLocation::Field {
        return RootModificationOutcome::NormalizeRootModification2;
    }
    if !new_representation.fits_into(old_details.representation()) {
        return RootModificationOutcome::NormalizeRootModification4;
    }
    RootModificationOutcome::Ok
}

/// Обобщаемость локаций (IsGeneralizableTo эталона):
/// Field обобщает всё, Descriptor обобщается только в себя через b==Field или a==Descriptor.
///
/// Вход: `from`; `to`. Выход: признак обобщаемости.
/// Зависимости: нет. Побочные эффекты: нет.
pub fn is_generalizable_location_of(from: PropertyLocation, to: PropertyLocation) -> bool {
    to == PropertyLocation::Field || from == PropertyLocation::Descriptor
}

/// Запись фактической смены представления на индексе обхода
/// (GeneralizeField in-place шаг вызывающего слоя Map).
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct GeneralizedField {
    /// Индекс дескриптора.
    pub index: i32,
    /// Обобщённое представление.
    pub representation: Representation,
}

/// Параметры обхода FindTargetMap: карты, границы индексов и
/// предикаты поиска/equality вызывающего слоя.
pub struct FindTargetParams<'a, S: Fn(Tagged<Map>, Tagged<Name>, PropertyKind, u32) -> Option<Tagged<Map>>, E: Fn(Tagged<Object>, Tagged<Object>) -> bool> {
    /// Корневая карта начала обхода.
    pub root_map: Tagged<Map>,
    /// Старая карта с обновлёнными дескрипторами.
    pub old_map: Tagged<Map>,
    /// Число дескрипторов корня.
    pub root_nof: i32,
    /// Число дескрипторов старой карты.
    pub old_nof: i32,
    /// Поиск перехода вызывающего слоя (SearchTransition эталона).
    pub search_transition: &'a S,
    /// Равенство immutable-значений accessor/descriptor веток.
    pub equal_immutable_values: &'a E,
}

/// Исход обхода FindTargetMap эталона.
#[derive(Debug, Clone, PartialEq)]
pub enum FindTargetOutcome {
    /// Обход завершён на целевой карте со списком смен представлений.
    Completed {
        /// Достигнутая целевая карта.
        target_map: Tagged<Map>,
        /// Фактические смены представлений для GeneralizeField вызывающего.
        generalized: Vec<GeneralizedField>,
    },
    /// Accessor-значение несовместимо (Normalize_Incompatible эталона).
    NormalizeIncompatible { index: i32 },
}

/// Обход FindTargetMap эталона без фабрики карт: поиск перехода
/// параметром вызывающего, DCHECK kind/attributes как assert,
/// accessor/descriptor равенство и generalized представления.
///
/// Вход: `params`. Выход: исход обхода.
/// Зависимости: [`is_generalizable_location_of`], DescriptorArray get_*.
/// Побочные эффекты: паника при расхождении kind/attributes с поиском.
///
/// # Safety
/// Карты обязаны быть валидными Map с дескрипторами; требование безопасности.
pub unsafe fn find_target_map_of<
    S: Fn(Tagged<Map>, Tagged<Name>, PropertyKind, u32) -> Option<Tagged<Map>>,
    E: Fn(Tagged<Object>, Tagged<Object>) -> bool,
>(
    params: FindTargetParams<'_, S, E>,
) -> FindTargetOutcome {
    // SAFETY: контракт функции — валидные карты вызывающего.
    unsafe {
        let FindTargetParams {
            root_map,
            old_map,
            root_nof,
            old_nof,
            search_transition,
            equal_immutable_values,
        } = params;
        let old_descriptors = instance_descriptors(old_map);
        let mut target_map = root_map;
        let mut generalized: Vec<GeneralizedField> = Vec::new();
        let mut i = root_nof;
        while i < old_nof {
            let old_details = get_details(old_descriptors, i);
            let Some(tmp_map) = search_transition(target_map, get_key(old_descriptors, i), old_details.kind(), old_details.attributes()) else {
                break;
            };
            let tmp_descriptors = instance_descriptors(tmp_map);
            let tmp_details = get_details(tmp_descriptors, i);
            assert_eq!(old_details.kind(), tmp_details.kind(), "FindTargetMap: kind не совпал с поиском");
            assert_eq!(
                old_details.attributes(),
                tmp_details.attributes(),
                "FindTargetMap: attributes не совпали с поиском"
            );
            if old_details.kind() == PropertyKind::Accessor
                && !equal_immutable_values(
                    get_value(old_descriptors, i).unchecked_cast::<Object>(),
                    get_strong_value(tmp_descriptors, i),
                )
            {
                return FindTargetOutcome::NormalizeIncompatible { index: i };
            }
            if !is_generalizable_location_of(old_details.location(), tmp_details.location()) {
                break;
            }
            let mut tmp_representation = tmp_details.representation();
            if !old_details.representation().fits_into(tmp_representation) {
                let generalized_repr = tmp_representation.generalize(old_details.representation());
                if !tmp_representation.can_be_in_place_changed_to(generalized_repr) {
                    break;
                }
                tmp_representation = generalized_repr;
                generalized.push(GeneralizedField {
                    index: i,
                    representation: generalized_repr,
                });
            }
            if tmp_details.location() == PropertyLocation::Field {
                // GeneralizeField с неизменённым представлением — no-op
                // вызывающего слоя; фактическая смена записана выше.
                let _ = tmp_representation;
            } else if !equal_immutable_values(
                get_value(old_descriptors, i).unchecked_cast::<Object>(),
                get_strong_value(tmp_descriptors, i),
            ) {
                break;
            }
            target_map = tmp_map;
            i += 1;
        }
        FindTargetOutcome::Completed {
            target_map,
            generalized,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::super::descriptor_array::{set_details as descriptor_set_details, set_key as descriptor_set_key};
    use super::super::elements_kind::ElementsKind;
    use super::super::map_bits::set_number_of_own_descriptors;
    use super::super::map_fields::set_instance_descriptors;
    use super::super::map_updater_steps::*;
    use super::super::name::{create_hash_field_value, HashFieldType};
    use super::super::property_details::{PropertyConstness, PropertyDetails, PropertyKind, PropertyLocation, NONE};
    use super::super::representation::Representation;
    use super::super::tagged::{DescriptorArray, Map, Name, Object, Tagged};
    use super::super::tagged_field::{NoWriteBarrier, WriteBarrierMode};

    /// Буферы фаз: имя (16), карта (72), дескрипторы (72 = заголовок 24 + 2 записи).
    #[repr(align(8))]
    struct NameBuffer([u8; 16]);
    #[repr(align(8))]
    struct MapBuffer([u8; 72]);
    #[repr(align(8))]
    struct DescriptorBuffer([u8; 72]);

    /// Создаёт имя с заданным хешем.
    ///
    /// Вход: `buf`; `hash`. Выход: имя.
    /// Зависимости: нет. Побочные эффекты: нет.
    fn make_name(buf: &mut NameBuffer, hash: u32) -> Tagged<Name> {
        let field = create_hash_field_value(hash, HashFieldType::Hash);
        buf.0[8..12].copy_from_slice(&field.to_le_bytes());
        Tagged::<Name>::from_heap_address(std::ptr::addr_of!(buf.0) as usize)
    }

    /// Запись фикстуры дескриптора: ключ, вид, атрибуты, локация, представление, значение.
    type DescriptorEntry = (Tagged<Name>, PropertyKind, u32, PropertyLocation, Representation, Tagged<Object>);

    /// Создаёт карту с дескрипторами из списка (kind, attrs, location, representation, value).
    ///
    /// Вход: буферы карты и дескрипторов, записи. Выход: карта.
    /// Зависимости: нет. Побочные эффекты: нет.
    ///
    /// # Safety
    /// Буферы обязаны быть валидными выровненными объектами; требование безопасности.
    unsafe fn make_map(
        map_buf: &mut MapBuffer,
        desc_buf: &mut DescriptorBuffer,
        entries: &[DescriptorEntry],
    ) -> Tagged<Map> {
        // SAFETY: контракт помощника — валидные буферы вызывающего.
        unsafe {
            let map = Tagged::<Map>::from_heap_address(std::ptr::addr_of_mut!(map_buf.0) as usize);
            let descriptors = Tagged::<DescriptorArray>::from_heap_address(std::ptr::addr_of_mut!(desc_buf.0) as usize);
            std::ptr::write((std::ptr::addr_of_mut!(desc_buf.0) as usize + 10) as *mut u16, entries.len() as u16);
            for (i, (key, kind, attrs, location, representation, value)) in entries.iter().enumerate() {
                let details = PropertyDetails::for_fast_without_index(
                    *kind,
                    *attrs,
                    *location,
                    PropertyConstness::Mutable,
                    *representation,
                );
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

    /// Проверяет валидность переходов видов элементов.
    #[test]
    fn elements_kind_transition_validity() {
        assert!(more_general_elements_kind_transition_of(ElementsKind::PackedSmiElements, ElementsKind::HoleySmiElements));
        assert!(!more_general_elements_kind_transition_of(ElementsKind::PackedSmiElements, ElementsKind::PackedSmiElements));
        assert!(more_general_elements_kind_transition_of(ElementsKind::HoleyDoubleElements, ElementsKind::PackedElements));
        assert!(!more_general_elements_kind_transition_of(ElementsKind::PackedElements, ElementsKind::HoleyDoubleElements));
        assert!(!more_general_elements_kind_transition_of(ElementsKind::HoleyElements, ElementsKind::PackedElements));
        assert!(!more_general_elements_kind_transition_of(ElementsKind::DictionaryElements, ElementsKind::PackedElements));
        assert!(elements_kind_transition_valid_of(ElementsKind::PackedSmiElements, ElementsKind::PackedSmiElements));
        assert!(elements_kind_transition_valid_of(ElementsKind::PackedSmiElements, ElementsKind::DictionaryElements));
        assert!(elements_kind_transition_valid_of(ElementsKind::PackedElements, ElementsKind::SlowStringWrapperElements));
        assert!(!elements_kind_transition_valid_of(ElementsKind::HoleyElements, ElementsKind::PackedElements));
        assert!(!elements_kind_transition_valid_of(ElementsKind::PackedElements, ElementsKind::HoleyDoubleElements));
    }

    /// Проверяет проверки модификации корня.
    #[test]
    fn root_modification_checks() {
        let old = PropertyDetails::for_fast_without_index(
            PropertyKind::Data,
            NONE,
            PropertyLocation::Field,
            PropertyConstness::Mutable,
            Representation::tagged(),
        );
        assert_eq!(
            check_root_modification_of(old, PropertyKind::Data, NONE, Representation::smi(), 0, 2),
            RootModificationOutcome::Ok
        );
        assert_eq!(
            check_root_modification_of(old, PropertyKind::Accessor, NONE, Representation::smi(), 0, 2),
            RootModificationOutcome::NormalizeRootModification1
        );
        let descriptor_old = PropertyDetails::for_fast_without_index(
            PropertyKind::Data,
            NONE,
            PropertyLocation::Descriptor,
            PropertyConstness::Mutable,
            Representation::tagged(),
        );
        assert_eq!(
            check_root_modification_of(descriptor_old, PropertyKind::Data, NONE, Representation::smi(), 0, 2),
            RootModificationOutcome::NormalizeRootModification2
        );
        let double_old = PropertyDetails::for_fast_without_index(
            PropertyKind::Data,
            NONE,
            PropertyLocation::Field,
            PropertyConstness::Mutable,
            Representation::double(),
        );
        assert_eq!(
            check_root_modification_of(double_old, PropertyKind::Data, NONE, Representation::tagged(), 0, 2),
            RootModificationOutcome::NormalizeRootModification4
        );
        // Modified вне корня — проверок нет.
        assert_eq!(
            check_root_modification_of(old, PropertyKind::Accessor, 7, Representation::double(), 5, 2),
            RootModificationOutcome::Ok
        );
        assert_eq!(
            check_root_modification_of(old, PropertyKind::Accessor, 7, Representation::double(), K_NOT_FOUND_DESCRIPTOR, 2),
            RootModificationOutcome::Ok
        );
    }

    /// Проверяет обход FindTargetMap по цепочке карт.
    #[test]
    fn find_target_map_walk() {
        let mut k0_buf = NameBuffer([0u8; 16]);
        let mut k1_buf = NameBuffer([0u8; 16]);
        let mut k2_buf = NameBuffer([0u8; 16]);
        let k0 = make_name(&mut k0_buf, 10);
        let k1 = make_name(&mut k1_buf, 20);
        let k2 = make_name(&mut k2_buf, 30);
        let hole = Tagged::<Object>::from_raw(0x5201);
        let accessor_value = Tagged::<Object>::from_raw(0x5203);
        let mut root_map_buf = MapBuffer([0u8; 72]);
        let mut root_desc_buf = DescriptorBuffer([0u8; 72]);
        let mut mid_map_buf = MapBuffer([0u8; 72]);
        let mut mid_desc_buf = DescriptorBuffer([0u8; 72]);
        let mut leaf_map_buf = MapBuffer([0u8; 72]);
        let mut leaf_desc_buf = DescriptorBuffer([0u8; 72]);
        let mut old_map_buf = MapBuffer([0u8; 72]);
        let mut old_desc_buf = DescriptorBuffer([0u8; 72]);
        // SAFETY: все объекты внутри валидных буферов теста.
        unsafe {
            let root = make_map(
                &mut root_map_buf,
                &mut root_desc_buf,
                &[(k0, PropertyKind::Data, NONE, PropertyLocation::Field, Representation::tagged(), hole)],
            );
            let mid = make_map(
                &mut mid_map_buf,
                &mut mid_desc_buf,
                &[
                    (k0, PropertyKind::Data, NONE, PropertyLocation::Field, Representation::tagged(), hole),
                    (k1, PropertyKind::Data, NONE, PropertyLocation::Field, Representation::double(), hole),
                ],
            );
            let leaf = make_map(
                &mut leaf_map_buf,
                &mut leaf_desc_buf,
                &[
                    (k0, PropertyKind::Data, NONE, PropertyLocation::Field, Representation::tagged(), hole),
                    (k1, PropertyKind::Data, NONE, PropertyLocation::Field, Representation::smi(), hole),
                    (k2, PropertyKind::Accessor, NONE, PropertyLocation::Descriptor, Representation::tagged(), accessor_value),
                ],
            );
            let old = make_map(
                &mut old_map_buf,
                &mut old_desc_buf,
                &[
                    (k0, PropertyKind::Data, NONE, PropertyLocation::Field, Representation::tagged(), hole),
                    (k1, PropertyKind::Data, NONE, PropertyLocation::Field, Representation::tagged(), hole),
                    (k2, PropertyKind::Accessor, NONE, PropertyLocation::Descriptor, Representation::tagged(), accessor_value),
                ],
            );
            let search = |from: Tagged<Map>, name: Tagged<Name>, _kind: PropertyKind, _attrs: u32| -> Option<Tagged<Map>> {
                if from.ptr() == root.ptr() && name == k1 {
                    Some(mid)
                } else if from.ptr() == mid.ptr() && name == k2 {
                    Some(leaf)
                } else {
                    None
                }
            };
            let equal = |a: Tagged<Object>, b: Tagged<Object>| a.ptr() == b.ptr();
            let outcome = find_target_map_of(FindTargetParams {
                root_map: root,
                old_map: old,
                root_nof: 1,
                old_nof: 3,
                search_transition: &search,
                equal_immutable_values: &equal,
            });
            match outcome {
                FindTargetOutcome::Completed { target_map, generalized } => {
                    assert_eq!(target_map, leaf);
                    assert_eq!(generalized.len(), 1);
                    assert_eq!(generalized[0].index, 1);
                    assert_eq!(generalized[0].representation, Representation::tagged());
                }
                other => panic!("ожидался Completed, получено {other:?}"),
            }
            // Несовпадение accessor-значения — Normalize_Incompatible на индексе 2.
            let leaf_bad_value = Tagged::<Object>::from_raw(0x5205);
            let mut bad_leaf_buf = MapBuffer([0u8; 72]);
            let mut bad_leaf_desc = DescriptorBuffer([0u8; 72]);
            let _bad_leaf = make_map(
                &mut bad_leaf_buf,
                &mut bad_leaf_desc,
                &[
                    (k0, PropertyKind::Data, NONE, PropertyLocation::Field, Representation::tagged(), hole),
                    (k1, PropertyKind::Data, NONE, PropertyLocation::Field, Representation::smi(), hole),
                    (k2, PropertyKind::Accessor, NONE, PropertyLocation::Descriptor, Representation::tagged(), leaf_bad_value),
                ],
            );
            let search_bad = |from: Tagged<Map>, name: Tagged<Name>, _kind: PropertyKind, _attrs: u32| -> Option<Tagged<Map>> {
                if from.ptr() == root.ptr() && name == k1 {
                    Some(mid)
                } else if from.ptr() == mid.ptr() && name == k2 {
                    Some(_bad_leaf)
                } else {
                    None
                }
            };
            let outcome = find_target_map_of(FindTargetParams {
                root_map: root,
                old_map: old,
                root_nof: 1,
                old_nof: 3,
                search_transition: &search_bad,
                equal_immutable_values: &equal,
            });
            assert_eq!(outcome, FindTargetOutcome::NormalizeIncompatible { index: 2 });
            // Обрыв поиска на первом шаге возвращает корень.
            let search_none = |_from: Tagged<Map>, _name: Tagged<Name>, _kind: PropertyKind, _attrs: u32| -> Option<Tagged<Map>> { None };
            let outcome = find_target_map_of(FindTargetParams {
                root_map: root,
                old_map: old,
                root_nof: 1,
                old_nof: 3,
                search_transition: &search_none,
                equal_immutable_values: &equal,
            });
            assert_eq!(
                outcome,
                FindTargetOutcome::Completed {
                    target_map: root,
                    generalized: Vec::new()
                }
            );
        }
    }
}
