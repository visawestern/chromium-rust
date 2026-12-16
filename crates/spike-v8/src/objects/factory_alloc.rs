//! Проверки размеров фабричных аллокаций из `AllocateRawFixedArray`,
//! `AllocateRawWeakArrayList`, `NewFixedArrayWithHoles/Zeroes` и
//! `AllocateRawArray` (factory-base.cc) эталона R0.
//!
//! Вход: длины/ёмкости вызывающего слоя и максимальный размер обычного
//! объекта кучи.
//! Выход: размеры сырых массивов, маршруты аллокации и признак marking
//! progress bar.
//! Зависимости: `size_for` FixedArray, `size_for_capacity` WeakArrayList
//! и kMaxLength порта.
//! Побочные эффекты: нет; паника как fatal оригинала.
//! Безопасности: unsafe нет.


use super::fixed_array::size_for as fixed_array_size_for;
use super::fixed_array_base::K_MAX_REGULAR_HEAP_OBJECT_SIZE;
use super::fixed_array_new::K_FIXED_ARRAY_MAX_LENGTH;
use super::weak_array_list::{size_for_capacity as weak_array_list_size_for_capacity, K_WEAK_ARRAY_LIST_MAX_CAPACITY};

/// AllocateRawFixedArray: длина сверх kMaxLength фатальна (assert),
/// иначе размер FixedArray.
pub fn allocate_raw_fixed_array_size_of(length: u32) -> i32 {
    assert!(length <= K_FIXED_ARRAY_MAX_LENGTH, "AllocateRawFixedArray: недопустимый размер {length}");
    fixed_array_size_for(length as i32)
}

/// AllocateRawWeakArrayList: ёмкость сверх максимума фатальна (assert),
/// иначе размер WeakArrayList.
pub fn allocate_raw_weak_array_list_size_of(capacity: u32) -> i32 {
    assert!(capacity <= K_WEAK_ARRAY_LIST_MAX_CAPACITY, "AllocateRawWeakArrayList: недопустимый размер {capacity}");
    weak_array_list_size_for_capacity(capacity as i32)
}

/// Маршрут аллокации FixedArray при известной длине.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum FixedArrayAllocRoute {
    /// Нулевая длина: канонический пустой массив корней.
    EmptyFixedArray,
    /// Аллокация с размером в байтах.
    Allocate {
        /// Размер сырого массива.
        size: i32,
    },
}

/// NewFixedArrayWithHoles: ноль даёт пустой массив, иначе аллокация.
pub fn new_fixed_array_with_holes_route_of(length: u32) -> FixedArrayAllocRoute {
    if length == 0 {
        return FixedArrayAllocRoute::EmptyFixedArray;
    }
    FixedArrayAllocRoute::Allocate {
        size: allocate_raw_fixed_array_size_of(length),
    }
}

/// NewFixedArrayWithZeroes: ноль даёт пустой массив, сверх kMaxLength
/// фатальная ошибка (assert), иначе аллокация.
pub fn new_fixed_array_with_zeroes_route_of(length: u32) -> FixedArrayAllocRoute {
    if length == 0 {
        return FixedArrayAllocRoute::EmptyFixedArray;
    }
    assert!(length <= K_FIXED_ARRAY_MAX_LENGTH, "NewFixedArrayWithZeroes: недопустимый размер {length}");
    FixedArrayAllocRoute::Allocate {
        size: allocate_raw_fixed_array_size_of(length),
    }
}

/// AllocateRawArray: marking progress bar включается для объекта больше
/// максимального обычного размера при включённом флаге.
pub const fn needs_marking_progress_bar_of(size: i32, max_regular_heap_object_size: i32, use_marking_progress_bar: bool) -> bool {
    size > max_regular_heap_object_size && use_marking_progress_bar
}

/// Максимальный размер обычного объекта порта для вызывающих по умолчанию.
pub const K_DEFAULT_MAX_REGULAR_HEAP_OBJECT_SIZE: i32 = K_MAX_REGULAR_HEAP_OBJECT_SIZE;

#[cfg(test)]
mod tests {
    use super::super::factory_alloc::*;
    use super::super::fixed_array_base::K_MAX_REGULAR_HEAP_OBJECT_SIZE;
    use super::super::fixed_array_new::K_FIXED_ARRAY_MAX_LENGTH;
    use super::super::weak_array_list::K_WEAK_ARRAY_LIST_MAX_CAPACITY;

    /// Проверяет размер сырого FixedArray и границу kMaxLength.
    #[test]
    fn fixed_array_raw_size() {
        assert_eq!(allocate_raw_fixed_array_size_of(0), 16);
        assert_eq!(allocate_raw_fixed_array_size_of(2), 32);
        assert_eq!(allocate_raw_fixed_array_size_of(K_FIXED_ARRAY_MAX_LENGTH), 16 + (K_FIXED_ARRAY_MAX_LENGTH as i32) * 8);
    }

    /// Проверяет панику длины сверх kMaxLength (fatal оригинала).
    #[test]
    #[should_panic]
    fn fixed_array_over_max_panics() {
        let _ = allocate_raw_fixed_array_size_of(K_FIXED_ARRAY_MAX_LENGTH + 1);
    }

    /// Проверяет размер сырого WeakArrayList и границу ёмкости.
    #[test]
    fn weak_array_list_raw_size() {
        assert_eq!(allocate_raw_weak_array_list_size_of(0), 16);
        assert_eq!(allocate_raw_weak_array_list_size_of(2), 32);
        assert_eq!(allocate_raw_weak_array_list_size_of(K_WEAK_ARRAY_LIST_MAX_CAPACITY), 16 + (K_WEAK_ARRAY_LIST_MAX_CAPACITY as i32) * 8);
    }

    /// Проверяет панику ёмкости сверх максимума (fatal оригинала).
    #[test]
    #[should_panic]
    fn weak_array_list_over_max_panics() {
        let _ = allocate_raw_weak_array_list_size_of(K_WEAK_ARRAY_LIST_MAX_CAPACITY + 1);
    }

    /// Проверяет маршруты нулевой длины NewFixedArrayWithHoles/Zeroes.
    #[test]
    fn zero_length_routes() {
        assert_eq!(new_fixed_array_with_zeroes_route_of(0), FixedArrayAllocRoute::EmptyFixedArray);
        assert_eq!(
            new_fixed_array_with_zeroes_route_of(3),
            FixedArrayAllocRoute::Allocate { size: 40 }
        );
        assert_eq!(new_fixed_array_with_holes_route_of(0), FixedArrayAllocRoute::EmptyFixedArray);
        assert_eq!(
            new_fixed_array_with_holes_route_of(2),
            FixedArrayAllocRoute::Allocate { size: 32 }
        );
    }

    /// Проверяет панику размера сверх kMaxLength в маршруте zeroes (fatal оригинала).
    #[test]
    #[should_panic]
    fn zeroes_over_max_panics() {
        let _ = new_fixed_array_with_zeroes_route_of(K_FIXED_ARRAY_MAX_LENGTH + 1);
    }

    /// Проверяет включение marking progress bar для большого объекта.
    #[test]
    fn marking_progress_bar() {
        assert!(needs_marking_progress_bar_of(K_MAX_REGULAR_HEAP_OBJECT_SIZE + 1, K_MAX_REGULAR_HEAP_OBJECT_SIZE, true));
        assert!(!needs_marking_progress_bar_of(K_MAX_REGULAR_HEAP_OBJECT_SIZE + 1, K_MAX_REGULAR_HEAP_OBJECT_SIZE, false));
        assert!(!needs_marking_progress_bar_of(K_MAX_REGULAR_HEAP_OBJECT_SIZE, K_MAX_REGULAR_HEAP_OBJECT_SIZE, true));
    }
}
