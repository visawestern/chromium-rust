//! Порт `DependentCode` из `v8/src/objects/dependent-code.h` эталона R0:
//! представления записей зависимого кода поверх WeakArrayList.
//!
//! Соответствие имён: `DependencyGroup` → [`DependencyGroup`],
//! `DependencyGroups` → [`DependencyGroups`], `kSlotsPerEntry` →
//! [`K_SLOTS_PER_ENTRY`], `kCodeSlotOffset`/`kGroupsSlotOffset` →
//! [`K_CODE_SLOT_OFFSET`]/[`K_GROUPS_SLOT_OFFSET`], `DependencyGroupName`
//! → [`DependencyGroup::name`]. Запись: слот кода (weak) и слот групп
//! Smi. Установка зависимостей, деоптимизация и компакция требуют
//! isolate/кучи и не переносятся здесь; LazyDeoptimizeReason — слой
//! деоптимизации, имена групп взяты из dependent-code.cc оригинала.

use super::smi::from_int;
use super::tagged::{DependentCode, MaybeObject, Object, Smi, Tagged};
use super::tagged_field::{WriteBarrierHook, WriteBarrierMode};
use super::weak_array_list::{get, length, set, set_smi};

/// Группа зависимостей кода (DependencyGroup в эталоне, биты 0..10).
#[repr(u32)]
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum DependencyGroup {
    /// Код с внедрённой сменой карты.
    Transition = 1 << 0,
    /// Код без runtime-проверок прототипа.
    PrototypeCheck = 1 << 1,
    /// Код зависит от неизменности property cell.
    PropertyCellChanged = 1 << 2,
    /// Код зависит от типа поля.
    FieldType = 1 << 3,
    /// Код зависит от константности поля.
    FieldConst = 1 << 4,
    /// Код зависит от представления поля.
    FieldRepresentation = 1 << 5,
    /// Код зависит от начальной карты конструктора.
    InitialMapChanged = 1 << 6,
    /// Код зависит от информации о tenure в AllocationSite.
    AllocationSiteTenuringChanged = 1 << 7,
    /// Код зависит от информации о переходе элементов в AllocationSite.
    AllocationSiteTransitionChanged = 1 << 8,
    /// Код зависит от слота контекста.
    ContextCellChanged = 1 << 9,
    /// Код зависит от пустого расширения контекста.
    EmptyContextExtension = 1 << 10,
}

impl DependencyGroup {
    /// Битовая маска одного значения группы.
    pub const fn value(self) -> u32 {
        self as u32
    }

    /// Имя группы как в dependent-code.cc оригинала.
    pub const fn name(self) -> &'static str {
        match self {
            DependencyGroup::Transition => "transition",
            DependencyGroup::PrototypeCheck => "prototype-check",
            DependencyGroup::PropertyCellChanged => "property-cell-changed",
            DependencyGroup::FieldConst => "field-const",
            DependencyGroup::FieldType => "field-type",
            DependencyGroup::FieldRepresentation => "field-representation",
            DependencyGroup::InitialMapChanged => "initial-map-changed",
            DependencyGroup::AllocationSiteTenuringChanged => "allocation-site-tenuring-changed",
            DependencyGroup::AllocationSiteTransitionChanged => "allocation-site-transition-changed",
            DependencyGroup::ContextCellChanged => "script-context-slot-property-changed",
            DependencyGroup::EmptyContextExtension => "empty-context-extension",
        }
    }
}

/// Биты групп зависимостей (DependencyGroups = Flags<u32> в эталоне).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Default)]
pub struct DependencyGroups {
    bits_: u32,
}

impl DependencyGroups {
    /// Пустой набор групп.
    pub const fn empty() -> Self {
        DependencyGroups { bits_: 0 }
    }

    /// Набор из сырых битов.
    pub const fn from_bits(bits_: u32) -> Self {
        DependencyGroups { bits_ }
    }

    /// Сырые биты набора.
    pub const fn bits(self) -> u32 {
        self.bits_
    }

    /// Содержит ли набор заданную группу.
    pub const fn is_set(self, group: DependencyGroup) -> bool {
        (self.bits_ & group.value()) != 0
    }

    /// Возвращает копию с добавленной группой.
    pub const fn with(self, group: DependencyGroup) -> Self {
        DependencyGroups { bits_: self.bits_ | group.value() }
    }
}

impl std::ops::BitOr for DependencyGroups {
    type Output = Self;
    /// Объединение наборов групп.
    fn bitor(self, rhs: Self) -> Self {
        DependencyGroups { bits_: self.bits_ | rhs.bits_ }
    }
}

impl std::ops::BitAnd for DependencyGroups {
    type Output = Self;
    /// Пересечение наборов групп.
    fn bitand(self, rhs: Self) -> Self {
        DependencyGroups { bits_: self.bits_ & rhs.bits_ }
    }
}

impl std::ops::Sub for DependencyGroups {
    type Output = Self;
    /// Разность наборов групп.
    fn sub(self, rhs: Self) -> Self {
        DependencyGroups { bits_: self.bits_ & !rhs.bits_ }
    }
}

/// Слотов на запись зависимого кода (code + groups).
pub const K_SLOTS_PER_ENTRY: u32 = 2;
/// Смещение слота кода внутри записи.
pub const K_CODE_SLOT_OFFSET: u32 = 0;
/// Смещение слота групп внутри записи.
pub const K_GROUPS_SLOT_OFFSET: u32 = 1;

/// Число записей зависимого кода (слоты длины списка / 2).
///
/// Вход: `deps`. Выход: число записей.
/// Зависимости: [`length`]. Побочные эффекты: нет.
///
/// # Safety
/// Объект обязан быть валидным DependentCode; требование безопасности.
pub unsafe fn entry_count(deps: Tagged<DependentCode>) -> u32 {
    // SAFETY: контракт функции — валидный зависимый код.
    unsafe {
        length(deps.unchecked_cast()).into_value() / K_SLOTS_PER_ENTRY
    }
}

/// Читает слабый код записи.
///
/// Вход: `deps`; `entry`. Выход: значение слота кода.
/// Зависимости: [`get`]. Побочные эффекты: нет.
///
/// # Safety
/// Объект обязан быть валидным DependentCode; требование безопасности.
pub unsafe fn get_code(deps: Tagged<DependentCode>, entry: u32) -> Tagged<MaybeObject> {
    // SAFETY: контракт функции — валидный зависимый код, запись в пределах.
    unsafe {
        get(deps.unchecked_cast(), entry * K_SLOTS_PER_ENTRY + K_CODE_SLOT_OFFSET)
    }
}

/// Читает группы записи из Smi-слота.
///
/// Вход: `deps`; `entry`. Выход: набор групп.
/// Зависимости: [`get`]. Побочные эффекты: нет.
///
/// # Safety
/// Объект обязан быть валидным DependentCode; требование безопасности.
pub unsafe fn get_groups(deps: Tagged<DependentCode>, entry: u32) -> DependencyGroups {
    // SAFETY: контракт функции — валидный зависимый код, запись в пределах.
    unsafe {
        let raw = get(deps.unchecked_cast(), entry * K_SLOTS_PER_ENTRY + K_GROUPS_SLOT_OFFSET);
        assert!(
            raw.unchecked_cast::<Object>().is_smi(),
            "get_groups: слот групп обязан быть Smi"
        );
        DependencyGroups::from_bits(raw.unchecked_cast::<Smi>().value() as u32)
    }
}

/// Записывает запись: код с барьером и группы Smi без барьера.
///
/// Вход: `deps`; `entry`; `code`; `groups`; `mode`; `barrier`. Выход: нет.
/// Зависимости: [`set`], [`set_smi`], [`from_int`]. Побочные эффекты: записывает оба слота.
///
/// # Safety
/// Объект обязан быть валидным изменяемым DependentCode; требование безопасности.
pub unsafe fn set_entry<B: WriteBarrierHook>(
    deps: Tagged<DependentCode>,
    entry: u32,
    code: Tagged<MaybeObject>,
    groups: DependencyGroups,
    mode: WriteBarrierMode,
    barrier: &mut B,
) {
    // SAFETY: контракт функции — валидный изменяемый зависимый код.
    unsafe {
        set(deps.unchecked_cast(), entry * K_SLOTS_PER_ENTRY + K_CODE_SLOT_OFFSET, code, mode, barrier);
        set_smi(
            deps.unchecked_cast(),
            entry * K_SLOTS_PER_ENTRY + K_GROUPS_SLOT_OFFSET,
            from_int(groups.bits() as i32),
        );
    }
}

#[cfg(test)]
mod tests {
    use super::super::dependent_code::*;
    use super::super::tagged::{DependentCode, MaybeObject, Tagged};
    use super::super::tagged_field::{NoWriteBarrier, RecordingBarrier, WriteBarrierMode};
    use super::super::weak_array_list::{set_capacity, set_length};

    /// Выровненный буфер зависимого кода на 2 записи (4 слота).
    #[repr(align(8))]
    struct DepBuffer([u8; 48]);

    /// Проверяет группы зависимостей, записи код/группы и счётчик записей.
    #[test]
    fn dependent_code_entries_and_groups() {
        assert_eq!(K_SLOTS_PER_ENTRY, 2);
        assert_eq!(K_CODE_SLOT_OFFSET, 0);
        assert_eq!(K_GROUPS_SLOT_OFFSET, 1);
        assert_eq!(DependencyGroup::Transition.value(), 1 << 0);
        assert_eq!(DependencyGroup::PrototypeCheck.value(), 1 << 1);
        assert_eq!(DependencyGroup::PropertyCellChanged.value(), 1 << 2);
        assert_eq!(DependencyGroup::FieldType.value(), 1 << 3);
        assert_eq!(DependencyGroup::FieldConst.value(), 1 << 4);
        assert_eq!(DependencyGroup::FieldRepresentation.value(), 1 << 5);
        assert_eq!(DependencyGroup::InitialMapChanged.value(), 1 << 6);
        assert_eq!(DependencyGroup::AllocationSiteTenuringChanged.value(), 1 << 7);
        assert_eq!(DependencyGroup::AllocationSiteTransitionChanged.value(), 1 << 8);
        assert_eq!(DependencyGroup::ContextCellChanged.value(), 1 << 9);
        assert_eq!(DependencyGroup::EmptyContextExtension.value(), 1 << 10);
        assert_eq!(DependencyGroup::Transition.name(), "transition");
        assert_eq!(DependencyGroup::ContextCellChanged.name(), "script-context-slot-property-changed");
        assert_eq!(DependencyGroup::EmptyContextExtension.name(), "empty-context-extension");
        let groups = DependencyGroups::empty()
            .with(DependencyGroup::Transition)
            .with(DependencyGroup::FieldType);
        assert!(groups.is_set(DependencyGroup::Transition));
        assert!(!groups.is_set(DependencyGroup::FieldConst));
        assert_eq!(groups.bits(), (1 << 0) | (1 << 3));
        let union = groups | DependencyGroups::from_bits(1 << 2);
        assert!(union.is_set(DependencyGroup::PropertyCellChanged));
        assert_eq!((union - groups).bits(), 1 << 2);
        assert_eq!((union & groups).bits(), groups.bits());
        let mut buf = DepBuffer([0u8; 48]);
        let base = std::ptr::addr_of_mut!(buf.0) as usize;
        let deps = Tagged::<DependentCode>::from_heap_address(base);
        let mut barrier = RecordingBarrier::default();
        // SAFETY: буфер зависимого кода валиден, ёмкость 4 слота.
        unsafe {
            set_capacity(deps.unchecked_cast(), 4);
            set_length(deps.unchecked_cast(), 4);
            set_entry(
                deps,
                0,
                Tagged::<MaybeObject>::from_raw(0x1003),
                groups,
                WriteBarrierMode::UpdateWriteBarrier,
                &mut barrier,
            );
            assert_eq!(barrier.calls, 1);
            set_entry(
                deps,
                1,
                Tagged::<MaybeObject>::from_raw(0x2001),
                DependencyGroups::empty().with(DependencyGroup::EmptyContextExtension),
                WriteBarrierMode::SkipWriteBarrier,
                &mut NoWriteBarrier,
            );
            assert_eq!(entry_count(deps), 2);
            assert_eq!(get_code(deps, 0).ptr(), 0x1003);
            assert_eq!(get_groups(deps, 0), groups);
            assert_eq!(get_code(deps, 1).ptr(), 0x2001);
            assert!(get_groups(deps, 1).is_set(DependencyGroup::EmptyContextExtension));
            assert_eq!(std::ptr::read((base + 16 + 8) as *const usize), (groups.bits() as usize) << 32);
        }
    }
}
