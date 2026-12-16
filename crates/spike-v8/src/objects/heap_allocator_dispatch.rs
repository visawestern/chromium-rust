//! Диспетчеризация `HeapAllocator::AllocateRaw`/`AllocateRawWith`
//! (heap-allocator-inl.h, globals.h) эталона R0 по пространствам кучи.
//!
//! Вход: тип аллокации, вид выравнивания, признак runtime origin,
//! writable read-only пространства, single generation флаг и результат
//! быстрой попытки.
//! Выход: выбранное пространство, эффективный тип, признак большого
//! объекта и маршрут быстрый/медленный.
//! Зависимости: [`super::lab_alloc`] вид выравнивания.
//! Побочные эффекты: нет; паника при DCHECK.
//! Безопасности: unsafe нет.


use super::lab_alloc::AllocationAlignment;

/// Тип аллокации (порядок globals.h эталона).
#[repr(u8)]
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum AllocationType {
    /// Новое пространство или NEW_LO_SPACE.
    Young = 0,
    /// OLD_SPACE или LO_SPACE.
    Old = 1,
    /// CODE_SPACE или CODE_LO_SPACE.
    Code = 2,
    /// Map в OLD_SPACE.
    Map = 3,
    /// RO_SPACE.
    ReadOnly = 4,
    /// OLD_SPACE общего пространства.
    SharedOld = 5,
    /// Map в OLD_SPACE общего пространства.
    SharedMap = 6,
    /// Trusted общее пространство.
    SharedTrusted = 7,
    /// TRUSTED_SPACE или TRUSTED_LO_SPACE.
    Trusted = 8,
}

impl AllocationType {
    /// Числовое значение типа.
    pub const fn value(self) -> u8 {
        self as u8
    }
}

/// Пространство кучи, выбираемое для регулярного объекта.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SpaceKind {
    /// Новое пространство.
    NewSpace,
    /// Старое пространство.
    OldSpace,
    /// Пространство кода.
    CodeSpace,
    /// Read-only пространство.
    ReadOnlySpace,
    /// Общее пространство.
    SharedSpace,
    /// Trusted пространство.
    TrustedSpace,
    /// Общее Trusted пространство.
    SharedTrustedSpace,
}

/// Выбор пространства по типу аллокации (switch AllocateRaw эталона).
pub const fn space_selection_of(allocation: AllocationType) -> SpaceKind {
    match allocation {
        AllocationType::Young => SpaceKind::NewSpace,
        AllocationType::Old | AllocationType::Map => SpaceKind::OldSpace,
        AllocationType::Code => SpaceKind::CodeSpace,
        AllocationType::ReadOnly => SpaceKind::ReadOnlySpace,
        AllocationType::SharedMap | AllocationType::SharedOld => SpaceKind::SharedSpace,
        AllocationType::Trusted => SpaceKind::TrustedSpace,
        AllocationType::SharedTrusted => SpaceKind::SharedTrustedSpace,
    }
}

/// Выбор пространства с DCHECK-ами веток эталона: Code только с tagged
/// выравниванием, ReadOnly только при writable пространстве и runtime origin.
pub fn space_selection_checks_of(
    allocation: AllocationType,
    alignment: AllocationAlignment,
    origin_is_runtime: bool,
    read_only_writable: bool,
) -> SpaceKind {
    if allocation == AllocationType::Code {
        assert_eq!(alignment, AllocationAlignment::TaggedAligned, "Code аллокация только с tagged выравниванием");
    }
    if allocation == AllocationType::ReadOnly {
        assert!(read_only_writable, "ReadOnly аллокация требует writable пространства");
        assert!(origin_is_runtime, "ReadOnly аллокация только из runtime origin");
    }
    space_selection_of(allocation)
}

/// Эффективный тип: молодая аллокация перенаправляется в старую при
/// single generation.
pub const fn effective_allocation_type_of(allocation: AllocationType, single_generation: bool) -> AllocationType {
    if single_generation && matches!(allocation, AllocationType::Young) {
        AllocationType::Old
    } else {
        allocation
    }
}

/// Большой ли объект: размер строго больше порога.
pub const fn is_large_object_of(size_in_bytes: usize, large_object_threshold: usize) -> bool {
    size_in_bytes > large_object_threshold
}

/// Маршрут AllocateRawWith после быстрой попытки.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum AllocateRawWithRoute {
    /// Быстрая попытка успешна в указанном пространстве.
    Fast {
        /// Пространство попытки.
        space: SpaceKind,
    },
    /// Медленный путь повтора/фейла.
    SlowPath,
}

/// AllocateRawWith: быстрый путь по пространству типа при успехе,
/// иначе медленный путь (политика retry/fail передаётся параметром режима
/// вызывающего).
pub const fn allocate_raw_with_route_of(allocation: AllocationType, fast_result_available: bool) -> AllocateRawWithRoute {
    if fast_result_available {
        AllocateRawWithRoute::Fast {
            space: space_selection_of(allocation),
        }
    } else {
        AllocateRawWithRoute::SlowPath
    }
}

#[cfg(test)]
mod tests {
    use super::super::heap_allocator_dispatch::*;
    use super::super::lab_alloc::AllocationAlignment;

    /// Проверяет выбор пространства по типу аллокации.
    #[test]
    fn space_selection() {
        assert_eq!(space_selection_of(AllocationType::Young), SpaceKind::NewSpace);
        assert_eq!(space_selection_of(AllocationType::Old), SpaceKind::OldSpace);
        assert_eq!(space_selection_of(AllocationType::Map), SpaceKind::OldSpace);
        assert_eq!(space_selection_of(AllocationType::Code), SpaceKind::CodeSpace);
        assert_eq!(space_selection_of(AllocationType::ReadOnly), SpaceKind::ReadOnlySpace);
        assert_eq!(space_selection_of(AllocationType::SharedMap), SpaceKind::SharedSpace);
        assert_eq!(space_selection_of(AllocationType::SharedOld), SpaceKind::SharedSpace);
        assert_eq!(space_selection_of(AllocationType::Trusted), SpaceKind::TrustedSpace);
        assert_eq!(space_selection_of(AllocationType::SharedTrusted), SpaceKind::SharedTrustedSpace);
    }

    /// Проверяет DCHECK-и веток: Code только tagged, ReadOnly только writable runtime.
    #[test]
    fn space_selection_checks() {
        assert_eq!(
            space_selection_checks_of(AllocationType::Code, AllocationAlignment::TaggedAligned, false, false),
            SpaceKind::CodeSpace
        );
        assert_eq!(
            space_selection_checks_of(AllocationType::ReadOnly, AllocationAlignment::TaggedAligned, true, true),
            SpaceKind::ReadOnlySpace
        );
        assert_eq!(
            space_selection_checks_of(AllocationType::Young, AllocationAlignment::DoubleAligned, false, false),
            SpaceKind::NewSpace
        );
    }

    /// Проверяет паники DCHECK Code не tagged и ReadOnly не writable/runtime.
    #[test]
    #[should_panic]
    fn code_double_aligned_panics() {
        let _ = space_selection_checks_of(AllocationType::Code, AllocationAlignment::DoubleAligned, false, false);
    }

    /// ReadOnly без writable падает по DCHECK оригинала.
    #[test]
    #[should_panic]
    fn read_only_not_writable_panics() {
        let _ = space_selection_checks_of(AllocationType::ReadOnly, AllocationAlignment::TaggedAligned, true, false);
    }

    /// ReadOnly без runtime origin падает по DCHECK оригинала.
    #[test]
    #[should_panic]
    fn read_only_not_runtime_panics() {
        let _ = space_selection_checks_of(AllocationType::ReadOnly, AllocationAlignment::TaggedAligned, false, true);
    }

    /// Проверяет перенаправление молодой аллокации при single generation.
    #[test]
    fn single_generation_redirect() {
        assert_eq!(effective_allocation_type_of(AllocationType::Young, true), AllocationType::Old);
        assert_eq!(effective_allocation_type_of(AllocationType::Young, false), AllocationType::Young);
        assert_eq!(effective_allocation_type_of(AllocationType::Code, true), AllocationType::Code);
    }

    /// Проверяет порог большого объекта (строго больше).
    #[test]
    fn large_object_threshold() {
        assert!(is_large_object_of(101, 100));
        assert!(!is_large_object_of(100, 100));
        assert!(!is_large_object_of(99, 100));
    }

    /// Проверяет маршрут AllocateRawWith: быстрый или медленный путь.
    #[test]
    fn allocate_raw_with_route() {
        assert_eq!(
            allocate_raw_with_route_of(AllocationType::Young, true),
            AllocateRawWithRoute::Fast { space: SpaceKind::NewSpace }
        );
        assert_eq!(allocate_raw_with_route_of(AllocationType::Old, true), AllocateRawWithRoute::Fast { space: SpaceKind::OldSpace });
        assert_eq!(allocate_raw_with_route_of(AllocationType::Code, false), AllocateRawWithRoute::SlowPath);
    }
}
