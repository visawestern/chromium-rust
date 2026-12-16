//! Чистое состояние запроса `MapUpdater` из
//! `objects/map-updater.h` и `map-updater.cc` эталона R0:
//! инициализация из старой карты, ReconfigureElementsKind и
//! ChangeInstanceType(kTypedArrayDetaching) запросы, precondition
//! UpdateImpl. Шаги FindRootMap/FindTargetMap/BuildDescriptorArray/
//! ConstructNewMap с переходным деревом, дескрипторами и фабрикой
//! карт — слои Map/фабрики и здесь не переносятся.
//!
//! Значения JS_TYPED_ARRAY_TYPE и JS_DETACHED_TYPED_ARRAY_TYPE —
//! сгенерированные instance type слоя Torque/metagen (см.
//! instance_type.rs): старый и новый типы передаёт вызывающий
//! слой явными словами, CHECK_EQ оригинала проверяется по ним.


use super::elements_kind::{is_fast_elements_kind, ElementsKind, TERMINAL_FAST_ELEMENTS_KIND};
use super::map::instance_type as map_instance_type;
use super::map_bits::{elements_kind as map_elements_kind, is_deprecated as map_is_deprecated, number_of_own_descriptors};
use super::tagged::{JSPrototype, Map, Tagged};

/// Сентинел отсутствующего modified descriptor
/// (InternalIndex::NotFound в эталоне равен −1).
pub const K_NOT_FOUND_DESCRIPTOR: i32 = -1;

/// Фаза состояния MapUpdater (enum State в эталоне, порядок объявления).
#[repr(i32)]
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum MapUpdaterPhase {
    /// Инициализировано, запрос ещё не выполнен.
    Initialized = 0,
    /// У корня дерева переходов.
    AtRootMap = 1,
    /// У целевой карты.
    AtTargetMap = 2,
    /// У карты источника integrity level.
    AtIntegrityLevelSource = 3,
    /// Завершено.
    End = 4,
}

impl MapUpdaterPhase {
    /// Числовое значение фазы.
    pub const fn value(self) -> i32 {
        self as i32
    }
}

/// Переходный ли быстрый вид элементов:
/// быстрый и не терминальный (IsTransitionableFastElementsKind эталона).
///
/// Вход: `kind`. Выход: признак переходности.
/// Зависимости: нет. Побочные эффекты: нет.
pub const fn is_transitionable_fast_elements_kind_of(kind: ElementsKind) -> bool {
    is_fast_elements_kind(kind) && kind.value() != TERMINAL_FAST_ELEMENTS_KIND.value()
}

/// Чистое состояние запроса MapUpdater: старая карта, счётчик
/// дескрипторов, запрошенные вид элементов и instance type,
/// фаза и integrity-поля эталона без handle/isolate полей.
pub struct MapUpdaterState {
    old_map_: Tagged<Map>,
    old_nof_: i32,
    new_elements_kind_: ElementsKind,
    new_instance_type_: u16,
    is_transitionable_fast_elements_kind_: bool,
    phase_: MapUpdaterPhase,
    has_integrity_level_transition_: bool,
    integrity_level_: u32,
    modified_descriptor_: i32,
    new_prototype_: Option<Tagged<JSPrototype>>,
}

impl MapUpdaterState {
    /// Инициализирует состояние из старой карты как конструктор эталона:
    /// old_nof из числа собственных дескрипторов, запрошенные вид и тип
    /// равны текущим, переходность вычисляется из вида.
    ///
    /// Вход: `old_map`. Выход: состояние в фазе Initialized.
    /// Зависимости: [`map_elements_kind`], [`map_instance_type`], [`number_of_own_descriptors`].
    /// Побочные эффекты: нет.
    ///
    /// # Safety
    /// Карта обязана быть валидным объектом Map; требование безопасности.
    pub unsafe fn new(old_map: Tagged<Map>) -> Self {
        // SAFETY: контракт функции — валидная старая карта.
        unsafe {
            let kind = map_elements_kind(old_map);
            MapUpdaterState {
                old_map_: old_map,
                old_nof_: number_of_own_descriptors(old_map),
                new_elements_kind_: kind,
                new_instance_type_: map_instance_type(old_map),
                is_transitionable_fast_elements_kind_: is_transitionable_fast_elements_kind_of(kind),
                phase_: MapUpdaterPhase::Initialized,
                has_integrity_level_transition_: false,
                integrity_level_: 0,
                modified_descriptor_: K_NOT_FOUND_DESCRIPTOR,
                new_prototype_: None,
            }
        }
    }

    /// Старая карта запроса.
    ///
    /// Вход: нет. Выход: старая карта. Зависимости: нет. Побочные эффекты: нет.
    pub const fn old_map(&self) -> Tagged<Map> {
        self.old_map_
    }

    /// Число собственных дескрипторов старой карты на инициализации.
    ///
    /// Вход: нет. Выход: old_nof. Зависимости: нет. Побочные эффекты: нет.
    pub const fn old_nof(&self) -> i32 {
        self.old_nof_
    }

    /// Запрошенный вид элементов.
    ///
    /// Вход: нет. Выход: new_elements_kind.
    /// Зависимости: нет. Побочные эффекты: нет.
    pub const fn new_elements_kind(&self) -> ElementsKind {
        self.new_elements_kind_
    }

    /// Запрошенный instance type сырым словом вызывающего слоя.
    ///
    /// Вход: нет. Выход: new_instance_type.
    /// Зависимости: нет. Побочные эффекты: нет.
    pub const fn new_instance_type(&self) -> u16 {
        self.new_instance_type_
    }

    /// Переходный ли запрошенный быстрый вид.
    ///
    /// Вход: нет. Выход: признак переходности.
    /// Зависимости: нет. Побочные эффекты: нет.
    pub const fn is_transitionable_fast_elements_kind(&self) -> bool {
        self.is_transitionable_fast_elements_kind_
    }

    /// Текущая фаза запроса.
    ///
    /// Вход: нет. Выход: фаза.
    /// Зависимости: нет. Побочные эффекты: нет.
    pub const fn phase(&self) -> MapUpdaterPhase {
        self.phase_
    }

    /// Была ли integrity level транзиция на пути к старой карте.
    ///
    /// Вход: нет. Выход: признак транзиции.
    /// Зависимости: нет. Побочные эффекты: нет.
    pub const fn has_integrity_level_transition(&self) -> bool {
        self.has_integrity_level_transition_
    }

    /// Integrity level атрибуты транзиции (NONE в инициализации эталона).
    ///
    /// Вход: нет. Выход: атрибуты.
    /// Зависимости: нет. Побочные эффекты: нет.
    pub const fn integrity_level(&self) -> u32 {
        self.integrity_level_
    }

    /// Modified descriptor или K_NOT_FOUND_DESCRIPTOR.
    ///
    /// Вход: нет. Выход: индекс дескриптора.
    /// Зависимости: нет. Побочные эффекты: нет.
    pub const fn modified_descriptor(&self) -> i32 {
        self.modified_descriptor_
    }

    /// Новый прототип запроса или None (new_prototype_ эталона null в инициализации).
    ///
    /// Вход: нет. Выход: прототип или None.
    /// Зависимости: нет. Побочные эффекты: нет.
    pub const fn new_prototype(&self) -> Option<Tagged<JSPrototype>> {
        self.new_prototype_
    }
}

/// Запрос смены вида элементов (ReconfigureElementsKind эталона):
/// фаза обязана быть Initialized, поля вида и переходности обновляются,
/// Update() дерева переходов — слой Map/фабрики вызывающего.
///
/// Вход: `state`; `kind`. Выход: нет.
/// Зависимости: [`is_transitionable_fast_elements_kind_of`].
/// Побочные эффекты: записывает запрошенный вид; паника вне Initialized.
pub fn reconfigure_elements_kind_of(state: &mut MapUpdaterState, kind: ElementsKind) {
    assert_eq!(state.phase_, MapUpdaterPhase::Initialized, "ReconfigureElementsKind только из Initialized");
    state.new_elements_kind_ = kind;
    state.is_transitionable_fast_elements_kind_ = is_transitionable_fast_elements_kind_of(kind);
}

/// Запрос ChangeInstanceType(kTypedArrayDetaching эталона):
/// старый instance type обязан равняться переданному expected
/// (CHECK_EQ оригинала с JS_TYPED_ARRAY_TYPE как assert), новый
/// тип записывается переданным detached-словом; Update() дерева
/// переходов — слой Map/фабрики вызывающего.
///
/// Вход: `state`; `expected_old_type`; `detached_type`. Выход: записанный новый тип.
/// Зависимости: [`map_instance_type`]. Побочные эффекты: записывает новый тип; паника при несовпадении.
///
/// # Safety
/// Старая карта состояния обязана быть валидным Map; требование безопасности.
pub unsafe fn change_instance_type_typed_array_detaching_of(
    state: &mut MapUpdaterState,
    expected_old_type: u16,
    detached_type: u16,
) -> u16 {
    // SAFETY: контракт функции — валидная старая карта состояния.
    unsafe {
        assert_eq!(state.phase_, MapUpdaterPhase::Initialized, "ChangeInstanceType только из Initialized");
        assert_eq!(
            map_instance_type(state.old_map_),
            expected_old_type,
            "ChangeInstanceType: старый instance type не совпал с ожидаемым typed array"
        );
        state.new_instance_type_ = detached_type;
        detached_type
    }
}

/// Precondition UpdateImpl эталона без изменений запроса:
/// если новый прототип не задан и вид с типом не изменились,
/// старая карта обязана быть deprecated (DCHECK_IMPLIES как проверка).
///
/// Вход: `state`. Выход: признак выполнения precondition.
/// Зависимости: [`map_elements_kind`], [`map_instance_type`], [`map_is_deprecated`].
/// Побочные эффекты: нет.
///
/// # Safety
/// Старая карта состояния обязана быть валидным Map; требование безопасности.
pub unsafe fn update_precondition_holds_of(state: &MapUpdaterState) -> bool {
    // SAFETY: контракт функции — валидная старая карта состояния.
    unsafe {
        let unchanged = state.new_prototype_.is_none()
            && state.new_elements_kind_ == map_elements_kind(state.old_map_)
            && state.new_instance_type_ == map_instance_type(state.old_map_);
        !unchanged || map_is_deprecated(state.old_map_)
    }
}

#[cfg(test)]
mod tests {
    use super::super::elements_kind::ElementsKind;
    use super::super::map_bits::{elements_kind as map_elements_kind, set_elements_kind};
    use super::super::map_updater::*;
    use super::super::tagged::{Map, Tagged};

    /// Буфер карты на 72 байта.
    #[repr(align(8))]
    struct MapBuffer([u8; 72]);

    /// Проверяет инициализацию состояния из старой карты.
    #[test]
    fn map_updater_initial_state() {
        assert_eq!(MapUpdaterPhase::Initialized.value(), 0);
        assert_eq!(MapUpdaterPhase::AtRootMap.value(), 1);
        assert_eq!(MapUpdaterPhase::AtTargetMap.value(), 2);
        assert_eq!(MapUpdaterPhase::AtIntegrityLevelSource.value(), 3);
        assert_eq!(MapUpdaterPhase::End.value(), 4);
        assert_eq!(K_NOT_FOUND_DESCRIPTOR, -1);
        assert!(is_transitionable_fast_elements_kind_of(ElementsKind::PackedSmiElements));
        assert!(is_transitionable_fast_elements_kind_of(ElementsKind::HoleyDoubleElements));
        assert!(!is_transitionable_fast_elements_kind_of(ElementsKind::DictionaryElements));
        let mut buf = MapBuffer([0u8; 72]);
        let map = Tagged::<Map>::from_heap_address(std::ptr::addr_of_mut!(buf.0) as usize);
        // SAFETY: карта внутри валидного выровненного буфера.
        unsafe {
            set_elements_kind(map, ElementsKind::PackedElements);
            let mut state = MapUpdaterState::new(map);
            assert_eq!(state.phase(), MapUpdaterPhase::Initialized);
            assert_eq!(state.new_elements_kind(), ElementsKind::PackedElements);
            assert!(state.is_transitionable_fast_elements_kind());
            assert_eq!(state.old_nof(), 0);
            assert_eq!(state.modified_descriptor(), K_NOT_FOUND_DESCRIPTOR);
            assert!(!state.has_integrity_level_transition());
            reconfigure_elements_kind_of(&mut state, ElementsKind::DictionaryElements);
            assert_eq!(state.new_elements_kind(), ElementsKind::DictionaryElements);
            assert!(!state.is_transitionable_fast_elements_kind());
            assert_eq!(map_elements_kind(map), ElementsKind::PackedElements);
        }
    }

    /// Проверяет ChangeInstanceType запрос с дискриминантами вызывающего слоя.
    #[test]
    fn change_instance_type_request() {
        let mut buf = MapBuffer([0u8; 72]);
        let map = Tagged::<Map>::from_heap_address(std::ptr::addr_of_mut!(buf.0) as usize);
        // SAFETY: карта внутри валидного выровненного буфера.
        unsafe {
            super::super::map::set_instance_type(map, 0x1234);
            let mut state = MapUpdaterState::new(map);
            assert_eq!(state.new_instance_type(), 0x1234);
            let requested = change_instance_type_typed_array_detaching_of(&mut state, 0x1234, 0x1235);
            assert_eq!(requested, 0x1235);
            assert_eq!(state.new_instance_type(), 0x1235);
            assert_eq!(state.phase(), MapUpdaterPhase::Initialized);
        }
    }

    /// Проверяет панику ChangeInstanceType при несовпадении старого типа (CHECK оригинала).
    #[test]
    #[should_panic]
    fn change_instance_type_mismatch_panics() {
        let mut buf = MapBuffer([0u8; 72]);
        let map = Tagged::<Map>::from_heap_address(std::ptr::addr_of_mut!(buf.0) as usize);
        // SAFETY: карта валидна; паника ожидаема по CHECK оригинала.
        unsafe {
            super::super::map::set_instance_type(map, 0x1234);
            let mut state = MapUpdaterState::new(map);
            let _ = change_instance_type_typed_array_detaching_of(&mut state, 0x9999, 0x1235);
        }
    }

    /// Проверяет precondition UpdateImpl: без изменений нужна deprecated карта.
    #[test]
    fn update_precondition_requires_deprecated() {
        let mut buf = MapBuffer([0u8; 72]);
        let map = Tagged::<Map>::from_heap_address(std::ptr::addr_of_mut!(buf.0) as usize);
        // SAFETY: карта внутри валидного выровненного буфера.
        unsafe {
            set_elements_kind(map, ElementsKind::PackedSmiElements);
            let state = MapUpdaterState::new(map);
            assert!(!update_precondition_holds_of(&state));
            super::super::map_bits::set_is_deprecated(map, true);
            assert!(update_precondition_holds_of(&state));
        }
    }
}
