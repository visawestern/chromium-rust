//! Арифметика LinearAllocationArea и быстрых путей аллокатора из
//! `linear-allocation-area.h` и `main-allocator-inl.h` эталона R0.
//!
//! Вход: start/top/limit области выделения, размеры и вид выравнивания.
//! Выход: выровненный размер, новое состояние top/start, адрес объекта
//! и filler.
//! Зависимости: нет.
//! Побочные эффекты: изменяет предоставленное состояние области.
//! Безопасности: unsafe нет (адреса как значения, без разыменования).


/// kObjectAlignment целевой платформы.
pub const K_OBJECT_ALIGNMENT: u32 = 8;
/// kDoubleSize целевой платформы.
pub const K_DOUBLE_SIZE: u32 = 8;
/// kDoubleAlignmentMask = kDoubleSize − 1.
pub const K_DOUBLE_ALIGNMENT_MASK: u32 = K_DOUBLE_SIZE - 1;

/// Состояние LinearAllocationArea: начало области, вершина и предел.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct LinearAllocationArea {
    /// Начало текущей области.
    pub start: usize,
    /// Текущая вершина.
    pub top: usize,
    /// Предел области.
    pub limit: usize,
}

/// Вид выравнивания AllocationAlignment эталона.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum AllocationAlignment {
    /// Обычное тегированное выравнивание.
    TaggedAligned,
    /// Double выровнен.
    DoubleAligned,
    /// Double не выровнен.
    DoubleUnaligned,
}

/// ALIGN_TO_ALLOCATION_ALIGNMENT: округление вверх к kObjectAlignment.
pub const fn align_to_allocation_alignment_of(size: u32) -> u32 {
    (size + K_OBJECT_ALIGNMENT - 1) & !(K_OBJECT_ALIGNMENT - 1)
}

/// CanIncrementTop: top плюс байты не выше предела.
pub const fn can_increment_top_of(top: usize, limit: usize, bytes: usize) -> bool {
    top + bytes <= limit
}

/// IncrementTop: новая вершина (старая возвращается вызывающему).
pub const fn increment_top_of(top: usize, bytes: usize) -> usize {
    top + bytes
}

/// DecrementTopIfAdjacent: если новая вершина плюс байты равна текущей,
/// вершина откатывается, а начало не выше новой вершины; иначе None.
pub const fn decrement_top_if_adjacent_of(start: usize, top: usize, new_top: usize, bytes: usize) -> Option<(usize, usize)> {
    if new_top + bytes == top {
        let new_start = if start > new_top { new_top } else { start };
        Some((new_top, new_start))
    } else {
        None
    }
}

/// GetFillToAlign: filler до double-выравнивания объекта. Ветка 8GB-сжатия
/// указателей в целевой конфигурации порта (без сжатия) отсутствует.
pub const fn get_fill_to_align_of(address: usize, alignment: AllocationAlignment) -> u32 {
    match alignment {
        AllocationAlignment::DoubleAligned => {
            if address & K_DOUBLE_ALIGNMENT_MASK as usize != 0 {
                8
            } else {
                0
            }
        }
        AllocationAlignment::DoubleUnaligned => {
            if address & K_DOUBLE_ALIGNMENT_MASK as usize == 0 {
                K_DOUBLE_SIZE - 8
            } else {
                0
            }
        }
        AllocationAlignment::TaggedAligned => 0,
    }
}

/// AllocateFastUnaligned: выравнивание размера, проверка места,
/// сдвиг вершины; адрес объекта.
pub fn allocate_fast_unaligned_of(area: &mut LinearAllocationArea, size_in_bytes: u32) -> Option<usize> {
    let aligned = align_to_allocation_alignment_of(size_in_bytes) as usize;
    if !can_increment_top_of(area.top, area.limit, aligned) {
        return None;
    }
    let object_address = area.top;
    area.top = increment_top_of(area.top, aligned);
    Some(object_address)
}

/// Результат AllocateFastAligned.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct FastAlignedResult {
    /// Адрес объекта после filler-а.
    pub object_address: usize,
    /// Выровненный размер (размер плюс filler).
    pub aligned_size: u32,
    /// Размер filler-а перед объектом.
    pub filler_size: u32,
}

/// AllocateFastAligned: filler до выравнивания, проверка места,
/// сдвиг вершины на выровненный размер и адрес объекта после filler-а.
pub fn allocate_fast_aligned_of(
    area: &mut LinearAllocationArea,
    size_in_bytes: u32,
    alignment: AllocationAlignment,
) -> Option<FastAlignedResult> {
    let filler_size = get_fill_to_align_of(area.top, alignment);
    let aligned_size = size_in_bytes + filler_size;
    if !can_increment_top_of(area.top, area.limit, aligned_size as usize) {
        return None;
    }
    let old_top = area.top;
    area.top = increment_top_of(area.top, aligned_size as usize);
    Some(FastAlignedResult {
        object_address: old_top + filler_size as usize,
        aligned_size,
        filler_size,
    })
}

#[cfg(test)]
mod tests {
    use super::super::lab_alloc::*;

    /// Новая область выделения с заданными адресами.
    fn area(top: usize, limit: usize) -> LinearAllocationArea {
        LinearAllocationArea { start: top, top, limit }
    }

    /// Проверяет выравнивание размера к kObjectAlignment.
    #[test]
    fn align_size() {
        assert_eq!(align_to_allocation_alignment_of(0), 0);
        assert_eq!(align_to_allocation_alignment_of(1), 8);
        assert_eq!(align_to_allocation_alignment_of(8), 8);
        assert_eq!(align_to_allocation_alignment_of(9), 16);
        assert_eq!(K_OBJECT_ALIGNMENT, 8);
    }

    /// Проверяет CanIncrementTop/IncrementTop.
    #[test]
    fn top_arithmetic() {
        assert!(can_increment_top_of(100, 120, 20));
        assert!(!can_increment_top_of(100, 120, 21));
        assert_eq!(increment_top_of(100, 20), 120);
    }

    /// Проверяет DecrementTopIfAdjacent с откатом start.
    #[test]
    fn decrement_adjacent() {
        assert_eq!(decrement_top_if_adjacent_of(90, 120, 100, 20), Some((100, 90)));
        assert_eq!(decrement_top_if_adjacent_of(90, 120, 100, 19), None);
        // Новый top ниже start: start сбрасывается на top.
        assert_eq!(decrement_top_if_adjacent_of(110, 120, 100, 20), Some((100, 100)));
        assert_eq!(decrement_top_if_adjacent_of(100, 120, 100, 20), Some((100, 100)));
    }

    /// Проверяет GetFillToAlign для видов выравнивания.
    #[test]
    fn fill_to_align() {
        assert_eq!(get_fill_to_align_of(0x1000, AllocationAlignment::TaggedAligned), 0);
        assert_eq!(get_fill_to_align_of(0x1000, AllocationAlignment::DoubleAligned), 0);
        assert_eq!(get_fill_to_align_of(0x1004, AllocationAlignment::DoubleAligned), 8);
        // На 64-битной цели без сжатия kDoubleSize − kTaggedSize = 0.
        assert_eq!(get_fill_to_align_of(0x1000, AllocationAlignment::DoubleUnaligned), 0);
        assert_eq!(get_fill_to_align_of(0x1004, AllocationAlignment::DoubleUnaligned), 0);
    }

    /// Проверяет быстрое невыровненное выделение и отказ при нехватке места.
    #[test]
    fn fast_unaligned() {
        let mut lab = area(100, 200);
        assert_eq!(allocate_fast_unaligned_of(&mut lab, 5), Some(100));
        assert_eq!(lab.top, 108);
        let mut small = area(100, 105);
        assert_eq!(allocate_fast_unaligned_of(&mut small, 5), None);
        assert_eq!(small.top, 100);
    }

    /// Проверяет быстрое выровненное выделение с filler-ом.
    #[test]
    fn fast_aligned() {
        let mut lab = area(0x1000, 0x1020);
        let result = allocate_fast_aligned_of(&mut lab, 8, AllocationAlignment::DoubleUnaligned).unwrap();
        assert_eq!(result.filler_size, 0);
        assert_eq!(result.aligned_size, 8);
        assert_eq!(result.object_address, 0x1000);
        assert_eq!(lab.top, 0x1008);
        // Невыровненная вершина: filler 8 и объект после него.
        let mut unaligned = area(0x1004, 0x1020);
        let result = allocate_fast_aligned_of(&mut unaligned, 8, AllocationAlignment::DoubleAligned).unwrap();
        assert_eq!(result.filler_size, 8);
        assert_eq!(result.aligned_size, 16);
        assert_eq!(result.object_address, 0x100C);
        assert_eq!(unaligned.top, 0x1014);
        // Нехватка места с учётом filler-а.
        let mut small = area(0x1004, 0x1010);
        assert_eq!(allocate_fast_aligned_of(&mut small, 8, AllocationAlignment::DoubleAligned), None);
        assert_eq!(small.top, 0x1004);
    }
}
