//! Копирование элементов и обрезка фиксированных массивов из
//! `fixed-array-inl.h` эталона R0 для 64-битной цели.
//!
//! EmptyFixedArray — корневой пустой FixedArray (Torque type,
//! длина 0 всегда). TaggedArrayBase::CopyElements оригинала зовёт
//! heap CopyRange/MoveRange с барьерной политикой кучи; здесь
//!.copy выполняется прямым чтением/записью слотов с барьером
//! вызывающего на каждый элемент (порядок и границы — DCHECK
//! оригинала как assert). RightTrimArray кучи создаёт filler-объект,
//! поэтому длина читается acquire в AllocatedSize эталона; здесь
//! план обрезки и запись длины без filler-аллокации кучи.


use super::fixed_array::get as fixed_get;
use super::fixed_array_base::{length_acquire as base_length_acquire, length as base_length, set_length_release as base_set_length_release};
use super::tagged::{EmptyFixedArray, FixedArray, HeapObject, Object, Tagged, WeakFixedArray, K_HEAP_OBJECT_TAG};
use super::tagged_field::{WriteBarrierHook, WriteBarrierMode};
use super::tagged_member::TaggedMember;
use super::weak_fixed_arrays::{weak_get, weak_length_of, weak_set, K_WEAK_FIXED_ARRAY_HEADER_SIZE};

/// Длина корневого пустого FixedArray (canonical empty array эталона).
pub const K_EMPTY_FIXED_ARRAY_LENGTH: u32 = 0;
/// Размер заголовка FixedArray на 64-битной цели (база 16 из fixed_array_base).
pub const K_FIXED_ARRAY_COPY_HEADER_SIZE: usize = 16;

/// План RightTrim без аллокации filler-объекта кучи.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum RightTrimPlan {
    /// Новая ёмкость равна текущей — обрезка не нужна.
    NoOp,
    /// Требуется обрезка кучей до новой ёмкости.
    Trim,
}

/// Адрес объекта без тега по тегированному значению.
///
/// Вход: `ptr`. Выход: адрес в куче. Зависимости: нет. Побочные эффекты: нет.
const fn untagged(ptr: usize) -> usize {
    ptr.wrapping_sub(K_HEAP_OBJECT_TAG)
}

/// Ссылка на TaggedMember-слот по адресу объекта и смещению.
///
/// Вход: `address`; `offset`. Выход: ссылка на член поля.
/// Зависимости: нет. Побочные эффекты: нет.
///
/// # Safety
/// Смещение обязано указывать на валидный слот; требование безопасности.
unsafe fn member_at<'a, T>(address: usize, offset: usize) -> &'a TaggedMember<T> {
    // SAFETY: контракт помощника — валидный слот объекта по смещению.
    unsafe {
        &*((address + offset) as *const TaggedMember<T>)
    }
}

/// Является ли объект пустым FixedArray корней по длине базы.
///
/// Вход: `empty`. Выход: признак длины 0.
/// Зависимости: [`base_length`]. Побочные эффекты: нет.
///
/// # Safety
/// Объект обязан быть валидным EmptyFixedArray; требование безопасности.
pub unsafe fn is_empty_fixed_array_of(empty: Tagged<EmptyFixedArray>) -> bool {
    // SAFETY: контракт функции — валидный EmptyFixedArray.
    unsafe {
        base_length(empty.unchecked_cast::<super::tagged::FixedArrayBase>()).into_value() == K_EMPTY_FIXED_ARRAY_LENGTH
    }
}

/// Длина пустого FixedArray корней.
///
/// Вход: `empty`. Выход: всегда 0 при валидном объекте.
/// Зависимости: [`is_empty_fixed_array_of`]. Побочные эффекты: паника при ненулевой длине.
///
/// # Safety
/// Объект обязан быть валидным EmptyFixedArray; требование безопасности.
pub unsafe fn empty_fixed_array_length_of(empty: Tagged<EmptyFixedArray>) -> u32 {
    // SAFETY: контракт функции — валидный EmptyFixedArray.
    unsafe {
        assert!(is_empty_fixed_array_of(empty), "EmptyFixedArray с ненулевой длиной");
        K_EMPTY_FIXED_ARRAY_LENGTH
    }
}

/// Представляет корневой пустой массив как FixedArray теми же битами
/// (Torque type EmptyFixedArray extends FixedArray в эталоне).
///
/// Вход: `empty`. Выход: FixedArray.
/// Зависимости: нет. Побочные эффекты: нет.
pub const fn empty_to_fixed_array(empty: Tagged<EmptyFixedArray>) -> Tagged<FixedArray> {
    empty.unchecked_cast()
}

/// Ёмкость FixedArray acquire-чтением длины базы
/// (AllocatedSize базы эталона читает capacity с acquire из-за RightTrim).
///
/// Вход: `arr`. Выход: ёмкость в элементах.
/// Зависимости: [`base_length_acquire`]. Побочные эффекты: нет.
///
/// # Safety
/// Объект обязан быть валидным FixedArray; требование безопасности.
pub unsafe fn fixed_capacity_acquire_of(arr: Tagged<FixedArray>) -> u32 {
    // SAFETY: контракт функции — валидный FixedArray.
    unsafe {
        base_length_acquire(arr.unchecked_cast::<super::tagged::FixedArrayBase>()).into_value()
    }
}

/// Выделенный размер FixedArray по acquire-ёмкости (AllocatedSize эталона).
///
/// Вход: `arr`. Выход: размер в байтах.
/// Зависимости: [`fixed_capacity_acquire_of`]. Побочные эффекты: нет.
///
/// # Safety
/// Объект обязан быть валидным FixedArray; требование безопасности.
pub unsafe fn fixed_allocated_size_of(arr: Tagged<FixedArray>) -> i32 {
    // SAFETY: контракт функции — валидный FixedArray.
    unsafe {
        (16 + fixed_capacity_acquire_of(arr) * 8) as i32
    }
}

/// Адрес первого элемента FixedArray (RawFieldOfFirstElement эталона).
///
/// Вход: `arr`. Выход: адрес слота первого элемента.
/// Зависимости: [`untagged`]. Побочные эффекты: нет.
pub const fn raw_first_element_address_of(arr: Tagged<FixedArray>) -> usize {
    untagged(arr.ptr()) + K_FIXED_ARRAY_COPY_HEADER_SIZE
}

/// Адрес элемента FixedArray по индексу (RawFieldOfElementAt эталона).
///
/// Вход: `arr`; `index`. Выход: адрес слота.
/// Зависимости: [`raw_first_element_address_of`]. Побочные эффекты: нет.
pub const fn raw_element_address_of(arr: Tagged<FixedArray>, index: u32) -> usize {
    raw_first_element_address_of(arr) + index as usize * 8
}

/// Копирует диапазон элементов FixedArray попарно с барьером на элемент
/// (CopyElements базы эталона; heap CopyRange — слой кучи).
///
/// Вход: `dst`; `dst_index`; `src`; `src_index`; `len`; `mode`; `barrier`.
/// Выход: нет. Зависимости: [`fixed_get`], [`fixed_set`].
/// Побочные эффекты: записывает слоты цели; паника вне границ.
///
/// # Safety
/// Оба объекта обязаны быть валидными FixedArray; требование безопасности.
pub unsafe fn copy_elements_of<B: WriteBarrierHook>(
    dst: Tagged<FixedArray>,
    dst_index: u32,
    src: Tagged<FixedArray>,
    src_index: u32,
    len: u32,
    mode: WriteBarrierMode,
    barrier: &mut B,
) {
    // SAFETY: контракт функции — валидные FixedArray.
    unsafe {
        if len == 0 {
            return;
        }
        let dst_capacity = fixed_capacity_acquire_of(dst);
        let src_capacity = fixed_capacity_acquire_of(src);
        assert!(
            dst_index < dst_capacity && dst_index + len <= dst_capacity,
            "копирование цели вне ёмкости FixedArray"
        );
        assert!(
            src_index < src_capacity && src_index + len <= src_capacity,
            "копирование источника вне ёмкости FixedArray"
        );
        for offset in 0..len {
            let value = fixed_get(src, src_index + offset);
            member_at::<Object>(
                untagged(dst.ptr()),
                K_FIXED_ARRAY_COPY_HEADER_SIZE + (dst_index + offset) as usize * 8,
            )
            .relaxed_store_with_barrier(
                dst.unchecked_cast::<HeapObject>(),
                value,
                mode,
                barrier,
            );
        }
    }
}

/// Копирует диапазон WeakFixedArray попарно с барьером на элемент
/// (CopyElements базы эталона для MaybeObject элементов).
///
/// Вход: `dst`; `dst_index`; `src`; `src_index`; `len`; `mode`; `barrier`.
/// Выход: нет. Зависимости: [`weak_get`], [`weak_set`].
/// Побочные эффекты: записывает слоты цели; паника вне границ.
///
/// # Safety
/// Оба объекта обязаны быть валидными WeakFixedArray; требование безопасности.
pub unsafe fn copy_weak_elements_of<B: WriteBarrierHook>(
    dst: Tagged<WeakFixedArray>,
    dst_index: u32,
    src: Tagged<WeakFixedArray>,
    src_index: u32,
    len: u32,
    mode: WriteBarrierMode,
    barrier: &mut B,
) {
    // SAFETY: контракт функции — валидные WeakFixedArray.
    unsafe {
        if len == 0 {
            return;
        }
        let dst_capacity = weak_length_of(dst);
        let src_capacity = weak_length_of(src);
        assert!(dst_index < dst_capacity && dst_index + len <= dst_capacity, "копирование цели вне WeakFixedArray");
        assert!(src_index < src_capacity && src_index + len <= src_capacity, "копирование источника вне WeakFixedArray");
        for offset in 0..len {
            let value = weak_get(src, src_index + offset);
            weak_set(dst, dst_index + offset, value, mode, barrier);
        }
    }
}

/// План обрезки WeakFixedArray по новой ёмкости
/// (RightTrim базы эталона без filler-кучи: CHECK границ как assert).
///
/// Вход: `arr`; `new_capacity` положительная и не больше текущей.
/// Выход: план обрезки. Зависимости: [`weak_length_of`].
/// Побочные эффекты: паника при нулевой или превышающей ёмкости.
///
/// # Safety
/// Объект обязан быть валидным WeakFixedArray; требование безопасности.
pub unsafe fn right_trim_plan_of(arr: Tagged<WeakFixedArray>, new_capacity: u32) -> RightTrimPlan {
    // SAFETY: контракт функции — валидный WeakFixedArray.
    unsafe {
        let old_capacity = weak_length_of(arr);
        assert!(new_capacity > 0, "RightTrim: новая ёмкость обязана быть положительной");
        assert!(new_capacity <= old_capacity, "RightTrim: новая ёмкость сверх текущей");
        if new_capacity == old_capacity {
            RightTrimPlan::NoOp
        } else {
            RightTrimPlan::Trim
        }
    }
}

/// Публикует новую длину FixedArray release-записью базы
/// (шаг публикации RightTrimArray эталона без filler-объекта кучи).
///
/// Вход: `arr`; `value`. Выход: нет.
/// Зависимости: [`base_set_length_release`]. Побочные эффекты: записывает длину.
///
/// # Safety
/// Объект обязан быть валидным изменяемым FixedArray; требование безопасности.
pub unsafe fn publish_fixed_length_release(arr: Tagged<FixedArray>, value: u32) {
    // SAFETY: контракт функции — валидный изменяемый FixedArray.
    unsafe {
        base_set_length_release(arr.unchecked_cast::<super::tagged::FixedArrayBase>(), value);
    }
}

/// Заголовок WeakFixedArray для адресной арифметики копирования.
pub const K_WEAK_COPY_HEADER_SIZE: usize = K_WEAK_FIXED_ARRAY_HEADER_SIZE;

#[cfg(test)]
mod tests {
    use super::super::fixed_array_copy::*;
    use super::super::tagged::{FixedArray, Object, Tagged, WeakFixedArray};
    use super::super::tagged_field::{NoWriteBarrier, RecordingBarrier, WriteBarrierMode};
    use super::super::weak_fixed_arrays::{weak_get, weak_set};

    /// Буферы FixedArray на 4 элемента и WeakFixedArray на 3.
    #[repr(align(8))]
    struct Buffer([u8; 48]);
    #[repr(align(8))]
    struct WeakBuffer([u8; 40]);

    /// Проверяет EmptyFixedArray, копирование FixedArray и acquire-длину.
    #[test]
    fn empty_and_copy_fixed_array() {
        assert_eq!(K_EMPTY_FIXED_ARRAY_LENGTH, 0);
        let mut src_buf = Buffer([0u8; 48]);
        let mut dst_buf = Buffer([0u8; 48]);
        let mut empty_buf = Buffer([0u8; 48]);
        let src_base = std::ptr::addr_of_mut!(src_buf.0) as usize;
        let dst_base = std::ptr::addr_of_mut!(dst_buf.0) as usize;
        let src = Tagged::<FixedArray>::from_heap_address(src_base);
        let dst = Tagged::<FixedArray>::from_heap_address(dst_base);
        let empty = Tagged::<super::super::tagged::EmptyFixedArray>::from_heap_address(std::ptr::addr_of_mut!(empty_buf.0) as usize);
        let mut barrier = RecordingBarrier::default();
        // SAFETY: объекты внутри валидных выровненных буферов.
        unsafe {
            assert!(is_empty_fixed_array_of(empty));
            assert_eq!(empty_fixed_array_length_of(empty), 0);
            assert_eq!(empty_to_fixed_array(empty), Tagged::<FixedArray>::from_raw(empty.ptr()));
            std::ptr::write((src_base + 8) as *mut u32, 4);
            std::ptr::write((dst_base + 8) as *mut u32, 4);
            super::super::fixed_array::set(src, 0, Tagged::<Object>::from_raw(0x3a01));
            super::super::fixed_array::set(src, 1, Tagged::<Object>::from_raw(0x3a03));
            super::super::fixed_array::set(src, 2, Tagged::<Object>::from_raw(0x3a05));
            super::super::fixed_array::set(src, 3, Tagged::<Object>::from_raw(0x3a07));
            copy_elements_of(dst, 1, src, 0, 2, WriteBarrierMode::UpdateWriteBarrier, &mut barrier);
            assert_eq!(barrier.calls, 2);
            assert_eq!(super::super::fixed_array::get(dst, 1).ptr(), 0x3a01);
            assert_eq!(super::super::fixed_array::get(dst, 2).ptr(), 0x3a03);
            assert_eq!(fixed_allocated_size_of(src), 48);
            assert_eq!(fixed_capacity_acquire_of(src), 4);
            copy_elements_of(dst, 0, src, 0, 0, WriteBarrierMode::SkipWriteBarrier, &mut NoWriteBarrier);
            assert_eq!(barrier.calls, 2);
            assert_eq!(raw_first_element_address_of(dst), dst_base + 16);
            assert_eq!(raw_element_address_of(dst, 2), dst_base + 32);
        }
    }

    /// Проверяет копирование WeakFixedArray и right-trim план.
    #[test]
    fn copy_weak_and_trim_plan() {
        let mut src_buf = WeakBuffer([0u8; 40]);
        let mut dst_buf = WeakBuffer([0u8; 40]);
        let src_base = std::ptr::addr_of_mut!(src_buf.0) as usize;
        let dst_base = std::ptr::addr_of_mut!(dst_buf.0) as usize;
        let src = Tagged::<WeakFixedArray>::from_heap_address(src_base);
        let dst = Tagged::<WeakFixedArray>::from_heap_address(dst_base);
        let mut barrier = RecordingBarrier::default();
        // SAFETY: объекты внутри валидных выровненных буферов.
        unsafe {
            std::ptr::write((src_base + 8) as *mut u32, 3);
            std::ptr::write((dst_base + 8) as *mut u32, 3);
            weak_set(src, 0, Tagged::<super::super::tagged::MaybeObject>::from_raw(0x3b03), WriteBarrierMode::SkipWriteBarrier, &mut NoWriteBarrier);
            weak_set(src, 2, Tagged::<super::super::tagged::MaybeObject>::from_raw(0x3b07), WriteBarrierMode::SkipWriteBarrier, &mut NoWriteBarrier);
            copy_weak_elements_of(dst, 0, src, 0, 3, WriteBarrierMode::UpdateWriteBarrier, &mut barrier);
            assert_eq!(weak_get(dst, 0).ptr(), 0x3b03);
            assert_eq!(weak_get(dst, 2).ptr(), 0x3b07);
            assert_eq!(right_trim_plan_of(dst, 3), RightTrimPlan::NoOp);
            assert_eq!(right_trim_plan_of(dst, 1), RightTrimPlan::Trim);
        }
    }

    /// Проверяет панику копирования вне диапазона.
    #[test]
    #[should_panic]
    fn copy_out_of_bounds_panics() {
        let mut src_buf = Buffer([0u8; 48]);
        let mut dst_buf = Buffer([0u8; 48]);
        let src_base = std::ptr::addr_of_mut!(src_buf.0) as usize;
        let dst_base = std::ptr::addr_of_mut!(dst_buf.0) as usize;
        let src = Tagged::<FixedArray>::from_heap_address(src_base);
        let dst = Tagged::<FixedArray>::from_heap_address(dst_base);
        // SAFETY: объекты валидны; паника ожидаема по границам копирования.
        unsafe {
            std::ptr::write((src_base + 8) as *mut u32, 2);
            std::ptr::write((dst_base + 8) as *mut u32, 2);
            copy_elements_of(dst, 1, src, 0, 2, WriteBarrierMode::SkipWriteBarrier, &mut NoWriteBarrier);
        }
    }
}
