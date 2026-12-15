//! Порт ядра `FixedArray` из `v8/src/objects/fixed-array.h` и
//! `fixed-array-inl.h` эталона R0 для 64-битной цели без сжатия указателей.
//!
//! Соответствие имён: `FixedArray` → функции над `Tagged<FixedArray>`,
//! `get`/`set` с тегами порядков → [`get`]/[`get_acquire`]/[`get_seq_cst`] и
//! [`set`]/[`set_release`]/[`set_seq_cst`], `swap`/`compare_and_swap` →
//! [`swap_seq_cst`]/[`compare_and_swap_seq_cst`], `SizeFor` → [`size_for`],
//! `OffsetOfElementAt` → [`offset_of_element_at`], `MaxRegularCapacity` →
//! [`max_regular_capacity`], `AllocatedSize` → [`allocated_size`],
//! `RawFieldOfElementAt` → [`element_slot`]. Длина наследуется от
//! FixedArrayBase (слой fixed_array_base, реэкспорт ниже). Проверки
//! границ здесь всегда активны (строже DCHECK эталона); COW-проверки и
//! write barrier записи требуют корней и кучи — честно отложены слоям
//! roots/heap, запись выполняется сырыми порядками слотов.

use super::fixed_array_base::{K_FIXED_ARRAY_HEADER_SIZE, K_MAX_REGULAR_HEAP_OBJECT_SIZE};
use super::slots::FullObjectSlot;
use super::tagged::{FixedArray, FixedArrayBase, Object, Tagged, K_HEAP_OBJECT_TAG};
use std::sync::atomic::Ordering;

pub use super::fixed_array_base::{
    get_max_length_for_new_space_allocation, length, length_acquire, length_relaxed, set_length, set_length_release,
    ulength, K_FIXED_ARRAY_LENGTH_OFFSET, K_FIXED_ARRAY_PADDING_OFFSET, K_MAX_FIXED_ARRAY_CAPACITY,
    K_MAX_REGULAR_LENGTH,
};

/// Размер одного элемента FixedArray в байтах (kTaggedSize).
pub const K_ELEMENT_SIZE: i32 = 8;

/// Адрес объекта массива без тега.
///
/// Вход: `arr`. Выход: адрес в куче. Зависимости: нет. Побочные эффекты: нет.
const fn array_address(arr: Tagged<FixedArray>) -> usize {
    arr.ptr().wrapping_sub(K_HEAP_OBJECT_TAG)
}

/// Проверяет индекс по длине массива (всегда активная проверка порта).
///
/// Вход: `arr`; `index`. Выход: нет; паника при выходе за длину.
/// Зависимости: [`length`]. Побочные эффекты: паника при нарушении.
///
/// # Safety
/// Массив обязан быть валидным объектом; требование безопасности.
unsafe fn assert_in_bounds(arr: Tagged<FixedArray>, index: u32) {
    // SAFETY: контракт помощника — валидный массив.
    unsafe {
        assert!(index < length(arr.unchecked_cast()).into_value(), "индекс за пределами FixedArray");
    }
}

/// Попадает ли знаковый индекс в диапазон длин (IsInBounds в эталоне).
///
/// Вход: `arr`; `index` как i32, приводимый к u32 как в оригинале.
/// Выход: true при (index as u32) < length.
/// Зависимости: [`length`]. Побочные эффекты: нет.
///
/// # Safety
/// Массив обязан быть валидным объектом; требование безопасности.
pub unsafe fn is_in_bounds(arr: Tagged<FixedArrayBase>, index: i32) -> bool {
    // SAFETY: контракт функции — валидный массив.
    unsafe {
        (index as u32) < length(arr).into_value()
    }
}

/// Размер в байтах для заданной ёмкости (SizeFor в эталоне).
///
/// Вход: `capacity`. Выход: header + capacity * 8 с wrap-арифметикой как int эталона.
/// Зависимости: нет. Побочные эффекты: нет.
pub const fn size_for(capacity: i32) -> i32 {
    (K_FIXED_ARRAY_HEADER_SIZE as i32).wrapping_add(capacity.wrapping_mul(K_ELEMENT_SIZE))
}

/// Смещение элемента index от начала объекта (OffsetOfElementAt).
///
/// Вход: `index`. Выход: size_for(index) как в эталоне.
/// Зависимости: [`size_for`]. Побочные эффекты: нет.
pub const fn offset_of_element_at(index: i32) -> i32 {
    size_for(index)
}

/// Максимальная обычная ёмкость (MaxRegularCapacity в эталоне).
///
/// Вход: нет. Выход: (max_regular - header) / 8.
/// Зависимости: нет. Побочные эффекты: нет.
pub const fn max_regular_capacity() -> i32 {
    (K_MAX_REGULAR_HEAP_OBJECT_SIZE - K_FIXED_ARRAY_HEADER_SIZE as i32) / K_ELEMENT_SIZE
}

/// Выделенный размер массива по его длине с acquire (AllocatedSize эталона).
///
/// Вход: `arr`. Выход: size_for(length_acquire).
/// Зависимости: [`length_acquire`], [`size_for`]. Побочные эффекты: нет.
///
/// # Safety
/// Массив обязан быть валидным объектом; требование безопасности.
pub unsafe fn allocated_size(arr: Tagged<FixedArray>) -> i32 {
    // SAFETY: контракт функции — валидный массив.
    unsafe {
        size_for(length_acquire(arr.unchecked_cast()).into_value() as i32)
    }
}

/// Слот элемента массива (RawFieldOfElementAt в эталоне).
///
/// Вход: `arr`; `index` в пределах длины. Выход: FullObjectSlot элемента.
/// Зависимости: [`assert_in_bounds`], [`FullObjectSlot::from_address`]. Побочные эффекты: нет.
///
/// # Safety
/// Массив обязан быть валидным объектом на всю длину; требование безопасности.
pub unsafe fn element_slot(arr: Tagged<FixedArray>, index: u32) -> FullObjectSlot {
    // SAFETY: контракт функции — валидный массив.
    unsafe {
        assert_in_bounds(arr, index);
        FullObjectSlot::from_address(array_address(arr) + K_FIXED_ARRAY_HEADER_SIZE + (index as usize) * 8)
    }
}

/// Расслабленное чтение элемента (get без тега в эталоне делегирует в Relaxed_Load).
///
/// Вход: `arr`; `index`. Выход: значение элемента.
/// Зависимости: [`element_slot`]. Побочные эффекты: нет.
///
/// # Safety
/// Массив обязан быть валидным объектом; требование безопасности.
pub unsafe fn get(arr: Tagged<FixedArray>, index: u32) -> Tagged<Object> {
    // SAFETY: контракт функции — валидный массив.
    unsafe {
        element_slot(arr, index).relaxed_load()
    }
}

/// Чтение элемента с acquire.
///
/// Вход: `arr`; `index`. Выход: значение элемента.
/// Зависимости: [`element_slot`]. Побочные эффекты: нет.
///
/// # Safety
/// Массив обязан быть валидным объектом; требование безопасности.
pub unsafe fn get_acquire(arr: Tagged<FixedArray>, index: u32) -> Tagged<Object> {
    // SAFETY: контракт функции — валидный массив.
    unsafe {
        element_slot(arr, index).acquire_load()
    }
}

/// Чтение элемента seq_cst.
///
/// Вход: `arr`; `index`. Выход: значение элемента.
/// Зависимости: [`element_slot`]. Побочные эффекты: нет.
///
/// # Safety
/// Массив обязан быть валидным объектом; требование безопасности.
pub unsafe fn get_seq_cst(arr: Tagged<FixedArray>, index: u32) -> Tagged<Object> {
    // SAFETY: контракт функции — валидный массив.
    unsafe {
        Tagged::from_raw(element_slot(arr, index).atomic_at().load(Ordering::SeqCst))
    }
}

/// Расслабленная запись элемента без барьера (барьер — слой кучи).
///
/// Вход: `arr`; `index`; `value`. Выход: нет.
/// Зависимости: [`element_slot`]. Побочные эффекты: записывает элемент.
///
/// # Safety
/// Массив обязан быть валидным изменяемым объектом; требование безопасности.
pub unsafe fn set(arr: Tagged<FixedArray>, index: u32, value: Tagged<Object>) {
    // SAFETY: контракт функции — валидный изменяемый массив.
    unsafe {
        element_slot(arr, index).relaxed_store(value);
    }
}

/// Запись элемента с release без барьера.
///
/// Вход: `arr`; `index`; `value`. Выход: нет.
/// Зависимости: [`element_slot`]. Побочные эффекты: записывает элемент.
///
/// # Safety
/// Массив обязан быть валидным изменяемым объектом; требование безопасности.
pub unsafe fn set_release(arr: Tagged<FixedArray>, index: u32, value: Tagged<Object>) {
    // SAFETY: контракт функции — валидный изменяемый массив.
    unsafe {
        element_slot(arr, index).release_store(value);
    }
}

/// Запись элемента seq_cst без барьера.
///
/// Вход: `arr`; `index`; `value`. Выход: нет.
/// Зависимости: [`element_slot`]. Побочные эффекты: записывает элемент.
///
/// # Safety
/// Массив обязан быть валидным изменяемым объектом; требование безопасности.
pub unsafe fn set_seq_cst(arr: Tagged<FixedArray>, index: u32, value: Tagged<Object>) {
    // SAFETY: контракт функции — валидный изменяемый массив.
    unsafe {
        element_slot(arr, index).atomic_at().store(value.ptr(), Ordering::SeqCst);
    }
}

/// Обмен seq_cst; возвращает прежнее значение элемента.
///
/// Вход: `arr`; `index`; `value`. Выход: прежнее значение.
/// Зависимости: [`element_slot`]. Побочные эффекты: записывает элемент.
///
/// # Safety
/// Массив обязан быть валидным изменяемым объектом; требование безопасности.
pub unsafe fn swap_seq_cst(arr: Tagged<FixedArray>, index: u32, value: Tagged<Object>) -> Tagged<Object> {
    // SAFETY: контракт функции — валидный изменяемый массив.
    unsafe {
        Tagged::from_raw(element_slot(arr, index).atomic_at().swap(value.ptr(), Ordering::SeqCst))
    }
}

/// Сравнение с обменом seq_cst; возвращает прежнее значение элемента.
///
/// Вход: `arr`; `index`; `expected`; `value`. Выход: прежнее значение.
/// Зависимости: [`element_slot`]. Побочные эффекты: возможная запись.
///
/// # Safety
/// Массив обязан быть валидным изменяемым объектом; требование безопасности.
pub unsafe fn compare_and_swap_seq_cst(
    arr: Tagged<FixedArray>,
    index: u32,
    expected: Tagged<Object>,
    value: Tagged<Object>,
) -> Tagged<Object> {
    // SAFETY: контракт функции — валидный изменяемый массив.
    unsafe {
        let prev = element_slot(arr, index)
            .atomic_at()
            .compare_exchange(expected.ptr(), value.ptr(), Ordering::SeqCst, Ordering::SeqCst)
            .unwrap_or_else(|actual| actual);
        Tagged::from_raw(prev)
    }
}

#[cfg(test)]
mod tests {
    use super::super::fixed_array::*;
    use super::super::smi::from_int;
    use super::super::tagged::{FixedArray, Object, Tagged};

    /// Выровненный буфер фиксированного массива на 4 элемента.
    #[repr(align(8))]
    struct ArrayBuffer([u8; 48]);

    /// Проверяет элементы FixedArray всеми порядками, размеры и границы.
    #[test]
    fn fixed_array_elements_and_sizes() {
        let mut buf = ArrayBuffer([0u8; 48]);
        let base = std::ptr::addr_of_mut!(buf.0) as usize;
        let arr = Tagged::<FixedArray>::from_heap_address(base);
        assert_eq!(K_FIXED_ARRAY_HEADER_SIZE, 16);
        assert_eq!(size_for(4), 48);
        assert_eq!(offset_of_element_at(2), 32);
        assert_eq!(max_regular_capacity(), 16_382);
        // SAFETY: массив внутри валидного выровненного буфера на 4 элемента.
        unsafe {
            set_length(arr.unchecked_cast(), 3);
            assert_eq!(length(arr.unchecked_cast()).into_value(), 3);
            set(arr, 0, Tagged::<Object>::from_raw(from_int(42).ptr()));
            assert_eq!(get(arr, 0).ptr(), from_int(42).ptr());
            assert_eq!(get_acquire(arr, 0).ptr(), from_int(42).ptr());
            set_release(arr, 1, Tagged::<Object>::from_raw(from_int(-1).ptr()));
            assert_eq!(get_seq_cst(arr, 1).ptr(), from_int(-1).ptr());
            let old = swap_seq_cst(arr, 0, Tagged::<Object>::from_raw(from_int(7).ptr()));
            assert_eq!(old.ptr(), from_int(42).ptr());
            let prev = compare_and_swap_seq_cst(
                arr,
                0,
                Tagged::<Object>::from_raw(from_int(7).ptr()),
                Tagged::<Object>::from_raw(from_int(9).ptr()),
            );
            assert_eq!(prev.ptr(), from_int(7).ptr());
            assert_eq!(get(arr, 0).ptr(), from_int(9).ptr());
            assert_eq!(element_slot(arr, 2).address(), base + 32);
            assert_eq!(allocated_size(arr), 40);
            assert!(is_in_bounds(arr.unchecked_cast(), 2));
            assert!(!is_in_bounds(arr.unchecked_cast(), 3));
            assert!(!is_in_bounds(arr.unchecked_cast(), -1));
        }
    }
}
