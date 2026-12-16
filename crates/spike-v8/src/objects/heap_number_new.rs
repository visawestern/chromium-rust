//! `FactoryBase::NewHeapNumber` и инициализация значения HeapNumber
//! (factory-base.cc, objects-inl.h, globals.h) эталона R0 поверх
//! портированного heap_number.
//!
//! Вход: флаг выравнивания аллокации, максимальный размер обычного
//! объекта, вид начального значения.
//! Выход: вид выравнивания, проверка размера, режим барьера immortal map,
//! биты и записанное значение.
//! Зависимости: [`super::heap_number`] и [`super::lab_alloc`].
//! Побочные эффекты: записывает значение предоставленного HeapNumber.
//! Безопасности: unsafe функция записи требует валидный HeapNumber.


use super::heap_number::{set_value, set_value_as_bits, K_HEAP_NUMBER_SIZE, K_HOLE_NAN};
use super::lab_alloc::AllocationAlignment;
use super::tagged::{HeapNumber, Tagged};
use super::tagged_field::WriteBarrierMode;

/// USE_ALLOCATION_ALIGNMENT_HEAP_NUMBER_BOOL эталона R0 (globals.h).
pub const K_USE_ALLOCATION_ALIGNMENT_HEAP_NUMBER: bool = false;
/// Режим барьера записи карты immortal-объекта (SetMapAfterAllocation SKIP).
pub const K_IMMORTAL_MAP_WRITE_BARRIER: WriteBarrierMode = WriteBarrierMode::SkipWriteBarrier;

/// Врид выравнивания NewHeapNumber: double-unaligned при включённом флаге,
/// иначе tagged.
pub const fn heap_number_new_alignment_of(use_allocation_alignment: bool) -> AllocationAlignment {
    if use_allocation_alignment {
        AllocationAlignment::DoubleUnaligned
    } else {
        AllocationAlignment::TaggedAligned
    }
}

/// static_assert sizeof(HeapNumber) <= kMaxRegularHeapObjectSize эталона.
pub const fn heap_number_fits_regular_of(max_regular_heap_object_size: i32) -> bool {
    (K_HEAP_NUMBER_SIZE as i32) <= max_regular_heap_object_size
}

/// Вид начального значения HeapNumber.
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum HeapNumberInit {
    /// Hole NaN корневое значение.
    HoleNaN,
    /// Готовые биты.
    Bits(u64),
    /// Число с плавающей точкой.
    Value(f64),
}

/// Биты начального значения: hole NaN, заданные или полученные из f64.
pub fn initialized_bits_of(init: HeapNumberInit) -> u64 {
    match init {
        HeapNumberInit::HoleNaN => K_HOLE_NAN,
        HeapNumberInit::Bits(bits) => bits,
        HeapNumberInit::Value(value) => value.to_bits(),
    }
}

/// Инициализирует значение HeapNumber после аллокации фабрикой
/// (NewHeapNumber(double)/NewHeapNumberFromBits/WithHoleNaN).
///
/// Вход: `number`; `init`. Выход: нет.
/// Зависимости: [`initialized_bits_of`], [`set_value`], [`set_value_as_bits`].
/// Побочные эффекты: записывает поле значения.
///
/// # Safety
/// Объект обязан быть валидным HeapNumber; требование безопасности.
pub unsafe fn initialize_heap_number_of(number: Tagged<HeapNumber>, init: HeapNumberInit) {
    // SAFETY: контракт функции — валидный HeapNumber.
    unsafe {
        match init {
            HeapNumberInit::Value(value) => set_value(number, value),
            HeapNumberInit::HoleNaN | HeapNumberInit::Bits(_) => set_value_as_bits(number, initialized_bits_of(init)),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::super::fixed_array_base::K_MAX_REGULAR_HEAP_OBJECT_SIZE;
    use super::super::heap_number::{
        value, value_as_bits, K_HEAP_NUMBER_SIZE, K_HOLE_NAN,
    };
    use super::super::heap_number_new::*;
    use super::super::lab_alloc::AllocationAlignment;
    use super::super::tagged::{HeapNumber, Tagged};
    use super::super::tagged_field::WriteBarrierMode;

    /// Буфер HeapNumber на 16 байт.
    #[repr(align(8))]
    struct HeapNumberBuffer([u8; 16]);

    /// Объект HeapNumber в буфере.
    ///
    /// # Safety
    /// Буфер обязан быть валидным выровненным объектом; требование безопасности.
    unsafe fn make_number(buf: &mut HeapNumberBuffer) -> Tagged<HeapNumber> {
        Tagged::<HeapNumber>::from_heap_address(std::ptr::addr_of_mut!(buf.0) as usize)
    }

    /// Проверяет выравнивание и размер HeapNumber.
    #[test]
    fn alignment_and_size() {
        const { assert!(!K_USE_ALLOCATION_ALIGNMENT_HEAP_NUMBER) };
        assert_eq!(heap_number_new_alignment_of(false), AllocationAlignment::TaggedAligned);
        assert_eq!(heap_number_new_alignment_of(true), AllocationAlignment::DoubleUnaligned);
        assert!(heap_number_fits_regular_of(K_MAX_REGULAR_HEAP_OBJECT_SIZE));
        assert!(!heap_number_fits_regular_of((K_HEAP_NUMBER_SIZE as i32) - 1));
        assert_eq!(K_IMMORTAL_MAP_WRITE_BARRIER, WriteBarrierMode::SkipWriteBarrier);
    }

    /// Проверяет вычисление инициализирующих битов.
    #[test]
    fn initialized_bits() {
        assert_eq!(initialized_bits_of(HeapNumberInit::HoleNaN), K_HOLE_NAN);
        assert_eq!(initialized_bits_of(HeapNumberInit::Bits(0x1234)), 0x1234);
        assert_eq!(initialized_bits_of(HeapNumberInit::Value(1.5)), 1.5f64.to_bits());
    }

    /// Проверяет запись инициализирующего значения в HeapNumber.
    #[test]
    fn initialize_number() {
        let mut buf = HeapNumberBuffer([0u8; 16]);
        // SAFETY: объект внутри валидного буфера.
        unsafe {
            let number = make_number(&mut buf);
            initialize_heap_number_of(number, HeapNumberInit::Value(2.5));
            assert_eq!(value(number), 2.5);
            initialize_heap_number_of(number, HeapNumberInit::HoleNaN);
            assert_eq!(value_as_bits(number), K_HOLE_NAN);
            initialize_heap_number_of(number, HeapNumberInit::Bits(7));
            assert_eq!(value_as_bits(number), 7);
        }
    }
}
