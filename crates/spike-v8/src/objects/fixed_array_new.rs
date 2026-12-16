//! Инициализация `FixedArray::New`, `TrustedFixedArray::New` и
//! `ProtectedFixedArray::New` из `fixed-array-inl.h` эталона R0
//! как чистая часть фабричной аллокации.
//!
//! FixedArray::New: длина сверх kMaxLength — фатальная ошибка
//! оригинала (паника порта), нулевая длина возвращает канонический
//! пустой массив корней вызывающего слоя, иначе Allocate кучи
//! заполняет элементы undefined корнем (MemsetTagged). Здесь
//! аллокация заменена предоставленным вызывающим уже выделенным
//! объектом: функция устанавливает длину базы, заполняет слоты
//! и возвращает исход (CanonicalEmpty/Initialized). Callback-вариант
//! пишет элементы callback-значениями; барьерная политика
//! оригинала (Skip для young) передаётся вызывающим режимом.
//! Trusted/Protected варианты заполняют Smi::zero, нулевая ёмкость
//! НЕ канонизируется (TODO оригинала о trusted roots).


use super::fixed_array_base::{set_length as base_set_length, K_MAX_FIXED_ARRAY_CAPACITY};
use super::tagged::{FixedArray, HeapObject, Object, ProtectedFixedArray, Tagged, TrustedFixedArray, K_HEAP_OBJECT_TAG};
use super::tagged_field::{WriteBarrierHook, WriteBarrierMode};
use super::tagged_member::TaggedMember;
use super::trusted_fixed_array::set_trusted_length;

/// Максимальная длина FixedArray (kMaxLength базы в эталоне).
pub const K_FIXED_ARRAY_MAX_LENGTH: u32 = K_MAX_FIXED_ARRAY_CAPACITY;
/// Заголовок FixedArray на 64-битной цели.
pub const K_FIXED_ARRAY_NEW_HEADER_SIZE: usize = 16;

/// Исход New-инициализации FixedArray.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum NewFixedArrayOutcome {
    /// Нулевая длина: возвращён канонический пустой массив корней.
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

/// Адрес слота элемента FixedArray по индексу внутри длины.
///
/// Вход: `arr`; `index`. Выход: адрес слота.
/// Зависимости: [`untagged`]. Побочные эффекты: нет.
const fn element_address(arr: Tagged<FixedArray>, index: u32) -> usize {
    untagged(arr.ptr()) + K_FIXED_ARRAY_NEW_HEADER_SIZE + index as usize * 8
}

/// Проверяет длину против kMaxLength базы (fatal оригинала как assert).
///
/// Вход: `length`. Выход: нет. Зависимости: нет. Побочные эффекты: паника сверх лимита.
fn assert_length_within_max(length: u32) {
    assert!(length <= K_FIXED_ARRAY_MAX_LENGTH, "длина FixedArray сверх kMaxLength");
}

/// Инициализирует предоставленный FixedArray как New эталона:
/// ноль возвращает CanonicalEmpty без записи объекта, иначе длина
/// базы устанавливается и элементы заполняются undefined корнем
/// вызывающего слоя plain-записью (MemsetTagged оригинала).
///
/// Вход: `arr`; `empty_root`; `length`; `undefined`. Выход: исход.
/// Зависимости: [`assert_length_within_max`], [`base_set_length`].
/// Побочные эффекты: записывает длину и слоты; паника сверх лимита.
///
/// # Safety
/// Объект обязан быть валидным изменяемым FixedArray ёмкости не меньше length; требование безопасности.
pub unsafe fn new_fixed_array(
    arr: Tagged<FixedArray>,
    _empty_root: Tagged<FixedArray>,
    length: u32,
    undefined: Tagged<Object>,
) -> NewFixedArrayOutcome {
    // SAFETY: контракт функции — валидный изменяемый FixedArray вызывающего.
    unsafe {
        assert_length_within_max(length);
        if length == 0 {
            return NewFixedArrayOutcome::CanonicalEmpty;
        }
        base_set_length(arr.unchecked_cast::<super::tagged::FixedArrayBase>(), length);
        for i in 0..length {
            std::ptr::write(element_address(arr, i) as *mut usize, undefined.ptr());
        }
        NewFixedArrayOutcome::Initialized
    }
}

/// Callback-вариант New эталона: элементы заполняются callback-значениями
/// с барьерной политикой вызывающего (Skip для young в оригинале).
///
/// Вход: `arr`; `empty_root`; `length`; `mode`; `barrier`; `callback`.
/// Выход: исход. Зависимости: [`assert_length_within_max`].
/// Побочные эффекты: записывает длину и слоты; паника сверх лимита.
///
/// # Safety
/// Объект обязан быть валидным изменяемым FixedArray ёмкости не меньше length; требование безопасности.
pub unsafe fn new_fixed_array_with_callback<B: WriteBarrierHook, F: FnMut(u32) -> Tagged<Object>>(
    arr: Tagged<FixedArray>,
    _empty_root: Tagged<FixedArray>,
    length: u32,
    mode: WriteBarrierMode,
    barrier: &mut B,
    callback: &mut F,
) -> NewFixedArrayOutcome {
    // SAFETY: контракт функции — валидный изменяемый FixedArray вызывающего.
    unsafe {
        assert_length_within_max(length);
        if length == 0 {
            return NewFixedArrayOutcome::CanonicalEmpty;
        }
        base_set_length(arr.unchecked_cast::<super::tagged::FixedArrayBase>(), length);
        for i in 0..length {
            let value = callback(i);
            let member = &*(element_address(arr, i) as *const TaggedMember<Object>);
            match mode {
                WriteBarrierMode::SkipWriteBarrier
                | WriteBarrierMode::SkipWriteBarrierScope
                | WriteBarrierMode::SkipWriteBarrierForGc
                | WriteBarrierMode::UnsafeSkipWriteBarrier => {
                    member.relaxed_store_no_write_barrier(value);
                }
                _ => {
                    member.relaxed_store_with_barrier(
                        arr.unchecked_cast::<HeapObject>(),
                        value,
                        mode,
                        barrier,
                    );
                }
            }
        }
        NewFixedArrayOutcome::Initialized
    }
}

/// Инициализирует TrustedFixedArray: длина базы и Smi::zero слоты
/// (New эталона; нулевая ёмкость не канонизируется).
///
/// Вход: `arr`; `capacity`. Выход: нет.
/// Зависимости: [`assert_length_within_max`], [`set_trusted_length`].
/// Побочные эффекты: записывает длину и слоты; паника сверх лимита.
///
/// # Safety
/// Объект обязан быть валидным изменяемым TrustedFixedArray; требование безопасности.
pub unsafe fn new_trusted_fixed_array(arr: Tagged<TrustedFixedArray>, capacity: u32) {
    // SAFETY: контракт функции — валидный изменяемый TrustedFixedArray.
    unsafe {
        assert_length_within_max(capacity);
        set_trusted_length(arr.unchecked_cast::<super::tagged::TrustedFixedArrayBase>(), capacity);
        let base = untagged(arr.ptr());
        for i in 0..capacity {
            std::ptr::write((base + K_FIXED_ARRAY_NEW_HEADER_SIZE + i as usize * 8) as *mut usize, 0);
        }
    }
}

/// Инициализирует ProtectedFixedArray: длина базы и Smi::zero слоты
/// (New эталона, аллокация kTrusted фабрики вызывающего).
///
/// Вход: `arr`; `capacity`. Выход: нет.
/// Зависимости: [`assert_length_within_max`], [`set_trusted_length`].
/// Побочные эффекты: записывает длину и слоты; паника сверх лимита.
///
/// # Safety
/// Объект обязан быть валидным изменяемым ProtectedFixedArray; требование безопасности.
pub unsafe fn new_protected_fixed_array(arr: Tagged<ProtectedFixedArray>, capacity: u32) {
    // SAFETY: контракт функции — валидный изменяемый ProtectedFixedArray.
    unsafe {
        assert_length_within_max(capacity);
        set_trusted_length(arr.unchecked_cast::<super::tagged::TrustedFixedArrayBase>(), capacity);
        let base = untagged(arr.ptr());
        for i in 0..capacity {
            std::ptr::write((base + K_FIXED_ARRAY_NEW_HEADER_SIZE + i as usize * 8) as *mut usize, 0);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::super::fixed_array_new::*;
    use super::super::tagged::{FixedArray, Object, ProtectedFixedArray, Tagged, TrustedFixedArray};
    use super::super::tagged_field::{RecordingBarrier, WriteBarrierMode};

    /// Буферы FixedArray (48), TrustedFixedArray (48), ProtectedFixedArray (48).
    #[repr(align(8))]
    struct Buffer([u8; 48]);

    /// Проверяет канонизацию нуля, инициализацию undefined и callback-вариант.
    #[test]
    fn fixed_array_new_canonicalization_and_init() {
        assert_eq!(K_FIXED_ARRAY_MAX_LENGTH, 128 * 1024 * 1024);
        let mut buf = Buffer([0u8; 48]);
        let base = std::ptr::addr_of_mut!(buf.0) as usize;
        let arr = Tagged::<FixedArray>::from_heap_address(base);
        let empty_root = Tagged::<FixedArray>::from_raw(0x3e01);
        let undefined = Tagged::<Object>::from_raw(0x3e03);
        let mut barrier = RecordingBarrier::default();
        // SAFETY: объект внутри валидного выровненного буфера.
        unsafe {
            assert_eq!(
                new_fixed_array(arr, empty_root, 0, undefined),
                NewFixedArrayOutcome::CanonicalEmpty
            );
            assert_eq!(
                new_fixed_array(arr, empty_root, 4, undefined),
                NewFixedArrayOutcome::Initialized
            );
            assert_eq!(
                super::super::fixed_array_base::length(arr.unchecked_cast::<super::super::tagged::FixedArrayBase>()).into_value(),
                4
            );
            assert_eq!(std::ptr::read((base + 16) as *const usize), undefined.ptr());
            assert_eq!(std::ptr::read((base + 40) as *const usize), undefined.ptr());
            // Callback-вариант заполняет элементы значением по индексу.
            let values = [0x3e05usize, 0x3e07, 0x3e09, 0x3e0b];
            let mut index = 0usize;
            let outcome = new_fixed_array_with_callback(
                arr,
                empty_root,
                4,
                WriteBarrierMode::SkipWriteBarrier,
                &mut barrier,
                &mut |i: u32| {
                    index = i as usize;
                    Tagged::<Object>::from_raw(values[index])
                },
            );
            assert_eq!(outcome, NewFixedArrayOutcome::Initialized);
            assert_eq!(barrier.calls, 0);
            assert_eq!(super::super::fixed_array::get(arr, 2).ptr(), 0x3e09);
        }
    }

    /// Проверяет Smi-нуль инициализацию trusted/protected вариантов.
    #[test]
    fn trusted_and_protected_new_smi_zero() {
        let mut trusted_buf = Buffer([0u8; 48]);
        let mut protected_buf = Buffer([0u8; 48]);
        let trusted_base = std::ptr::addr_of_mut!(trusted_buf.0) as usize;
        let protected_base = std::ptr::addr_of_mut!(protected_buf.0) as usize;
        let trusted = Tagged::<TrustedFixedArray>::from_heap_address(trusted_base);
        let protected = Tagged::<ProtectedFixedArray>::from_heap_address(protected_base);
        // SAFETY: объекты внутри валидных выровненных буферов.
        unsafe {
            new_trusted_fixed_array(trusted, 3);
            assert_eq!(super::super::trusted_fixed_array::trusted_length(trusted.unchecked_cast()), 3);
            assert_eq!(std::ptr::read((trusted_base + 16) as *const usize), 0);
            assert_eq!(std::ptr::read((trusted_base + 32) as *const usize), 0);
            new_protected_fixed_array(protected, 2);
            assert_eq!(super::super::trusted_fixed_array::protected_fixed_get(protected, 1).ptr(), 0);
            // Нулевая ёмкость trusted не канонизируется (TODO оригинала).
            new_trusted_fixed_array(trusted, 0);
            assert_eq!(super::super::trusted_fixed_array::trusted_length(trusted.unchecked_cast()), 0);
        }
    }

    /// Проверяет панику New сверх kMaxLength.
    #[test]
    #[should_panic]
    fn new_fixed_array_too_large_panics() {
        let mut buf = Buffer([0u8; 48]);
        let arr = Tagged::<FixedArray>::from_heap_address(std::ptr::addr_of_mut!(buf.0) as usize);
        let empty_root = Tagged::<FixedArray>::from_raw(0x3e21);
        let undefined = Tagged::<Object>::from_raw(0x3e23);
        // SAFETY: объект валиден; паника ожидаема по лимиту длины.
        unsafe {
            let _ = new_fixed_array(arr, empty_root, K_FIXED_ARRAY_MAX_LENGTH + 1, undefined);
        }
    }
}
