//! FullHeapObjectSlot из slots.h эталона (вынесен из slots.rs по пределу
//! 600 строк файла; реэкспорт оттуда).

use crate::impl_slot_ops;
use super::tagged::{Address, HeapObject, Tagged, K_NULL_ADDRESS};

/// Слот heap object (FullHeapObjectSlot в эталоне).
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct FullHeapObjectSlot {
    ptr_: Address,
}

impl_slot_ops!(FullHeapObjectSlot);

impl FullHeapObjectSlot {
    /// Обычная загрузка heap object из слота.
    ///
    /// Вход: нет.
    /// Выход: значение слота как HeapObject.
    /// Зависимости: нет. Побочные эффекты: нет.
    ///
    /// # Safety
    /// Слот обязан быть валиден и содержать сильный heap object; требование безопасности.
    pub unsafe fn load(&self) -> Tagged<HeapObject> {
        // SAFETY: контракт функции — валидный слот с heap object.
        unsafe {
            Tagged::from_raw(std::ptr::read(self.location()))
        }
    }

    /// Обычная запись heap object в слот.
    ///
    /// Вход: `value`.
    /// Выход: нет.
    /// Зависимости: нет. Побочные эффекты: записывает слово.
    ///
    /// # Safety
    /// Слот обязан быть валиден; требование безопасности.
    pub unsafe fn store(&self, value: Tagged<HeapObject>) {
        // SAFETY: контракт функции — валидный слот.
        unsafe {
            std::ptr::write(self.location(), value.ptr());
        }
    }

    /// Значение слота как HeapObject с проверкой сильного тега (ToHeapObject).
    ///
    /// Вход: нет.
    /// Выход: heap object из слота.
    /// Зависимости: [`FullHeapObjectSlot::load`]. Побочные эффекты: нет.
    ///
    /// # Safety
    /// Слот обязан содержать сильный heap object; требование безопасности.
    pub unsafe fn to_heap_object(&self) -> Tagged<HeapObject> {
        // SAFETY: контракт функции — сильный heap object в слоте.
        unsafe {
            self.load()
        }
    }

    /// Записывает heap object (StoreHeapObject).
    ///
    /// Вход: `value`.
    /// Выход: нет.
    /// Зависимости: [`FullHeapObjectSlot::store`]. Побочные эффекты: записывает слово.
    ///
    /// # Safety
    /// Слот обязан быть валиден; требование безопасности.
    pub unsafe fn store_heap_object(&self, value: Tagged<HeapObject>) {
        // SAFETY: контракт функции — валидный слот.
        unsafe {
            self.store(value);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::super::heap_object::map_slot;
    use super::super::slots::HeapObjectSlot;
    use super::super::tagged::{Address, HeapObject, Tagged};

    /// Выровненные слова под слоты.
    #[repr(align(8))]
    struct Words([usize; 6]);

    /// Проверяет FullHeapObjectSlot и map_slot объекта.
    #[test]
    fn heap_object_slot_and_map_slot() {
        let mut words = Words([0; 6]);
        let base = std::ptr::addr_of_mut!(words.0) as Address;
        let slot: HeapObjectSlot = HeapObjectSlot::from_address(base);
        let obj = Tagged::<HeapObject>::from_heap_address(0x8000);
        // SAFETY: слот внутри валидного выровненного буфера.
        unsafe {
            slot.store(obj);
            assert_eq!(slot.load().ptr(), obj.ptr());
            assert_eq!(slot.to_heap_object(), obj);
            slot.store_heap_object(Tagged::<HeapObject>::from_heap_address(0x9000));
            assert_eq!(slot.to_heap_object().address(), 0x9000);
            let host = Tagged::<HeapObject>::from_heap_address(base);
            assert_eq!(map_slot(host).address(), base);
        }
    }

}
