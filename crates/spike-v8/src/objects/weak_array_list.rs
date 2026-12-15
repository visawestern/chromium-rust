//! Порт ядра `WeakArrayList` из `v8/src/objects/fixed-array.h` и
//! `fixed-array-inl.h` эталона R0 для 64-битной цели.
//!
//! Соответствие имён: `capacity()`/`capacity(RelaxedLoadTag)` →
//! [`capacity`]/[`capacity_relaxed`], `set_capacity` → [`set_capacity`]/
//! [`set_capacity_release`], `length()`/`ulength()`/`set_length` →
//! [`length`]/[`ulength`]/[`set_length`], `Get`/`Set` → [`get`]/[`set`],
//! `Set(Smi)` → [`set_smi`], `SizeForCapacity` → [`size_for_capacity`],
//! `CapacityForLength` → [`capacity_for_length`], `AllocatedSize` →
//! [`allocated_size`]. Раскладка: capacity u32 @8, length u32 @12,
//! элементы TaggedMember<MaybeObject> с @16. AddToEnd/Compact/Append с
//! ростом и GC — слой кучи; здесь только заголовок и слоты.

use super::fixed_array_base::K_MAX_FIXED_ARRAY_CAPACITY;
use super::heap_object::SafeHeapObjectSize;
use super::tagged::{HeapObject, MaybeObject, Smi, Tagged, WeakArrayList, K_HEAP_OBJECT_TAG};
use super::tagged_field::{WriteBarrierHook, WriteBarrierMode};
use super::tagged_member::TaggedMember;
use std::sync::atomic::{AtomicU32, Ordering};

/// Смещение capacity_ в WeakArrayList.
pub const K_WEAK_ARRAY_LIST_CAPACITY_OFFSET: usize = 8;
/// Смещение length_ в WeakArrayList.
pub const K_WEAK_ARRAY_LIST_LENGTH_OFFSET: usize = 12;
/// Размер заголовка WeakArrayList.
pub const K_WEAK_ARRAY_LIST_HEADER_SIZE: usize = 16;
/// Максимальная ёмкость слабого списка (kMaxCapacity базы).
pub const K_WEAK_ARRAY_LIST_MAX_CAPACITY: u32 = K_MAX_FIXED_ARRAY_CAPACITY;

/// Адрес объекта без тега.
///
/// Вход: `list`. Выход: адрес в куче. Зависимости: нет. Побочные эффекты: нет.
const fn list_address(list: Tagged<WeakArrayList>) -> usize {
    list.ptr().wrapping_sub(K_HEAP_OBJECT_TAG)
}

/// Сырой указатель на u32 поле по смещению.
///
/// Вход: `list`; `offset`. Выход: указатель на поле.
/// Зависимости: [`list_address`]. Побочные эффекты: нет.
///
/// # Safety
/// Смещение обязано указывать на валидное u32 поле списка; требование безопасности.
unsafe fn u32_ptr_at(list: Tagged<WeakArrayList>, offset: usize) -> *mut u32 {
    (list_address(list) + offset) as *mut u32
}

/// Атомарное представление u32 поля по смещению.
///
/// Вход: `list`; `offset`. Выход: ссылка на AtomicU32.
/// Зависимости: [`u32_ptr_at`]. Побочные эффекты: нет.
///
/// # Safety
/// Смещение обязано указывать на валидное выровненное поле; требование безопасности.
unsafe fn atomic_u32_at<'a>(list: Tagged<WeakArrayList>, offset: usize) -> &'a AtomicU32 {
    // SAFETY: контракт помощника — валидное выровненное поле списка.
    unsafe {
        &*(u32_ptr_at(list, offset) as *const AtomicU32)
    }
}

/// Ссылка на слот элемента по индексу.
///
/// Вход: `list`; `index`. Выход: ссылка на член слота.
/// Зависимости: [`list_address`]. Побочные эффекты: нет.
///
/// # Safety
/// Индекс обязан быть в пределах выделенной ёмкости; требование безопасности.
unsafe fn slot_at<'a>(list: Tagged<WeakArrayList>, index: u32) -> &'a TaggedMember<MaybeObject> {
    // SAFETY: контракт помощника — индекс внутри ёмкости валидного списка.
    unsafe {
        &*((list_address(list) + K_WEAK_ARRAY_LIST_HEADER_SIZE + (index as usize) * 8)
            as *const TaggedMember<MaybeObject>)
    }
}

/// Размер для заданной ёмкости (SizeForCapacity в эталоне).
///
/// Вход: `capacity`. Выход: header + capacity * 8 с wrap-арифметикой.
/// Зависимости: нет. Побочные эффекты: нет.
pub const fn size_for_capacity(capacity: i32) -> i32 {
    (K_WEAK_ARRAY_LIST_HEADER_SIZE as i32).wrapping_add(capacity.wrapping_mul(8))
}

/// Ёмкость для заданной длины: length + max(length/2, 2) (CapacityForLength).
///
/// Вход: `length`. Выход: рекомендуемая ёмкость.
/// Зависимости: нет. Побочные эффекты: нет.
pub const fn capacity_for_length(length: u32) -> u32 {
    let half = length / 2;
    length.wrapping_add(if half > 2 { half } else { 2 })
}

/// Обычная загрузка ёмкости.
///
/// Вход: `list`. Выход: ёмкость как SafeHeapObjectSize.
/// Зависимости: [`u32_ptr_at`]. Побочные эффекты: нет.
///
/// # Safety
/// Список обязан быть валидным WeakArrayList; требование безопасности.
pub unsafe fn capacity(list: Tagged<WeakArrayList>) -> SafeHeapObjectSize {
    // SAFETY: контракт функции — валидный список.
    unsafe {
        SafeHeapObjectSize::new(std::ptr::read(u32_ptr_at(list, K_WEAK_ARRAY_LIST_CAPACITY_OFFSET)))
    }
}

/// Relaxed-загрузка ёмкости.
///
/// Вход: `list`. Выход: ёмкость как SafeHeapObjectSize.
/// Зависимости: [`atomic_u32_at`]. Побочные эффекты: нет.
///
/// # Safety
/// Список обязан быть валидным WeakArrayList; требование безопасности.
pub unsafe fn capacity_relaxed(list: Tagged<WeakArrayList>) -> SafeHeapObjectSize {
    // SAFETY: контракт функции — валидный список.
    unsafe {
        SafeHeapObjectSize::new(
            atomic_u32_at(list, K_WEAK_ARRAY_LIST_CAPACITY_OFFSET).load(Ordering::Relaxed),
        )
    }
}

/// Обычная запись ёмкости.
///
/// Вход: `list`; `value`. Выход: нет.
/// Зависимости: [`u32_ptr_at`]. Побочные эффекты: записывает поле.
///
/// # Safety
/// Список обязан быть валидным изменяемым WeakArrayList; требование безопасности.
pub unsafe fn set_capacity(list: Tagged<WeakArrayList>, value: u32) {
    // SAFETY: контракт функции — валидный изменяемый список.
    unsafe {
        std::ptr::write(u32_ptr_at(list, K_WEAK_ARRAY_LIST_CAPACITY_OFFSET), value);
    }
}

/// Запись ёмкости с release (set_capacity с ReleaseStoreTag в эталоне).
///
/// Вход: `list`; `value`. Выход: нет.
/// Зависимости: [`atomic_u32_at`]. Побочные эффекты: записывает поле.
///
/// # Safety
/// Список обязан быть валидным изменяемым WeakArrayList; требование безопасности.
pub unsafe fn set_capacity_release(list: Tagged<WeakArrayList>, value: u32) {
    // SAFETY: контракт функции — валидный изменяемый список.
    unsafe {
        atomic_u32_at(list, K_WEAK_ARRAY_LIST_CAPACITY_OFFSET).store(value, Ordering::Release);
    }
}

/// Обычная загрузка длины в слотах.
///
/// Вход: `list`. Выход: длина как SafeHeapObjectSize.
/// Зависимости: [`u32_ptr_at`]. Побочные эффекты: нет.
///
/// # Safety
/// Список обязан быть валидным WeakArrayList; требование безопасности.
pub unsafe fn length(list: Tagged<WeakArrayList>) -> SafeHeapObjectSize {
    // SAFETY: контракт функции — валидный список.
    unsafe {
        SafeHeapObjectSize::new(std::ptr::read(u32_ptr_at(list, K_WEAK_ARRAY_LIST_LENGTH_OFFSET)))
    }
}

/// Длина беззнаковая (ulength() в эталоне тождественна length()).
///
/// Вход: `list`. Выход: длина как SafeHeapObjectSize.
/// Зависимости: [`length`]. Побочные эффекты: нет.
///
/// # Safety
/// Список обязан быть валидным WeakArrayList; требование безопасности.
pub unsafe fn ulength(list: Tagged<WeakArrayList>) -> SafeHeapObjectSize {
    // SAFETY: контракт функции — валидный список.
    unsafe {
        length(list)
    }
}

/// Обычная запись длины.
///
/// Вход: `list`; `value`. Выход: нет.
/// Зависимости: [`u32_ptr_at`]. Побочные эффекты: записывает поле длины.
///
/// # Safety
/// Список обязан быть валидным изменяемым WeakArrayList; требование безопасности.
pub unsafe fn set_length(list: Tagged<WeakArrayList>, value: u32) {
    // SAFETY: контракт функции — валидный изменяемый список.
    unsafe {
        std::ptr::write(u32_ptr_at(list, K_WEAK_ARRAY_LIST_LENGTH_OFFSET), value);
    }
}

/// Проверяет индекс слота по длине (всегда активная проверка порта).
///
/// Вход: `list`; `index`. Выход: нет; паника при выходе за длину.
/// Зависимости: [`length`]. Побочные эффекты: паника при нарушении.
///
/// # Safety
/// Список обязан быть валидным WeakArrayList; требование безопасности.
unsafe fn assert_slot_in_bounds(list: Tagged<WeakArrayList>, index: u32) {
    // SAFETY: контракт помощника — валидный список.
    unsafe {
        assert!(index < length(list).into_value(), "индекс слота за пределами WeakArrayList");
    }
}

/// Читает элемент relaxed-загрузкой (Get в эталоне).
///
/// Вход: `list`; `index`. Выход: возможно слабое значение.
/// Зависимости: [`slot_at`], [`assert_slot_in_bounds`]. Побочные эффекты: нет.
///
/// # Safety
/// Список обязан быть валидным WeakArrayList; требование безопасности.
pub unsafe fn get(list: Tagged<WeakArrayList>, index: u32) -> Tagged<MaybeObject> {
    // SAFETY: контракт функции — валидный список.
    unsafe {
        assert_slot_in_bounds(list, index);
        slot_at(list, index).relaxed_load()
    }
}

/// Записывает элемент relaxed-записью с барьером (Set в эталоне).
///
/// Вход: `list`; `index`; `value`; `mode`; `barrier`. Выход: нет.
/// Зависимости: [`slot_at`], [`assert_slot_in_bounds`]. Побочные эффекты: записывает слот и вызывает барьер.
///
/// # Safety
/// Список обязан быть валидным изменяемым WeakArrayList; требование безопасности.
pub unsafe fn set<B: WriteBarrierHook>(
    list: Tagged<WeakArrayList>,
    index: u32,
    value: Tagged<MaybeObject>,
    mode: WriteBarrierMode,
    barrier: &mut B,
) {
    // SAFETY: контракт функции — валидный изменяемый список.
    unsafe {
        assert_slot_in_bounds(list, index);
        slot_at(list, index).relaxed_store_with_barrier(list.unchecked_cast::<HeapObject>(), value, mode, barrier);
    }
}

/// Записывает Smi-слот без барьера (Set(Smi) в эталоне с SKIP_WRITE_BARRIER).
///
/// Вход: `list`; `index`; `value`. Выход: нет.
/// Зависимости: [`slot_at`], [`assert_slot_in_bounds`]. Побочные эффекты: записывает слот.
///
/// # Safety
/// Список обязан быть валидным изменяемым WeakArrayList; требование безопасности.
pub unsafe fn set_smi(list: Tagged<WeakArrayList>, index: u32, value: Tagged<Smi>) {
    // SAFETY: контракт функции — валидный изменяемый список.
    unsafe {
        assert_slot_in_bounds(list, index);
        slot_at(list, index).relaxed_store_no_write_barrier(value.unchecked_cast());
    }
}

/// Выделенный размер по ёмкости с relaxed-загрузкой (AllocatedSize эталона).
///
/// Вход: `list`. Выход: size_for_capacity(capacity_relaxed).
/// Зависимости: [`capacity_relaxed`], [`size_for_capacity`]. Побочные эффекты: нет.
///
/// # Safety
/// Список обязан быть валидным WeakArrayList; требование безопасности.
pub unsafe fn allocated_size(list: Tagged<WeakArrayList>) -> i32 {
    // SAFETY: контракт функции — валидный список.
    unsafe {
        size_for_capacity(capacity_relaxed(list).into_value() as i32)
    }
}

#[cfg(test)]
mod tests {
    use super::super::heap_object::SafeHeapObjectSize;
    use super::super::smi::from_int;
    use super::super::tagged::{MaybeObject, Tagged, WeakArrayList};
    use super::super::tagged_field::{NoWriteBarrier, RecordingBarrier, WriteBarrierMode};
    use super::super::weak_array_list::*;

    /// Выровненный буфер слабого списка на 3 слота.
    #[repr(align(8))]
    struct ListBuffer([u8; 40]);

    /// Проверяет заголовок, ёмкость, длину и слоты слабого списка.
    #[test]
    fn weak_array_list_header_and_slots() {
        assert_eq!(K_WEAK_ARRAY_LIST_CAPACITY_OFFSET, 8);
        assert_eq!(K_WEAK_ARRAY_LIST_LENGTH_OFFSET, 12);
        assert_eq!(K_WEAK_ARRAY_LIST_HEADER_SIZE, 16);
        assert_eq!(size_for_capacity(3), 40);
        assert_eq!(capacity_for_length(4), 6);
        assert_eq!(capacity_for_length(0), 2);
        assert_eq!(capacity_for_length(5), 7);
        let mut buf = ListBuffer([0u8; 40]);
        let base = std::ptr::addr_of_mut!(buf.0) as usize;
        let list = Tagged::<WeakArrayList>::from_heap_address(base);
        let mut barrier = RecordingBarrier::default();
        // SAFETY: список внутри валидного выровненного буфера.
        unsafe {
            set_capacity(list, 3);
            assert_eq!(capacity(list), SafeHeapObjectSize::new(3));
            assert_eq!(capacity_relaxed(list), SafeHeapObjectSize::new(3));
            set_capacity_release(list, 4);
            assert_eq!(capacity(list), SafeHeapObjectSize::new(4));
            set_length(list, 2);
            assert_eq!(length(list), SafeHeapObjectSize::new(2));
            assert_eq!(ulength(list), SafeHeapObjectSize::new(2));
            assert_eq!(std::ptr::read((base + 12) as *const u32), 2);
            set(list, 0, Tagged::<MaybeObject>::from_raw(0x1003), WriteBarrierMode::UpdateWriteBarrier, &mut barrier);
            assert_eq!(barrier.calls, 1);
            assert_eq!(get(list, 0).ptr(), 0x1003);
            set_smi(list, 1, from_int(9));
            assert_eq!(get(list, 1).ptr(), from_int(9).ptr());
            assert_eq!(allocated_size(list), 48);
            let _ = NoWriteBarrier;
        }
    }
}
