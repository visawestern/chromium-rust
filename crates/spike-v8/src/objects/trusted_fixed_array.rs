//! Порт доверенного семейства фиксированных массивов эталона R0:
//! `TrustedFixedArrayBase`, `TrustedFixedArray`, `TrustedByteArray`
//! и `ProtectedFixedArray` из `fixed-array-base.tq`, `fixed-array.tq`
//! и `fixed-primitive-array.tq` для 64-битной цели.
//!
//! Раскладка зеркалит FixedArrayBase (база TrustedObject без полей):
//! length u32 (const) @8, optional_padding u32 @12, заголовок 16
//! байт; данные с @16. TrustedFixedArray — объекты Object[length]
//! (plain/acquire чтение, plain/release запись с барьером);
//! TrustedByteArray — байты uint8[length] (plain get/set и
//! невыровненные int-доступы); ProtectedFixedArray — объекты
//! TrustedObject|Smi[length] (здесь Object-слоты). Проверки границ
//! по length активны всегда (строже DCHECK эталона). Weak-варианты
//! (MaybeObject-элементы) — слой слабых слотов.


use super::tagged::{
    HeapObject, Object, ProtectedFixedArray, Tagged, TrustedByteArray, TrustedFixedArray, TrustedFixedArrayBase,
    K_HEAP_OBJECT_TAG,
};
use super::tagged_field::{WriteBarrierHook, WriteBarrierMode};
use super::tagged_member::TaggedMember;
use std::sync::atomic::{AtomicU32, Ordering};

/// Смещение length_ в TrustedFixedArrayBase (sizeof(TrustedObject)).
pub const K_TRUSTED_FIXED_ARRAY_LENGTH_OFFSET: usize = 8;
/// Смещение optional_padding_ после length_.
pub const K_TRUSTED_FIXED_ARRAY_PADDING_OFFSET: usize = 12;
/// Размер заголовка доверенных фиксированных массивов.
pub const K_TRUSTED_FIXED_ARRAY_HEADER_SIZE: usize = 16;
/// Максимальная ёмкость доверенных фиксированных массивов (kMaxCapacity базы).
pub const K_MAX_TRUSTED_FIXED_ARRAY_CAPACITY: u32 = 128 * 1024 * 1024;

/// Адрес объекта без тега по тегированному значению.
///
/// Вход: `ptr`. Выход: адрес в куче. Зависимости: нет. Побочные эффекты: нет.
const fn untagged(ptr: usize) -> usize {
    ptr.wrapping_sub(K_HEAP_OBJECT_TAG)
}

/// Атомарное представление length_.
///
/// Вход: `arr`. Выход: ссылка на AtomicU32 длины.
/// Зависимости: [`untagged`]. Побочные эффекты: нет.
///
/// # Safety
/// Объект обязан быть валидным TrustedFixedArrayBase; требование безопасности.
unsafe fn length_atomic<'a>(arr: Tagged<TrustedFixedArrayBase>) -> &'a AtomicU32 {
    // SAFETY: контракт помощника — валидное выровненное поле длины.
    unsafe {
        &*((untagged(arr.ptr()) + K_TRUSTED_FIXED_ARRAY_LENGTH_OFFSET) as *const AtomicU32)
    }
}

/// Проверяет индекс элемента против длины (граница всегда активна).
///
/// Вход: `length`; `index`. Выход: нет. Зависимости: нет. Побочные эффекты: паника вне длины.
fn assert_in_bounds(length: u32, index: u32) {
    assert!(index < length, "индекс элемента вне длины доверенного массива");
}

/// Читает length_ обычной загрузкой u32.
///
/// Вход: `arr`. Выход: длина массива.
/// Зависимости: [`length_atomic`]. Побочные эффекты: нет.
///
/// # Safety
/// Объект обязан быть валидным TrustedFixedArrayBase; требование безопасности.
pub unsafe fn trusted_length(arr: Tagged<TrustedFixedArrayBase>) -> u32 {
    // SAFETY: контракт функции — валидный TrustedFixedArrayBase.
    unsafe {
        std::ptr::read((untagged(arr.ptr()) + K_TRUSTED_FIXED_ARRAY_LENGTH_OFFSET) as *const u32)
    }
}

/// Читает длину как беззнаковую (ulength эталона — то же поле u32).
///
/// Вход: `arr`. Выход: длина массива.
/// Зависимости: [`trusted_length`]. Побочные эффекты: нет.
///
/// # Safety
/// Объект обязан быть валидным TrustedFixedArrayBase; требование безопасности.
pub unsafe fn trusted_ulength(arr: Tagged<TrustedFixedArrayBase>) -> u32 {
    // SAFETY: контракт функции — валидный TrustedFixedArrayBase.
    unsafe {
        trusted_length(arr)
    }
}

/// Relaxed-чтение length_ (length(RelaxedLoadTag) эталона).
///
/// Вход: `arr`. Выход: длина массива. Зависимости: [`length_atomic`]. Побочные эффекты: нет.
///
/// # Safety
/// Объект обязан быть валидным TrustedFixedArrayBase; требование безопасности.
pub unsafe fn trusted_length_relaxed(arr: Tagged<TrustedFixedArrayBase>) -> u32 {
    // SAFETY: контракт функции — валидный TrustedFixedArrayBase.
    unsafe {
        length_atomic(arr).load(Ordering::Relaxed)
    }
}

/// Acquire-чтение length_ (length(AcquireLoadTag) эталона).
///
/// Вход: `arr`. Выход: длина массива. Зависимости: [`length_atomic`]. Побочные эффекты: нет.
///
/// # Safety
/// Объект обязан быть валидным TrustedFixedArrayBase; требование безопасности.
pub unsafe fn trusted_length_acquire(arr: Tagged<TrustedFixedArrayBase>) -> u32 {
    // SAFETY: контракт функции — валидный TrustedFixedArrayBase.
    unsafe {
        length_atomic(arr).load(Ordering::Acquire)
    }
}

/// Записывает length_ обычной записью (аллокационная запись const-поля эталона).
///
/// Вход: `arr`; `value`. Выход: нет. Зависимости: [`length_atomic`]. Побочные эффекты: записывает поле.
///
/// # Safety
/// Объект обязан быть валидным изменяемым TrustedFixedArrayBase; требование безопасности.
pub unsafe fn set_trusted_length(arr: Tagged<TrustedFixedArrayBase>, value: u32) {
    // SAFETY: контракт функции — валидный изменяемый TrustedFixedArrayBase.
    unsafe {
        std::ptr::write(
            (untagged(arr.ptr()) + K_TRUSTED_FIXED_ARRAY_LENGTH_OFFSET) as *mut u32,
            value,
        );
    }
}

/// Записывает length_ release-записью (set_length с ReleaseStore эталона).
///
/// Вход: `arr`; `value`. Выход: нет. Зависимости: [`length_atomic`]. Побочные эффекты: записывает поле.
///
/// # Safety
/// Объект обязан быть валидным изменяемым TrustedFixedArrayBase; требование безопасности.
pub unsafe fn set_trusted_length_release(arr: Tagged<TrustedFixedArrayBase>, value: u32) {
    // SAFETY: контракт функции — валидный изменяемый TrustedFixedArrayBase.
    unsafe {
        length_atomic(arr).store(value, Ordering::Release);
    }
}

/// Ссылка на элементный слот по адресу объекта и индексу.
///
/// Вход: `address`; `index`. Выход: ссылка на член слота.
/// Зависимости: нет. Побочные эффекты: нет.
///
/// # Safety
/// Индекс обязан быть внутри массива; требование безопасности.
unsafe fn element_member<'a>(address: usize, index: u32) -> &'a TaggedMember<Object> {
    // SAFETY: контракт помощника — валидный элементный слот.
    unsafe {
        &*((address + K_TRUSTED_FIXED_ARRAY_HEADER_SIZE + index as usize * 8) as *const TaggedMember<Object>)
    }
}

/// Читает элемент TrustedFixedArray обычной загрузкой с проверкой границы.
///
/// Вход: `arr`; `index` меньше длины. Выход: элемент.
/// Зависимости: [`trusted_length`], [`element_member`]. Побочные эффекты: паника вне длины.
///
/// # Safety
/// Объект обязан быть валидным TrustedFixedArray; требование безопасности.
pub unsafe fn trusted_fixed_get(arr: Tagged<TrustedFixedArray>, index: u32) -> Tagged<Object> {
    // SAFETY: контракт функции — валидный TrustedFixedArray.
    unsafe {
        assert_in_bounds(trusted_length(arr.unchecked_cast()), index);
        element_member(untagged(arr.ptr()), index).load()
    }
}

/// Читает элемент TrustedFixedArray с acquire.
///
/// Вход: `arr`; `index` меньше длины. Выход: элемент.
/// Зависимости: [`trusted_length`], [`element_member`]. Побочные эффекты: паника вне длины.
///
/// # Safety
/// Объект обязан быть валидным TrustedFixedArray; требование безопасности.
pub unsafe fn trusted_fixed_get_acquire(arr: Tagged<TrustedFixedArray>, index: u32) -> Tagged<Object> {
    // SAFETY: контракт функции — валидный TrustedFixedArray.
    unsafe {
        assert_in_bounds(trusted_length(arr.unchecked_cast()), index);
        element_member(untagged(arr.ptr()), index).acquire_load()
    }
}

/// Записывает элемент TrustedFixedArray с барьером.
///
/// Вход: `arr`; `index` меньше длины; `value`; `mode`; `barrier`. Выход: нет.
/// Зависимости: [`trusted_length`], [`element_member`]. Побочные эффекты: записывает слот; паника вне длины.
///
/// # Safety
/// Объект обязан быть валидным TrustedFixedArray; требование безопасности.
pub unsafe fn trusted_fixed_set<B: WriteBarrierHook>(
    arr: Tagged<TrustedFixedArray>,
    index: u32,
    value: Tagged<Object>,
    mode: WriteBarrierMode,
    barrier: &mut B,
) {
    // SAFETY: контракт функции — валидный TrustedFixedArray.
    unsafe {
        assert_in_bounds(trusted_length(arr.unchecked_cast()), index);
        element_member(untagged(arr.ptr()), index)
            .store_with_barrier(arr.unchecked_cast::<HeapObject>(), value, mode, barrier);
    }
}

/// Записывает элемент TrustedFixedArray release-записью с барьером.
///
/// Вход: `arr`; `index` меньше длины; `value`; `mode`; `barrier`. Выход: нет.
/// Зависимости: [`trusted_length`], [`element_member`]. Побочные эффекты: записывает слот; паника вне длины.
///
/// # Safety
/// Объект обязан быть валидным TrustedFixedArray; требование безопасности.
pub unsafe fn trusted_fixed_set_release<B: WriteBarrierHook>(
    arr: Tagged<TrustedFixedArray>,
    index: u32,
    value: Tagged<Object>,
    mode: WriteBarrierMode,
    barrier: &mut B,
) {
    // SAFETY: контракт функции — валидный TrustedFixedArray.
    unsafe {
        assert_in_bounds(trusted_length(arr.unchecked_cast()), index);
        element_member(untagged(arr.ptr()), index)
            .release_store_with_barrier(arr.unchecked_cast::<HeapObject>(), value, mode, barrier);
    }
}

/// Полный размер TrustedFixedArray: заголовок плюс length слотов.
///
/// Вход: `arr`. Выход: размер в байтах.
/// Зависимости: [`trusted_length`]. Побочные эффекты: паника при переполнении i32.
///
/// # Safety
/// Объект обязан быть валидным TrustedFixedArray; требование безопасности.
pub unsafe fn trusted_fixed_allocated_size(arr: Tagged<TrustedFixedArray>) -> i32 {
    // SAFETY: контракт функции — валидный TrustedFixedArray.
    unsafe {
        let total = K_TRUSTED_FIXED_ARRAY_HEADER_SIZE + trusted_length(arr.unchecked_cast()) as usize * 8;
        i32::try_from(total).expect("размер TrustedFixedArray вне i32")
    }
}

/// Читает байт TrustedByteArray с проверкой границы.
///
/// Вход: `arr`; `index` меньше длины. Выход: байт.
/// Зависимости: [`trusted_length`]. Побочные эффекты: паника вне длины.
///
/// # Safety
/// Объект обязан быть валидным TrustedByteArray; требование безопасности.
pub unsafe fn trusted_byte_get(arr: Tagged<TrustedByteArray>, index: u32) -> u8 {
    // SAFETY: контракт функции — валидный TrustedByteArray.
    unsafe {
        assert_in_bounds(trusted_length(arr.unchecked_cast()), index);
        std::ptr::read((untagged(arr.ptr()) + K_TRUSTED_FIXED_ARRAY_HEADER_SIZE + index as usize) as *const u8)
    }
}

/// Записывает байт TrustedByteArray с проверкой границы.
///
/// Вход: `arr`; `index` меньше длины; `value`. Выход: нет.
/// Зависимости: [`trusted_length`]. Побочные эффекты: записывает байт; паника вне длины.
///
/// # Safety
/// Объект обязан быть валидным изменяемым TrustedByteArray; требование безопасности.
pub unsafe fn trusted_byte_set(arr: Tagged<TrustedByteArray>, index: u32, value: u8) {
    // SAFETY: контракт функции — валидный изменяемый TrustedByteArray.
    unsafe {
        assert_in_bounds(trusted_length(arr.unchecked_cast()), index);
        std::ptr::write(
            (untagged(arr.ptr()) + K_TRUSTED_FIXED_ARRAY_HEADER_SIZE + index as usize) as *mut u8,
            value,
        );
    }
}

/// Читает невыровненный u32 по байтовому смещению с проверкой конца.
///
/// Вход: `arr`; `offset` с offset+4 не больше длины. Выход: слово.
/// Зависимости: [`trusted_length`]. Побочные эффекты: паника вне длины.
///
/// # Safety
/// Объект обязан быть валидным TrustedByteArray; требование безопасности.
pub unsafe fn trusted_byte_get_int(arr: Tagged<TrustedByteArray>, offset: u32) -> u32 {
    // SAFETY: контракт функции — валидный TrustedByteArray.
    unsafe {
        let length = trusted_length(arr.unchecked_cast());
        let end = offset.checked_add(4).expect("смещение int вне длины");
        assert!(end <= length, "int-доступ выходит за длину TrustedByteArray");
        std::ptr::read_unaligned(
            (untagged(arr.ptr()) + K_TRUSTED_FIXED_ARRAY_HEADER_SIZE + offset as usize) as *const u32,
        )
    }
}

/// Записывает невыровненный u32 по байтовому смещению с проверкой конца.
///
/// Вход: `arr`; `offset` с offset+4 не больше длины; `value`. Выход: нет.
/// Зависимости: [`trusted_length`]. Побочные эффекты: записывает слово; паника вне длины.
///
/// # Safety
/// Объект обязан быть валидным изменяемым TrustedByteArray; требование безопасности.
pub unsafe fn trusted_byte_set_int(arr: Tagged<TrustedByteArray>, offset: u32, value: u32) {
    // SAFETY: контракт функции — валидный изменяемый TrustedByteArray.
    unsafe {
        let length = trusted_length(arr.unchecked_cast());
        let end = offset.checked_add(4).expect("смещение int вне длины");
        assert!(end <= length, "int-доступ выходит за длину TrustedByteArray");
        std::ptr::write_unaligned(
            (untagged(arr.ptr()) + K_TRUSTED_FIXED_ARRAY_HEADER_SIZE + offset as usize) as *mut u32,
            value,
        );
    }
}

/// Полный размер TrustedByteArray с выравниванием указателя.
///
/// Вход: `arr`. Выход: размер в байтах.
/// Зависимости: [`trusted_length`]. Побочные эффекты: паника при переполнении i32.
///
/// # Safety
/// Объект обязан быть валидным TrustedByteArray; требование безопасности.
pub unsafe fn trusted_byte_allocated_size(arr: Tagged<TrustedByteArray>) -> i32 {
    // SAFETY: контракт функции — валидный TrustedByteArray.
    unsafe {
        let total = K_TRUSTED_FIXED_ARRAY_HEADER_SIZE + trusted_length(arr.unchecked_cast()) as usize;
        let aligned = (total + 7) & !7;
        i32::try_from(aligned).expect("размер TrustedByteArray вне i32")
    }
}

/// Длина данных TrustedByteArray как i32 (data_size зеркала ByteArray).
///
/// Вход: `arr`. Выход: длина байтов.
/// Зависимости: [`trusted_length`]. Побочные эффекты: паника вне i32.
///
/// # Safety
/// Объект обязан быть валидным TrustedByteArray; требование безопасности.
pub unsafe fn trusted_byte_data_size(arr: Tagged<TrustedByteArray>) -> i32 {
    // SAFETY: контракт функции — валидный TrustedByteArray.
    unsafe {
        i32::try_from(trusted_length(arr.unchecked_cast())).expect("длина TrustedByteArray вне i32")
    }
}

/// Читает элемент ProtectedFixedArray обычной загрузкой с проверкой границы.
///
/// Вход: `arr`; `index` меньше длины. Выход: элемент.
/// Зависимости: [`trusted_length`], [`element_member`]. Побочные эффекты: паника вне длины.
///
/// # Safety
/// Объект обязан быть валидным ProtectedFixedArray; требование безопасности.
pub unsafe fn protected_fixed_get(arr: Tagged<ProtectedFixedArray>, index: u32) -> Tagged<Object> {
    // SAFETY: контракт функции — валидный ProtectedFixedArray.
    unsafe {
        assert_in_bounds(trusted_length(arr.unchecked_cast()), index);
        element_member(untagged(arr.ptr()), index).load()
    }
}

/// Читает элемент ProtectedFixedArray без проверок GC-пути
/// (unchecked_object_at эталона; граница здесь всё равно проверяется).
///
/// Вход: `arr`; `index` меньше длины. Выход: элемент.
/// Зависимости: [`trusted_length`], [`element_member`]. Побочные эффекты: паника вне длины.
///
/// # Safety
/// Объект обязан быть валидным ProtectedFixedArray; требование безопасности.
pub unsafe fn protected_fixed_unchecked_object_at(arr: Tagged<ProtectedFixedArray>, index: u32) -> Tagged<Object> {
    // SAFETY: контракт функции — валидный ProtectedFixedArray.
    unsafe {
        assert_in_bounds(trusted_length(arr.unchecked_cast()), index);
        element_member(untagged(arr.ptr()), index).load()
    }
}

/// Записывает элемент ProtectedFixedArray с барьером.
///
/// Вход: `arr`; `index` меньше длины; `value`; `mode`; `barrier`. Выход: нет.
/// Зависимости: [`trusted_length`], [`element_member`]. Побочные эффекты: записывает слот; паника вне длины.
///
/// # Safety
/// Объект обязан быть валидным ProtectedFixedArray; требование безопасности.
pub unsafe fn protected_fixed_set<B: WriteBarrierHook>(
    arr: Tagged<ProtectedFixedArray>,
    index: u32,
    value: Tagged<Object>,
    mode: WriteBarrierMode,
    barrier: &mut B,
) {
    // SAFETY: контракт функции — валидный ProtectedFixedArray.
    unsafe {
        assert_in_bounds(trusted_length(arr.unchecked_cast()), index);
        element_member(untagged(arr.ptr()), index)
            .store_with_barrier(arr.unchecked_cast::<HeapObject>(), value, mode, barrier);
    }
}

#[cfg(test)]
mod tests {
    use super::super::tagged::{HeapObject, Object, ProtectedFixedArray, Tagged, TrustedByteArray, TrustedFixedArray, TrustedFixedArrayBase};
    use super::super::tagged_field::{NoWriteBarrier, RecordingBarrier, WriteBarrierMode};
    use super::super::trusted_fixed_array::*;

    /// Буферы доверенных массивов: объекты 40, байты 32, защищённый 32.
    #[repr(align(8))]
    struct ObjectsBuffer([u8; 40]);
    #[repr(align(8))]
    struct BytesBuffer([u8; 32]);

    /// Проверяет длину базы и элементы TrustedFixedArray.
    #[test]
    fn trusted_fixed_array_elements() {
        assert_eq!(K_TRUSTED_FIXED_ARRAY_LENGTH_OFFSET, 8);
        assert_eq!(K_TRUSTED_FIXED_ARRAY_PADDING_OFFSET, 12);
        assert_eq!(K_TRUSTED_FIXED_ARRAY_HEADER_SIZE, 16);
        assert_eq!(K_MAX_TRUSTED_FIXED_ARRAY_CAPACITY, 128 * 1024 * 1024);
        let mut buf = ObjectsBuffer([0u8; 40]);
        let base = std::ptr::addr_of_mut!(buf.0) as usize;
        let array = Tagged::<TrustedFixedArray>::from_heap_address(base);
        let base_view = array.unchecked_cast::<TrustedFixedArrayBase>();
        let mut barrier = RecordingBarrier::default();
        // SAFETY: объект внутри валидного выровненного буфера.
        unsafe {
            std::ptr::write((base + 8) as *mut u32, 3);
            assert_eq!(trusted_length(base_view), 3);
            assert_eq!(trusted_ulength(base_view), 3);
            assert_eq!(trusted_length_relaxed(base_view), 3);
            assert_eq!(trusted_length_acquire(base_view), 3);
            assert_eq!(trusted_fixed_allocated_size(array), 40);
            let v0 = Tagged::<Object>::from_raw(0xf101);
            trusted_fixed_set(array, 0, v0, WriteBarrierMode::UpdateWriteBarrier, &mut barrier);
            assert_eq!(barrier.calls, 1);
            assert_eq!(trusted_fixed_get(array, 0), v0);
            let v1 = Tagged::<Object>::from_raw(0xf102);
            trusted_fixed_set_release(array, 1, v1, WriteBarrierMode::SkipWriteBarrier, &mut NoWriteBarrier);
            assert_eq!(trusted_fixed_get_acquire(array, 1), v1);
            assert_eq!(std::ptr::read((base + 16) as *const usize), v0.ptr());
            let _heap: Tagged<HeapObject> = array.unchecked_cast();
        }
    }

    /// Проверяет байты TrustedByteArray и невыровненные int-доступы.
    #[test]
    fn trusted_byte_array_elements() {
        let mut buf = BytesBuffer([0u8; 32]);
        let base = std::ptr::addr_of_mut!(buf.0) as usize;
        let array = Tagged::<TrustedByteArray>::from_heap_address(base);
        // SAFETY: объект внутри валидного выровненного буфера.
        unsafe {
            std::ptr::write((base + 8) as *mut u32, 5);
            assert_eq!(trusted_byte_allocated_size(array), 24);
            assert_eq!(trusted_byte_data_size(array), 5);
            trusted_byte_set(array, 0, 0xab);
            trusted_byte_set(array, 4, 0xcd);
            assert_eq!(trusted_byte_get(array, 0), 0xab);
            assert_eq!(trusted_byte_get(array, 4), 0xcd);
            trusted_byte_set_int(array, 1, 0x1122_3344);
            assert_eq!(trusted_byte_get_int(array, 1), 0x1122_3344);
        }
    }

    /// Проверяет элементы ProtectedFixedArray и панику выхода за длину.
    #[test]
    fn protected_fixed_array_elements() {
        let mut buf = BytesBuffer([0u8; 32]);
        let base = std::ptr::addr_of_mut!(buf.0) as usize;
        let array = Tagged::<ProtectedFixedArray>::from_heap_address(base);
        let mut barrier = RecordingBarrier::default();
        // SAFETY: объект внутри валидного выровненного буфера.
        unsafe {
            std::ptr::write((base + 8) as *mut u32, 2);
            let v0 = Tagged::<Object>::from_raw(0xf201);
            protected_fixed_set(array, 0, v0, WriteBarrierMode::UpdateWriteBarrier, &mut barrier);
            assert_eq!(barrier.calls, 1);
            assert_eq!(protected_fixed_get(array, 0), v0);
            assert_eq!(protected_fixed_unchecked_object_at(array, 0), v0);
            set_trusted_length(array.unchecked_cast::<TrustedFixedArrayBase>(), 2);
            assert_eq!(trusted_length(array.unchecked_cast::<TrustedFixedArrayBase>()), 2);
        }
    }

    /// Проверяет панику чтения элемента вне длины.
    #[test]
    #[should_panic]
    fn trusted_fixed_get_out_of_bounds_panics() {
        let mut buf = ObjectsBuffer([0u8; 40]);
        let base = std::ptr::addr_of_mut!(buf.0) as usize;
        let array = Tagged::<TrustedFixedArray>::from_heap_address(base);
        // SAFETY: объект валиден; паника ожидаема по проверке длины.
        unsafe {
            std::ptr::write((base + 8) as *mut u32, 1);
            let _ = trusted_fixed_get(array, 1);
        }
    }
}
