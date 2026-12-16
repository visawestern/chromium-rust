//! Завершающие шаги `MapUpdater::ConstructNewMap` эталона R0:
//! DeprecateTransitionTree, NotifyLeafMapLayoutChange,
//! Map::AddMissingTransitions и Map::ReplaceDescriptors из
//! map.cc/map-inl.h поверх портированных битов Map.
//!
//! Фабричная часть (CopyDropDescriptors/InstallDescriptors/
//! InitializeDescriptors аллокации карт, DependentCode группы
//! деоптимизации, SetInObjectUnusedPropertyFields) — слои
//! фабрики/Map вызывающего параметрами-колбэками; TryGetBackPointer
//! и IsUndefined(GetBackPointer) — предикаты back-pointer слоя
//! вызывающего. Порядок шагов и записи битов/полей оригинала
//! повторяются дословно.


use super::map_bits::{
    is_deprecated, is_unstable, number_of_own_descriptors, set_enum_length, set_is_deprecated, set_is_unstable,
    set_may_have_interesting_properties, set_number_of_own_descriptors, set_owns_descriptors,
};
use super::map_fields::{instance_descriptors, set_instance_descriptors};
use super::property_details::K_INVALID_ENUM_CACHE_SENTINEL;
use super::tagged::{DescriptorArray, Map, Tagged};

/// NotifyLeafMapLayoutChange (map-inl.h эталона): стабильная карта
/// маркируется unstable (группа деоптимизации PrototypeCheck —
/// слой DependentCode вызывающего).
///
/// Вход: `map`. Выход: была ли карта стабильна и маркирована.
/// Зависимости: [`is_unstable`], [`set_is_unstable`].
/// Побочные эффекты: записывает бит unstable стабильной карты.
///
/// # Safety
/// Карта обязана быть валидным объектом Map; требование безопасности.
pub unsafe fn notify_leaf_map_layout_change_of(map: Tagged<Map>) -> bool {
    // SAFETY: контракт функции — валидная карта.
    unsafe {
        if is_unstable(map) {
            return false;
        }
        set_is_unstable(map, true);
        true
    }
}

/// Исход DeprecateTransitionTree эталона.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct DeprecateOutcome {
    /// Корень уже был deprecated — ранний выход оригинала.
    pub already_deprecated: bool,
    /// Число вновь deprecated карт поддерева.
    pub deprecated_count: i32,
    /// Число карт, маркированных unstable уведомлением.
    pub unstable_notified_count: i32,
}

/// Рекурсивный помощник post-order помечания поддерева.
///
/// Вход: `map`; `children_of`; счётчики. Выход: нет.
/// Зависимости: [`notify_leaf_map_layout_change_of`].
/// Побочные эффекты: помечает deprecated и unstable по дереву.
///
/// # Safety
/// Карты обязаны быть валидными Map вызывающего; требование безопасности.
unsafe fn deprecate_subtree_of<C: Fn(Tagged<Map>) -> Vec<Tagged<Map>>>(
    map: Tagged<Map>,
    children_of: &C,
    deprecated_count: &mut i32,
    unstable_notified_count: &mut i32,
) {
    // SAFETY: контракт помощника — валидные карты вызывающего.
    unsafe {
        if is_deprecated(map) {
            return;
        }
        for child in children_of(map) {
            deprecate_subtree_of(child, children_of, deprecated_count, unstable_notified_count);
        }
        set_is_deprecated(map, true);
        *deprecated_count += 1;
        if notify_leaf_map_layout_change_of(map) {
            *unstable_notified_count += 1;
        }
    }
}

/// DeprecateTransitionTree эталона без DependentCode слоя:
/// дети обходятся параметром вызывающего (ForEachTransition),
/// пометка post-order с ранним выходом на deprecated картах.
///
/// Вход: `map`; `children_of`. Выход: исход помечания.
/// Зависимости: [`deprecate_subtree_of`].
/// Побочные эффекты: помечает поддерево deprecated.
///
/// # Safety
/// Карты обязаны быть валидными Map вызывающего; требование безопасности.
pub unsafe fn deprecate_transition_tree_of<C: Fn(Tagged<Map>) -> Vec<Tagged<Map>>>(
    map: Tagged<Map>,
    children_of: &C,
) -> DeprecateOutcome {
    // SAFETY: контракт функции — валидные карты вызывающего.
    unsafe {
        if is_deprecated(map) {
            return DeprecateOutcome {
                already_deprecated: true,
                deprecated_count: 0,
                unstable_notified_count: 0,
            };
        }
        let mut deprecated_count = 0;
        let mut unstable_notified_count = 0;
        deprecate_subtree_of(map, children_of, &mut deprecated_count, &mut unstable_notified_count);
        DeprecateOutcome {
            already_deprecated: false,
            deprecated_count,
            unstable_notified_count,
        }
    }
}

/// Исход ReplaceDescriptors эталона.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ReplaceOutcome {
    /// Ранний выход: пустая карта или undefined back pointer.
    NoopEmptyOrInitialMap,
    /// Дескрипторы заменены на цепочке карт.
    Replaced {
        /// Число обновлённых карт цепочки.
        replaced_count: i32,
    },
}

/// ReplaceDescriptors эталона без isolate: цепочка назад по
/// TryGetBackPointer вызывающего слоя; enum length каждой карты
/// в сентинел, instance descriptors заменяются, owns бит снимается.
///
/// Вход: `map`; `new_descriptors`; `try_back_pointer`;
/// `back_pointer_is_undefined`. Выход: исход замены.
/// Зависимости: [`instance_descriptors`], [`set_enum_length`].
/// Побочные эффекты: записывает дескрипторы и enum length цепочки.
///
/// # Safety
/// Карты обязаны быть валидными Map вызывающего; требование безопасности.
pub unsafe fn replace_descriptors_of<P: Fn(Tagged<Map>) -> Option<Tagged<Map>>, U: Fn(Tagged<Map>) -> bool>(
    map: Tagged<Map>,
    new_descriptors: Tagged<DescriptorArray>,
    try_back_pointer: &P,
    back_pointer_is_undefined: &U,
) -> ReplaceOutcome {
    // SAFETY: контракт функции — валидные карты вызывающего.
    unsafe {
        if number_of_own_descriptors(map) == 0 || back_pointer_is_undefined(map) {
            return ReplaceOutcome::NoopEmptyOrInitialMap;
        }
        let to_replace = instance_descriptors(map);
        let mut current = map;
        let mut replaced_count = 0;
        while instance_descriptors(current) == to_replace {
            let Some(next) = try_back_pointer(current) else {
                break;
            };
            set_enum_length(current, K_INVALID_ENUM_CACHE_SENTINEL);
            set_instance_descriptors(current, new_descriptors);
            set_number_of_own_descriptors(current, number_of_own_descriptors(current));
            replaced_count += 1;
            current = next;
        }
        set_owns_descriptors(map, false);
        ReplaceOutcome::Replaced { replaced_count }
    }
}

/// Параметры AddMissingTransitions: split карта, построенные
/// дескрипторы, границы и фабричные колбэки вызывающего слоя.
pub struct AddMissingParams<
    'a,
    C: FnMut(Tagged<Map>) -> Tagged<Map>,
    I: FnMut(Tagged<Map>, Tagged<Map>, i32, bool),
    Z: FnMut(Tagged<Map>, Tagged<DescriptorArray>),
    U: FnMut(Tagged<Map>),
> {
    /// Split карта (NumberOfOwnDescriptors равен split_nof).
    pub split_map: Tagged<Map>,
    /// Построенные новые дескрипторы.
    pub descriptors: Tagged<DescriptorArray>,
    /// Число дескрипторов split карты.
    pub split_nof: i32,
    /// Число дескрипторов нового массива.
    pub nof_descriptors: i32,
    /// CopyDropDescriptors фабрики вызывающего слоя.
    pub copy_drop_descriptors: &'a mut C,
    /// InstallDescriptors соединения вызывающего слоя.
    pub install_descriptors: &'a mut I,
    /// InitializeDescriptors установки полных дескрипторов вызывающего.
    pub initialize_descriptors: &'a mut Z,
    /// SetInObjectUnusedPropertyFields(0) слоя Map вызывающего.
    pub set_unused_property_fields_zero: &'a mut U,
}

/// AddMissingTransitions эталона в порядке оригинала: последняя карта
/// создаётся первой с полными дескрипторами и временным interesting
/// флагом, промежуточные карты соединяются force_connect, финал —
/// установка последней карты; фабрика карт — колбэки вызывающего.
///
/// Вход: `params`. Выход: последняя карта с полными дескрипторами.
/// Зависимости: [`notify_leaf_map_layout_change_of`].
/// Побочные эффекты: вызывает фабричные колбэки вызывающего; паника
/// при split_nof >= nof_descriptors (CHECK_LT оригинала).
///
/// # Safety
/// Карты обязаны быть валидными Map вызывающего; требование безопасности.
pub unsafe fn add_missing_transitions_of<
    C: FnMut(Tagged<Map>) -> Tagged<Map>,
    I: FnMut(Tagged<Map>, Tagged<Map>, i32, bool),
    Z: FnMut(Tagged<Map>, Tagged<DescriptorArray>),
    U: FnMut(Tagged<Map>),
>(
    params: AddMissingParams<'_, C, I, Z, U>,
) -> Tagged<Map> {
    // SAFETY: контракт функции — валидные карты вызывающего.
    unsafe {
        let AddMissingParams {
            split_map,
            descriptors,
            split_nof,
            nof_descriptors,
            copy_drop_descriptors,
            install_descriptors,
            initialize_descriptors,
            set_unused_property_fields_zero,
        } = params;
        assert!(split_nof < nof_descriptors, "AddMissingTransitions: split_nof обязан быть меньше nof");
        let last_map = copy_drop_descriptors(split_map);
        set_unused_property_fields_zero(last_map);
        initialize_descriptors(last_map, descriptors);
        set_may_have_interesting_properties(last_map, true);
        let mut map = split_map;
        for i in split_nof..nof_descriptors - 1 {
            let new_map = copy_drop_descriptors(map);
            install_descriptors(map, new_map, i, true);
            map = new_map;
        }
        let _ = notify_leaf_map_layout_change_of(map);
        set_may_have_interesting_properties(last_map, false);
        install_descriptors(map, last_map, nof_descriptors - 1, false);
        last_map
    }
}

/// Нужна ли инициализация enum cache новой карты (ConstructNewMap
/// эталона): enum cache был у split или старой карты и у новой
/// карты есть перечислимые свойства.
///
/// Вход: `split_has_enum_cache`; `old_has_enum_cache`;
/// `new_map_enumerable_properties`. Выход: признак инициализации.
/// Зависимости: нет. Побочные эффекты: нет.
pub const fn needs_enum_cache_init_of(
    split_has_enum_cache: bool,
    old_has_enum_cache: bool,
    new_map_enumerable_properties: i32,
) -> bool {
    (split_has_enum_cache || old_has_enum_cache) && new_map_enumerable_properties > 0
}

#[cfg(test)]
mod tests {
    use super::super::map_bits::{
        is_deprecated as map_is_deprecated, is_unstable as map_is_unstable, may_have_interesting_properties,
        number_of_own_descriptors, owns_descriptors, set_enum_length, set_is_deprecated, set_number_of_own_descriptors,
        set_owns_descriptors,
    };
    use super::super::map_fields::{instance_descriptors, set_instance_descriptors};
    use super::super::map_updater_finish::*;
    use super::super::property_details::K_INVALID_ENUM_CACHE_SENTINEL;
    use super::super::tagged::{DescriptorArray, Map, Tagged};
    use std::cell::Cell;
    use std::cell::RefCell;

    /// Буферы фаз: карта (72), дескрипторы (72).
    #[repr(align(8))]
    struct MapBuffer([u8; 72]);
    #[repr(align(8))]
    struct DescriptorBuffer([u8; 72]);

    /// Создаёт карту с дескрипторами и числом собственных записей.
    ///
    /// # Safety
    /// Буферы обязаны быть валидными выровненными объектами; требование безопасности.
    unsafe fn make_map(map_buf: &mut MapBuffer, descriptors: Tagged<DescriptorArray>, nof: i32) -> Tagged<Map> {
        // SAFETY: контракт помощника — валидные буферы вызывающего.
        unsafe {
            let map = Tagged::<Map>::from_heap_address(std::ptr::addr_of_mut!(map_buf.0) as usize);
            set_instance_descriptors(map, descriptors);
            set_number_of_own_descriptors(map, nof);
            map
        }
    }

    /// Проверяет NotifyLeafMapLayoutChange: стабильная карта маркируется.
    #[test]
    fn notify_marks_unstable_once() {
        let mut buf = MapBuffer([0u8; 72]);
        let map = Tagged::<Map>::from_heap_address(std::ptr::addr_of_mut!(buf.0) as usize);
        // SAFETY: карта внутри валидного буфера.
        unsafe {
            assert!(!map_is_unstable(map));
            assert!(notify_leaf_map_layout_change_of(map));
            assert!(map_is_unstable(map));
            assert!(!notify_leaf_map_layout_change_of(map));
        }
    }

    /// Проверяет рекурсивное deprecated помечание дерева переходов.
    #[test]
    fn deprecate_tree_post_order() {
        let mut root_buf = MapBuffer([0u8; 72]);
        let mut a_buf = MapBuffer([0u8; 72]);
        let mut b_buf = MapBuffer([0u8; 72]);
        let mut a1_buf = MapBuffer([0u8; 72]);
        let root = Tagged::<Map>::from_heap_address(std::ptr::addr_of_mut!(root_buf.0) as usize);
        let a = Tagged::<Map>::from_heap_address(std::ptr::addr_of_mut!(a_buf.0) as usize);
        let b = Tagged::<Map>::from_heap_address(std::ptr::addr_of_mut!(b_buf.0) as usize);
        let a1 = Tagged::<Map>::from_heap_address(std::ptr::addr_of_mut!(a1_buf.0) as usize);
        let children_of = |map: Tagged<Map>| {
            if map.ptr() == root.ptr() {
                vec![a, b]
            } else if map.ptr() == a.ptr() {
                vec![a1]
            } else {
                Vec::new()
            }
        };
        // SAFETY: все карты внутри валидных буферов теста.
        unsafe {
            set_is_deprecated(a1, true);
            let outcome = deprecate_transition_tree_of(root, &children_of);
            assert!(!outcome.already_deprecated);
            assert_eq!(outcome.deprecated_count, 3);
            assert_eq!(outcome.unstable_notified_count, 3);
            assert!(map_is_deprecated(root));
            assert!(map_is_deprecated(a));
            assert!(map_is_deprecated(b));
            assert!(map_is_unstable(root));
            let again = deprecate_transition_tree_of(root, &children_of);
            assert!(again.already_deprecated);
            assert_eq!(again.deprecated_count, 0);
        }
    }

    /// Проверяет ReplaceDescriptors по цепочке назад с early no-op ветками.
    #[test]
    fn replace_descriptors_chain_and_noop() {
        let mut this_buf = MapBuffer([0u8; 72]);
        let mut parent_buf = MapBuffer([0u8; 72]);
        let mut grand_buf = MapBuffer([0u8; 72]);
        let mut old_desc_buf = DescriptorBuffer([0u8; 72]);
        let mut new_desc_buf = DescriptorBuffer([0u8; 72]);
        let old_descriptors = Tagged::<DescriptorArray>::from_heap_address(std::ptr::addr_of_mut!(old_desc_buf.0) as usize);
        let new_descriptors = Tagged::<DescriptorArray>::from_heap_address(std::ptr::addr_of_mut!(new_desc_buf.0) as usize);
        // SAFETY: все объекты внутри валидных буферов теста.
        unsafe {
            let this = make_map(&mut this_buf, old_descriptors, 2);
            let parent = make_map(&mut parent_buf, old_descriptors, 2);
            let grand = make_map(&mut grand_buf, old_descriptors, 2);
            set_owns_descriptors(this, true);
            set_enum_length(this, 7);
            set_enum_length(parent, 9);
            let try_back = |map: Tagged<Map>| {
                if map.ptr() == this.ptr() {
                    Some(parent)
                } else if map.ptr() == parent.ptr() {
                    Some(grand)
                } else {
                    None
                }
            };
            let back_undefined = |_map: Tagged<Map>| false;
            let outcome = replace_descriptors_of(this, new_descriptors, &try_back, &back_undefined);
            assert_eq!(outcome, ReplaceOutcome::Replaced { replaced_count: 2 });
            assert_eq!(instance_descriptors(this), new_descriptors);
            assert_eq!(instance_descriptors(parent), new_descriptors);
            assert_eq!(instance_descriptors(grand), old_descriptors);
            assert!(!owns_descriptors(this));
            assert_eq!(super::super::map_bits::enum_length(this), K_INVALID_ENUM_CACHE_SENTINEL);
            assert_eq!(super::super::map_bits::enum_length(parent), K_INVALID_ENUM_CACHE_SENTINEL);
            assert_eq!(number_of_own_descriptors(this), 2);
            // Пустая карта — no-op.
            let empty = make_map(&mut MapBuffer([0u8; 72]), old_descriptors, 0);
            let _ = empty;
            let mut empty_buf = MapBuffer([0u8; 72]);
            let empty_map = make_map(&mut empty_buf, old_descriptors, 0);
            assert_eq!(
                replace_descriptors_of(empty_map, new_descriptors, &try_back, &back_undefined),
                ReplaceOutcome::NoopEmptyOrInitialMap
            );
            // Undefined back pointer — no-op.
            let back_undefined_yes = |_map: Tagged<Map>| true;
            let mut undef_buf = MapBuffer([0u8; 72]);
            let undef_map = make_map(&mut undef_buf, old_descriptors, 1);
            assert_eq!(
                replace_descriptors_of(undef_map, new_descriptors, &try_back, &back_undefined_yes),
                ReplaceOutcome::NoopEmptyOrInitialMap
            );
            assert_eq!(instance_descriptors(undef_map), old_descriptors);
        }
    }

    /// Проверяет порядок AddMissingTransitions и флаги интересности.
    #[test]
    fn add_missing_transitions_order() {
        let mut split_buf = MapBuffer([0u8; 72]);
        let mut pool: Vec<MapBuffer> = (0..4).map(|_| MapBuffer([0u8; 72])).collect();
        let mut desc_buf = DescriptorBuffer([0u8; 72]);
        let split_map = Tagged::<Map>::from_heap_address(std::ptr::addr_of_mut!(split_buf.0) as usize);
        let descriptors = Tagged::<DescriptorArray>::from_heap_address(std::ptr::addr_of_mut!(desc_buf.0) as usize);
        let pool_ptrs: Vec<usize> = pool.iter().map(|b| std::ptr::addr_of!(b.0) as usize).collect();
        let counter = Cell::new(0usize);
        let installs: RefCell<Vec<(usize, usize, i32, bool)>> = RefCell::new(Vec::new());
        let initialized: Cell<bool> = Cell::new(false);
        let unused_zeroed: Cell<bool> = Cell::new(false);
        // SAFETY: все карты внутри валидных буферов теста.
        unsafe {
            let mut copy_drop = |_from: Tagged<Map>| {
                let i = counter.get();
                counter.set(i + 1);
                Tagged::<Map>::from_heap_address(pool_ptrs[i])
            };
            let mut install = |parent: Tagged<Map>, child: Tagged<Map>, index: i32, force: bool| {
                installs.borrow_mut().push((parent.ptr(), child.ptr(), index, force));
            };
            let mut initialize = |map: Tagged<Map>, _descs: Tagged<DescriptorArray>| {
                set_instance_descriptors(map, descriptors);
                initialized.set(true);
            };
            let mut set_unused_zero = |_map: Tagged<Map>| {
                unused_zeroed.set(true);
            };
            let last = add_missing_transitions_of(AddMissingParams {
                split_map,
                descriptors,
                split_nof: 1,
                nof_descriptors: 4,
                copy_drop_descriptors: &mut copy_drop,
                install_descriptors: &mut install,
                initialize_descriptors: &mut initialize,
                set_unused_property_fields_zero: &mut set_unused_zero,
            });
            let created: Vec<Tagged<Map>> = pool_ptrs.iter().map(|p| Tagged::<Map>::from_heap_address(*p)).collect();
            assert_eq!(last, created[0]);
            assert!(initialized.get());
            assert!(unused_zeroed.get());
            assert_eq!(counter.get(), 3);
            let log = installs.borrow();
            assert_eq!(log.len(), 3);
            assert_eq!(log[0], (split_map.ptr(), created[1].ptr(), 1, true));
            assert_eq!(log[1], (created[1].ptr(), created[2].ptr(), 2, true));
            assert_eq!(log[2], (created[2].ptr(), created[0].ptr(), 3, false));
            assert!(!may_have_interesting_properties(last));
            assert!(map_is_unstable(created[2]));
            let _ = pool.as_mut_ptr();
        }
    }

    /// Проверяет решение инициализации enum cache.
    #[test]
    fn enum_cache_decision() {
        assert!(needs_enum_cache_init_of(true, false, 1));
        assert!(needs_enum_cache_init_of(false, true, 2));
        assert!(!needs_enum_cache_init_of(true, true, 0));
        assert!(!needs_enum_cache_init_of(false, false, 3));
    }

    /// Проверяет панику AddMissingTransitions при split_nof >= nof (CHECK_LT оригинала).
    #[test]
    #[should_panic]
    fn add_missing_transitions_check_panics() {
        let mut split_buf = MapBuffer([0u8; 72]);
        let mut desc_buf = DescriptorBuffer([0u8; 72]);
        let split_map = Tagged::<Map>::from_heap_address(std::ptr::addr_of_mut!(split_buf.0) as usize);
        let descriptors = Tagged::<DescriptorArray>::from_heap_address(std::ptr::addr_of_mut!(desc_buf.0) as usize);
        let mut copy_drop = |map: Tagged<Map>| map;
        let mut install = |_p: Tagged<Map>, _c: Tagged<Map>, _i: i32, _f: bool| {};
        let mut initialize = |_m: Tagged<Map>, _d: Tagged<DescriptorArray>| {};
        let mut set_unused_zero = |_m: Tagged<Map>| {};
        // SAFETY: карты валидны; паника ожидаема по CHECK оригинала.
        unsafe {
            let _ = add_missing_transitions_of(AddMissingParams {
                split_map,
                descriptors,
                split_nof: 4,
                nof_descriptors: 4,
                copy_drop_descriptors: &mut copy_drop,
                install_descriptors: &mut install,
                initialize_descriptors: &mut initialize,
                set_unused_property_fields_zero: &mut set_unused_zero,
            });
        }
    }
}
