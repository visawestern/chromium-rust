//! Оставшиеся шаги `MapUpdater::UpdateImpl` эталона R0: integrity
//! обнаружение, проверки FindRootMap, integrity конструктор, Normalize
//! причины и композиция UpdateImpl с колбэками вызывающего слоя.
use super::elements_kind::{is_any_nonextensible_elements_kind_unchecked, is_typed_array_or_rab_gsab_elements_kind, ElementsKind};
use super::map_bits::{elements_kind, is_dictionary_map, is_extensible, number_of_own_descriptors};
use super::map_fields::instance_descriptors;
use super::map_updater::MapUpdaterState;
use super::map_updater_compose::ConstructFinalOutcome;
use super::map_updater_steps::{check_root_modification_of, elements_kind_transition_valid_of, RootModificationOutcome, K_NOT_FOUND_DESCRIPTOR};
use super::property_details::{PropertyDetails, PropertyKind, NONE};
use super::representation::Representation;
use super::tagged::{DescriptorArray, Map, Tagged};
/// Информация integrity транзиции (IntegrityLevelTransitionInfo эталона).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct IntegrityTransitionInfo {
    pub has_integrity_level_transition: bool,
    pub integrity_level: u32,
    pub integrity_level_symbol_word: usize,
    pub integrity_level_source_map: Tagged<Map>,
}
/// DetectIntegrityLevelTransitions эталона по back-pointer цепочке.
///
///
/// # Safety
/// Карты обязаны быть валидными Map вызывающего; требование безопасности.
pub unsafe fn detect_integrity_level_transitions_of<B: Fn(Tagged<Map>) -> Option<Tagged<Map>>, H: Fn(Tagged<Map>, Tagged<Map>) -> Option<(usize, u32)>>(
    map: Tagged<Map>, back_pointer_of: &B, has_integrity_transition_to: &H,
) -> IntegrityTransitionInfo {
    // SAFETY: контракт функции — валидные карты вызывающего.
    unsafe {
        let mut info = IntegrityTransitionInfo {
            has_integrity_level_transition: false,
            integrity_level: NONE,
            integrity_level_symbol_word: 0,
            integrity_level_source_map: map,
        };
        assert!(!is_extensible(map), "DetectIntegrity: карта обязана быть не extensible");
        let previous = back_pointer_of(map).expect("DetectIntegrity: back pointer обязан быть картой");
        let Some((symbol_word, level)) = has_integrity_transition_to(previous, map) else {
            return info;
        };
        info.integrity_level_symbol_word = symbol_word;
        info.integrity_level = level;
        let mut source_map = previous;
        while !is_extensible(source_map) {
            let previous = back_pointer_of(source_map).expect("DetectIntegrity: back pointer обязан быть картой");
            if has_integrity_transition_to(previous, source_map).is_none() {
                return info;
            }
            source_map = previous;
        }
        assert_eq!(number_of_own_descriptors(map), number_of_own_descriptors(source_map), "DetectIntegrity: integrity транзиции не меняют число дескрипторов", );
        info.has_integrity_level_transition = true;
        info.integrity_level_source_map = source_map;
        info
    }
}
/// Сохранённое состояние TrySaveIntegrityLevelTransitions эталона.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct SavedIntegrityState {
    pub has_integrity_level_transition: bool,
    pub level: u32,
    pub symbol_word: usize,
    pub source_map: Tagged<Map>,
    pub source_descriptors: Tagged<DescriptorArray>,
}
/// TrySaveIntegrityLevelTransitions эталона как запись состояния.
///
/// # Safety
/// Карты обязаны быть валидными Map вызывающего; требование безопасности.
pub unsafe fn try_save_integrity_level_transitions_of<B: Fn(Tagged<Map>) -> Option<Tagged<Map>>, H: Fn(Tagged<Map>, Tagged<Map>) -> Option<(usize, u32)>>(
    old_map: Tagged<Map>, back_pointer_of: &B, has_integrity_transition_to: &H,
) -> Option<SavedIntegrityState> {
    // SAFETY: контракт функции — валидные карты вызывающего.
    unsafe {
        let info = detect_integrity_level_transitions_of(old_map, back_pointer_of, has_integrity_transition_to);
        if !info.has_integrity_level_transition {
            return None;
        }
        Some(SavedIntegrityState {
            has_integrity_level_transition: true,
            level: info.integrity_level,
            symbol_word: info.integrity_level_symbol_word,
            source_map: info.integrity_level_source_map,
            source_descriptors: instance_descriptors(info.integrity_level_source_map),
        })
    }
}
/// Причины Normalize эталона, достижимые чистыми шагами выбора.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum NormalizeReason {
    NotEquivalent,
    PrivateSymbolsOnNonExtensible,
    InvalidElementsTransition,
    RootModification1,
    RootModification2,
    RootModification4,
    Incompatible,
    CantHaveMoreTransitions,
}
/// Параметры чистых проверок FindRootMap эталона.
#[derive(Clone, Copy)]
pub struct FindRootParams<'a, B: Fn(Tagged<Map>) -> Option<Tagged<Map>>, H: Fn(Tagged<Map>, Tagged<Map>) -> Option<(usize, u32)>> {
    pub old_map: Tagged<Map>, pub root_map: Tagged<Map>, pub equivalent_to_root: bool, pub new_elements_kind: ElementsKind,
    pub modified_descriptor: i32, pub modified_details: Option<PropertyDetails>, pub new_kind: PropertyKind, pub new_attributes: u32,
    pub new_representation: Representation, pub root_nof: i32, pub back_pointer_of: &'a B, pub has_integrity_transition_to: &'a H,
}
/// Исход чистых проверок FindRootMap эталона.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum RootOutcome {
    AtRootMap {
            to_kind: ElementsKind,
            integrity: Option<IntegrityTransitionInfo>,
    },
    Normalize(NormalizeReason),
}
/// Чистые проверки FindRootMap эталона без фабричных шагов карт.
///
///
/// # Safety
/// Карты обязаны быть валидными Map вызывающего; требование безопасности.
pub unsafe fn find_root_map_checks_of<B: Fn(Tagged<Map>) -> Option<Tagged<Map>>, H: Fn(Tagged<Map>, Tagged<Map>) -> Option<(usize, u32)>>(
    params: &FindRootParams<'_, B, H>,
) -> RootOutcome {
    // SAFETY: контракт функции — валидные карты вызывающего.
    unsafe {
        if !params.equivalent_to_root {
            return RootOutcome::Normalize(NormalizeReason::NotEquivalent);
        }
        let from_kind = elements_kind(params.root_map);
        let (to_kind, integrity) = if is_extensible(params.old_map) != is_extensible(params.root_map) {
            assert!(!is_extensible(params.old_map), "FindRootMap: старая карта обязана быть не extensible");
            assert!(is_extensible(params.root_map), "FindRootMap: корень обязан быть extensible");
            let info = detect_integrity_level_transitions_of(params.old_map, params.back_pointer_of, params.has_integrity_transition_to);
            if !info.has_integrity_level_transition {
                return RootOutcome::Normalize(NormalizeReason::PrivateSymbolsOnNonExtensible);
            }
            assert!(
                params.new_elements_kind == ElementsKind::DictionaryElements
                    || params.new_elements_kind == ElementsKind::SlowStringWrapperElements
                    || is_typed_array_or_rab_gsab_elements_kind(params.new_elements_kind)
                    || is_any_nonextensible_elements_kind_unchecked(params.new_elements_kind),
                "FindRootMap: запрошенный вид integrity ветки вне допустимого множества"
            );
            let to_kind = elements_kind(info.integrity_level_source_map);
            (to_kind, Some(info))
        } else {
            (params.new_elements_kind, None)
        };
        if from_kind != to_kind && !elements_kind_transition_valid_of(from_kind, to_kind) {
            return RootOutcome::Normalize(NormalizeReason::InvalidElementsTransition);
        }
        if params.modified_descriptor != K_NOT_FOUND_DESCRIPTOR && params.modified_descriptor < params.root_nof {
            let old_details = params.modified_details.expect("FindRootMap: модификатор корня обязан иметь детали");
            match check_root_modification_of(old_details, params.new_kind, params.new_attributes, params.new_representation, params.modified_descriptor, params.root_nof) {
                RootModificationOutcome::Ok => {}
                RootModificationOutcome::NormalizeRootModification1 => return RootOutcome::Normalize(NormalizeReason::RootModification1),
                RootModificationOutcome::NormalizeRootModification2 => return RootOutcome::Normalize(NormalizeReason::RootModification2),
                RootModificationOutcome::NormalizeRootModification4 => return RootOutcome::Normalize(NormalizeReason::RootModification4),
            }
        }
        RootOutcome::AtRootMap { to_kind, integrity }
    }
}
/// Исход ConstructNewMapWithIntegrityLevelTransition эталона.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum IntegrityConstructOutcome {
    NormalizedCantHaveMoreTransitions,
    Completed {
            result_map: Tagged<Map>,
    },
}
/// ConstructNewMapWithIntegrityLevelTransition эталона.
///
///
/// # Safety
/// Карты обязаны быть валидными Map вызывающего; требование безопасности.
pub unsafe fn construct_new_map_with_integrity_level_transition_of<C: FnMut() -> Tagged<Map>>(
    _target_map: Tagged<Map>, can_have_more_transitions: bool, old_map: Tagged<Map>, copy_for_prevent_extensions: &mut C,
) -> IntegrityConstructOutcome {
    // SAFETY: контракт функции — валидные карты вызывающего.
    unsafe {
        if !can_have_more_transitions {
            return IntegrityConstructOutcome::NormalizedCantHaveMoreTransitions;
        }
        let result_map = copy_for_prevent_extensions();
        assert!(
            elements_kind(old_map) != ElementsKind::DictionaryElements || is_dictionary_map(result_map),
            "ConstructWithIntegrity: dictionary старая карта требует dictionary результата"
        );
        IntegrityConstructOutcome::Completed { result_map }
    }
}
/// Исход шага FindTargetMap для композиции (раунд 186 адаптер вызывающего).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum TargetStepOutcome {
    Completed {
            target_map: Tagged<Map>,
    },
    NormalizeIncompatible,
}
/// Финальный исход композиции UpdateImpl эталона.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum UpdateOutcome {
    Completed {
            result_map: Tagged<Map>,
            migration_target_set: bool,
    },
    Normalized {
            reason: NormalizeReason,
            result_map: Tagged<Map>,
    },
}
/// Параметры композиции UpdateImpl: состояние запроса раунда 185,
/// параметры проверок корня и фабричные колбэки вызывающего слоя.
pub struct UpdateParams<'a, B: Fn(Tagged<Map>) -> Option<Tagged<Map>>, H: Fn(Tagged<Map>, Tagged<Map>) -> Option<(usize, u32)>, R: FnMut(Tagged<Map>, ElementsKind) -> Tagged<Map>, FE: Fn(Tagged<Map>) -> bool, FT: FnMut(Tagged<Map>) -> TargetStepOutcome, CS: FnMut(Tagged<Map>) -> ConstructFinalOutcome, CM: Fn(Tagged<Map>) -> bool, CP: FnMut() -> Tagged<Map>, NM: FnMut(NormalizeReason) -> Tagged<Map>, SM: FnMut(Tagged<Map>, Tagged<Map>)> {
    pub state: &'a MapUpdaterState, pub root: FindRootParams<'a, B, H>, pub resolve_final_root_map: &'a mut R,
    pub final_root_equivalent: &'a FE, pub find_target_step: &'a mut FT, pub construct_step: &'a mut CS,
    pub can_have_more_transitions: &'a CM, pub copy_for_prevent_extensions: &'a mut CP, pub normalize_map: &'a mut NM,
    pub fast_map_update_enabled: bool, pub set_migration_target: &'a mut SM,
}
/// Композиция UpdateImpl эталона порядком оригинала.
///
///
/// # Safety
/// Карты обязаны быть валидными Map вызывающего; требование безопасности.
#[allow(clippy::type_complexity)]
pub unsafe fn update_impl_of<B: Fn(Tagged<Map>) -> Option<Tagged<Map>>, H: Fn(Tagged<Map>, Tagged<Map>) -> Option<(usize, u32)>, R: FnMut(Tagged<Map>, ElementsKind) -> Tagged<Map>, FE: Fn(Tagged<Map>) -> bool, FT: FnMut(Tagged<Map>) -> TargetStepOutcome, CS: FnMut(Tagged<Map>) -> ConstructFinalOutcome, CM: Fn(Tagged<Map>) -> bool, CP: FnMut() -> Tagged<Map>, NM: FnMut(NormalizeReason) -> Tagged<Map>, SM: FnMut(Tagged<Map>, Tagged<Map>)>(
    params: UpdateParams<'_, B, H, R, FE, FT, CS, CM, CP, NM, SM>,
) -> UpdateOutcome {
    // SAFETY: контракт функции — валидные карты вызывающего.
    unsafe {
        let UpdateParams {
            state,
            root,
            resolve_final_root_map,
            final_root_equivalent,
            find_target_step,
            construct_step,
            can_have_more_transitions,
            copy_for_prevent_extensions,
            normalize_map,
            fast_map_update_enabled,
            set_migration_target,
        } = params;
        assert!(
            super::map_updater::update_precondition_holds_of(state),
            "UpdateImpl: без изменений старая карта обязана быть deprecated"
        );
        let old_map = state.old_map();
        let to_kind = match find_root_map_checks_of(&root) {
            RootOutcome::Normalize(reason) => {
                return UpdateOutcome::Normalized { reason, result_map: normalize_map(reason) };
            }
            RootOutcome::AtRootMap { to_kind, .. } => to_kind,
        };
        let final_root = resolve_final_root_map(root.root_map, to_kind);
        assert!(final_root_equivalent(final_root), "UpdateImpl: финальный корень не эквивалентен запросу");
        let target_map = match find_target_step(final_root) {
            TargetStepOutcome::Completed { target_map } => target_map,
            TargetStepOutcome::NormalizeIncompatible => {
                let reason = NormalizeReason::Incompatible;
                return UpdateOutcome::Normalized { reason, result_map: normalize_map(reason) };
            }
        };
        let result_map = match construct_step(target_map) {
            ConstructFinalOutcome::End { result_map } => result_map,
            ConstructFinalOutcome::NormalizeCantHaveMoreTransitions => {
                let reason = NormalizeReason::CantHaveMoreTransitions;
                return UpdateOutcome::Normalized { reason, result_map: normalize_map(reason) };
            }
            ConstructFinalOutcome::AtIntegrityLevelSource { target_map } => {
                match construct_new_map_with_integrity_level_transition_of(
                    target_map,
                    can_have_more_transitions(target_map),
                    old_map,
                    copy_for_prevent_extensions,
                ) {
                    IntegrityConstructOutcome::Completed { result_map } => result_map,
                    IntegrityConstructOutcome::NormalizedCantHaveMoreTransitions => {
                        let reason = NormalizeReason::CantHaveMoreTransitions;
                        return UpdateOutcome::Normalized { reason, result_map: normalize_map(reason) };
                    }
                }
            }
        };
        let migration_target_set = if fast_map_update_enabled && super::map_bits::is_deprecated(old_map) {
            set_migration_target(old_map, result_map);
            true
        } else {
            false
        };
        UpdateOutcome::Completed { result_map, migration_target_set }
    }
}
#[cfg(test)]
mod tests {
    use super::super::elements_kind::ElementsKind;
    use super::super::map_bits::{set_elements_kind, set_is_extensible, set_number_of_own_descriptors};
    use super::super::map_fields::set_instance_descriptors;
    use super::super::map_updater::MapUpdaterState;
    use super::super::map_updater_compose::ConstructFinalOutcome;
    use super::super::map_updater_update::*;
    use super::super::property_details::{PropertyConstness, PropertyDetails, PropertyKind, PropertyLocation, NONE};
    use super::super::representation::Representation;
    use super::super::tagged::{DescriptorArray, Map, Tagged};
    use std::cell::Cell;

    /// Буферы фаз.
    #[repr(align(8))]
    struct MapBuffer([u8; 72]);
    #[repr(align(8))]
    struct DescriptorBuffer([u8; 72]);

    /// Создаёт карту с дескрипторами и флагами.
    ///
    /// # Safety
    /// Буферы обязаны быть валидными; требование безопасности.
    unsafe fn make_map(map_buf: &mut MapBuffer, descriptors: Tagged<DescriptorArray>, nof: i32, extensible: bool, kind: ElementsKind) -> Tagged<Map> {
        // SAFETY: контракт помощника — валидные буферы вызывающего.
        unsafe {
            let map = Tagged::<Map>::from_heap_address(std::ptr::addr_of_mut!(map_buf.0) as usize);
            set_instance_descriptors(map, descriptors);
            set_number_of_own_descriptors(map, nof);
            set_is_extensible(map, extensible);
            set_elements_kind(map, kind);
            map
        }
    }

    /// Дескрипторы-пустышка буфера.
    fn desc_of(buf: &mut DescriptorBuffer) -> Tagged<DescriptorArray> {
        Tagged::<DescriptorArray>::from_heap_address(std::ptr::addr_of_mut!(buf.0) as usize)
    }

    /// Проверяет обнаружение integrity транзиций по цепочке назад.
    #[test]
    fn detect_integrity_chain() {
        let mut map_buf = MapBuffer([0u8; 72]);
        let mut prev1_buf = MapBuffer([0u8; 72]);
        let mut prev2_buf = MapBuffer([0u8; 72]);
        let mut d1 = DescriptorBuffer([0u8; 72]);
        let mut d2 = DescriptorBuffer([0u8; 72]);
        let mut d3 = DescriptorBuffer([0u8; 72]);
        // SAFETY: все карты внутри валидных буферов теста.
        unsafe {
            let map = make_map(&mut map_buf, desc_of(&mut d1), 2, false, ElementsKind::DictionaryElements);
            let prev1 = make_map(&mut prev1_buf, desc_of(&mut d2), 2, false, ElementsKind::DictionaryElements);
            let prev2 = make_map(&mut prev2_buf, desc_of(&mut d3), 2, true, ElementsKind::PackedSmiElements);
            let back = |m: Tagged<Map>| if m.ptr() == map.ptr() { Some(prev1) } else if m.ptr() == prev1.ptr() { Some(prev2) } else { None };
            let has_to = |parent: Tagged<Map>, child: Tagged<Map>| {
                if parent.ptr() == prev1.ptr() && child.ptr() == map.ptr() { Some((0x6001usize, 3u32)) }
                else if parent.ptr() == prev2.ptr() && child.ptr() == prev1.ptr() { Some((0x6003usize, 3u32)) } else { None }
            };
            let info = detect_integrity_level_transitions_of(map, &back, &has_to);
            assert!(info.has_integrity_level_transition);
            assert_eq!(info.integrity_level, 3);
            assert_eq!(info.integrity_level_symbol_word, 0x6001);
            assert_eq!(info.integrity_level_source_map, prev2);
            // Первый переход не integrity — bail без флага.
            let has_none = |_p: Tagged<Map>, _c: Tagged<Map>| None;
            let info = detect_integrity_level_transitions_of(map, &back, &has_none);
            assert!(!info.has_integrity_level_transition);
            assert_eq!(info.integrity_level_source_map, map);
            // Обрыв в середине цепочки — bail, но outs первого вызова сохранены.
            let has_walk_none = |parent: Tagged<Map>, child: Tagged<Map>| if parent.ptr() == prev1.ptr() && child.ptr() == map.ptr() { Some((0x6001usize, 5u32)) } else { None };
            let info = detect_integrity_level_transitions_of(map, &back, &has_walk_none);
            assert!(!info.has_integrity_level_transition);
            assert_eq!(info.integrity_level, 5);
            assert_eq!(info.integrity_level_symbol_word, 0x6001);
            // try_save успех и bail.
            let saved = try_save_integrity_level_transitions_of(map, &back, &has_to);
            assert!(saved.is_some());
            let saved = saved.unwrap();
            assert!(saved.has_integrity_level_transition);
            assert_eq!(saved.source_map, prev2);
            assert_eq!(saved.source_descriptors, desc_of(&mut d3));
            assert!(try_save_integrity_level_transitions_of(map, &back, &has_none).is_none());
        }
    }

    /// Проверяет проверки FindRootMap: эквивалентность, вид элементов, модификацию корня.
    #[test]
    fn find_root_checks_branches() {
        let mut old_buf = MapBuffer([0u8; 72]);
        let mut root_buf = MapBuffer([0u8; 72]);
        let mut d1 = DescriptorBuffer([0u8; 72]);
        let mut d2 = DescriptorBuffer([0u8; 72]);
        // SAFETY: карты внутри валидных буферов теста.
        unsafe {
            let old_map = make_map(&mut old_buf, desc_of(&mut d1), 1, true, ElementsKind::PackedElements);
            let root_map = make_map(&mut root_buf, desc_of(&mut d2), 1, true, ElementsKind::PackedElements);
            let back_none = |_m: Tagged<Map>| None;
            let has_none = |_p: Tagged<Map>, _c: Tagged<Map>| None;
            let base = FindRootParams {
                old_map, root_map, equivalent_to_root: true, new_elements_kind: ElementsKind::PackedElements, modified_descriptor: -1,
                modified_details: None, new_kind: PropertyKind::Data, new_attributes: NONE, new_representation: Representation::tagged(),
                root_nof: 1, back_pointer_of: &back_none, has_integrity_transition_to: &has_none,
            };
            // Неэквивалентность корню.
            let params = FindRootParams { equivalent_to_root: false, ..base };
            assert_eq!(find_root_map_checks_of(&params), RootOutcome::Normalize(NormalizeReason::NotEquivalent));
            // Невалидный переход вида Packed -> HoleyDouble.
            let params = FindRootParams { new_elements_kind: ElementsKind::HoleyDoubleElements, ..base };
            assert_eq!(find_root_map_checks_of(&params), RootOutcome::Normalize(NormalizeReason::InvalidElementsTransition));
            // Модификация корня с другим видом свойства.
            let old_details = PropertyDetails::for_fast_without_index(PropertyKind::Data, NONE, PropertyLocation::Field, PropertyConstness::Mutable, Representation::tagged());
            let params = FindRootParams {
                modified_descriptor: 0,
                modified_details: Some(old_details),
                new_kind: PropertyKind::Accessor,
                ..base
            };
            assert_eq!(find_root_map_checks_of(&params), RootOutcome::Normalize(NormalizeReason::RootModification1));
            // Успешный проход без изменений.
            let outcome = find_root_map_checks_of(&base);
            assert_eq!(outcome, RootOutcome::AtRootMap { to_kind: ElementsKind::PackedElements, integrity: None });
        }
    }

    /// Проверяет integrity ветку FindRootMap с обнаружением источника.
    #[test]
    fn find_root_integrity_branch() {
        let mut old_buf = MapBuffer([0u8; 72]);
        let mut root_buf = MapBuffer([0u8; 72]);
        let mut prev1_buf = MapBuffer([0u8; 72]);
        let mut prev2_buf = MapBuffer([0u8; 72]);
        let mut d1 = DescriptorBuffer([0u8; 72]);
        let mut d2 = DescriptorBuffer([0u8; 72]);
        let mut d3 = DescriptorBuffer([0u8; 72]);
        let mut d4 = DescriptorBuffer([0u8; 72]);
        // SAFETY: карты внутри валидных буферов теста.
        unsafe {
            let old_map = make_map(&mut old_buf, desc_of(&mut d1), 1, false, ElementsKind::DictionaryElements);
            let root_map = make_map(&mut root_buf, desc_of(&mut d2), 1, true, ElementsKind::PackedSmiElements);
            let prev1 = make_map(&mut prev1_buf, desc_of(&mut d3), 1, false, ElementsKind::DictionaryElements);
            let prev2 = make_map(&mut prev2_buf, desc_of(&mut d4), 1, true, ElementsKind::PackedSmiElements);
            let back = |m: Tagged<Map>| if m.ptr() == old_map.ptr() { Some(prev1) } else if m.ptr() == prev1.ptr() { Some(prev2) } else { None };
            let has_to = |parent: Tagged<Map>, child: Tagged<Map>| {
                if (parent.ptr() == prev1.ptr() && child.ptr() == old_map.ptr()) || (parent.ptr() == prev2.ptr() && child.ptr() == prev1.ptr()) { Some((0x6001usize, 3u32)) } else { None }
            };
            let params = FindRootParams {
                old_map, root_map, equivalent_to_root: true, new_elements_kind: ElementsKind::DictionaryElements, modified_descriptor: -1,
                modified_details: None, new_kind: PropertyKind::Data, new_attributes: NONE, new_representation: Representation::tagged(),
                root_nof: 1, back_pointer_of: &back, has_integrity_transition_to: &has_to,
            };
            match find_root_map_checks_of(&params) {
                RootOutcome::AtRootMap { to_kind, integrity: Some(info) } => {
                    assert_eq!(to_kind, ElementsKind::PackedSmiElements);
                    assert!(info.has_integrity_level_transition);
                    assert_eq!(info.integrity_level_source_map, prev2);
                }
                other => panic!("ожидался AtRootMap с integrity, получено {other:?}"),
            }
            // Обнаружение не нашло integrity — Normalize ветка.
            let has_none = |_p: Tagged<Map>, _c: Tagged<Map>| None;
            let params = FindRootParams {
                old_map, root_map, equivalent_to_root: true, new_elements_kind: ElementsKind::DictionaryElements,
                modified_descriptor: -1, modified_details: None, new_kind: PropertyKind::Data, new_attributes: NONE,
                new_representation: Representation::tagged(), root_nof: 1, back_pointer_of: &back, has_integrity_transition_to: &has_none,
            };
            assert_eq!(find_root_map_checks_of(&params), RootOutcome::Normalize(NormalizeReason::PrivateSymbolsOnNonExtensible));
        }
    }

    /// Проверяет шаг ConstructNewMapWithIntegrityLevelTransition.
    #[test]
    fn construct_with_integrity_step() {
        let mut old_buf = MapBuffer([0u8; 72]);
        let mut result_buf = MapBuffer([0u8; 72]);
        let mut d1 = DescriptorBuffer([0u8; 72]);
        let result = Tagged::<Map>::from_heap_address(std::ptr::addr_of_mut!(result_buf.0) as usize);
        let calls = Cell::new(0i32);
        let mut copy = || {
            calls.set(calls.get() + 1);
            result
        };
        // SAFETY: карты внутри валидных буферов теста.
        unsafe {
            let old_map = make_map(&mut old_buf, desc_of(&mut d1), 1, true, ElementsKind::PackedElements);
            let target = old_map;
            assert_eq!(construct_new_map_with_integrity_level_transition_of(target, false, old_map, &mut copy), IntegrityConstructOutcome::NormalizedCantHaveMoreTransitions);
            assert_eq!(calls.get(), 0);
            assert_eq!(construct_new_map_with_integrity_level_transition_of(target, true, old_map, &mut copy), IntegrityConstructOutcome::Completed { result_map: result });
            assert_eq!(calls.get(), 1);
        }
    }

    /// Проверяет панику dictionary implication integrity шага (DCHECK оригинала).
    #[test]
    #[should_panic]
    fn construct_with_integrity_dictionary_panics() {
        let mut old_buf = MapBuffer([0u8; 72]);
        let mut result_buf = MapBuffer([0u8; 72]);
        let mut d1 = DescriptorBuffer([0u8; 72]);
        let result = Tagged::<Map>::from_heap_address(std::ptr::addr_of_mut!(result_buf.0) as usize);
        let mut copy = || result;
        // SAFETY: карты валидны; паника ожидаема по DCHECK оригинала.
        unsafe {
            let old_map = make_map(&mut old_buf, desc_of(&mut d1), 1, true, ElementsKind::DictionaryElements);
            let _ = construct_new_map_with_integrity_level_transition_of(old_map, true, old_map, &mut copy);
        }
    }

    /// Собирает стандартные колбэки композиции и запускает сценарий.
    #[test]
    fn update_impl_completed_path() {
        let mut old_buf = MapBuffer([0u8; 72]);
        let mut root_buf = MapBuffer([0u8; 72]);
        let mut final_root_buf = MapBuffer([0u8; 72]);
        let mut target_buf = MapBuffer([0u8; 72]);
        let mut result_buf = MapBuffer([0u8; 72]);
        let mut d1 = DescriptorBuffer([0u8; 72]);
        let mut d2 = DescriptorBuffer([0u8; 72]);
        // SAFETY: карты внутри валидных буферов теста.
        unsafe {
            let old_map = make_map(&mut old_buf, desc_of(&mut d1), 1, true, ElementsKind::PackedSmiElements);
            let root_map = make_map(&mut root_buf, desc_of(&mut d2), 1, true, ElementsKind::PackedSmiElements);
            let final_root = Tagged::<Map>::from_heap_address(std::ptr::addr_of_mut!(final_root_buf.0) as usize);
            let target = Tagged::<Map>::from_heap_address(std::ptr::addr_of_mut!(target_buf.0) as usize);
            let result = Tagged::<Map>::from_heap_address(std::ptr::addr_of_mut!(result_buf.0) as usize);
            let mut state = MapUpdaterState::new(old_map);
            super::super::map_updater::reconfigure_elements_kind_of(&mut state, ElementsKind::DictionaryElements);
            super::super::map_bits::set_is_deprecated(old_map, true);
            let back_none = |_m: Tagged<Map>| None;
            let has_none = |_p: Tagged<Map>, _c: Tagged<Map>| None;
            let migrations = Cell::new(0i32);
            let mut resolve_root = |_root: Tagged<Map>, _to_kind: ElementsKind| final_root;
            let final_equivalent = |map: Tagged<Map>| map.ptr() == final_root.ptr();
            let mut find_target = |_root: Tagged<Map>| TargetStepOutcome::Completed { target_map: target };
            let mut construct = |_target: Tagged<Map>| ConstructFinalOutcome::End { result_map: result };
            let can_have_more = |_map: Tagged<Map>| true;
            let mut copy_prevent = || result;
            let mut normalize = |_reason: NormalizeReason| result;
            let mut set_migration = |_old: Tagged<Map>, _res: Tagged<Map>| { migrations.set(migrations.get() + 1); };
            let outcome = update_impl_of(UpdateParams {
                state: &state, root: FindRootParams { old_map,
                root_map, equivalent_to_root: true, new_elements_kind: ElementsKind::PackedSmiElements,
                modified_descriptor: -1, modified_details: None, new_kind: PropertyKind::Data,
                new_attributes: NONE, new_representation: Representation::tagged(), root_nof: 1,
                back_pointer_of: &back_none, has_integrity_transition_to: &has_none, },
                resolve_final_root_map: &mut resolve_root, final_root_equivalent: &final_equivalent, find_target_step: &mut find_target,
                construct_step: &mut construct, can_have_more_transitions: &can_have_more, copy_for_prevent_extensions: &mut copy_prevent,
                normalize_map: &mut normalize, fast_map_update_enabled: true, set_migration_target: &mut set_migration,
            });
            assert_eq!(outcome, UpdateOutcome::Completed { result_map: result, migration_target_set: true });
            assert_eq!(migrations.get(), 1);
        }
    }

    /// Проверяет Normalize ветки композиции: корень и несовместимость цели.
    #[test]
    fn update_impl_normalize_paths() {
        let mut old_buf = MapBuffer([0u8; 72]);
        let mut normalized_buf = MapBuffer([0u8; 72]);
        let mut d1 = DescriptorBuffer([0u8; 72]);
        // SAFETY: карты внутри валидных буферов теста.
        unsafe {
            let old_map = make_map(&mut old_buf, desc_of(&mut d1), 1, true, ElementsKind::PackedSmiElements);
            let normalized = Tagged::<Map>::from_heap_address(std::ptr::addr_of_mut!(normalized_buf.0) as usize);
            let mut state = MapUpdaterState::new(old_map);
            super::super::map_updater::reconfigure_elements_kind_of(&mut state, ElementsKind::DictionaryElements);
            let back_none = |_m: Tagged<Map>| None;
            let has_none = |_p: Tagged<Map>, _c: Tagged<Map>| None;
            let mut resolve_root = |root: Tagged<Map>, _to_kind: ElementsKind| root;
            let final_equivalent = |_map: Tagged<Map>| true;
            let mut find_target = |_root: Tagged<Map>| TargetStepOutcome::Completed { target_map: old_map };
            let mut construct = |_target: Tagged<Map>| ConstructFinalOutcome::End { result_map: old_map };
            let can_have_more = |_map: Tagged<Map>| true;
            let mut copy_prevent = || normalized;
            let mut normalize = |_reason: NormalizeReason| normalized;
            let mut set_migration = |_old: Tagged<Map>, _res: Tagged<Map>| {};
            // Неэквивалентность корня уходит в Normalize фабрикой вызывающего.
            let outcome = update_impl_of(UpdateParams {
                state: &state, root: FindRootParams { old_map,
                root_map: old_map, equivalent_to_root: false, new_elements_kind: ElementsKind::PackedSmiElements,
                modified_descriptor: -1, modified_details: None, new_kind: PropertyKind::Data,
                new_attributes: NONE, new_representation: Representation::tagged(), root_nof: 1,
                back_pointer_of: &back_none, has_integrity_transition_to: &has_none, },
                resolve_final_root_map: &mut resolve_root, final_root_equivalent: &final_equivalent, find_target_step: &mut find_target,
                construct_step: &mut construct, can_have_more_transitions: &can_have_more, copy_for_prevent_extensions: &mut copy_prevent,
                normalize_map: &mut normalize, fast_map_update_enabled: false, set_migration_target: &mut set_migration,
            });
            assert_eq!(outcome, UpdateOutcome::Normalized { reason: NormalizeReason::NotEquivalent, result_map: normalized });
            // Несовместимость цели уходит в Normalize_Incompatible.
            let mut find_target = |_root: Tagged<Map>| TargetStepOutcome::NormalizeIncompatible;
            let outcome = update_impl_of(UpdateParams {
                state: &state, root: FindRootParams { old_map,
                root_map: old_map, equivalent_to_root: true, new_elements_kind: ElementsKind::PackedSmiElements,
                modified_descriptor: -1, modified_details: None, new_kind: PropertyKind::Data,
                new_attributes: NONE, new_representation: Representation::tagged(), root_nof: 1,
                back_pointer_of: &back_none, has_integrity_transition_to: &has_none, },
                resolve_final_root_map: &mut resolve_root, final_root_equivalent: &final_equivalent, find_target_step: &mut find_target,
                construct_step: &mut construct, can_have_more_transitions: &can_have_more, copy_for_prevent_extensions: &mut copy_prevent,
                normalize_map: &mut normalize, fast_map_update_enabled: false, set_migration_target: &mut set_migration,
            });
            assert_eq!(outcome, UpdateOutcome::Normalized { reason: NormalizeReason::Incompatible, result_map: normalized });
        }
    }
}
