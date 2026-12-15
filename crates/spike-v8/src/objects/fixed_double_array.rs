//! Порт ядра `FixedDoubleArray` из `fixed-primitive-array.h` и
//! `fixed-primitive-array-inl.h` эталона R0 для 64-битной цели.
//!
//! Соответствие имён: `get_scalar` → [`get_scalar`], `get_representation`
//! → [`get_representation`], `set` → [`set`] с канонизацией NaN в тихий,
//! `set_the_hole`/`is_the_hole` → [`set_the_hole`]/[`is_the_hole`] с
//! битами kHoleNanInt64 (0xFFF7FFFF_FFF7FFFF вне MIPS), `FillWithHoles` →
//! [`fill_with_holes`], `MoveElements` → [`move_elements`], размеры →
//! [`size_for`]/[`offset_of_element_at`]/[`max_regular_length`],
//! `AllocatedSize`/`DataSize` → [`allocated_size`]/[`data_size`],
//! `begin`/`end` → [`begin_address`]/[`end_address`]. Элементы могут быть
//! невыровнены (баг v8:8875 оригинала) — доступ через невыровненные
//! чтение/запись memory.h. Проверки границ всегда активны (строже DCHECK);
//! Handle-варианты и undefined-double ветка (V8_ENABLE_UNDEFINED_DOUBLE
//! выключен в целевой конфигурации) — слоями handles/корней.

use super::fixed_array_base::{length, length_acquire, K_FIXED_ARRAY_HEADER_SIZE, K_MAX_FIXED_ARRAY_CAPACITY};
use super::primitive_array_base::{data_size_for, max_regular_length_for, offset_of_element_at as offset_with_size, size_for as size_for_with};
use super::tagged::{FixedDoubleArray, Tagged, K_HEAP_OBJECT_TAG};
use crate::base::memcopy::mem_move;

/// Биты элемента-дыры double (kHoleNanInt64 вне MIPS: верх/низ 0xFFF7FFFF).
pub const K_HOLE_NAN_INT64: u64 = 0xfff7_ffff_fff7_ffff;
/// Размер элемента double в байтах.
pub const K_DOUBLE_ELEMENT_SIZE: i32 = 8;
/// Максимальная длина double-массива (kMaxLength базы).
pub const K_MAX_LENGTH: u32 = K_MAX_FIXED_ARRAY_CAPACITY;

/// Адрес объекта массива без тега.
///
/// Вход: `arr`. Выход: адрес в куче. Зависимости: нет. Побочные эффекты: нет.
const fn array_address(arr: Tagged<FixedDoubleArray>) -> usize {
    arr.ptr().wrapping_sub(K_HEAP_OBJECT_TAG)
}

/// Проверяет индекс по длине массива.
///
/// Вход: `arr`; `index`. Выход: нет; паника при выходе за длину.
/// Зависимости: [`length`]. Побочные эффекты: паника при нарушении.
///
/// # Safety
/// Массив обязан быть валидным объектом; требование безопасности.
unsafe fn assert_in_bounds(arr: Tagged<FixedDoubleArray>, index: u32) {
    // SAFETY: контракт помощника — валидный массив.
    unsafe {
        assert!(index < length(arr.unchecked_cast()).into_value(), "индекс за пределами FixedDoubleArray");
    }
}

/// Размер объекта для заданной длины (SizeFor с align8 в эталоне).
///
/// Вход: `length`. Выход: размер в байтах.
/// Зависимости: [`size_for_with`]. Побочные эффекты: нет.
pub const fn size_for(length: i32) -> i32 {
    size_for_with(length, K_DOUBLE_ELEMENT_SIZE)
}

/// Смещение элемента index от начала объекта.
///
/// Вход: `index`. Выход: смещение в байтах.
/// Зависимости: [`offset_with_size`]. Побочные эффекты: нет.
pub const fn offset_of_element_at(index: i32) -> i32 {
    offset_with_size(index, K_DOUBLE_ELEMENT_SIZE)
}

/// Максимальная обычная длина double-массива.
///
/// Вход: нет. Выход: max_regular_length_for(8).
/// Зависимости: [`max_regular_length_for`]. Побочные эффекты: нет.
pub const fn max_regular_length() -> i32 {
    max_regular_length_for(K_DOUBLE_ELEMENT_SIZE)
}

/// Выделенный размер по длине с acquire (AllocatedSize эталона).
///
/// Вход: `arr`. Выход: size_for(length_acquire).
/// Зависимости: [`length_acquire`], [`size_for`]. Побочные эффекты: нет.
///
/// # Safety
/// Массив обязан быть валидным объектом; требование безопасности.
pub unsafe fn allocated_size(arr: Tagged<FixedDoubleArray>) -> i32 {
    // SAFETY: контракт функции — валидный массив.
    unsafe {
        size_for(length_acquire(arr.unchecked_cast()).into_value() as i32)
    }
}

/// Размер данных без заголовка (DataSize эталона).
///
/// Вход: `arr`. Выход: data_size_for(length, 8).
/// Зависимости: [`length`], [`data_size_for`]. Побочные эффекты: нет.
///
/// # Safety
/// Массив обязан быть валидным объектом; требование безопасности.
pub unsafe fn data_size(arr: Tagged<FixedDoubleArray>) -> i32 {
    // SAFETY: контракт функции — валидный массив.
    unsafe {
        data_size_for(length(arr.unchecked_cast()).into_value() as i32, K_DOUBLE_ELEMENT_SIZE)
    }
}

/// Адрес первого элемента (begin в эталоне).
///
/// Вход: `arr`. Выход: адрес данных. Зависимости: [`array_address`]. Побочные эффекты: нет.
pub const fn begin_address(arr: Tagged<FixedDoubleArray>) -> usize {
    array_address(arr) + K_FIXED_ARRAY_HEADER_SIZE
}

/// Адрес за последним элементом (end в эталоне).
///
/// Вход: `arr`. Выход: адрес конца данных. Зависимости: [`length`]. Побочные эффекты: нет.
///
/// # Safety
/// Массив обязан быть валидным объектом; требование безопасности.
pub unsafe fn end_address(arr: Tagged<FixedDoubleArray>) -> usize {
    // SAFETY: контракт функции — валидный массив.
    unsafe {
        begin_address(arr) + (length(arr.unchecked_cast()).into_value() as usize) * 8
    }
}

/// Читает биты элемента как u64 (get_representation в эталоне).
///
/// Вход: `arr`; `index`. Выход: биты double элемента.
/// Зависимости: [`assert_in_bounds`]. Побочные эффекты: нет.
///
/// # Safety
/// Массив обязан быть валидным объектом; требование безопасности.
pub unsafe fn get_representation(arr: Tagged<FixedDoubleArray>, index: u32) -> u64 {
    // SAFETY: контракт функции — валидный массив, элемент внутри длины.
    unsafe {
        assert_in_bounds(arr, index);
        crate::base::memory::read_unaligned_value_at::<u64>(
            (begin_address(arr) + (index as usize) * 8) as *const u8,
        )
    }
}

/// Читает скалярное значение элемента (get_scalar: элемент не дыра по DCHECK).
///
/// Вход: `arr`; `index`. Выход: значение double.
/// Зависимости: [`get_representation`]. Побочные эффекты: нет.
///
/// # Safety
/// Массив обязан быть валидным объектом; требование безопасности.
pub unsafe fn get_scalar(arr: Tagged<FixedDoubleArray>, index: u32) -> f64 {
    // SAFETY: контракт функции — валидный массив.
    unsafe {
        f64::from_bits(get_representation(arr, index))
    }
}

/// Записывает значение элемента с канонизацией любого NaN в тихий (set эталона).
///
/// Вход: `arr`; `index`; `value`. Выход: нет.
/// Зависимости: нет. Побочные эффекты: записывает 8 байтов элемента.
///
/// # Safety
/// Массив обязан быть валидным изменяемым объектом; требование безопасности.
pub unsafe fn set(arr: Tagged<FixedDoubleArray>, index: u32, value: f64) {
    let canonical = if value.is_nan() { f64::NAN } else { value };
    // SAFETY: контракт функции — валидный изменяемый массив.
    unsafe {
        assert_in_bounds(arr, index);
        crate::base::memory::write_unaligned_value_at::<u64>(
            (begin_address(arr) + (index as usize) * 8) as *mut u8,
            canonical.to_bits(),
        );
    }
}

/// Записывает биты дыры в элемент (set_the_hole).
///
/// Вход: `arr`; `index`. Выход: нет.
/// Зависимости: [`get_representation`]-адресация. Побочные эффекты: записывает элемент.
///
/// # Safety
/// Массив обязан быть валидным изменяемым объектом; требование безопасности.
pub unsafe fn set_the_hole(arr: Tagged<FixedDoubleArray>, index: u32) {
    // SAFETY: контракт функции — валидный изменяемый массив.
    unsafe {
        assert_in_bounds(arr, index);
        crate::base::memory::write_unaligned_value_at::<u64>(
            (begin_address(arr) + (index as usize) * 8) as *mut u8,
            K_HOLE_NAN_INT64,
        );
    }
}

/// Является ли элемент дырой (is_the_hole по битам эталона).
///
/// Вход: `arr`; `index`. Выход: сравнение битов с K_HOLE_NAN_INT64.
/// Зависимости: [`get_representation`]. Побочные эффекты: нет.
///
/// # Safety
/// Массив обязан быть валидным объектом; требование безопасности.
pub unsafe fn is_the_hole(arr: Tagged<FixedDoubleArray>, index: u32) -> bool {
    // SAFETY: контракт функции — валидный массив.
    unsafe {
        get_representation(arr, index) == K_HOLE_NAN_INT64
    }
}

/// Заполняет диапазон дырами (FillWithHoles эталона).
///
/// Вход: `arr`; `from`; `to` не меньше from. Выход: нет.
/// Зависимости: [`set_the_hole`]. Побочные эффекты: записывает диапазон.
///
/// # Safety
/// Массив обязан быть валидным изменяемым объектом; требование безопасности.
pub unsafe fn fill_with_holes(arr: Tagged<FixedDoubleArray>, from: u32, to: u32) {
    assert!(from <= to, "FillWithHoles: from больше to");
    // SAFETY: контракт функции — валидный изменяемый массив.
    unsafe {
        for i in from..to {
            set_the_hole(arr, i);
        }
    }
}

/// Переносит элементы внутри массива как memmove (MoveElements эталона).
///
/// Вход: `arr`; `dst_index`; `src_index`; `len` в пределах длины. Выход: нет.
/// Зависимости: [`mem_move`]. Побочные эффекты: переносит байты элементов.
///
/// # Safety
/// Массив обязан быть валидным объектом; диапазоны обязаны лежать в длине; требование безопасности.
pub unsafe fn move_elements(arr: Tagged<FixedDoubleArray>, dst_index: u32, src_index: u32, len: u32) {
    // SAFETY: контракт функции — валидный массив и диапазоны в длине.
    unsafe {
        assert_in_bounds(arr, dst_index);
        if len > 0 {
            assert_in_bounds(arr, src_index + len - 1);
        }
        mem_move(
            (begin_address(arr) + (dst_index as usize) * 8) as *mut u8,
            (begin_address(arr) + (src_index as usize) * 8) as *const u8,
            (len as usize) * 8,
        );
    }
}

#[cfg(test)]
mod tests {
    use super::super::fixed_array_base::set_length;
    use super::super::fixed_double_array::*;
    use super::super::tagged::{FixedDoubleArray, Tagged};

    /// Выровненный буфер double-массива на 4 элемента.
    #[repr(align(8))]
    struct ArrayBuffer([u8; 48]);

    /// Проверяет scalar/representation доступы, дыры, перенос и размеры.
    #[test]
    fn double_array_access() {
        let mut buf = ArrayBuffer([0u8; 48]);
        let base = std::ptr::addr_of_mut!(buf.0) as usize;
        let arr = Tagged::<FixedDoubleArray>::from_heap_address(base);
        assert_eq!(size_for(4), 48);
        assert_eq!(offset_of_element_at(2), 32);
        assert_eq!(max_regular_length(), 16_382);
        // SAFETY: массив внутри валидного выровненного буфера на 4 элемента.
        unsafe {
            set_length(arr.unchecked_cast(), 4);
            set(arr, 0, 1.5);
            set(arr, 1, -2.25);
            assert_eq!(get_scalar(arr, 0), 1.5);
            assert_eq!(get_scalar(arr, 1), -2.25);
            assert_eq!(get_representation(arr, 0), 1.5f64.to_bits());
            set(arr, 2, f64::from_bits(0x7ff0_0000_0000_0001));
            assert_eq!(get_representation(arr, 2), 0x7ff8_0000_0000_0000);
            set_the_hole(arr, 3);
            assert!(is_the_hole(arr, 3));
            assert_eq!(get_representation(arr, 3), K_HOLE_NAN_INT64);
            fill_with_holes(arr, 1, 3);
            assert!(is_the_hole(arr, 1));
            assert!(is_the_hole(arr, 2));
            set(arr, 0, 10.0);
            set(arr, 1, 20.0);
            set(arr, 2, 30.0);
            move_elements(arr, 1, 0, 3);
            assert_eq!(get_scalar(arr, 0), 10.0);
            assert_eq!(get_scalar(arr, 1), 10.0);
            assert_eq!(get_scalar(arr, 2), 20.0);
            assert_eq!(get_scalar(arr, 3), 30.0);
            assert_eq!(allocated_size(arr), 48);
            assert_eq!(data_size(arr), 32);
            assert_eq!(begin_address(arr), base + 16);
            assert_eq!(end_address(arr), base + 48);
        }
    }
}
