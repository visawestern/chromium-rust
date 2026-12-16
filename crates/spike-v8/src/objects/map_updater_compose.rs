//! Композиция `MapUpdater::ConstructNewMap` эталона R0 из шагов
//! раундов 186-191: сборка дескрипторов (раунд 190), поиск split
//! карты (раунд 187 с NowIs адаптером раунда 189), решение
//! (раунд 187), deprecate существующего перехода, уведомление
//! старой карты, AddMissingTransitions (раунд 191), инициализация
//! enum cache по решению раунда 191 и ReplaceDescriptors
//! (раунд 191). Порядок и ранние выходы повторяют
//! map-updater.cc эталона: полный split уходит в integrity source
//! до поиска перехода; Normalize_CantHaveMoreTransitions — после
//! deprecate существующего перехода и до уведомления.
//! Фабрика карт, соединения переходов и InitializeFastPropertyEnumCache —
//! колбэки вызывающего слоя; фазы состояния MapUpdater раунда 185
//! композиция возвращает исходом вместо записи поля state_.


use super::descriptor_array::{get_details, get_key, number_of_descriptors};
use super::map_bits::number_of_own_descriptors;
use super::map_updater_build::{build_descriptor_array_of, BuildParams};
use super::map_updater_construct::{construct_decision_of, find_split_map_of, ConstructOutcome, FindSplitParams};
use super::map_updater_finish::{
    add_missing_transitions_of, deprecate_transition_tree_of, needs_enum_cache_init_of, notify_leaf_map_layout_change_of,
    replace_descriptors_of, AddMissingParams,
};
use super::map_updater_merge::now_is_stored_field_types_of;
use super::property_details::PropertyKind;
use super::tagged::{DescriptorArray, Map, Name, Object, Tagged};
use super::tagged_field::{WriteBarrierHook, WriteBarrierMode};

/// Финальный исход композиции ConstructNewMap эталона (state_ выходы).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ConstructFinalOutcome {
    /// Переход к integrity source: при полном split — сама split карта,
    /// иначе созданная новая карта цели (шаг ConstructNewMapWithIntegrityLevelTransition вызывающего).
    AtIntegrityLevelSource {
        /// Целевая карта integrity шага.
        target_map: Tagged<Map>,
    },
    /// Завершено: результат — созданная новая карта.
    End {
        /// Созданная новая карта.
        result_map: Tagged<Map>,
    },
    /// Normalize_CantHaveMoreTransitions эталона.
    NormalizeCantHaveMoreTransitions,
}

/// Параметры композиции: готовые массивы и карты, границы, флаги,
/// предикаты map-слоя, поиск переходов, обход детей, back-pointer
/// предикаты и фабричные колбэки вызывающего слоя.
#[allow(clippy::type_complexity)]
pub struct ConstructNewParams<'a, V: Fn(Tagged<Object>) -> Option<Tagged<Map>>, S: Fn(Tagged<Map>) -> bool, J: Fn(Tagged<Map>) -> bool, M: Fn(Tagged<Object>) -> bool, E: Fn(Tagged<Object>, Tagged<Object>) -> bool, Srch: Fn(Tagged<Map>, Tagged<Name>, PropertyKind, u32) -> Option<Tagged<Map>>, Ch: Fn(Tagged<Map>) -> Vec<Tagged<Map>>, P: Fn(Tagged<Map>) -> Option<Tagged<Map>>, U: Fn(Tagged<Map>) -> bool, C: FnMut(Tagged<Map>) -> Tagged<Map>, I: FnMut(Tagged<Map>, Tagged<Map>, i32, bool), Z: FnMut(Tagged<Map>, Tagged<DescriptorArray>), Uz: FnMut(Tagged<Map>), EC: FnMut(Tagged<Map>), B: WriteBarrierHook> {
    pub new_descriptors: Tagged<DescriptorArray>,
    pub old_descriptors: Tagged<DescriptorArray>,
    pub target_descriptors: Tagged<DescriptorArray>,
    pub root_map: Tagged<Map>,
    pub old_map: Tagged<Map>,
    pub root_nof: i32,
    pub target_nof: i32,
    pub old_nof: i32,
    pub has_integrity_level_transition: bool,
    pub in_object_field_count: i32,
    pub target_in_object_start: i32,
    pub track_field_types: bool,
    pub can_have_transitionable: bool,
    pub is_transitionable_fast_elements_kind: bool,
    pub can_have_more_transitions: bool,
    pub split_has_enum_cache: bool,
    pub old_has_enum_cache: bool,
    pub new_map_enumerable_properties: i32,
    pub heap_object_map: &'a V,
    pub map_is_stable: &'a S,
    pub map_is_js_receiver_map: &'a J,
    pub is_map: &'a M,
    pub equal_immutable_values: &'a E,
    pub search_transition: &'a Srch,
    pub children_of: &'a Ch,
    pub try_back_pointer: &'a P,
    pub back_pointer_is_undefined: &'a U,
    pub copy_drop_descriptors: &'a mut C,
    pub install_descriptors: &'a mut I,
    pub initialize_descriptors: &'a mut Z,
    pub set_unused_property_fields_zero: &'a mut Uz,
    pub initialize_enum_cache: &'a mut EC,
    pub mode: WriteBarrierMode,
    pub barrier: &'a mut B,
}

/// Композиция ConstructNewMap эталона из шагов раундов 186-191
/// в порядке оригинала (см. шапку модуля).
///
/// Вход: `params`. Выход: финальный исход с картой результата.
/// Зависимости: сборка, split поиск, решение, deprecate,
/// уведомление, AddMissingTransitions, enum cache, ReplaceDescriptors.
/// Побочные эффекты: записывает новый массив; помечает deprecated,
/// unstable и дескрипторы по веткам оригинала; вызывает фабричные
/// колбэки вызывающего слоя; паника полного split без integrity
/// транзиции (CHECK оригинала в решении).
///
/// # Safety
/// Карты и массивы обязаны быть валидными объектами вызывающего; требование безопасности.
#[allow(clippy::too_many_arguments)]
#[allow(clippy::type_complexity)]
pub unsafe fn construct_new_map_of<V: Fn(Tagged<Object>) -> Option<Tagged<Map>>, S: Fn(Tagged<Map>) -> bool, J: Fn(Tagged<Map>) -> bool, M: Fn(Tagged<Object>) -> bool, E: Fn(Tagged<Object>, Tagged<Object>) -> bool, Srch: Fn(Tagged<Map>, Tagged<Name>, PropertyKind, u32) -> Option<Tagged<Map>>, Ch: Fn(Tagged<Map>) -> Vec<Tagged<Map>>, P: Fn(Tagged<Map>) -> Option<Tagged<Map>>, U: Fn(Tagged<Map>) -> bool, C: FnMut(Tagged<Map>) -> Tagged<Map>, I: FnMut(Tagged<Map>, Tagged<Map>, i32, bool), Z: FnMut(Tagged<Map>, Tagged<DescriptorArray>), Uz: FnMut(Tagged<Map>), EC: FnMut(Tagged<Map>), B: WriteBarrierHook>(
    params: ConstructNewParams<'_, V, S, J, M, E, Srch, Ch, P, U, C, I, Z, Uz, EC, B>,
) -> ConstructFinalOutcome {
    // SAFETY: контракт функции — валидные карты и массивы вызывающего.
    unsafe {
        let ConstructNewParams {
            new_descriptors,
            old_descriptors,
            target_descriptors,
            root_map,
            old_map,
            root_nof,
            target_nof,
            old_nof,
            has_integrity_level_transition,
            in_object_field_count,
            target_in_object_start,
            track_field_types,
            can_have_transitionable,
            is_transitionable_fast_elements_kind,
            can_have_more_transitions,
            split_has_enum_cache,
            old_has_enum_cache,
            new_map_enumerable_properties,
            heap_object_map,
            map_is_stable,
            map_is_js_receiver_map,
            is_map,
            equal_immutable_values,
            search_transition,
            children_of,
            try_back_pointer,
            back_pointer_is_undefined,
            copy_drop_descriptors,
            install_descriptors,
            initialize_descriptors,
            set_unused_property_fields_zero,
            initialize_enum_cache,
            mode,
            barrier,
        } = params;
        build_descriptor_array_of(BuildParams {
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
        });
        let now_is_stored = |new_d: Tagged<DescriptorArray>, next_d: Tagged<DescriptorArray>, index: i32| {
            now_is_stored_field_types_of(new_d, next_d, index, is_map)
        };
        let split_map = find_split_map_of(FindSplitParams {
            root_map,
            new_descriptors,
            root_nof,
            old_nof,
            search_transition,
            now_is_field_type: &now_is_stored,
            equal_immutable_values,
        });
        let split_nof = number_of_own_descriptors(split_map);
        if old_nof == split_nof {
            assert_eq!(
                construct_decision_of(old_nof, split_nof, has_integrity_level_transition, false, false),
                ConstructOutcome::AtIntegrityLevelSource
            );
            return ConstructFinalOutcome::AtIntegrityLevelSource { target_map: split_map };
        }
        let split_details = get_details(old_descriptors, split_nof);
        let maybe_transition = search_transition(
            split_map,
            get_key(old_descriptors, split_nof),
            split_details.kind(),
            split_details.attributes(),
        );
        if let Some(transition) = maybe_transition {
            let _ = deprecate_transition_tree_of(transition, children_of);
        }
        match construct_decision_of(old_nof, split_nof, has_integrity_level_transition, maybe_transition.is_some(), can_have_more_transitions) {
            ConstructOutcome::NormalizeCantHaveMoreTransitions => {
                return ConstructFinalOutcome::NormalizeCantHaveMoreTransitions;
            }
            ConstructOutcome::ReadyToAddMissingTransitions { .. } => {}
            ConstructOutcome::AtIntegrityLevelSource => unreachable!("полный split обработан выше"),
        }
        let _ = notify_leaf_map_layout_change_of(old_map);
        let nof_descriptors = i32::from(number_of_descriptors(new_descriptors));
        let new_map = add_missing_transitions_of(AddMissingParams {
            split_map,
            descriptors: new_descriptors,
            split_nof,
            nof_descriptors,
            copy_drop_descriptors,
            install_descriptors,
            initialize_descriptors,
            set_unused_property_fields_zero,
        });
        if needs_enum_cache_init_of(split_has_enum_cache, old_has_enum_cache, new_map_enumerable_properties) {
            initialize_enum_cache(new_map);
        }
        let _ = replace_descriptors_of(split_map, new_descriptors, try_back_pointer, back_pointer_is_undefined);
        if has_integrity_level_transition {
            ConstructFinalOutcome::AtIntegrityLevelSource { target_map: new_map }
        } else {
            ConstructFinalOutcome::End { result_map: new_map }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::super::descriptor_array::{set_details as descriptor_set_details, set_key as descriptor_set_key};
    use super::super::field_type::{field_type_any, field_type_class_of, wrap_field_type_of};
    use super::super::map_bits::{is_deprecated as map_is_deprecated, is_unstable as map_is_unstable, may_have_interesting_properties, set_number_of_own_descriptors, set_owns_descriptors};
    use super::super::map_fields::{instance_descriptors, set_instance_descriptors};
    use super::super::map_updater_compose::*;
    use super::super::name::{create_hash_field_value, HashFieldType};
    use super::super::property_details::{PropertyConstness, PropertyDetails, PropertyKind, PropertyLocation, NONE};
    use super::super::representation::Representation;
    use super::super::tagged::{DescriptorArray, Map, MaybeObject, Name, Object, Tagged};
    use super::super::tagged_field::{NoWriteBarrier, RecordingBarrier, WriteBarrierMode};
    use std::cell::{Cell, RefCell};
    use PropertyConstness::{Const, Mutable};

    /// Буферы фаз: имя (16), карта (72), дескрипторы (128).
    #[repr(align(8))] struct NameBuffer([u8; 16]);
    #[repr(align(8))] struct MapBuffer([u8; 72]);
    #[repr(align(8))] struct DescriptorBuffer([u8; 128]);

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
    /// Буферы обязаны быть валидными; требование безопасности.
    unsafe fn make_map_full(map_buf: &mut MapBuffer, desc_buf: &mut DescriptorBuffer, entries: &[Entry]) -> (Tagged<Map>, Tagged<DescriptorArray>) {
        // SAFETY: контракт помощника — валидные буферы вызывающего.
        unsafe {
            let map = Tagged::<Map>::from_heap_address(std::ptr::addr_of_mut!(map_buf.0) as usize);
            let descriptors = Tagged::<DescriptorArray>::from_heap_address(std::ptr::addr_of_mut!(desc_buf.0) as usize);
            std::ptr::write((std::ptr::addr_of_mut!(desc_buf.0) as usize + 10) as *mut u16, entries.len() as u16);
            for (i, (key, kind, location, constness, representation, slot)) in entries.iter().enumerate() {
                let details = PropertyDetails::for_fast_without_index(*kind, NONE, *location, *constness, *representation);
                descriptor_set_key(descriptors, i as i32, *key, WriteBarrierMode::SkipWriteBarrier, &mut NoWriteBarrier);
                descriptor_set_details(descriptors, i as i32, details, WriteBarrierMode::SkipWriteBarrier, &mut NoWriteBarrier);
                super::super::descriptor_array::set_value(descriptors, i as i32, slot.unchecked_cast::<MaybeObject>(), WriteBarrierMode::SkipWriteBarrier, &mut NoWriteBarrier);
            }
            set_instance_descriptors(map, descriptors);
            set_number_of_own_descriptors(map, entries.len() as i32);
            (map, descriptors)
        }
    }

    /// Общая фикстура карт: буферы стабильны в Box, слова вычислены от буферов.
    struct Fixture {
        k0_buf: NameBuffer, k1_buf: NameBuffer, k2_buf: NameBuffer, class_a_buf: MapBuffer, old_map_buf: MapBuffer, old_desc_buf: DescriptorBuffer,
        target_map_buf: MapBuffer, target_desc_buf: DescriptorBuffer, root_map_buf: MapBuffer, root_desc_buf: DescriptorBuffer,
        mid_map_buf: MapBuffer, mid_desc_buf: DescriptorBuffer, leaf_map_buf: MapBuffer, leaf_desc_buf: DescriptorBuffer,
        dep_buf: MapBuffer, dep_child_buf: MapBuffer, new_desc_buf: DescriptorBuffer,
        k0: Tagged<Name>, k1: Tagged<Name>, k2: Tagged<Name>, class_a: Tagged<Map>, wrapped_a: Tagged<MaybeObject>, constant_value: Tagged<Object>,
        old_map: Tagged<Map>, old_descriptors: Tagged<DescriptorArray>, target_descriptors: Tagged<DescriptorArray>,
        root_map: Tagged<Map>, mid_map: Tagged<Map>, leaf_map: Tagged<Map>, dep_root: Tagged<Map>, dep_child: Tagged<Map>, new_descriptors: Tagged<DescriptorArray>,
    }

    impl Fixture {
        /// Собирает фикстуру: старые/целевые/корневая/средняя/листовая карты и dep карты.
        ///
        /// # Safety
        /// Все буферы валидны внутри Box; требование безопасности.
        unsafe fn new() -> Box<Self> {
            // SAFETY: контракт помощника — валидные буферы вызывающего.
            unsafe {
                let zero_name = || Tagged::<Name>::from_raw(0);
                let zero_map = || Tagged::<Map>::from_raw(0);
                let zero_desc = || Tagged::<DescriptorArray>::from_raw(0);
                let mut fx = Box::new(Fixture {
                    k0_buf: NameBuffer([0u8; 16]), k1_buf: NameBuffer([0u8; 16]), k2_buf: NameBuffer([0u8; 16]), class_a_buf: MapBuffer([0u8; 72]),
                    old_map_buf: MapBuffer([0u8; 72]), old_desc_buf: DescriptorBuffer([0u8; 128]), target_map_buf: MapBuffer([0u8; 72]),
                    target_desc_buf: DescriptorBuffer([0u8; 128]), root_map_buf: MapBuffer([0u8; 72]), root_desc_buf: DescriptorBuffer([0u8; 128]),
                    mid_map_buf: MapBuffer([0u8; 72]), mid_desc_buf: DescriptorBuffer([0u8; 128]), leaf_map_buf: MapBuffer([0u8; 72]),
                    leaf_desc_buf: DescriptorBuffer([0u8; 128]), dep_buf: MapBuffer([0u8; 72]), dep_child_buf: MapBuffer([0u8; 72]),
                    new_desc_buf: DescriptorBuffer([0u8; 128]),
                    k0: zero_name(), k1: zero_name(), k2: zero_name(), class_a: zero_map(), wrapped_a: Tagged::<MaybeObject>::from_raw(0),
                    constant_value: Tagged::<Object>::from_raw(0x5607), old_map: zero_map(), old_descriptors: zero_desc(),
                    target_descriptors: zero_desc(), root_map: zero_map(), mid_map: zero_map(), leaf_map: zero_map(), dep_root: zero_map(),
                    dep_child: zero_map(), new_descriptors: zero_desc(),
                });
                fx.k0 = make_name(&mut fx.k0_buf, 10);
                fx.k1 = make_name(&mut fx.k1_buf, 20);
                fx.k2 = make_name(&mut fx.k2_buf, 30);
                fx.class_a = Tagged::<Map>::from_heap_address(std::ptr::addr_of_mut!(fx.class_a_buf.0) as usize);
                let is_map = |word: Tagged<Object>| word.ptr() == fx.class_a.ptr();
                fx.wrapped_a = wrap_field_type_of(field_type_class_of(fx.class_a), &is_map);
                let slot_a = Tagged::<Object>::from_raw(fx.wrapped_a.ptr());
                let (old_map, old_descriptors) = make_map_full(&mut fx.old_map_buf, &mut fx.old_desc_buf, &[
                    (fx.k0, PropertyKind::Data, PropertyLocation::Field, Mutable, Representation::tagged(), slot_a),
                    (fx.k1, PropertyKind::Data, PropertyLocation::Field, Mutable, Representation::tagged(), slot_a),
                    (fx.k2, PropertyKind::Data, PropertyLocation::Descriptor, Const, Representation::tagged(), fx.constant_value),
                ]);
                fx.old_map = old_map;
                fx.old_descriptors = old_descriptors;
                descriptor_set_details(old_descriptors, 0, PropertyDetails::for_fast(PropertyKind::Data, NONE, PropertyLocation::Field, Mutable, Representation::tagged(), 24, true), WriteBarrierMode::SkipWriteBarrier, &mut NoWriteBarrier);
                let (_t, target_descriptors) = make_map_full(&mut fx.target_map_buf, &mut fx.target_desc_buf, &[
                    (fx.k0, PropertyKind::Data, PropertyLocation::Field, Mutable, Representation::tagged(), slot_a),
                    (fx.k1, PropertyKind::Data, PropertyLocation::Field, Mutable, Representation::smi(), slot_a),
                ]);
                fx.target_descriptors = target_descriptors;
                let (root_map, _r) = make_map_full(&mut fx.root_map_buf, &mut fx.root_desc_buf, &[(fx.k0, PropertyKind::Data, PropertyLocation::Field, Mutable, Representation::tagged(), slot_a)]);
                fx.root_map = root_map;
                let (mid_map, _m) = make_map_full(&mut fx.mid_map_buf, &mut fx.mid_desc_buf, &[
                    (fx.k0, PropertyKind::Data, PropertyLocation::Field, Mutable, Representation::tagged(), slot_a),
                    (fx.k1, PropertyKind::Data, PropertyLocation::Field, Mutable, Representation::tagged(), slot_a),
                ]);
                fx.mid_map = mid_map;
                set_owns_descriptors(mid_map, true);
                let (leaf_map, _l) = make_map_full(&mut fx.leaf_map_buf, &mut fx.leaf_desc_buf, &[
                    (fx.k0, PropertyKind::Data, PropertyLocation::Field, Mutable, Representation::tagged(), slot_a),
                    (fx.k1, PropertyKind::Data, PropertyLocation::Field, Mutable, Representation::tagged(), Tagged::<Object>::from_raw(field_type_any().ptr())),
                    (fx.k2, PropertyKind::Data, PropertyLocation::Descriptor, Const, Representation::tagged(), fx.constant_value),
                ]);
                fx.leaf_map = leaf_map;
                fx.dep_root = Tagged::<Map>::from_heap_address(std::ptr::addr_of_mut!(fx.dep_buf.0) as usize);
                fx.dep_child = Tagged::<Map>::from_heap_address(std::ptr::addr_of_mut!(fx.dep_child_buf.0) as usize);
                fx.new_descriptors = Tagged::<DescriptorArray>::from_heap_address(std::ptr::addr_of_mut!(fx.new_desc_buf.0) as usize);
                std::ptr::write((std::ptr::addr_of_mut!(fx.new_desc_buf.0) as usize + 10) as *mut u16, 3u16);
                fx
            }
        }
    }

    /// Проверяет полный путь ConstructNewMap до End результата.
    #[test]
    fn compose_end_path() {
        // SAFETY: фикстура внутри валидных буферов.
        unsafe {
            let fx = Fixture::new();
            let mut pool: Vec<MapBuffer> = (0..3).map(|_| MapBuffer([0u8; 72])).collect();
            let pool_ptrs: Vec<usize> = pool.iter().map(|b| std::ptr::addr_of!(b.0) as usize).collect();
            let copies = Cell::new(0usize);
            let installs: RefCell<Vec<(usize, usize, i32, bool)>> = RefCell::new(Vec::new());
            let enum_inits = Cell::new(0i32);
            let search = |from: Tagged<Map>, name: Tagged<Name>, _kind: PropertyKind, _attrs: u32| if from.ptr() == fx.root_map.ptr() && name == fx.k1 { Some(fx.mid_map) } else { None };
            let children_of = |_map: Tagged<Map>| Vec::new();
            let try_back = |_map: Tagged<Map>| None;
            let back_undefined = |_map: Tagged<Map>| false;
            let no_heap_map = |_value: Tagged<Object>| None;
            let stable = |_map: Tagged<Map>| true;
            let js_receiver = |_map: Tagged<Map>| true;
            let is_map = |word: Tagged<Object>| word.ptr() == fx.class_a.ptr();
            let equal = |a: Tagged<Object>, b: Tagged<Object>| a.ptr() == b.ptr();
            let mut copy_drop = |_from: Tagged<Map>| { let i = copies.get(); copies.set(i + 1); Tagged::<Map>::from_heap_address(pool_ptrs[i]) };
            let mut install = |parent: Tagged<Map>, child: Tagged<Map>, index: i32, force: bool| { installs.borrow_mut().push((parent.ptr(), child.ptr(), index, force)); };
            let mut initialize = |map: Tagged<Map>, descs: Tagged<DescriptorArray>| { set_instance_descriptors(map, descs); };
            let mut set_unused_zero = |_map: Tagged<Map>| {};
            let mut init_enum = |_map: Tagged<Map>| { enum_inits.set(enum_inits.get() + 1); };
            let mut barrier = RecordingBarrier::default();
            let outcome = construct_new_map_of(ConstructNewParams {
                new_descriptors: fx.new_descriptors, old_descriptors: fx.old_descriptors, target_descriptors: fx.target_descriptors, root_map: fx.root_map,
                old_map: fx.old_map, root_nof: 1, target_nof: 2, old_nof: 3, has_integrity_level_transition: false, in_object_field_count: 2, target_in_object_start: 3,
                track_field_types: true, can_have_transitionable: false, is_transitionable_fast_elements_kind: false, can_have_more_transitions: true,
                split_has_enum_cache: false, old_has_enum_cache: true, new_map_enumerable_properties: 2, heap_object_map: &no_heap_map, map_is_stable: &stable,
                map_is_js_receiver_map: &js_receiver, is_map: &is_map, equal_immutable_values: &equal, search_transition: &search, children_of: &children_of,
                try_back_pointer: &try_back, back_pointer_is_undefined: &back_undefined, copy_drop_descriptors: &mut copy_drop, install_descriptors: &mut install,
                initialize_descriptors: &mut initialize, set_unused_property_fields_zero: &mut set_unused_zero, initialize_enum_cache: &mut init_enum,
                mode: WriteBarrierMode::UpdateWriteBarrier, barrier: &mut barrier,
            });
            let last = Tagged::<Map>::from_heap_address(pool_ptrs[0]);
            assert_eq!(outcome, ConstructFinalOutcome::End { result_map: last });
            assert_eq!(copies.get(), 1);
            assert_eq!(enum_inits.get(), 1);
            assert!(map_is_unstable(fx.old_map));
            assert!(!may_have_interesting_properties(last));
            assert_eq!(instance_descriptors(last), fx.new_descriptors);
            let log = installs.borrow();
            assert_eq!(log.len(), 1);
            assert_eq!(log[0], (fx.mid_map.ptr(), last.ptr(), 2, false));
            let _ = pool.as_mut_ptr();
        }
    }

    /// Проверяет Normalize ветку без создания карт и без уведомления.
    #[test]
    fn compose_normalize_cant_have_more() {
        // SAFETY: фикстура внутри валидных буферов.
        unsafe {
            let fx = Fixture::new();
            let copies = Cell::new(0usize);
            let enum_inits = Cell::new(0i32);
            let search = |_from: Tagged<Map>, _name: Tagged<Name>, _kind: PropertyKind, _attrs: u32| -> Option<Tagged<Map>> { None };
            let children_of = |_map: Tagged<Map>| Vec::new();
            let try_back = |_map: Tagged<Map>| None;
            let back_undefined = |_map: Tagged<Map>| false;
            let no_heap_map = |_value: Tagged<Object>| None;
            let stable = |_map: Tagged<Map>| true;
            let js_receiver = |_map: Tagged<Map>| true;
            let is_map = |word: Tagged<Object>| word.ptr() == fx.class_a.ptr();
            let equal = |a: Tagged<Object>, b: Tagged<Object>| a.ptr() == b.ptr();
            let mut copy_drop = |from: Tagged<Map>| { copies.set(copies.get() + 1); from };
            let mut install = |_p: Tagged<Map>, _c: Tagged<Map>, _i: i32, _f: bool| {};
            let mut initialize = |_m: Tagged<Map>, _d: Tagged<DescriptorArray>| {};
            let mut set_unused_zero = |_map: Tagged<Map>| {};
            let mut init_enum = |_map: Tagged<Map>| { enum_inits.set(enum_inits.get() + 1); };
            let mut barrier = RecordingBarrier::default();
            let outcome = construct_new_map_of(ConstructNewParams {
                new_descriptors: fx.new_descriptors, old_descriptors: fx.old_descriptors, target_descriptors: fx.target_descriptors, root_map: fx.root_map,
                old_map: fx.old_map, root_nof: 1, target_nof: 2, old_nof: 3, has_integrity_level_transition: false, in_object_field_count: 2, target_in_object_start: 3,
                track_field_types: true, can_have_transitionable: false, is_transitionable_fast_elements_kind: false, can_have_more_transitions: false,
                split_has_enum_cache: true, old_has_enum_cache: true, new_map_enumerable_properties: 2, heap_object_map: &no_heap_map, map_is_stable: &stable,
                map_is_js_receiver_map: &js_receiver, is_map: &is_map, equal_immutable_values: &equal, search_transition: &search, children_of: &children_of,
                try_back_pointer: &try_back, back_pointer_is_undefined: &back_undefined, copy_drop_descriptors: &mut copy_drop, install_descriptors: &mut install,
                initialize_descriptors: &mut initialize, set_unused_property_fields_zero: &mut set_unused_zero, initialize_enum_cache: &mut init_enum,
                mode: WriteBarrierMode::UpdateWriteBarrier, barrier: &mut barrier,
            });
            assert_eq!(outcome, ConstructFinalOutcome::NormalizeCantHaveMoreTransitions);
            assert_eq!(copies.get(), 0);
            assert_eq!(enum_inits.get(), 0);
            assert!(!map_is_unstable(fx.old_map));
        }
    }

    /// Проверяет deprecate существующего перехода на split индексе перед созданием.
    #[test]
    fn compose_deprecates_existing_transition() {
        // SAFETY: фикстура внутри валидных буферов.
        unsafe {
            let fx = Fixture::new();
            let mut pool: Vec<MapBuffer> = (0..3).map(|_| MapBuffer([0u8; 72])).collect();
            let pool_ptrs: Vec<usize> = pool.iter().map(|b| std::ptr::addr_of!(b.0) as usize).collect();
            let copies = Cell::new(0usize);
            let search_calls = Cell::new(0i32);
            // Первый вызов — split walk (нет перехода), второй — поиск на split индексе (есть).
            let search = |_from: Tagged<Map>, _name: Tagged<Name>, _kind: PropertyKind, _attrs: u32| -> Option<Tagged<Map>> {
                let call = search_calls.get();
                search_calls.set(call + 1);
                if call == 0 { None } else { Some(fx.dep_root) }
            };
            let children_of = |map: Tagged<Map>| if map.ptr() == fx.dep_root.ptr() { vec![fx.dep_child] } else { Vec::new() };
            let try_back = |_map: Tagged<Map>| None;
            let back_undefined = |_map: Tagged<Map>| false;
            let no_heap_map = |_value: Tagged<Object>| None;
            let stable = |_map: Tagged<Map>| true;
            let js_receiver = |_map: Tagged<Map>| true;
            let is_map = |word: Tagged<Object>| word.ptr() == fx.class_a.ptr();
            let equal = |a: Tagged<Object>, b: Tagged<Object>| a.ptr() == b.ptr();
            let mut copy_drop = |_from: Tagged<Map>| { let i = copies.get(); copies.set(i + 1); Tagged::<Map>::from_heap_address(pool_ptrs[i]) };
            let mut install = |_p: Tagged<Map>, _c: Tagged<Map>, _i: i32, _f: bool| {};
            let mut initialize = |map: Tagged<Map>, descs: Tagged<DescriptorArray>| { set_instance_descriptors(map, descs); };
            let mut set_unused_zero = |_map: Tagged<Map>| {};
            let mut init_enum = |_map: Tagged<Map>| {};
            let mut barrier = RecordingBarrier::default();
            let outcome = construct_new_map_of(ConstructNewParams {
                new_descriptors: fx.new_descriptors, old_descriptors: fx.old_descriptors, target_descriptors: fx.target_descriptors, root_map: fx.root_map,
                old_map: fx.old_map, root_nof: 1, target_nof: 2, old_nof: 3, has_integrity_level_transition: false, in_object_field_count: 2, target_in_object_start: 3,
                track_field_types: true, can_have_transitionable: false, is_transitionable_fast_elements_kind: false, can_have_more_transitions: false,
                split_has_enum_cache: false, old_has_enum_cache: false, new_map_enumerable_properties: 0, heap_object_map: &no_heap_map, map_is_stable: &stable,
                map_is_js_receiver_map: &js_receiver, is_map: &is_map, equal_immutable_values: &equal, search_transition: &search, children_of: &children_of,
                try_back_pointer: &try_back, back_pointer_is_undefined: &back_undefined, copy_drop_descriptors: &mut copy_drop, install_descriptors: &mut install,
                initialize_descriptors: &mut initialize, set_unused_property_fields_zero: &mut set_unused_zero, initialize_enum_cache: &mut init_enum,
                mode: WriteBarrierMode::UpdateWriteBarrier, barrier: &mut barrier,
            });
            let last = Tagged::<Map>::from_heap_address(pool_ptrs[0]);
            assert_eq!(outcome, ConstructFinalOutcome::End { result_map: last });
            assert!(map_is_deprecated(fx.dep_root));
            assert!(map_is_deprecated(fx.dep_child));
            assert_eq!(copies.get(), 2);
            let _ = pool.as_mut_ptr();
        }
    }

    /// Проверяет полный split с integrity транзицией без создания карт.
    #[test]
    fn compose_full_split_integrity() {
        // SAFETY: фикстура внутри валидных буферов.
        unsafe {
            let fx = Fixture::new();
            let copies = Cell::new(0usize);
            let search = |from: Tagged<Map>, name: Tagged<Name>, _kind: PropertyKind, _attrs: u32| -> Option<Tagged<Map>> {
                if from.ptr() == fx.root_map.ptr() && name == fx.k1 { Some(fx.mid_map) } else if from.ptr() == fx.mid_map.ptr() && name == fx.k2 { Some(fx.leaf_map) } else { None }
            };
            let children_of = |_map: Tagged<Map>| Vec::new();
            let try_back = |_map: Tagged<Map>| None;
            let back_undefined = |_map: Tagged<Map>| false;
            let no_heap_map = |_value: Tagged<Object>| None;
            let stable = |_map: Tagged<Map>| true;
            let js_receiver = |_map: Tagged<Map>| true;
            let is_map = |word: Tagged<Object>| word.ptr() == fx.class_a.ptr();
            let equal = |a: Tagged<Object>, b: Tagged<Object>| a.ptr() == b.ptr();
            let mut copy_drop = |from: Tagged<Map>| { copies.set(copies.get() + 1); from };
            let mut install = |_p: Tagged<Map>, _c: Tagged<Map>, _i: i32, _f: bool| {};
            let mut initialize = |_m: Tagged<Map>, _d: Tagged<DescriptorArray>| {};
            let mut set_unused_zero = |_map: Tagged<Map>| {};
            let mut init_enum = |_map: Tagged<Map>| {};
            let mut barrier = RecordingBarrier::default();
            let outcome = construct_new_map_of(ConstructNewParams {
                new_descriptors: fx.new_descriptors, old_descriptors: fx.old_descriptors, target_descriptors: fx.target_descriptors, root_map: fx.root_map,
                old_map: fx.old_map, root_nof: 1, target_nof: 2, old_nof: 3, has_integrity_level_transition: true, in_object_field_count: 2, target_in_object_start: 3,
                track_field_types: true, can_have_transitionable: false, is_transitionable_fast_elements_kind: false, can_have_more_transitions: false,
                split_has_enum_cache: false, old_has_enum_cache: false, new_map_enumerable_properties: 0, heap_object_map: &no_heap_map, map_is_stable: &stable,
                map_is_js_receiver_map: &js_receiver, is_map: &is_map, equal_immutable_values: &equal, search_transition: &search, children_of: &children_of,
                try_back_pointer: &try_back, back_pointer_is_undefined: &back_undefined, copy_drop_descriptors: &mut copy_drop, install_descriptors: &mut install,
                initialize_descriptors: &mut initialize, set_unused_property_fields_zero: &mut set_unused_zero, initialize_enum_cache: &mut init_enum,
                mode: WriteBarrierMode::UpdateWriteBarrier, barrier: &mut barrier,
            });
            assert_eq!(outcome, ConstructFinalOutcome::AtIntegrityLevelSource { target_map: fx.leaf_map });
            assert_eq!(copies.get(), 0);
        }
    }
}
