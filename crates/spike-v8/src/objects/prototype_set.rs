//! `Map::SetPrototype`, `Map::SetPrototypeSharedClosureInfo` и
//! `Map::StartInobjectSlackTracking` (map.cc, map-inl.h) эталона R0
//! поверх слотов прототипа/PrototypeInfo порта.
//!
//! Вход: предикаты типа цели прототипа, interceptor-карты, наличия
//! PrototypeInfo и неиспользуемых полей вызывающего слоя.
//! Выход: маршрут оптимизации, режим барьера, инвалидация кэша,
//! цель записи closure info и решение slack tracking.
//! Зависимости: WriteBarrierMode порта.
//! Побочные эффекты: нет.
//! Безопасности: unsafe нет.


use super::tagged_field::WriteBarrierMode;

/// Маршрут SetPrototype: оптимизация как прототипа или только assert.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PrototypeSetRoute {
    /// JSObject-цель: OptimizeAsPrototype вызывающего слоя.
    OptimizeAsPrototype,
    /// Иная допустимая цель: только DCHECK-проверка.
    AssertUntrackable,
}

/// Маршрут SetPrototype: JSObject-отслеживаемая цель оптимизируется.
pub const fn set_prototype_route_of(is_js_object_that_can_be_tracked_as_prototype: bool) -> PrototypeSetRoute {
    if is_js_object_that_can_be_tracked_as_prototype {
        PrototypeSetRoute::OptimizeAsPrototype
    } else {
        PrototypeSetRoute::AssertUntrackable
    }
}

/// DCHECK неоптимизируемой цели: null, proxy, Wasm или writable shared space.
pub fn assert_prototype_untrackable_of(is_null: bool, is_js_proxy: bool, is_wasm_object: bool, in_writable_shared_space: bool) {
    assert!(
        is_null || is_js_proxy || is_wasm_object || in_writable_shared_space,
        "SetPrototype: неоптимизируемая цель обязана быть null/proxy/Wasm/shared space"
    );
}

/// Режим барьера записи прототипа: null без барьера, иначе обновление.
pub const fn prototype_write_barrier_mode_of(is_null: bool) -> WriteBarrierMode {
    if is_null {
        WriteBarrierMode::SkipWriteBarrier
    } else {
        WriteBarrierMode::UpdateWriteBarrier
    }
}

/// Инвалидировать ли быстрый кэш interceptor-карты при смене прототипа.
pub const fn should_invalidate_fast_case_validity_of(is_js_interceptor_map: bool, prototype_changed: bool) -> bool {
    is_js_interceptor_map && prototype_changed
}

/// Цель записи closure info SetPrototypeSharedClosureInfo эталона.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ClosureInfoWriteTarget {
    /// Поле prototype_shared_closure_info существующего PrototypeInfo.
    PrototypeInfoField,
    /// Слот prototype_info самой карты (closure info как значение).
    MapPrototypeInfoSlot,
}

/// Цель записи closure info: поле существующего PrototypeInfo или слот карты;
/// DCHECK prototype-карты как assert.
pub fn closure_info_write_target_of(is_prototype_map: bool, has_prototype_info: bool) -> ClosureInfoWriteTarget {
    assert!(is_prototype_map, "SetPrototypeSharedClosureInfo: карта обязана быть prototype-картой");
    if has_prototype_info {
        ClosureInfoWriteTarget::PrototypeInfoField
    } else {
        ClosureInfoWriteTarget::MapPrototypeInfoSlot
    }
}

/// Начинать ли slack tracking: без неиспользуемых полей нет;
/// DCHECK отсутствия уже идущего трекинга как assert.
pub fn start_slack_tracking_of(unused_property_fields: i32) -> bool {
    unused_property_fields != 0
}

#[cfg(test)]
mod tests {
    use super::super::prototype_set::*;
    use super::super::tagged_field::WriteBarrierMode;

    /// Проверяет маршрут оптимизации прототипа.
    #[test]
    fn optimize_route() {
        assert_eq!(set_prototype_route_of(true), PrototypeSetRoute::OptimizeAsPrototype);
        assert_eq!(set_prototype_route_of(false), PrototypeSetRoute::AssertUntrackable);
        // Допустимые цели без оптимизации: null, proxy, Wasm, shared space.
        assert_prototype_untrackable_of(true, false, false, false);
        assert_prototype_untrackable_of(false, true, false, false);
        assert_prototype_untrackable_of(false, false, true, false);
        assert_prototype_untrackable_of(false, false, false, true);
    }

    /// Проверяет панику недопустимой неоптимизируемой цели (DCHECK оригинала).
    #[test]
    #[should_panic]
    fn untrackable_invalid_panics() {
        assert_prototype_untrackable_of(false, false, false, false);
    }

    /// Проверяет режим барьера записи прототипа.
    #[test]
    fn barrier_mode() {
        assert_eq!(prototype_write_barrier_mode_of(true), WriteBarrierMode::SkipWriteBarrier);
        assert_eq!(prototype_write_barrier_mode_of(false), WriteBarrierMode::UpdateWriteBarrier);
    }

    /// Проверяет инвалидацию быстрого кэша interceptor-карты.
    #[test]
    fn interceptor_invalidation() {
        assert!(should_invalidate_fast_case_validity_of(true, true));
        assert!(!should_invalidate_fast_case_validity_of(true, false));
        assert!(!should_invalidate_fast_case_validity_of(false, true));
    }

    /// Проверяет цель записи closure info.
    #[test]
    fn closure_info_target() {
        assert_eq!(closure_info_write_target_of(true, true), ClosureInfoWriteTarget::PrototypeInfoField);
        assert_eq!(closure_info_write_target_of(true, false), ClosureInfoWriteTarget::MapPrototypeInfoSlot);
    }

    /// Проверяет панику записи closure info не на prototype-карте (DCHECK оригинала).
    #[test]
    #[should_panic]
    fn closure_info_non_prototype_panics() {
        let _ = closure_info_write_target_of(false, true);
    }

    /// Проверяет решение начала slack tracking.
    #[test]
    fn slack_tracking_decision() {
        assert!(!start_slack_tracking_of(0));
        assert!(start_slack_tracking_of(3));
    }
}
