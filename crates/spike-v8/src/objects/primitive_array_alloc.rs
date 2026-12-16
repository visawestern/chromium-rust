//! `PrimitiveArrayBase::Allocate` и `FromAddressOfFirstElement`
//! (fixed-primitive-array-inl.h) эталона R0 поверх factory_alloc раунда 233.
//!
//! Вход: длина, максимум длины, вид выравнивания и SizeFor вызывающего
//! подтипа (FixedArray/FixedDoubleArray).
//! Выход: план аллокации (размер, выравнивание, режим барьера карты,
//! очистка padding) и адрес объекта из адреса первого элемента.
//! Зависимости: kHeapObjectTag порта.
//! Побочные эффекты: нет; паника при DCHECK.
//! Безопасности: unsafe нет (адреса как значения).


use super::lab_alloc::AllocationAlignment;
use super::tagged_field::WriteBarrierMode;

/// Тег heap-объекта на x64-цели.
pub const K_HEAP_OBJECT_TAG: usize = 1;

/// План PrimitiveArrayBase::Allocate.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct PrimitiveArrayAllocatePlan {
    /// Длина массива.
    pub length: u32,
    /// Размер в байтах (SizeFor подтипа).
    pub size: i32,
    /// Выравнивание аллокации.
    pub alignment: AllocationAlignment,
    /// Режим барьера записи карты после аллокации.
    pub map_write_mode: WriteBarrierMode,
    /// Очищать optional padding (TAGGED_SIZE_8_BYTES).
    pub clear_optional_padding: bool,
}

/// Allocate эталона: длина не выше максимума (DCHECK_LE как assert), размер
/// SizeFor подтипа, карта RO корня пишется без барьера, длина и padding.
pub fn primitive_array_allocate_plan_of<S: Fn(u32) -> i32>(
    length: u32,
    max_length: u32,
    alignment: AllocationAlignment,
    size_for: &S,
) -> PrimitiveArrayAllocatePlan {
    assert!(length <= max_length, "PrimitiveArrayBase::Allocate: длина не выше максимума");
    PrimitiveArrayAllocatePlan {
        length,
        size: size_for(length),
        alignment,
        map_write_mode: WriteBarrierMode::SkipWriteBarrier,
        clear_optional_padding: true,
    }
}

/// FromAddressOfFirstElement эталона: адрес минус OFFSET_OF_DATA_START(D)
/// плюс тег объекта; адрес обязан быть выровнен по слову
/// (DCHECK_TAG_ALIGNED как assert).
pub fn from_address_of_first_element_of(address: usize, offset_of_data_start: usize) -> usize {
    assert_eq!(address % 8, 0, "FromAddressOfFirstElement: адрес выровнен по слову");
    address - offset_of_data_start + K_HEAP_OBJECT_TAG
}

#[cfg(test)]
mod tests {
    use super::super::fixed_array::size_for;
    use super::super::lab_alloc::AllocationAlignment;
    use super::super::primitive_array_alloc::*;
    use super::super::tagged_field::WriteBarrierMode;

    /// Проверяет план аллокации примитивного массива.
    #[test]
    fn allocate_plan() {
        let size_of = |length: u32| size_for(length as i32);
        let plan = primitive_array_allocate_plan_of(3, 1_000_000, AllocationAlignment::TaggedAligned, &size_of);
        assert_eq!(plan.length, 3);
        assert_eq!(plan.size, size_for(3));
        assert_eq!(plan.alignment, AllocationAlignment::TaggedAligned);
        assert_eq!(plan.map_write_mode, WriteBarrierMode::SkipWriteBarrier);
        assert!(plan.clear_optional_padding);
        // Нулевая длина разрешена (не все подтипы каноничны).
        let zero = primitive_array_allocate_plan_of(0, 10, AllocationAlignment::DoubleAligned, &size_of);
        assert_eq!(zero.length, 0);
        assert_eq!(zero.size, size_for(0));
    }

    /// Проверяет панику длины сверх максимума (DCHECK_LE).
    #[test]
    #[should_panic]
    fn over_max_panics() {
        let size_of = |length: u32| size_for(length as i32);
        let _ = primitive_array_allocate_plan_of(11, 10, AllocationAlignment::TaggedAligned, &size_of);
    }

    /// Проверяет адрес объекта из адреса первого элемента.
    #[test]
    fn from_address_of_first_element() {
        assert_eq!(from_address_of_first_element_of(0x1010, 16), 0x1010 - 16 + 1);
        assert_eq!(from_address_of_first_element_of(0x1008, 8), 0x1008 - 8 + 1);
    }

    /// Проверяет панику невыровненного адреса (DCHECK_TAG_ALIGNED).
    #[test]
    #[should_panic]
    fn unaligned_address_panics() {
        let _ = from_address_of_first_element_of(0x1004, 16);
    }
}
