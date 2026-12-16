//! Порт `ArrayList` из `fixed-array.h` и `fixed-array-inl.h`
//! эталона R0 для 64-битной цели, зеркало WeakArrayList с сильными
//! элементами Object.
//!
//! Раскладка: capacity u32 (const) @8, length u32 @12, заголовок 16
//! байт, элементы TaggedMember<Object> с @16. `length()` эталона
//! возвращает int с DCHECK на kMaxInt; `ulength()` — SafeHeapObjectSize.
//! New/Add/RightTrim с ростом и GC — слой кучи; здесь только
//! заголовок, ёмкость и слоты.


use super::fixed_array_base::K_MAX_FIXED_ARRAY_CAPACITY;
use super::heap_object::SafeHeapObjectSize;
use super::tagged::{ArrayList, HeapObject, Object, Smi, Tagged, K_HEAP_OBJECT_TAG};
use super::tagged_field::{WriteBarrierHook, WriteBarrierMode};
use super::tagged_member::TaggedMember;
use std::sync::atomic::{AtomicU32, Ordering};

/// Смещение capacity_ в ArrayList (sizeof(HeapObject) в эталоне).
pub const K_AL_CAPACITY_OFFSET: usize = 8;
/// Смещение length_ в ArrayList.
pub const K_AL_LENGTH_OFFSET: usize = 12;
/// Размер заголовка ArrayList (kHeaderSize в эталоне).
pub const K_AL_HEADER_SIZE: usize = 16;
/// Максимальная ёмкость ArrayList (kMaxCapacity базы).
pub const K_AL_MAX_CAPACITY: u32 = K_MAX_FIXED_ARRAY_CAPACITY;

/// Адрес объекта ArrayList без тега.
///
/// Вход: `list`. Выход: адрес в куче. Зависимости: нет. Побочные эффекты: нет.
const fn list_address(list: Tagged<ArrayList>) -> usize {
    list.ptr().wrapping_sub(K_HEAP_OBJECT_TAG)
}

/// Сырой указатель на u32 поле по смещению.
///
/// Вход: `list`; `offset`. Выход: указатель на поле.
/// Зависимости: [`list_address`]. Побочные эффекты: нет.
///
/// # Safety
/// Смещение обязано указывать на валидное u32 поле списка; требование безопасности.
unsafe fn u32_ptr_at(list: Tagged<ArrayList>, offset: usize) -> *mut u32 {
    (list_address(list) + offset) as *mut u32
}

/// Атомарное представление u32 поля по смещению.
///
/// Вход: `list`; `offset`. Выход: ссылка на AtomicU32.
/// Зависимости: [`u32_ptr_at`]. Побочные эффекты: нет.
///
/// # Safety
/// Смещение обязано указывать на валидное выровненное поле; требование безопасности.
unsafe fn atomic_u32_at<'a>(list: Tagged<ArrayList>, offset: usize) -> &'a AtomicU32 {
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
unsafe fn slot_at<'a>(list: Tagged<ArrayList>, index: u32) -> &'a TaggedMember<Object> {
    // SAFETY: контракт помощника — индекс внутри ёмкости валидного списка.
    unsafe {
        &*((list_address(list) + K_AL_HEADER_SIZE + (index as usize) * 8) as *const TaggedMember<Object>)
    }
}

/// Размер для заданной ёмкости (SizeForCapacity зеркала WeakArrayList).
///
/// Вход: `capacity`. Выход: header + capacity * 8 с wrap-арифметикой.
/// Зависимости: нет. Побочные эффекты: нет.
pub const fn size_for_capacity(capacity: i32) -> i32 {
    (K_AL_HEADER_SIZE as i32).wrapping_add(capacity.wrapping_mul(8))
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
/// Список обязан быть валидным ArrayList; требование безопасности.
pub unsafe fn capacity_of(list: Tagged<ArrayList>) -> SafeHeapObjectSize {
    // SAFETY: контракт функции — валидный список.
    unsafe {
        SafeHeapObjectSize::new(std::ptr::read(u32_ptr_at(list, K_AL_CAPACITY_OFFSET)))
    }
}

/// Relaxed-загрузка ёмкости.
///
/// Вход: `list`. Выход: ёмкость как SafeHeapObjectSize.
/// Зависимости: [`atomic_u32_at`]. Побочные эффекты: нет.
///
/// # Safety
/// Список обязан быть валидным ArrayList; требование безопасности.
pub unsafe fn capacity_relaxed_of(list: Tagged<ArrayList>) -> SafeHeapObjectSize {
    // SAFETY: контракт функции — валидный список.
    unsafe {
        SafeHeapObjectSize::new(atomic_u32_at(list, K_AL_CAPACITY_OFFSET).load(Ordering::Relaxed))
    }
}

/// Обычная запись ёмкости.
///
/// Вход: `list`; `value`. Выход: нет.
/// Зависимости: [`u32_ptr_at`]. Побочные эффекты: записывает поле.
///
/// # Safety
/// Список обязан быть валидным изменяемым ArrayList; требование безопасности.
pub unsafe fn set_capacity(list: Tagged<ArrayList>, value: u32) {
    // SAFETY: контракт функции — валидный изменяемый список.
    unsafe {
        std::ptr::write(u32_ptr_at(list, K_AL_CAPACITY_OFFSET), value);
    }
}

/// Запись ёмкости с release (set_capacity с ReleaseStoreTag зеркала).
///
/// Вход: `list`; `value`. Выход: нет.
/// Зависимости: [`atomic_u32_at`]. Побочные эффекты: записывает поле.
///
/// # Safety
/// Список обязан быть валидным изменяемым ArrayList; требование безопасности.
pub unsafe fn set_capacity_release(list: Tagged<ArrayList>, value: u32) {
    // SAFETY: контракт функции — валидный изменяемый список.
    unsafe {
        atomic_u32_at(list, K_AL_CAPACITY_OFFSET).store(value, Ordering::Release);
    }
}

/// Длина как int с проверкой kMaxInt эталона (DCHECK как assert).
///
/// Вход: `list`. Выход: длина. Зависимости: [`u32_ptr_at`]. Побочные эффекты: паника сверх kMaxInt.
///
/// # Safety
/// Список обязан быть валидным ArrayList; требование безопасности.
pub unsafe fn length_of(list: Tagged<ArrayList>) -> i32 {
    // SAFETY: контракт функции — валидный список.
    unsafe {
        let length = std::ptr::read(u32_ptr_at(list, K_AL_LENGTH_OFFSET));
        assert!(length <= i32::MAX as u32, "длина ArrayList сверх kMaxInt");
        length as i32
    }
}

/// Длина беззнаковая (ulength() в эталоне поверх length()).
///
/// Вход: `list`. Выход: длина как SafeHeapObjectSize.
/// Зависимости: [`length_of`]. Побочные эффекты: нет.
///
/// # Safety
/// Список обязан быть валидным ArrayList; требование безопасности.
pub unsafe fn ulength_of(list: Tagged<ArrayList>) -> SafeHeapObjectSize {
    // SAFETY: контракт функции — валидный список.
    unsafe {
        SafeHeapObjectSize::new(length_of(list) as u32)
    }
}

/// Обычная запись длины.
///
/// Вход: `list`; `value`. Выход: нет.
/// Зависимости: [`u32_ptr_at`]. Побочные эффекты: записывает поле длины.
///
/// # Safety
/// Список обязан быть валидным изменяемым ArrayList; требование безопасности.
pub unsafe fn set_length_of(list: Tagged<ArrayList>, value: u32) {
    // SAFETY: контракт функции — валидный изменяемый список.
    unsafe {
        std::ptr::write(u32_ptr_at(list, K_AL_LENGTH_OFFSET), value);
    }
}

/// Проверяет индекс слота по длине (всегда активная проверка порта).
///
/// Вход: `list`; `index`. Выход: нет; паника при выходе за длину.
/// Зависимости: [`ulength_of`]. Побочные эффекты: паника при нарушении.
///
/// # Safety
/// Список обязан быть валидным ArrayList; требование безопасности.
unsafe fn assert_slot_in_bounds(list: Tagged<ArrayList>, index: u32) {
    // SAFETY: контракт помощника — валидный список.
    unsafe {
        assert!(index < ulength_of(list).into_value(), "индекс слота за пределами ArrayList");
    }
}

/// Читает элемент relaxed-загрузкой (Get базы TaggedArrayBase в эталоне).
///
/// Вход: `list`; `index`. Выход: значение элемента.
/// Зависимости: [`slot_at`], [`assert_slot_in_bounds`]. Побочные эффекты: паника вне длины.
///
/// # Safety
/// Список обязан быть валидным ArrayList; требование безопасности.
pub unsafe fn get_of(list: Tagged<ArrayList>, index: u32) -> Tagged<Object> {
    // SAFETY: контракт функции — валидный список.
    unsafe {
        assert_slot_in_bounds(list, index);
        slot_at(list, index).relaxed_load()
    }
}

/// Записывает элемент relaxed-записью с барьером.
///
/// Вход: `list`; `index`; `value`; `mode`; `barrier`. Выход: нет.
/// Зависимости: [`slot_at`], [`assert_slot_in_bounds`]. Побочные эффекты: записывает слот; паника вне длины.
///
/// # Safety
/// Список обязан быть валидным изменяемым ArrayList; требование безопасности.
pub unsafe fn set_of<B: WriteBarrierHook>(
    list: Tagged<ArrayList>,
    index: u32,
    value: Tagged<Object>,
    mode: WriteBarrierMode,
    barrier: &mut B,
) {
    // SAFETY: контракт функции — валидный изменяемый список.
    unsafe {
        assert_slot_in_bounds(list, index);
        slot_at(list, index).relaxed_store_with_barrier(list.unchecked_cast::<HeapObject>(), value, mode, barrier);
    }
}

/// Записывает Smi-слот без барьера.
///
/// Вход: `list`; `index`; `value`. Выход: нет.
/// Зависимости: [`slot_at`], [`assert_slot_in_bounds`]. Побочные эффекты: записывает слот; паника вне длины.
///
/// # Safety
/// Список обязан быть валидным изменяемым ArrayList; требование безопасности.
pub unsafe fn set_smi_of(list: Tagged<ArrayList>, index: u32, value: Tagged<Smi>) {
    // SAFETY: контракт функции — валидный изменяемый список.
    unsafe {
        assert_slot_in_bounds(list, index);
        slot_at(list, index).relaxed_store_no_write_barrier(value.unchecked_cast());
    }
}

/// Выделенный размер по ёмкости с relaxed-загрузкой.
///
/// Вход: `list`. Выход: size_for_capacity(capacity_relaxed).
/// Зависимости: [`capacity_relaxed_of`], [`size_for_capacity`]. Побочные эффекты: нет.
///
/// # Safety
/// Список обязан быть валидным ArrayList; требование безопасности.
pub unsafe fn allocated_size_of(list: Tagged<ArrayList>) -> i32 {
    // SAFETY: контракт функции — валидный список.
    unsafe {
        size_for_capacity(capacity_relaxed_of(list).into_value() as i32)
    }
}

#[cfg(test)]
mod tests {
    use super::super::array_list::*;
    use super::super::heap_object::SafeHeapObjectSize;
    use super::super::smi::from_int;
    use super::super::tagged::{ArrayList, Object, Tagged};
    use super::super::tagged_field::{NoWriteBarrier, RecordingBarrier, WriteBarrierMode};

    /// Выровненный буфер ArrayList на 4 слота.
    #[repr(align(8))]
    struct ListBuffer([u8; 48]);

    /// Проверяет заголовок, ёмкость, длину и strong-слоты ArrayList.
    #[test]
    fn array_list_header_and_slots() {
        assert_eq!(K_AL_CAPACITY_OFFSET, 8);
        assert_eq!(K_AL_LENGTH_OFFSET, 12);
        assert_eq!(K_AL_HEADER_SIZE, 16);
        assert_eq!(K_AL_MAX_CAPACITY, 128 * 1024 * 1024);
        assert_eq!(size_for_capacity(4), 48);
        assert_eq!(capacity_for_length(4), 6);
        assert_eq!(capacity_for_length(0), 2);
        let mut buf = ListBuffer([0u8; 48]);
        let base = std::ptr::addr_of_mut!(buf.0) as usize;
        let list = Tagged::<ArrayList>::from_heap_address(base);
        let mut barrier = RecordingBarrier::default();
        // SAFETY: список внутри валидного выровненного буфера.
        unsafe {
            set_capacity(list, 4);
            assert_eq!(capacity_of(list), SafeHeapObjectSize::new(4));
            assert_eq!(capacity_relaxed_of(list), SafeHeapObjectSize::new(4));
            set_capacity_release(list, 3);
            assert_eq!(capacity_of(list), SafeHeapObjectSize::new(3));
            set_length_of(list, 2);
            assert_eq!(length_of(list), 2);
            assert_eq!(ulength_of(list), SafeHeapObjectSize::new(2));
            assert_eq!(std::ptr::read((base + 12) as *const u32), 2);
            let v0 = Tagged::<Object>::from_raw(0x2601);
            set_of(list, 0, v0, WriteBarrierMode::UpdateWriteBarrier, &mut barrier);
            assert_eq!(barrier.calls, 1);
            assert_eq!(get_of(list, 0), v0);
            set_smi_of(list, 1, from_int(9));
            assert_eq!(get_of(list, 1).ptr(), from_int(9).ptr());
            assert_eq!(allocated_size_of(list), 40);
            let _ = NoWriteBarrier;
        }
    }

    /// Проверяет панику get_of вне длины.
    #[test]
    #[should_panic]
    fn get_out_of_bounds_panics() {
        let mut buf = ListBuffer([0u8; 48]);
        let list = Tagged::<ArrayList>::from_heap_address(std::ptr::addr_of_mut!(buf.0) as usize);
        // SAFETY: список валиден; паника ожидаема по проверке длины.
        unsafe {
            set_length_of(list, 1);
            let _ = get_of(list, 1);
        }
    }
}
