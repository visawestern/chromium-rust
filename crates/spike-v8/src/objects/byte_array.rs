//! Порт ядра `ByteArray` из `fixed-primitive-array.h` и
//! `fixed-primitive-array-inl.h` эталона R0 для 64-битной цели.
//!
//! Соответствие имён: элемент u8 → [`get`]/[`set`], `get_int`/`set_int` →
//! [`get_int`]/[`set_int`] (невыровненное u32 по байтовому смещению),
//! `LengthFor` → [`length_for`], размеры → [`size_for`]/
//! [`offset_of_element_at`]/[`max_regular_length`],
//! `AllocatedSize`/`DataSize` → [`allocated_size`]/[`data_size`],
//! `begin` → [`begin_address`]. TrustedByteArray требует слоя trusted и
//! здесь не переносится. Проверки границ всегда активны (строже DCHECK).

use super::fixed_array_base::{length, length_acquire, K_FIXED_ARRAY_HEADER_SIZE, K_MAX_FIXED_ARRAY_CAPACITY};
use super::primitive_array_base::{data_size_for, max_regular_length_for, offset_of_element_at as offset_with_size, size_for as size_for_with};
use super::tagged::{ByteArray, Tagged, K_HEAP_OBJECT_TAG};

/// Размер байтового элемента.
pub const K_BYTE_ELEMENT_SIZE: i32 = 1;
/// Максимальная длина байтового массива (kMaxLength базы).
pub const K_MAX_LENGTH: u32 = K_MAX_FIXED_ARRAY_CAPACITY;

/// Адрес объекта массива без тега.
///
/// Вход: `arr`. Выход: адрес в куче. Зависимости: нет. Побочные эффекты: нет.
const fn array_address(arr: Tagged<ByteArray>) -> usize {
    arr.ptr().wrapping_sub(K_HEAP_OBJECT_TAG)
}

/// Проверяет байтовое смещение по длине массива.
///
/// Вход: `arr`; `offset`. Выход: нет; паника при выходе за длину.
/// Зависимости: [`length`]. Побочные эффекты: паника при нарушении.
///
/// # Safety
/// Массив обязан быть валидным объектом; требование безопасности.
unsafe fn assert_in_bounds(arr: Tagged<ByteArray>, offset: u32) {
    // SAFETY: контракт помощника — валидный массив.
    unsafe {
        assert!(offset < length(arr.unchecked_cast()).into_value(), "смещение за пределами ByteArray");
    }
}

/// Размер объекта для заданной длины (SizeFor с align8 в эталоне).
///
/// Вход: `length`. Выход: размер в байтах.
/// Зависимости: [`size_for_with`]. Побочные эффекты: нет.
pub const fn size_for(length: i32) -> i32 {
    size_for_with(length, K_BYTE_ELEMENT_SIZE)
}

/// Смещение байтового элемента от начала объекта.
///
/// Вход: `index`. Выход: смещение в байтах.
/// Зависимости: [`offset_with_size`]. Побочные эффекты: нет.
pub const fn offset_of_element_at(index: i32) -> i32 {
    offset_with_size(index, K_BYTE_ELEMENT_SIZE)
}

/// Максимальная обычная длина байтового массива.
///
/// Вход: нет. Выход: max_regular_length_for(1).
/// Зависимости: [`max_regular_length_for`]. Побочные эффекты: нет.
pub const fn max_regular_length() -> i32 {
    max_regular_length_for(K_BYTE_ELEMENT_SIZE)
}

/// Длина по полному размеру объекта (LengthFor в эталоне).
///
/// Вход: `size_in_bytes` кратный 8 и не меньше заголовка (DCHECK как assert).
/// Выход: длина в байтах данных. Зависимости: нет. Побочные эффекты: нет.
pub const fn length_for(size_in_bytes: i32) -> u32 {
    assert!(size_in_bytes % 8 == 0, "LengthFor: размер не кратен слову");
    assert!(size_in_bytes >= K_FIXED_ARRAY_HEADER_SIZE as i32, "LengthFor: размер меньше заголовка");
    (size_in_bytes - K_FIXED_ARRAY_HEADER_SIZE as i32) as u32
}

/// Выделенный размер по длине с acquire (AllocatedSize эталона).
///
/// Вход: `arr`. Выход: size_for(length_acquire).
/// Зависимости: [`length_acquire`], [`size_for`]. Побочные эффекты: нет.
///
/// # Safety
/// Массив обязан быть валидным объектом; требование безопасности.
pub unsafe fn allocated_size(arr: Tagged<ByteArray>) -> i32 {
    // SAFETY: контракт функции — валидный массив.
    unsafe {
        size_for(length_acquire(arr.unchecked_cast()).into_value() as i32)
    }
}

/// Размер данных без заголовка (DataSize эталона).
///
/// Вход: `arr`. Выход: data_size_for(length, 1).
/// Зависимости: [`length`], [`data_size_for`]. Побочные эффекты: нет.
///
/// # Safety
/// Массив обязан быть валидным объектом; требование безопасности.
pub unsafe fn data_size(arr: Tagged<ByteArray>) -> i32 {
    // SAFETY: контракт функции — валидный массив.
    unsafe {
        data_size_for(length(arr.unchecked_cast()).into_value() as i32, K_BYTE_ELEMENT_SIZE)
    }
}

/// Адрес первого байта данных (begin в эталоне).
///
/// Вход: `arr`. Выход: адрес данных. Зависимости: [`array_address`]. Побочные эффекты: нет.
pub const fn begin_address(arr: Tagged<ByteArray>) -> usize {
    array_address(arr) + K_FIXED_ARRAY_HEADER_SIZE
}

/// Читает байт элемента.
///
/// Вход: `arr`; `index`. Выход: значение байта.
/// Зависимости: нет. Побочные эффекты: нет.
///
/// # Safety
/// Массив обязан быть валидным объектом; требование безопасности.
pub unsafe fn get(arr: Tagged<ByteArray>, index: u32) -> u8 {
    // SAFETY: контракт функции — валидный массив.
    unsafe {
        assert_in_bounds(arr, index);
        std::ptr::read((begin_address(arr) + index as usize) as *const u8)
    }
}

/// Записывает байт элемента.
///
/// Вход: `arr`; `index`; `value`. Выход: нет.
/// Зависимости: нет. Побочные эффекты: записывает байт.
///
/// # Safety
/// Массив обязан быть валидным изменяемым объектом; требование безопасности.
pub unsafe fn set(arr: Tagged<ByteArray>, index: u32, value: u8) {
    // SAFETY: контракт функции — валидный изменяемый массив.
    unsafe {
        assert_in_bounds(arr, index);
        std::ptr::write((begin_address(arr) + index as usize) as *mut u8, value);
    }
}

/// Читает невыровненное u32 по байтовому смещению (get_int в эталоне).
///
/// Вход: `arr`; `offset` с offset+4 в пределах длины. Выход: значение u32.
/// Зависимости: [`assert_in_bounds`]. Побочные эффекты: нет.
///
/// # Safety
/// Массив обязан быть валидным объектом; требование безопасности.
pub unsafe fn get_int(arr: Tagged<ByteArray>, offset: u32) -> u32 {
    // SAFETY: контракт функции — валидный массив, окно из 4 байтов в длине.
    unsafe {
        assert_in_bounds(arr, offset);
        assert!(offset + 4 <= length(arr.unchecked_cast()).into_value(), "get_int: окно за пределами ByteArray");
        crate::base::memory::read_unaligned_value_at::<u32>(
            (begin_address(arr) + offset as usize) as *const u8,
        )
    }
}

/// Записывает невыровненное u32 по байтовому смещению (set_int в эталоне).
///
/// Вход: `arr`; `offset` с offset+4 в пределах длины; `value`. Выход: нет.
/// Зависимости: [`assert_in_bounds`]. Побочные эффекты: записывает 4 байта.
///
/// # Safety
/// Массив обязан быть валидным изменяемым объектом; требование безопасности.
pub unsafe fn set_int(arr: Tagged<ByteArray>, offset: u32, value: u32) {
    // SAFETY: контракт функции — валидный изменяемый массив.
    unsafe {
        assert_in_bounds(arr, offset);
        assert!(offset + 4 <= length(arr.unchecked_cast()).into_value(), "set_int: окно за пределами ByteArray");
        crate::base::memory::write_unaligned_value_at::<u32>(
            (begin_address(arr) + offset as usize) as *mut u8,
            value,
        );
    }
}

#[cfg(test)]
mod tests {
    use super::super::byte_array::*;
    use super::super::fixed_array_base::set_length;
    use super::super::tagged::{ByteArray, Tagged};

    /// Выровненный буфер байтового массива на 8 байтов данных.
    #[repr(align(8))]
    struct ArrayBuffer([u8; 24]);

    /// Проверяет байтовый и невыровненный int доступы ByteArray и LengthFor.
    #[test]
    fn byte_array_access() {
        let mut buf = ArrayBuffer([0u8; 24]);
        let base = std::ptr::addr_of_mut!(buf.0) as usize;
        let arr = Tagged::<ByteArray>::from_heap_address(base);
        assert_eq!(size_for(8), 24);
        assert_eq!(size_for(9), 32);
        assert_eq!(offset_of_element_at(3), 19);
        assert_eq!(max_regular_length(), 131_056);
        assert_eq!(length_for(24), 8);
        // SAFETY: массив внутри валидного выровненного буфера.
        unsafe {
            set_length(arr.unchecked_cast(), 8);
            set(arr, 0, 0xab);
            assert_eq!(get(arr, 0), 0xab);
            set_int(arr, 1, 0x1122_3344);
            assert_eq!(get_int(arr, 1), 0x1122_3344);
            assert_eq!(get(arr, 1), 0x44);
            assert_eq!(get(arr, 4), 0x11);
            assert_eq!(allocated_size(arr), 24);
            assert_eq!(data_size(arr), 8);
            assert_eq!(begin_address(arr), base + 16);
        }
    }
}
