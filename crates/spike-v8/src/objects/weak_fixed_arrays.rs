//! Порт слабых фиксированных массивов из `fixed-array.h` и
//! `fixed-array-inl.h` эталона R0 для 64-битной цели.
//!
//! Семейство TaggedArrayBase с элементами MaybeObject на базе
//! FixedArrayBase/TrustedFixedArrayBase: WeakFixedArray,
//! WeakHomomorphicFixedArray (кеш обратной связи), TrustedWeakFixedArray
//! на базе TrustedFixedArrayBase и ProtectedWeakFixedArray
//! (MaybeWeak<TrustedObject>|Smi элементами protected-слотами).
//! Раскладка всех: length u32 @8, padding @12, заголовок 16 байт,
//! элементы с @16. Доступы TaggedArrayBase эталона relaxed
//! (plain-варианты тоже relaxed-load в inl), запись relaxed с
//! барьером; seq_cst-варианты базы здесь не нужны вызывающим
//! weak-путям TransitionArray/Code. New фабричные аллокации — слой кучи.


use super::tagged::{
    HeapObject, MaybeObject, Object, Smi, Tagged, TrustedWeakFixedArray, WeakFixedArray, WeakHomomorphicFixedArray,
    ProtectedWeakFixedArray, K_HEAP_OBJECT_TAG,
};
use super::tagged_field::{WriteBarrierHook, WriteBarrierMode};
use super::tagged_member::TaggedMember;

/// Смещение length_ слабых фиксированных массивов (база FixedArrayBase).
pub const K_WEAK_FIXED_ARRAY_LENGTH_OFFSET: usize = 8;
/// Смещение optional_padding_ после length_.
pub const K_WEAK_FIXED_ARRAY_PADDING_OFFSET: usize = 12;
/// Размер заголовка слабых фиксированных массивов.
pub const K_WEAK_FIXED_ARRAY_HEADER_SIZE: usize = 16;

/// Адрес объекта без тега по тегированному значению.
///
/// Вход: `ptr`. Выход: адрес в куче. Зависимости: нет. Побочные эффекты: нет.
const fn untagged(ptr: usize) -> usize {
    ptr.wrapping_sub(K_HEAP_OBJECT_TAG)
}

/// Длина массива plain-загрузкой u32 @8.
///
/// Вход: `address` — адрес объекта без тега. Выход: длина в элементах.
/// Зависимости: нет. Побочные эффекты: нет.
///
/// # Safety
/// Объект обязан быть валидным слабым массивом; требование безопасности.
unsafe fn length_at(address: usize) -> u32 {
    // SAFETY: контракт помощника — валидный слабый массив.
    unsafe {
        std::ptr::read((address + K_WEAK_FIXED_ARRAY_LENGTH_OFFSET) as *const u32)
    }
}

/// Ссылка на элементный слот с проверкой индекса против длины.
///
/// Вход: `address`; `index` меньше длины. Выход: ссылка на слот.
/// Зависимости: нет. Побочные эффекты: паника вне длины.
///
/// # Safety
/// Индекс обязан быть внутри длины валидного массива; требование безопасности.
unsafe fn element_member<'a>(address: usize, index: u32) -> &'a TaggedMember<MaybeObject> {
    // SAFETY: контракт помощника — индекс внутри длины валидного массива.
    unsafe {
        assert!(index < length_at(address), "индекс элемента слабого массива вне длины");
        &*((address + K_WEAK_FIXED_ARRAY_HEADER_SIZE + index as usize * 8) as *const TaggedMember<MaybeObject>)
    }
}

/// Выделенный размер по длине: заголовок плюс элементы по 8 байт.
///
/// Вход: `length`. Выход: размер в байтах с wrap-арифметикой базы.
/// Зависимости: нет. Побочные эффекты: нет.
pub const fn allocated_size_for_length(length: u32) -> i32 {
    (K_WEAK_FIXED_ARRAY_HEADER_SIZE as i32).wrapping_add((length as i32).wrapping_mul(8))
}

/// Длина WeakFixedArray plain-загрузкой.
///
/// Вход: `arr`. Выход: число элементов.
/// Зависимости: [`length_at`]. Побочные эффекты: нет.
///
/// # Safety
/// Объект обязан быть валидным WeakFixedArray; требование безопасности.
pub unsafe fn weak_length_of(arr: Tagged<WeakFixedArray>) -> u32 {
    // SAFETY: контракт функции — валидный WeakFixedArray.
    unsafe {
        length_at(untagged(arr.ptr()))
    }
}

/// Читает элемент WeakFixedArray relaxed-загрузкой (get базы эталона).
///
/// Вход: `arr`; `index` меньше длины. Выход: maybe-значение.
/// Зависимости: [`element_member`]. Побочные эффекты: паника вне длины.
///
/// # Safety
/// Объект обязан быть валидным WeakFixedArray; требование безопасности.
pub unsafe fn weak_get(arr: Tagged<WeakFixedArray>, index: u32) -> Tagged<MaybeObject> {
    // SAFETY: контракт функции — валидный WeakFixedArray.
    unsafe {
        element_member(untagged(arr.ptr()), index).relaxed_load()
    }
}

/// Записывает элемент WeakFixedArray relaxed-записью с барьером.
///
/// Вход: `arr`; `index` меньше длины; `value`; `mode`; `barrier`. Выход: нет.
/// Зависимости: [`element_member`]. Побочные эффекты: записывает слот; паника вне длины.
///
/// # Safety
/// Объект обязан быть валидным WeakFixedArray; требование безопасности.
pub unsafe fn weak_set<B: WriteBarrierHook>(
    arr: Tagged<WeakFixedArray>,
    index: u32,
    value: Tagged<MaybeObject>,
    mode: WriteBarrierMode,
    barrier: &mut B,
) {
    // SAFETY: контракт функции — валидный WeakFixedArray.
    unsafe {
        element_member(untagged(arr.ptr()), index)
            .relaxed_store_with_barrier(arr.unchecked_cast::<HeapObject>(), value, mode, barrier);
    }
}

/// Записывает Smi-элемент WeakFixedArray без барьера (set Smi базы эталона).
///
/// Вход: `arr`; `index` меньше длины; `value`. Выход: нет.
/// Зависимости: [`element_member`]. Побочные эффекты: записывает слот; паника вне длины.
///
/// # Safety
/// Объект обязан быть валидным WeakFixedArray; требование безопасности.
pub unsafe fn weak_set_smi(arr: Tagged<WeakFixedArray>, index: u32, value: Tagged<Smi>) {
    // SAFETY: контракт функции — валидный WeakFixedArray.
    unsafe {
        element_member(untagged(arr.ptr()), index).relaxed_store_no_write_barrier(value.unchecked_cast());
    }
}

/// Выделенный размер WeakFixedArray по хранимой длине.
///
/// Вход: `arr`. Выход: размер в байтах.
/// Зависимости: [`weak_length_of`], [`allocated_size_for_length`]. Побочные эффекты: нет.
///
/// # Safety
/// Объект обязан быть валидным WeakFixedArray; требование безопасности.
pub unsafe fn weak_allocated_size_of(arr: Tagged<WeakFixedArray>) -> i32 {
    // SAFETY: контракт функции — валидный WeakFixedArray.
    unsafe {
        allocated_size_for_length(weak_length_of(arr))
    }
}

/// Длина WeakHomomorphicFixedArray plain-загрузкой.
///
/// Вход: `arr`. Выход: число элементов.
/// Зависимости: [`length_at`]. Побочные эффекты: нет.
///
/// # Safety
/// Объект обязан быть валидным WeakHomomorphicFixedArray; требование безопасности.
pub unsafe fn homomorphic_length_of(arr: Tagged<WeakHomomorphicFixedArray>) -> u32 {
    // SAFETY: контракт функции — валидный WeakHomomorphicFixedArray.
    unsafe {
        length_at(untagged(arr.ptr()))
    }
}

/// Читает элемент гомоморфного кеша relaxed-загрузкой.
///
/// Вход: `arr`; `index` меньше длины. Выход: maybe-значение.
/// Зависимости: [`element_member`]. Побочные эффекты: паника вне длины.
///
/// # Safety
/// Объект обязан быть валидным WeakHomomorphicFixedArray; требование безопасности.
pub unsafe fn homomorphic_get(arr: Tagged<WeakHomomorphicFixedArray>, index: u32) -> Tagged<MaybeObject> {
    // SAFETY: контракт функции — валидный WeakHomomorphicFixedArray.
    unsafe {
        element_member(untagged(arr.ptr()), index).relaxed_load()
    }
}

/// Записывает элемент гомоморфного кеша relaxed-записью с барьером.
///
/// Вход: `arr`; `index` меньше длины; `value`; `mode`; `barrier`. Выход: нет.
/// Зависимости: [`element_member`]. Побочные эффекты: записывает слот; паника вне длины.
///
/// # Safety
/// Объект обязан быть валидным WeakHomomorphicFixedArray; требование безопасности.
pub unsafe fn homomorphic_set<B: WriteBarrierHook>(
    arr: Tagged<WeakHomomorphicFixedArray>,
    index: u32,
    value: Tagged<MaybeObject>,
    mode: WriteBarrierMode,
    barrier: &mut B,
) {
    // SAFETY: контракт функции — валидный WeakHomomorphicFixedArray.
    unsafe {
        element_member(untagged(arr.ptr()), index)
            .relaxed_store_with_barrier(arr.unchecked_cast::<HeapObject>(), value, mode, barrier);
    }
}

/// Длина TrustedWeakFixedArray plain-загрузкой базы TrustedFixedArrayBase.
///
/// Вход: `arr`. Выход: число элементов.
/// Зависимости: [`length_at`]. Побочные эффекты: нет.
///
/// # Safety
/// Объект обязан быть валидным TrustedWeakFixedArray; требование безопасности.
pub unsafe fn trusted_weak_length_of(arr: Tagged<TrustedWeakFixedArray>) -> u32 {
    // SAFETY: контракт функции — валидный TrustedWeakFixedArray.
    unsafe {
        length_at(untagged(arr.ptr()))
    }
}

/// Читает элемент TrustedWeakFixedArray relaxed-загрузкой.
///
/// Вход: `arr`; `index` меньше длины. Выход: maybe-значение.
/// Зависимости: [`element_member`]. Побочные эффекты: паника вне длины.
///
/// # Safety
/// Объект обязан быть валидным TrustedWeakFixedArray; требование безопасности.
pub unsafe fn trusted_weak_get(arr: Tagged<TrustedWeakFixedArray>, index: u32) -> Tagged<MaybeObject> {
    // SAFETY: контракт функции — валидный TrustedWeakFixedArray.
    unsafe {
        element_member(untagged(arr.ptr()), index).relaxed_load()
    }
}

/// Записывает элемент TrustedWeakFixedArray relaxed-записью с барьером.
///
/// Вход: `arr`; `index` меньше длины; `value`; `mode`; `barrier`. Выход: нет.
/// Зависимости: [`element_member`]. Побочные эффекты: записывает слот; паника вне длины.
///
/// # Safety
/// Объект обязан быть валидным TrustedWeakFixedArray; требование безопасности.
pub unsafe fn trusted_weak_set<B: WriteBarrierHook>(
    arr: Tagged<TrustedWeakFixedArray>,
    index: u32,
    value: Tagged<MaybeObject>,
    mode: WriteBarrierMode,
    barrier: &mut B,
) {
    // SAFETY: контракт функции — валидный TrustedWeakFixedArray.
    unsafe {
        element_member(untagged(arr.ptr()), index)
            .relaxed_store_with_barrier(arr.unchecked_cast::<HeapObject>(), value, mode, barrier);
    }
}

/// Выделенный размер TrustedWeakFixedArray по длине.
///
/// Вход: `arr`. Выход: размер в байтах.
/// Зависимости: [`trusted_weak_length_of`], [`allocated_size_for_length`]. Побочные эффекты: нет.
///
/// # Safety
/// Объект обязан быть валидным TrustedWeakFixedArray; требование безопасности.
pub unsafe fn trusted_weak_allocated_size_of(arr: Tagged<TrustedWeakFixedArray>) -> i32 {
    // SAFETY: контракт функции — валидный TrustedWeakFixedArray.
    unsafe {
        allocated_size_for_length(trusted_weak_length_of(arr))
    }
}

/// Размер для заданной длины доверенного слабого массива (SizeFor зеркала).
///
/// Вход: `length`. Выход: размер в байтах.
/// Зависимости: [`allocated_size_for_length`]. Побочные эффекты: нет.
pub const fn trusted_weak_allocated_size_for_length(length: u32) -> i32 {
    allocated_size_for_length(length)
}

/// Длина ProtectedWeakFixedArray plain-загрузкой базы TrustedFixedArrayBase.
///
/// Вход: `arr`. Выход: число элементов.
/// Зависимости: [`length_at`]. Побочные эффекты: нет.
///
/// # Safety
/// Объект обязан быть валидным ProtectedWeakFixedArray; требование безопасности.
pub unsafe fn protected_weak_length_of(arr: Tagged<ProtectedWeakFixedArray>) -> u32 {
    // SAFETY: контракт функции — валидный ProtectedWeakFixedArray.
    unsafe {
        length_at(untagged(arr.ptr()))
    }
}

/// Читает элемент ProtectedWeakFixedArray как Object теми же битами
/// (MaybeWeak<TrustedObject>|Smi элементы protected-слотами эталона).
///
/// Вход: `arr`; `index` меньше длины. Выход: значение слота.
/// Зависимости: [`element_member`]. Побочные эффекты: паника вне длины.
///
/// # Safety
/// Объект обязан быть валидным ProtectedWeakFixedArray; требование безопасности.
pub unsafe fn protected_weak_get(arr: Tagged<ProtectedWeakFixedArray>, index: u32) -> Tagged<Object> {
    // SAFETY: контракт функции — валидный ProtectedWeakFixedArray.
    unsafe {
        element_member(untagged(arr.ptr()), index).relaxed_load().unchecked_cast::<Object>()
    }
}

/// Записывает элемент ProtectedWeakFixedArray relaxed-записью с барьером.
///
/// Вход: `arr`; `index` меньше длины; `value`; `mode`; `barrier`. Выход: нет.
/// Зависимости: [`element_member`]. Побочные эффекты: записывает слот; паника вне длины.
///
/// # Safety
/// Объект обязан быть валидным ProtectedWeakFixedArray; требование безопасности.
pub unsafe fn protected_weak_set<B: WriteBarrierHook>(
    arr: Tagged<ProtectedWeakFixedArray>,
    index: u32,
    value: Tagged<Object>,
    mode: WriteBarrierMode,
    barrier: &mut B,
) {
    // SAFETY: контракт функции — валидный ProtectedWeakFixedArray.
    unsafe {
        element_member(untagged(arr.ptr()), index)
            .relaxed_store_with_barrier(arr.unchecked_cast::<HeapObject>(), value.unchecked_cast::<MaybeObject>(), mode, barrier);
    }
}

/// Записывает Smi-элемент ProtectedWeakFixedArray без барьера.
///
/// Вход: `arr`; `index` меньше длины; `value`. Выход: нет.
/// Зависимости: [`element_member`]. Побочные эффекты: записывает слот; паника вне длины.
///
/// # Safety
/// Объект обязан быть валидным ProtectedWeakFixedArray; требование безопасности.
pub unsafe fn protected_weak_set_smi(arr: Tagged<ProtectedWeakFixedArray>, index: u32, value: Tagged<Smi>) {
    // SAFETY: контракт функции — валидный ProtectedWeakFixedArray.
    unsafe {
        element_member(untagged(arr.ptr()), index).relaxed_store_no_write_barrier(value.unchecked_cast());
    }
}

/// Выделенный размер ProtectedWeakFixedArray по хранимой длине.
///
/// Вход: `arr`. Выход: размер в байтах.
/// Зависимости: [`protected_weak_length_of`], [`allocated_size_for_length`]. Побочные эффекты: нет.
///
/// # Safety
/// Объект обязан быть валидным ProtectedWeakFixedArray; требование безопасности.
pub unsafe fn protected_weak_allocated_size_of(arr: Tagged<ProtectedWeakFixedArray>) -> i32 {
    // SAFETY: контракт функции — валидный ProtectedWeakFixedArray.
    unsafe {
        allocated_size_for_length(protected_weak_length_of(arr))
    }
}

#[cfg(test)]
mod tests {
    use super::super::smi::from_int;
    use super::super::tagged::{MaybeObject, Object, Tagged, WeakFixedArray, WeakHomomorphicFixedArray};
    use super::super::tagged_field::{NoWriteBarrier, RecordingBarrier, WriteBarrierMode};
    use super::super::weak_fixed_arrays::*;

    /// Буферы слабых массивов на 2 элемента.
    #[repr(align(8))]
    struct Buffer([u8; 32]);

    /// Проверяет WeakFixedArray и WeakHomomorphicFixedArray.
    #[test]
    fn weak_fixed_array_variants() {
        assert_eq!(K_WEAK_FIXED_ARRAY_LENGTH_OFFSET, 8);
        assert_eq!(K_WEAK_FIXED_ARRAY_HEADER_SIZE, 16);
        let mut weak_buf = Buffer([0u8; 32]);
        let mut homo_buf = Buffer([0u8; 32]);
        let weak_base = std::ptr::addr_of_mut!(weak_buf.0) as usize;
        let homo_base = std::ptr::addr_of_mut!(homo_buf.0) as usize;
        let weak = Tagged::<WeakFixedArray>::from_heap_address(weak_base);
        let homo = Tagged::<WeakHomomorphicFixedArray>::from_heap_address(homo_base);
        let mut barrier = RecordingBarrier::default();
        // SAFETY: объекты внутри валидных выровненных буферов.
        unsafe {
            std::ptr::write((weak_base + 8) as *mut u32, 2);
            std::ptr::write((homo_base + 8) as *mut u32, 2);
            assert_eq!(weak_length_of(weak), 2);
            assert_eq!(homomorphic_length_of(homo), 2);
            assert_eq!(weak_allocated_size_of(weak), 32);
            let v0 = Tagged::<MaybeObject>::from_raw(0x3803);
            weak_set(weak, 0, v0, WriteBarrierMode::UpdateWriteBarrier, &mut barrier);
            assert_eq!(barrier.calls, 1);
            assert_eq!(weak_get(weak, 0), v0);
            weak_set_smi(weak, 1, from_int(9));
            assert_eq!(weak_get(weak, 1).ptr(), from_int(9).ptr());
            let v1 = Tagged::<MaybeObject>::from_raw(0x3805);
            homomorphic_set(homo, 1, v1, WriteBarrierMode::SkipWriteBarrier, &mut NoWriteBarrier);
            assert_eq!(homomorphic_get(homo, 1), v1);
        }
    }

    /// Проверяет Trusted/Protected weak-массивы.
    #[test]
    fn trusted_and_protected_weak_arrays() {
        assert_eq!(trusted_weak_allocated_size_for_length(2), 32);
        let mut trusted_buf = Buffer([0u8; 32]);
        let mut protected_buf = Buffer([0u8; 32]);
        let trusted_base = std::ptr::addr_of_mut!(trusted_buf.0) as usize;
        let protected_base = std::ptr::addr_of_mut!(protected_buf.0) as usize;
        let trusted = Tagged::<super::super::tagged::TrustedWeakFixedArray>::from_heap_address(trusted_base);
        let protected = Tagged::<super::super::tagged::ProtectedWeakFixedArray>::from_heap_address(protected_base);
        let mut barrier = RecordingBarrier::default();
        // SAFETY: объекты внутри валидных выровненных буферов.
        unsafe {
            std::ptr::write((trusted_base + 8) as *mut u32, 2);
            std::ptr::write((protected_base + 8) as *mut u32, 2);
            let v0 = Tagged::<MaybeObject>::from_raw(0x3903);
            trusted_weak_set(trusted, 0, v0, WriteBarrierMode::UpdateWriteBarrier, &mut barrier);
            assert_eq!(barrier.calls, 1);
            assert_eq!(trusted_weak_get(trusted, 0), v0);
            let pv = Tagged::<Object>::from_raw(0x3905);
            protected_weak_set(protected, 1, pv, WriteBarrierMode::SkipWriteBarrier, &mut NoWriteBarrier);
            assert_eq!(protected_weak_get(protected, 1), pv);
            protected_weak_set_smi(protected, 0, from_int(4));
            assert_eq!(protected_weak_get(protected, 0).ptr(), from_int(4).ptr());
            assert_eq!(protected_weak_allocated_size_of(protected), 32);
        }
    }

    /// Проверяет панику выхода за длину WeakFixedArray.
    #[test]
    #[should_panic]
    fn weak_get_out_of_bounds_panics() {
        let mut buf = Buffer([0u8; 32]);
        let base = std::ptr::addr_of_mut!(buf.0) as usize;
        let weak = Tagged::<WeakFixedArray>::from_heap_address(base);
        // SAFETY: объект валиден; паника ожидаема по границе длины.
        unsafe {
            std::ptr::write((base + 8) as *mut u32, 1);
            let _ = weak_get(weak, 1);
        }
    }
}
