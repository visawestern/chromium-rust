//! `ReadOnlySpace::TryAllocateLinearlyAligned` и `AllocateRawAligned`
//! (read-only-spaces.cc) эталона R0 поверх арифметики LAB раунда 236.
//!
//! Вход: вершина/предел области вызывающего слоя, размер и вид
//! выравнивания; колбэк обеспечения места.
//! Выход: адрес объекта, новая вершина, занятый размер и filler;
//! либо отказ первой попытки.
//! Зависимости: [`super::lab_alloc`].
//! Побочные эффекты: изменяет область и вызывает обеспечение места.
//! Безопасности: unsafe нет (адреса как значения).


use super::lab_alloc::{align_to_allocation_alignment_of, get_fill_to_align_of, AllocationAlignment};
use super::allocator_slow::get_maximum_fill_to_align_of;

/// Линейная область read-only пространства.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct RoLinearArea {
    /// Текущая вершина.
    pub top: usize,
    /// Предел.
    pub limit: usize,
}

/// Результат линейной аллокации.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct RoAllocateResult {
    /// Адрес объекта после filler-а.
    pub object_address: usize,
    /// Новая вершина.
    pub new_top: usize,
    /// Занятые байты (filler плюс размер).
    pub allocated_size: u32,
    /// Размер filler-а перед объектом.
    pub filler_size: u32,
}

/// TryAllocateLinearlyAligned эталона: выровненный размер и filler,
/// проверка предела, сдвиг вершины и адрес объекта после filler-а;
/// при нехватке отказа без изменения вершины.
pub fn try_allocate_linearly_aligned_of(
    area: &mut RoLinearArea,
    size_in_bytes: u32,
    alignment: AllocationAlignment,
) -> Option<RoAllocateResult> {
    let size = align_to_allocation_alignment_of(size_in_bytes);
    let filler_size = get_fill_to_align_of(area.top, alignment);
    let new_top = area.top + filler_size as usize + size as usize;
    if new_top > area.limit {
        return None;
    }
    let object_address = area.top + filler_size as usize;
    area.top = new_top;
    Some(RoAllocateResult {
        object_address,
        new_top,
        allocated_size: filler_size + size,
        filler_size,
    })
}

/// Размер обеспечения места: выровненный размер плюс максимальный filler.
pub fn ensure_size_for_aligned_of(size_in_bytes: u32, alignment: AllocationAlignment) -> u32 {
    align_to_allocation_alignment_of(size_in_bytes) + get_maximum_fill_to_align_of(alignment)
}

/// AllocateRawAligned эталона: первая попытка, при отказе обеспечение
/// места под худший filler и повторная попытка с CHECK успеха.
pub fn allocate_raw_aligned_of<E: FnMut(&mut RoLinearArea, u32)>(
    area: &mut RoLinearArea,
    size_in_bytes: u32,
    alignment: AllocationAlignment,
    ensure_space: &mut E,
) -> Option<RoAllocateResult> {
    if let Some(result) = try_allocate_linearly_aligned_of(area, size_in_bytes, alignment) {
        return Some(result);
    }
    let ensure_size = ensure_size_for_aligned_of(size_in_bytes, alignment);
    ensure_space(area, ensure_size);
    let result = try_allocate_linearly_aligned_of(area, size_in_bytes, alignment);
    assert!(result.is_some(), "AllocateRawAligned: после обеспечения места аллокация обязана пройти");
    result
}

#[cfg(test)]
mod tests {
    use super::super::lab_alloc::AllocationAlignment;
    use super::super::read_only_alloc::*;
    use std::cell::Cell;

    /// Область с вершиной и пределом.
    fn area(top: usize, limit: usize) -> RoLinearArea {
        RoLinearArea { top, limit }
    }

    /// Проверяет успешную линейную аллокацию без filler-а.
    #[test]
    fn linear_allocate_no_filler() {
        let mut a = area(0x1000, 0x1020);
        let result = try_allocate_linearly_aligned_of(&mut a, 8, AllocationAlignment::DoubleAligned).unwrap();
        assert_eq!(result.filler_size, 0);
        assert_eq!(result.allocated_size, 8);
        assert_eq!(result.object_address, 0x1000);
        assert_eq!(result.new_top, 0x1008);
        assert_eq!(a.top, 0x1008);
    }

    /// Проверяет аллокацию с filler-ом на невыровненной вершине.
    #[test]
    fn linear_allocate_with_filler() {
        let mut a = area(0x1004, 0x1020);
        let result = try_allocate_linearly_aligned_of(&mut a, 8, AllocationAlignment::DoubleAligned).unwrap();
        assert_eq!(result.filler_size, 8);
        assert_eq!(result.allocated_size, 16);
        assert_eq!(result.object_address, 0x100C);
        assert_eq!(a.top, 0x1014);
    }

    /// Проверяет отказ без изменения вершины.
    #[test]
    fn linear_allocate_failure() {
        let mut a = area(0x1004, 0x1010);
        assert_eq!(try_allocate_linearly_aligned_of(&mut a, 8, AllocationAlignment::DoubleAligned), None);
        assert_eq!(a.top, 0x1004);
    }

    /// Проверяет размер обеспечения места с худшим filler-ом.
    #[test]
    fn ensure_size() {
        assert_eq!(ensure_size_for_aligned_of(8, AllocationAlignment::DoubleAligned), 16);
        assert_eq!(ensure_size_for_aligned_of(8, AllocationAlignment::TaggedAligned), 8);
        assert_eq!(ensure_size_for_aligned_of(5, AllocationAlignment::TaggedAligned), 8);
    }

    /// Проверяет повторную попытку после обеспечения места.
    #[test]
    fn allocate_with_retry() {
        let mut a = area(0x1004, 0x1010);
        let requested = Cell::new(0u32);
        let mut ensure = |area: &mut RoLinearArea, size: u32| {
            requested.set(size);
            area.limit = 0x1020;
        };
        let result = allocate_raw_aligned_of(&mut a, 8, AllocationAlignment::DoubleAligned, &mut ensure).unwrap();
        assert_eq!(requested.get(), 16);
        assert_eq!(result.object_address, 0x100C);
        assert_eq!(a.top, 0x1014);
    }

    /// Проверяет панику, если и после обеспечения места аллокация невозможна (CHECK).
    #[test]
    #[should_panic]
    fn allocate_retry_check_panics() {
        let mut a = area(0x1004, 0x1010);
        let mut ensure = |_area: &mut RoLinearArea, _size: u32| {};
        let _ = allocate_raw_aligned_of(&mut a, 8, AllocationAlignment::DoubleAligned, &mut ensure);
    }
}
