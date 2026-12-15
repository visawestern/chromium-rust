//! Базовый порт HeapObject из `v8/src/objects/heap-object.h` и
//! `heap-object-inl.h` эталона R0: адресные преобразования и доступы к
//! map-слову (первому слову объекта).
//!
//! Соответствие имён: `HeapObject::FromAddress` → [`from_address`],
//! `HeapObject::address()` → [`address_of`], чтение map-слова →
//! [`map_word_relaxed`], `set_map_word_forwarded` →
//! [`set_map_word_forwarded`]. Методы размера (Size/SafeSize) требуют
//! объекта Map с instance_type и придут со слоем Map; слоты полей
//! (ObjectSlot) — со слоем slots.

use super::map_word::MapWord;
use super::slots::FullObjectSlot;
use super::tagged::{Address, HeapObject, Tagged};
use std::sync::atomic::Ordering;

/// Преобразует адрес в указатель HeapObject (FromAddress в эталоне):
/// адрес плюс kHeapObjectTag, с DCHECK_TAG_ALIGNED как debug_assert.
///
/// Вход: `address` — выровненный по тегу адрес объекта.
/// Выход: тегированный указатель HeapObject.
/// Зависимости: [`Tagged::from_heap_address`]. Побочные эффекты: нет.
pub const fn from_address(address: Address) -> Tagged<HeapObject> {
    debug_assert!(address.is_multiple_of(8));
    Tagged::from_heap_address(address)
}

/// Адрес объекта без тега (`address()` в эталоне).
///
/// Вход: `tagged` — указатель heap object.
/// Выход: адрес без младших теговых битов.
/// Зависимости: нет. Побочные эффекты: нет.
pub const fn address_of(tagged: Tagged<HeapObject>) -> Address {
    tagged.address()
}

/// Слот map-слова объекта (map_slot в эталоне): первое слово объекта.
///
/// Вход: `tagged` — указатель на объект.
/// Выход: слот по адресу объекта.
/// Зависимости: [`FullObjectSlot::from_address`]. Побочные эффекты: нет.
pub const fn map_slot(tagged: Tagged<HeapObject>) -> FullObjectSlot {
    FullObjectSlot::from_address(tagged.address())
}

/// Расслабленно читает map-слово объекта (map_word с kRelaxedLoad в эталоне).
///
/// Вход: `tagged` — указатель на объект.
/// Выход: первое слово как MapWord.
/// Зависимости: [`MapWord::from_raw_value`]. Побочные эффекты: нет.
///
/// # Safety
/// Объект обязан быть валидным размещённым HeapObject; требование безопасности.
pub unsafe fn map_word_relaxed(tagged: Tagged<HeapObject>) -> MapWord {
    // SAFETY: контракт функции — валидный выровненный объект кучи.
    unsafe {
        let slot = address_of(tagged) as *const std::sync::atomic::AtomicUsize;
        MapWord::from_raw_value((*slot).load(Ordering::Relaxed))
    }
}

/// Записывает forwarding-адрес в map-слово (set_map_word_forwarded в эталоне,
/// обычная запись корня forward ветки без sandbox/external-config в снимке).
///
/// Вход: `tagged`; `target` — адрес переселения.
/// Выход: нет.
/// Зависимости: [`MapWord::from_forwarding_address`]. Побочные эффекты: записывает первое слово.
///
/// # Safety
/// Объект обязан быть валидным размещённым HeapObject; требование безопасности.
pub unsafe fn set_map_word_forwarded(tagged: Tagged<HeapObject>, target: Tagged<HeapObject>) {
    let word = MapWord::from_forwarding_address(tagged, target);
    // SAFETY: контракт функции — валидный выровненный объект кучи.
    unsafe {
        std::ptr::write(address_of(tagged) as *mut Address, word.ptr());
    }
}

#[cfg(test)]
mod tests {
    use super::super::heap_object::{address_of, from_address, map_word_relaxed, set_map_word_forwarded};
    use super::super::map_word::MapWord;
    use super::super::tagged::{HeapObject, Map, Tagged};

    /// Выровненные слова поддельного объекта.
    #[repr(align(8))]
    struct Words([usize; 2]);

    /// Проверяет FromAddress/address и map-слово объекта в буфере.
    #[test]
    fn heap_object_address_and_map_word() {
        let words = Words([0; 2]);
        let base = std::ptr::addr_of!(words.0) as usize;
        let heap_obj = from_address(base);
        assert_eq!(address_of(heap_obj), base);
        assert_eq!(heap_obj, Tagged::<HeapObject>::from_heap_address(base));
        let map = Tagged::<Map>::from_heap_address(0x2000);
        // SAFETY: первое слово буфера — валидный map-слот объекта.
        unsafe {
            std::ptr::write(base as *mut usize, MapWord::from_map(map).ptr());
            assert_eq!(map_word_relaxed(heap_obj).to_map(), map);
            let target = from_address(base + 0x100);
            set_map_word_forwarded(heap_obj, target);
            let word = map_word_relaxed(heap_obj);
            assert!(word.is_forwarding_address());
            assert_eq!(word.to_forwarding_address(heap_obj), target);
        }
    }
}
