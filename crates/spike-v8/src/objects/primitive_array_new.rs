//! Инициализация `ByteArray::New`, `TrustedByteArray::New` и
//! `FixedDoubleArray::New` из `fixed-primitive-array-inl.h`
//! эталона R0 как чистая часть фабричной Allocate.
//!
//! ByteArray::New: длина сверх kMaxLength — fatal оригинала
//! (паника порта), ноль возвращает канонический пустой ByteArray
//! корней вызывающего слоя, иначе длина базы устанавливается и
//! паддинг SizeFor(length) − OffsetOfElementAt(length) обнуляется
//! memset оригинала. TrustedByteArray::New тот же паддинг без
//! канонизации нуля (trusted roots ещё нет у оригинала).
//! FixedDoubleArray::New: ноль возвращает канонический пустой
//! FixedArray корней, callback-вариант пишет элементы через
//! set с канонизацией NaN существующего порта.


use super::byte_array::{offset_of_element_at as byte_offset_of_element_at, size_for as byte_size_for};
use super::fixed_array_base::{set_length as base_set_length, K_MAX_FIXED_ARRAY_CAPACITY};
use super::fixed_double_array::{set as double_set, K_MAX_LENGTH as DOUBLE_MAX_LENGTH};
use super::tagged::{ByteArray, FixedArray, Tagged, TrustedByteArray, TrustedFixedArrayBase, K_HEAP_OBJECT_TAG};
use super::trusted_fixed_array::set_trusted_length;

/// Максимальная длина ByteArray/TrustedByteArray (kMaxLength базы).
pub const K_BYTE_ARRAY_MAX_LENGTH: u32 = K_MAX_FIXED_ARRAY_CAPACITY;

/// Исход New-инициализации примитивного массива.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PrimitiveNewOutcome {
    /// Нулевая длина: канонический пустой массив корней вызывающего слоя.
    CanonicalEmpty,
    /// Объект инициализирован по длине.
    Initialized,
}

/// Адрес объекта без тега по тегированному значению.
///
/// Вход: `ptr`. Выход: адрес в куче. Зависимости: нет. Побочные эффекты: нет.
const fn untagged(ptr: usize) -> usize {
    ptr.wrapping_sub(K_HEAP_OBJECT_TAG)
}

/// Размер паддинга после данных для заданной байтовой длины
/// (SizeFor(length) − OffsetOfElementAt(length) эталона).
///
/// Вход: `length`. Выход: размер паддинга.
/// Зависимости: [`byte_size_for`], [`byte_offset_of_element_at`]. Побочные эффекты: нет.
pub const fn padding_size_for(length: i32) -> i32 {
    byte_size_for(length) - byte_offset_of_element_at(length)
}

/// Проверяет длину против kMaxLength (fatal оригинала как assert).
///
/// Вход: `length`; `max_length`. Выход: нет.
/// Зависимости: нет. Побочные эффекты: паника сверх лимита.
fn assert_within_max(length: u32, max_length: u32) {
    assert!(length <= max_length, "длина примитивного массива сверх kMaxLength");
}

/// Обнуляет паддинг после байтовых данных вызываемого объекта.
///
/// Вход: `address` — адрес объекта без тега; `length`. Выход: нет.
/// Зависимости: [`padding_size_for`]. Побочные эффекты: записывает паддинг нулями.
///
/// # Safety
/// Объект обязан иметь выделенный размер не меньше SizeFor(length); требование безопасности.
unsafe fn zero_byte_padding(address: usize, length: u32) {
    // SAFETY: контракт помощника — выделенный объект вызывающего.
    unsafe {
        let padding = padding_size_for(length as i32);
        let data_start = address + byte_offset_of_element_at(length as i32) as usize;
        let mut i = 0;
        while i < padding {
            std::ptr::write((data_start + i as usize) as *mut u8, 0);
            i += 1;
        }
    }
}

/// Инициализирует предоставленный ByteArray как New эталона:
/// ноль возвращает CanonicalEmpty без записи, иначе длина базы
/// и нулевой паддинг (элементы данных Allocate вызывающего
/// оставляет как есть — memset оригинала только паддинг).
///
/// Вход: `arr`; `empty_root`; `length`. Выход: исход.
/// Зависимости: [`assert_within_max`], [`base_set_length`], [`zero_byte_padding`].
/// Побочные эффекты: записывает длину и паддинг; паника сверх лимита.
///
/// # Safety
/// Объект обязан быть валидным изменяемым ByteArray ёмкости не меньше length; требование безопасности.
pub unsafe fn new_byte_array(arr: Tagged<ByteArray>, _empty_root: Tagged<ByteArray>, length: u32) -> PrimitiveNewOutcome {
    // SAFETY: контракт функции — валидный изменяемый ByteArray вызывающего.
    unsafe {
        assert_within_max(length, K_BYTE_ARRAY_MAX_LENGTH);
        if length == 0 {
            return PrimitiveNewOutcome::CanonicalEmpty;
        }
        base_set_length(arr.unchecked_cast::<super::tagged::FixedArrayBase>(), length);
        zero_byte_padding(untagged(arr.ptr()), length);
        PrimitiveNewOutcome::Initialized
    }
}

/// Инициализирует TrustedByteArray как New эталона: длина базы и
/// нулевой паддинг без канонизации нуля (trusted roots TODO оригинала).
///
/// Вход: `arr`; `length`. Выход: исход всегда Initialized.
/// Зависимости: [`assert_within_max`], [`set_trusted_length`], [`zero_byte_padding`].
/// Побочные эффекты: записывает длину и паддинг; паника сверх лимита.
///
/// # Safety
/// Объект обязан быть валидным изменяемым TrustedByteArray; требование безопасности.
pub unsafe fn new_trusted_byte_array(arr: Tagged<TrustedByteArray>, length: u32) -> PrimitiveNewOutcome {
    // SAFETY: контракт функции — валидный изменяемый TrustedByteArray.
    unsafe {
        assert_within_max(length, K_BYTE_ARRAY_MAX_LENGTH);
        set_trusted_length(arr.unchecked_cast::<TrustedFixedArrayBase>(), length);
        zero_byte_padding(untagged(arr.ptr()), length);
        PrimitiveNewOutcome::Initialized
    }
}

/// Инициализирует FixedDoubleArray как New эталона:
/// ноль возвращает CanonicalEmpty (empty_fixed_array корней),
/// иначе только длина базы — элементы Allocate вызывающего
/// остаются как есть (Allocate оригинала не memset-ит doubles).
///
/// Вход: `arr`; `empty_root`; `length`. Выход: исход.
/// Зависимости: [`assert_within_max`], [`base_set_length`].
/// Побочные эффекты: записывает длину; паника сверх лимита.
///
/// # Safety
/// Объект обязан быть валидным изменяемым FixedDoubleArray; требование безопасности.
pub unsafe fn new_fixed_double_array(
    arr: Tagged<super::tagged::FixedDoubleArray>,
    _empty_root: Tagged<FixedArray>,
    length: u32,
) -> PrimitiveNewOutcome {
    // SAFETY: контракт функции — валидный изменяемый FixedDoubleArray.
    unsafe {
        assert_within_max(length, DOUBLE_MAX_LENGTH);
        if length == 0 {
            return PrimitiveNewOutcome::CanonicalEmpty;
        }
        base_set_length(arr.unchecked_cast::<super::tagged::FixedArrayBase>(), length);
        PrimitiveNewOutcome::Initialized
    }
}

/// Callback-вариант FixedDoubleArray::New эталона: элементы пишутся
/// callback-значениями через set с канонизацией NaN существующего порта.
///
/// Вход: `arr`; `empty_root`; `length`; `callback`. Выход: исход.
/// Зависимости: [`assert_within_max`], [`base_set_length`], [`double_set`].
/// Побочные эффекты: записывает длину и элементы; паника сверх лимита.
///
/// # Safety
/// Объект обязан быть валидным изменяемым FixedDoubleArray ёмкости не меньше length; требование безопасности.
pub unsafe fn new_fixed_double_array_with_callback<F: FnMut(u32) -> f64>(
    arr: Tagged<super::tagged::FixedDoubleArray>,
    _empty_root: Tagged<FixedArray>,
    length: u32,
    callback: &mut F,
) -> PrimitiveNewOutcome {
    // SAFETY: контракт функции — валидный изменяемый FixedDoubleArray.
    unsafe {
        assert_within_max(length, DOUBLE_MAX_LENGTH);
        if length == 0 {
            return PrimitiveNewOutcome::CanonicalEmpty;
        }
        base_set_length(arr.unchecked_cast::<super::tagged::FixedArrayBase>(), length);
        for i in 0..length {
            let value = callback(i);
            double_set(arr, i, value);
        }
        PrimitiveNewOutcome::Initialized
    }
}

#[cfg(test)]
mod tests {
    use super::super::byte_array::{get as byte_get, set as byte_set, size_for as byte_size_for};
    use super::super::fixed_double_array::{get_scalar, is_the_hole, set as double_set, K_MAX_LENGTH as DOUBLE_MAX};
    use super::super::primitive_array_new::*;
    use super::super::tagged::{ByteArray, FixedDoubleArray, Tagged, TrustedByteArray};

    /// Буферы ByteArray (32), TrustedByteArray (32), FixedDoubleArray (48).
    #[repr(align(8))]
    struct ByteBuffer([u8; 32]);
    #[repr(align(8))]
    struct DoubleBuffer([u8; 48]);

    /// Проверяет ByteArray::New канонизацию, паддинг и callback.
    #[test]
    fn byte_array_new_paths() {
        assert_eq!(K_BYTE_ARRAY_MAX_LENGTH, 128 * 1024 * 1024);
        assert_eq!(padding_size_for(5), 3);
        assert_eq!(padding_size_for(8), 0);
        let mut buf = ByteBuffer([0xffu8; 32]);
        let base = std::ptr::addr_of_mut!(buf.0) as usize;
        let arr = Tagged::<ByteArray>::from_heap_address(base);
        let empty_root = Tagged::<ByteArray>::from_raw(0x3f01);
        // SAFETY: объект внутри валидного выровненного буфера.
        unsafe {
            assert_eq!(new_byte_array(arr, empty_root, 0), PrimitiveNewOutcome::CanonicalEmpty);
            assert_eq!(new_byte_array(arr, empty_root, 5), PrimitiveNewOutcome::Initialized);
            assert_eq!(super::super::byte_array::data_size(arr), 8);
            assert_eq!(byte_size_for(5), 24);
            byte_set(arr, 0, 0xab);
            assert_eq!(byte_get(arr, 0), 0xab);
            // Паддинг после данных обнулён: SizeFor(5)=24, данные до @21, хвост @21..24 нули.
            assert_eq!(std::ptr::read((base + 21) as *const u8), 0);
            assert_eq!(std::ptr::read((base + 23) as *const u8), 0);
        }
    }

    /// Проверяет TrustedByteArray::New без канонизации нуля.
    #[test]
    fn trusted_byte_array_new_paths() {
        let mut buf = ByteBuffer([0xffu8; 32]);
        let base = std::ptr::addr_of_mut!(buf.0) as usize;
        let arr = Tagged::<TrustedByteArray>::from_heap_address(base);
        // SAFETY: объект внутри валидного выровненного буфера.
        unsafe {
            assert_eq!(new_trusted_byte_array(arr, 0), PrimitiveNewOutcome::Initialized);
            assert_eq!(super::super::trusted_fixed_array::trusted_length(arr.unchecked_cast()), 0);
            assert_eq!(new_trusted_byte_array(arr, 6), PrimitiveNewOutcome::Initialized);
            assert_eq!(super::super::trusted_fixed_array::trusted_length(arr.unchecked_cast()), 6);
            assert_eq!(std::ptr::read((base + 22) as *const u8), 0);
        }
    }

    /// Проверяет FixedDoubleArray::New и callback-вариант с NaN-канонизацией set.
    #[test]
    fn fixed_double_array_new_paths() {
        assert_eq!(DOUBLE_MAX, 128 * 1024 * 1024);
        let mut buf = DoubleBuffer([0u8; 48]);
        let base = std::ptr::addr_of_mut!(buf.0) as usize;
        let arr = Tagged::<FixedDoubleArray>::from_heap_address(base);
        let empty_root = Tagged::<super::super::tagged::FixedArray>::from_raw(0x3f03);
        // SAFETY: объект внутри валидного выровненного буфера.
        unsafe {
            assert_eq!(new_fixed_double_array(arr, empty_root, 0), PrimitiveNewOutcome::CanonicalEmpty);
            assert_eq!(new_fixed_double_array(arr, empty_root, 3), PrimitiveNewOutcome::Initialized);
            double_set(arr, 0, f64::from_bits(0x7ff0_0000_0000_0001));
            assert_eq!(get_scalar(arr, 0).to_bits(), f64::NAN.to_bits());
            assert!(!is_the_hole(arr, 0));
            let values = [1.5f64, -2.25, 3.0];
            let mut index = 0usize;
            assert_eq!(
                new_fixed_double_array_with_callback(arr, empty_root, 3, &mut |i: u32| {
                    index = i as usize;
                    values[index]
                }),
                PrimitiveNewOutcome::Initialized
            );
            assert_eq!(get_scalar(arr, 1), -2.25);
        }
    }

    /// Проверяет панику ByteArray::New сверх лимита.
    #[test]
    #[should_panic]
    fn byte_array_new_too_large_panics() {
        let mut buf = ByteBuffer([0u8; 32]);
        let arr = Tagged::<ByteArray>::from_heap_address(std::ptr::addr_of_mut!(buf.0) as usize);
        let empty_root = Tagged::<ByteArray>::from_raw(0x3f21);
        // SAFETY: объект валиден; паника ожидаема по лимиту длины.
        unsafe {
            let _ = new_byte_array(arr, empty_root, K_BYTE_ARRAY_MAX_LENGTH + 1);
        }
    }
}
