//! Tagged-memory свободные функции из slots.h/slots-inl.h эталона
//! (вынесены из slots.rs по пределу 600 строк; реэкспорт оттуда).

use super::slots::FullObjectSlot;
use super::tagged::{Address, MaybeObject, Object, Tagged};
use crate::base::memcopy::{mem_copy, RelaxedStore};

/// Копирует tagged слова между непересекающимися областями (CopyTagged).
///
/// Вход: `dst`; `src`; `num_tagged` — число слов.
/// Выход: нет.
/// Зависимости: [`crate::base::memcopy::mem_copy`]. Побочные эффекты: записывает слова.
///
/// # Safety
/// Области валидны на num_tagged слов и не пересекаются; требование безопасности.
pub unsafe fn copy_tagged(dst: *mut Address, src: *const Address, num_tagged: usize) {
    // SAFETY: контракт функции — валидные непересекающиеся области.
    unsafe {
        mem_copy(dst as *mut u8, src as *const u8, num_tagged * std::mem::size_of::<Address>());
    }
}

/// Заполняет tagged слова значением (MemsetTagged по сырому указателю).
///
/// Вход: `start`; `value`; `count`.
/// Выход: нет.
/// Зависимости: нет. Побочные эффекты: записывает count слов.
///
/// # Safety
/// Область валидна на count слов; требование безопасности.
pub unsafe fn memset_tagged(start: *mut Address, value: Tagged<MaybeObject>, count: usize) {
    // SAFETY: контракт функции — валидная область на count слов.
    unsafe {
        let slice = std::slice::from_raw_parts_mut(start, count);
        slice.fill(value.ptr());
    }
}

/// Расслабленно заполняет tagged слова значением (Relaxed_MemsetTagged).
///
/// Вход: `start`; `value`; `count`.
/// Выход: нет.
/// Зависимости: [`RelaxedStore`]. Побочные эффекты: записывает count слов.
///
/// # Safety
/// Область валидна и выровнена на count слов; требование безопасности.
pub unsafe fn relaxed_memset_tagged(start: *mut Address, value: Tagged<MaybeObject>, count: usize) {
    // SAFETY: контракт функции — валидная выровненная область.
    unsafe {
        usize::relaxed_memset(start, value.ptr(), count);
    }
}

/// Заполняет tagged слова начиная со слота (MemsetTagged по SlotBase<T, Tagged_t>).
///
/// Вход: `start` — адрес слота; `value`; `count`.
/// Выход: нет.
/// Зависимости: [`memset_tagged`]. Побочные эффекты: записывает count слов.
///
/// # Safety
/// Слот и область валидны на count слов; требование безопасности.
pub unsafe fn memset_tagged_from_slot(start: Address, value: Tagged<MaybeObject>, count: usize) {
    // SAFETY: контракт функции — валидная область от адреса слота.
    unsafe {
        memset_tagged(start as *mut Address, value, count);
    }
}

/// Заполняет указатели начиная со слота (MemsetPointer).
///
/// Вход: `start` — стартовый слот; `value`; `count`.
/// Выход: нет.
/// Зависимости: нет. Побочные эффекты: записывает count слов.
///
/// # Safety
/// Слот и область валидны на count слов; требование безопасности.
pub unsafe fn memset_pointer(start: FullObjectSlot, value: Tagged<Object>, count: usize) {
    // SAFETY: контракт функции — валидная область от слота.
    unsafe {
        let slice = std::slice::from_raw_parts_mut(start.location(), count);
        slice.fill(value.ptr());
    }
}

#[cfg(test)]
mod tests {
    use super::super::smi::from_int;
    use super::super::slots::FullObjectSlot;
    use super::super::slots_mem::{copy_tagged, memset_pointer, memset_tagged, memset_tagged_from_slot, relaxed_memset_tagged};
    use super::super::tagged::{Address, MaybeObject, Object, Tagged};

    /// Выровненные слова под слоты.
    #[repr(align(8))]
    struct Words([usize; 6]);

    /// Проверяет свободные CopyTagged/MemsetTagged/MemsetPointer.
    #[test]
    fn tagged_memory_free_functions() {
        let mut src = Words([10, 20, 30, 0, 0, 0]);
        let mut dst = Words([0; 6]);
        // SAFETY: области валидны и не пересекаются на 3 слова.
        unsafe {
            copy_tagged(
                std::ptr::addr_of_mut!(dst.0) as *mut Address,
                std::ptr::addr_of!(src.0) as *const Address,
                3,
            );
        }
        assert_eq!(&dst.0[..3], &[10, 20, 30]);
        // SAFETY: запись внутри валидных буферов.
        unsafe {
            memset_tagged(
                std::ptr::addr_of_mut!(src.0) as *mut Address,
                Tagged::<MaybeObject>::from_raw(from_int(3).ptr()),
                2,
            );
            relaxed_memset_tagged(
                (std::ptr::addr_of_mut!(dst.0) as *mut Address).add(3),
                Tagged::<MaybeObject>::from_raw(from_int(4).ptr()),
                2,
            );
            memset_tagged_from_slot(
                (std::ptr::addr_of_mut!(src.0) as *mut Address).add(2) as Address,
                Tagged::<MaybeObject>::from_raw(from_int(3).ptr()),
                1,
            );
            let slot = FullObjectSlot::from_address(std::ptr::addr_of_mut!(dst.0) as Address);
            memset_pointer(slot, Tagged::<Object>::from_raw(from_int(5).ptr()), 2);
        }
        assert_eq!(src.0[0], from_int(3).ptr());
        assert_eq!(dst.0[3], from_int(4).ptr());
        assert_eq!(dst.0[0], from_int(5).ptr());
    }
}
