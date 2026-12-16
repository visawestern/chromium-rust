//! Параметры `TaggedArrayBase` из `fixed-array.h` и
//! `fixed-array-inl.h` эталона R0 для 64-битной цели, поверх
//! уже портированных FixedArrayBase/WeakArrayList доступов.
//!
//! capacity — length поле базы (или собственное capacity поле
//! списковых типов): plain/relaxed/acquire чтение и plain/release
//! запись атомарно. SizeFor = OFFSET_OF_DATA_START + capacity *
//! kElementSize (8); MaxRegularCapacity из kMaxRegularHeapObjectSize.
//! NewCapacityForIndex растёт формулой JSObject::NewElementsCapacity
//! (capacity + capacity/2 + 16 до покрытия индекса).
//! IsCowArray сравнивает map объекта с unchecked COW-картой корней,
//! предоставляемой вызывающим слоем корней (адреса корней здесь
//! не выдумываются). MoveElements — memmove-семантика базы с
//! барьером на элемент (heap MoveRange — слой кучи).
//! FixedArrayExact — финальный подтип FixedArray без канонизации
//! пустого массива (Torque/фабрика).


use super::fixed_array_base::{
    length as base_length, length_acquire as base_length_acquire, length_relaxed as base_length_relaxed,
    set_length as base_set_length, set_length_release as base_set_length_release, K_MAX_FIXED_ARRAY_CAPACITY,
    K_MAX_REGULAR_HEAP_OBJECT_SIZE,
};
use super::tagged::{FixedArray, FixedArrayBase, FixedArrayExact, HeapObject, Map, Object, Tagged, K_HEAP_OBJECT_TAG};
use super::tagged_field::{WriteBarrierHook, WriteBarrierMode};
use super::tagged_member::TaggedMember;

/// Максимальная ёмкость TaggedArrayBase (kMaxCapacity = kMaxFixedArrayCapacity).
pub const K_TAGGED_ARRAY_MAX_CAPACITY: u32 = K_MAX_FIXED_ARRAY_CAPACITY;
/// Размер элемента TaggedArrayBase в байтах (kElementSize = kTaggedSize).
pub const K_TAGGED_ARRAY_ELEMENT_SIZE: usize = 8;
/// Заголовок базы FixedArray на 64-битной цели (OFFSET_OF_DATA_START).
pub const K_TAGGED_ARRAY_HEADER_SIZE: usize = 16;
/// Максимальная регулярная ёмкость ((kMaxRegularHeapObjectSize − header)/element).
pub const K_TAGGED_ARRAY_MAX_REGULAR_CAPACITY: i32 =
    (K_MAX_REGULAR_HEAP_OBJECT_SIZE - K_TAGGED_ARRAY_HEADER_SIZE as i32) / K_TAGGED_ARRAY_ELEMENT_SIZE as i32;

/// Адрес объекта без тега по тегированному значению.
///
/// Вход: `ptr`. Выход: адрес в куче. Зависимости: нет. Побочные эффекты: нет.
const fn untagged(ptr: usize) -> usize {
    ptr.wrapping_sub(K_HEAP_OBJECT_TAG)
}

/// База FixedArray теми же битами.
///
/// Вход: `arr`. Выход: представление базы. Зависимости: нет. Побочные эффекты: нет.
const fn as_base(arr: Tagged<FixedArray>) -> Tagged<FixedArrayBase> {
    arr.unchecked_cast()
}

/// Размер для заданной ёмкости (SizeFor эталона: header + capacity * 8).
///
/// Вход: `capacity`. Выход: размер в байтах с wrap-арифметикой базы.
/// Зависимости: нет. Побочные эффекты: нет.
pub const fn size_for_capacity(capacity: i32) -> i32 {
    (K_TAGGED_ARRAY_HEADER_SIZE as i32).wrapping_add(capacity.wrapping_mul(K_TAGGED_ARRAY_ELEMENT_SIZE as i32))
}

/// Смещение элемента в байтах от начала объекта (OffsetOfElementAt эталона).
///
/// Вход: `index`. Выход: смещение. Зависимости: [`size_for_capacity`]. Побочные эффекты: нет.
pub const fn offset_of_element_at(index: i32) -> i32 {
    size_for_capacity(index)
}

/// Ёмкость для индекса по формуле роста эталона:
/// capacity = capacity + capacity/2 + 16 до покрытия индекса
/// (DCHECK index ≥ old_capacity как assert).
///
/// Вход: `index`; `old_capacity`. Выход: новая ёмкость.
/// Зависимости: нет. Побочные эффекты: паника при индексе ниже старой ёмкости.
pub const fn new_capacity_for_index(index: u32, old_capacity: u32) -> u32 {
    assert!(index >= old_capacity, "NewCapacityForIndex: индекс ниже старой ёмкости");
    let mut capacity = old_capacity;
    while capacity <= index {
        capacity = capacity.wrapping_add(capacity / 2).wrapping_add(16);
    }
    capacity
}

/// Ёмкость plain-чтением поля базы (capacity() эталона).
///
/// Вход: `arr`. Выход: ёмкость в элементах.
/// Зависимости: [`base_length`]. Побочные эффекты: нет.
///
/// # Safety
/// Объект обязан быть валидным FixedArray; требование безопасности.
pub unsafe fn capacity_of(arr: Tagged<FixedArray>) -> u32 {
    // SAFETY: контракт функции — валидный FixedArray.
    unsafe {
        base_length(as_base(arr)).into_value()
    }
}

/// Ёмкость relaxed-чтением (capacity(RelaxedLoadTag) эталона).
///
/// Вход: `arr`. Выход: ёмкость в элементах.
/// Зависимости: [`base_length_relaxed`]. Побочные эффекты: нет.
///
/// # Safety
/// Объект обязан быть валидным FixedArray; требование безопасности.
pub unsafe fn capacity_relaxed_of(arr: Tagged<FixedArray>) -> u32 {
    // SAFETY: контракт функции — валидный FixedArray.
    unsafe {
        base_length_relaxed(as_base(arr)).into_value()
    }
}

/// Ёмкость acquire-чтением (capacity(AcquireLoadTag) эталона).
///
/// Вход: `arr`. Выход: ёмкость в элементах.
/// Зависимости: [`base_length_acquire`]. Побочные эффекты: нет.
///
/// # Safety
/// Объект обязан быть валидным FixedArray; требование безопасности.
pub unsafe fn capacity_acquire_of(arr: Tagged<FixedArray>) -> u32 {
    // SAFETY: контракт функции — валидный FixedArray.
    unsafe {
        base_length_acquire(as_base(arr)).into_value()
    }
}

/// Записывает ёмкость plain-записью поля базы.
///
/// Вход: `arr`; `value`. Выход: нет.
/// Зависимости: [`base_set_length`]. Побочные эффекты: записывает поле.
///
/// # Safety
/// Объект обязан быть валидным изменяемым FixedArray; требование безопасности.
pub unsafe fn set_capacity_of(arr: Tagged<FixedArray>, value: u32) {
    // SAFETY: контракт функции — валидный изменяемый FixedArray.
    unsafe {
        base_set_length(as_base(arr), value);
    }
}

/// Записывает ёмкость release-записью (set_capacity с ReleaseStoreTag эталона).
///
/// Вход: `arr`; `value`. Выход: нет.
/// Зависимости: [`base_set_length_release`]. Побочные эффекты: записывает поле.
///
/// # Safety
/// Объект обязан быть валидным изменяемым FixedArray; требование безопасности.
pub unsafe fn set_capacity_release_of(arr: Tagged<FixedArray>, value: u32) {
    // SAFETY: контракт функции — валидный изменяемый FixedArray.
    unsafe {
        base_set_length_release(as_base(arr), value);
    }
}

/// Выделенный размер по acquire-ёмкости (AllocatedSize базы эталона).
///
/// Вход: `arr`. Выход: размер в байтах.
/// Зависимости: [`capacity_acquire_of`], [`size_for_capacity`]. Побочные эффекты: нет.
///
/// # Safety
/// Объект обязан быть валидным FixedArray; требование безопасности.
pub unsafe fn allocated_size_of(arr: Tagged<FixedArray>) -> i32 {
    // SAFETY: контракт функции — валидный FixedArray.
    unsafe {
        size_for_capacity(capacity_acquire_of(arr) as i32)
    }
}

/// Индекс внутри ёмкости (IsInBounds эталона: uint32 индекс < capacity).
///
/// Вход: `arr`; `index`. Выход: признак попадания.
/// Зависимости: [`capacity_of`]. Побочные эффекты: нет.
///
/// # Safety
/// Объект обязан быть валидным FixedArray; требование безопасности.
pub unsafe fn is_in_bounds_of(arr: Tagged<FixedArray>, index: u32) -> bool {
    // SAFETY: контракт функции — валидный FixedArray.
    unsafe {
        index < capacity_of(arr)
    }
}

/// Представляет FixedArrayExact как FixedArray теми же битами
/// (финальный подтип без канонизации в эталоне).
///
/// Вход: `exact`. Выход: FixedArray.
/// Зависимости: нет. Побочные эффекты: нет.
pub const fn exact_to_fixed_array(exact: Tagged<FixedArrayExact>) -> Tagged<FixedArray> {
    exact.unchecked_cast()
}

/// COW-массив ли объект: map равен переданной unchecked COW-карте корней
/// (IsCowArray эталона; карта корней предоставляется вызывающим слоем).
///
/// Вход: `arr`; `cow_map`. Выход: признак COW.
/// Зависимости: [`untagged`]. Побочные эффекты: нет.
///
/// # Safety
/// Объект обязан быть валидным FixedArray; требование безопасности.
pub unsafe fn is_cow_array_with_map_of(arr: Tagged<FixedArray>, cow_map: Tagged<Map>) -> bool {
    // SAFETY: контракт функции — валидный FixedArray, map-слово по @0.
    unsafe {
        let map_word = std::ptr::read(untagged(arr.ptr()) as *const usize);
        map_word == cow_map.ptr()
    }
}

/// Ссылка на элементный слот с проверкой индекса против ёмкости.
///
/// Вход: `address`; `index` меньше ёмкости базы. Выход: ссылка на слот.
/// Зависимости: нет. Побочные эффекты: паника вне ёмкости.
///
/// # Safety
/// Индекс обязан быть внутри ёмкости валидного массива; требование безопасности.
unsafe fn element_member<'a>(address: usize, index: u32) -> &'a TaggedMember<Object> {
    // SAFETY: контракт помощника — индекс внутри ёмкости валидного массива.
    unsafe {
        &*((address + K_TAGGED_ARRAY_HEADER_SIZE + index as usize * 8) as *const TaggedMember<Object>)
    }
}

/// Перемещает диапазон элементов memmove-семантикой базы эталона
/// с барьером на элемент (heap MoveRange — слой кучи;
/// перекрывающиеся диапазоны того же объекта поддерживаются
/// порядком копирования оригинала по направлению).
///
/// Вход: `dst`; `dst_index`; `src`; `src_index`; `len`; `barrier`.
/// Выход: нет. Зависимости: [`capacity_of`], [`element_member`].
/// Побочные эффекты: записывает слоты цели; паника вне границ.
///
/// # Safety
/// Оба объекта обязаны быть валидными FixedArray; требование безопасности.
pub unsafe fn move_elements_of<B: WriteBarrierHook>(
    dst: Tagged<FixedArray>,
    dst_index: u32,
    src: Tagged<FixedArray>,
    src_index: u32,
    len: u32,
    barrier: &mut B,
) {
    // SAFETY: контракт функции — валидные FixedArray.
    unsafe {
        if len == 0 {
            return;
        }
        let dst_capacity = capacity_of(dst);
        let src_capacity = capacity_of(src);
        assert!(dst_index < dst_capacity && dst_index + len <= dst_capacity, "MoveElements: цель вне ёмкости");
        assert!(src_index < src_capacity && src_index + len <= src_capacity, "MoveElements: источник вне ёмкости");
        let forward = dst.ptr() != src.ptr() || dst_index <= src_index;
        if forward {
            for offset in 0..len {
                let value = element_member(untagged(src.ptr()), src_index + offset).relaxed_load();
                element_member(untagged(dst.ptr()), dst_index + offset)
                    .relaxed_store_with_barrier(
                        dst.unchecked_cast::<HeapObject>(),
                        value,
                        WriteBarrierMode::UpdateWriteBarrier,
                        barrier,
                    );
            }
        } else {
            for offset in (0..len).rev() {
                let value = element_member(untagged(src.ptr()), src_index + offset).relaxed_load();
                element_member(untagged(dst.ptr()), dst_index + offset)
                    .relaxed_store_with_barrier(
                        dst.unchecked_cast::<HeapObject>(),
                        value,
                        WriteBarrierMode::UpdateWriteBarrier,
                        barrier,
                    );
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::super::smi::from_int;
    use super::super::tagged::{FixedArray, FixedArrayBase, FixedArrayExact, Map, Object, Tagged};
    use super::super::tagged_field::{NoWriteBarrier, RecordingBarrier};
    use super::super::tagged_array_base::*;

    /// Буферы FixedArray на 4 элемента и Map (72) для COW-проверки.
    #[repr(align(8))]
    struct Buffer([u8; 48]);
    #[repr(align(8))]
    struct MapBuffer([u8; 72]);

    /// Проверяет capacity-доступы, параметры размеров и COW-предикат.
    #[test]
    fn tagged_array_base_parameters() {
        assert_eq!(K_TAGGED_ARRAY_MAX_CAPACITY, 128 * 1024 * 1024);
        assert_eq!(K_TAGGED_ARRAY_ELEMENT_SIZE, 8);
        assert_eq!(K_TAGGED_ARRAY_MAX_REGULAR_CAPACITY, (131072 - 16) / 8);
        assert_eq!(size_for_capacity(4), 48);
        assert_eq!(offset_of_element_at(2), 32);
        assert_eq!(new_capacity_for_index(3, 2), 19);
        assert_eq!(new_capacity_for_index(20, 2), 44);
        let mut buf = Buffer([0u8; 48]);
        let mut map_buf = MapBuffer([0u8; 72]);
        let base = std::ptr::addr_of_mut!(buf.0) as usize;
        let arr = Tagged::<FixedArray>::from_heap_address(base);
        let as_base = arr.unchecked_cast::<FixedArrayBase>();
        let exact = Tagged::<FixedArrayExact>::from_heap_address(std::ptr::addr_of_mut!(buf.0) as usize);
        let _barrier = RecordingBarrier::default();
        // SAFETY: объекты внутри валидных выровненных буферов.
        unsafe {
            super::super::fixed_array_base::set_length(as_base, 4);
            assert_eq!(capacity_of(arr), 4);
            assert_eq!(capacity_relaxed_of(arr), 4);
            assert_eq!(capacity_acquire_of(arr), 4);
            set_capacity_of(arr, 3);
            assert_eq!(capacity_of(arr), 3);
            set_capacity_release_of(arr, 4);
            assert_eq!(capacity_acquire_of(arr), 4);
            assert_eq!(allocated_size_of(arr), 48);
            assert!(is_in_bounds_of(arr, 3));
            assert!(!is_in_bounds_of(arr, 4));
            assert_eq!(exact_to_fixed_array(exact), arr);
            // COW: карта равна переданной unchecked COW-карте корней.
            let cow_map = Tagged::<Map>::from_heap_address(std::ptr::addr_of_mut!(map_buf.0) as usize);
            std::ptr::write(base as *mut usize, cow_map.ptr());
            assert!(is_cow_array_with_map_of(arr, cow_map));
            assert!(!is_cow_array_with_map_of(arr, Tagged::<Map>::from_raw(0x3c01)));
        }
    }

    /// Проверяет MoveElements с перекрытием и zero-len noop.
    #[test]
    fn move_elements_overlap_and_noop() {
        let mut buf = Buffer([0u8; 48]);
        let base = std::ptr::addr_of_mut!(buf.0) as usize;
        let arr = Tagged::<FixedArray>::from_heap_address(base);
        let mut barrier = RecordingBarrier::default();
        // SAFETY: объект внутри валидного выровненного буфера.
        unsafe {
            super::super::fixed_array_base::set_length(arr.unchecked_cast::<FixedArrayBase>(), 4);
            super::super::fixed_array::set(arr, 0, Tagged::<Object>::from_raw(0x3d01));
            super::super::fixed_array::set(arr, 1, Tagged::<Object>::from_raw(0x3d03));
            super::super::fixed_array::set(arr, 2, Tagged::<Object>::from_raw(0x3d05));
            super::super::fixed_array::set(arr, 3, Tagged::<Object>::from_raw(0x3d07));
            move_elements_of(arr, 1, arr, 0, 3, &mut barrier);
            assert_eq!(super::super::fixed_array::get(arr, 1).ptr(), 0x3d01);
            assert_eq!(super::super::fixed_array::get(arr, 2).ptr(), 0x3d03);
            assert_eq!(super::super::fixed_array::get(arr, 3).ptr(), 0x3d05);
            let calls_before = barrier.calls;
            move_elements_of(arr, 0, arr, 0, 0, &mut barrier);
            assert_eq!(barrier.calls, calls_before);
            let _ = &mut NoWriteBarrier;
            let _ = from_int(1);
        }
    }

    /// Проверяет панику NewCapacityForIndex при индексе ниже старой ёмкости.
    #[test]
    #[should_panic]
    fn new_capacity_index_below_old_panics() {
        let _ = new_capacity_for_index(1, 10);
    }
}
