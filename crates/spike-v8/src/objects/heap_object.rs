//! Базовый порт HeapObject из `v8/src/objects/heap-object.h` и
//! `heap-object-inl.h` эталона R0: адресные преобразования и доступы к
//! map-слову (первому слову объекта).
//!
//! Соответствие имён: `HeapObject::FromAddress` → [`from_address`],
//! `HeapObject::address()` → [`address_of`], чтение map-слова →
//! [`map_word_relaxed`], `set_map_word_forwarded` →
//! [`set_map_word_forwarded`]. Размер по карте: фиксированная ветка
//! SizeFromMap (instance_size при ненулевом), переменные ветки по
//! сгенерированным диапазонам instance type — слой генератора; слоты
//! полей (ObjectSlot) — в слое slots.

use super::map::instance_size;
use super::map_word::MapWord;
use super::slots::FullObjectSlot;
use super::tagged::{Address, HeapObject, Map, Tagged};
use crate::base::strong_alias::StrongAlias;
use std::sync::atomic::Ordering;

/// Тег сильного алиаса безопасного размера объекта (HeapObjectSizeTag эталона).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct HeapObjectSizeTag;

/// Безопасный размер объекта кучи как u32 (SafeHeapObjectSize в эталоне).
pub type SafeHeapObjectSize = StrongAlias<HeapObjectSizeTag, u32>;

/// Сентинел переменной длины объекта (kVariableSizeSentinel = 0 в эталоне).
pub const K_VARIABLE_SIZE_SENTINEL: i32 = 0;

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

/// Читает map-слово объекта с acquire-упорядочением (map_word с
/// kAcquireLoad в эталоне).
///
/// Вход: `tagged` — указатель на объект.
/// Выход: первое слово как MapWord.
/// Зависимости: [`MapWord::from_raw_value`]. Побочные эффекты: нет.
///
/// # Safety
/// Объект обязан быть валидным размещённым HeapObject; требование безопасности.
pub unsafe fn map_word_acquire(tagged: Tagged<HeapObject>) -> MapWord {
    // SAFETY: контракт функции — валидный выровненный объект кучи.
    unsafe {
        let slot = address_of(tagged) as *const std::sync::atomic::AtomicUsize;
        MapWord::from_raw_value((*slot).load(Ordering::Acquire))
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

/// Фиксированный размер по карте: instance_size, если он не сентинел (0).
///
/// Вход: `map`. Выход: Some(размер в байтах) или None для переменной длины.
/// Зависимости: [`super::map::instance_size`]. Побочные эффекты: нет.
///
/// # Safety
/// Карта обязана быть валидным объектом Map; требование безопасности.
pub unsafe fn size_from_map_fixed(map: Tagged<Map>) -> Option<i32> {
    // SAFETY: контракт функции — валидная карта.
    unsafe {
        let size = instance_size(map);
        if size == K_VARIABLE_SIZE_SENTINEL { None } else { Some(size) }
    }
}

/// Безопасный фиксированный размер по карте (SafeSizeFromMap: приведение к u32).
///
/// Вход: `map`. Выход: Some(SafeHeapObjectSize) или None для переменной длины.
/// Зависимости: [`size_from_map_fixed`]. Побочные эффекты: нет.
///
/// # Safety
/// Карта обязана быть валидным объектом Map; требование безопасности.
pub unsafe fn safe_size_from_map_fixed(map: Tagged<Map>) -> Option<SafeHeapObjectSize> {
    // SAFETY: контракт функции — валидная карта.
    unsafe {
        size_from_map_fixed(map).map(|size| SafeHeapObjectSize::new(size as u32))
    }
}

/// Фиксированный размер объекта по его map-слову; forwarding даёт None.
///
/// Вход: `tagged`. Выход: Some(размер) или None (переменная длина или forwarding).
/// Зависимости: [`map_word_relaxed`], [`size_from_map_fixed`]. Побочные эффекты: нет.
///
/// # Safety
/// Объект обязан быть валидным размещённым HeapObject; требование безопасности.
pub unsafe fn size_of_object_fixed(tagged: Tagged<HeapObject>) -> Option<i32> {
    // SAFETY: контракт функции — валидный объект кучи.
    unsafe {
        let word = map_word_relaxed(tagged);
        if word.is_forwarding_address() {
            None
        } else {
            size_from_map_fixed(word.to_map())
        }
    }
}

#[cfg(test)]
mod tests {
    use super::super::heap_object::{
        address_of, from_address, map_word_acquire, map_word_relaxed, safe_size_from_map_fixed, set_map_word_forwarded,
        size_from_map_fixed, size_of_object_fixed, SafeHeapObjectSize,
    };
    use super::super::map::{set_instance_size, set_instance_size_in_words};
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
            assert_eq!(map_word_acquire(heap_obj).to_map(), map);
            let target = from_address(base + 0x100);
            set_map_word_forwarded(heap_obj, target);
            let word = map_word_relaxed(heap_obj);
            assert!(word.is_forwarding_address());
            assert_eq!(word.to_forwarding_address(heap_obj), target);
        }
    }

    /// Выровненный буфер карты на 72 байта для размеров.
    #[repr(align(8))]
    struct MapBuffer([u8; 72]);

    /// Проверяет фиксированную ветку SizeFromMap/SafeSizeFromMap и сентинел переменной длины.
    #[test]
    fn heap_object_size_from_map_fixed() {
        let mut map_buf = MapBuffer([0u8; 72]);
        let map = Tagged::<Map>::from_heap_address(std::ptr::addr_of_mut!(map_buf.0) as usize);
        let mut obj_buf = Words([0; 2]);
        let obj_base = std::ptr::addr_of_mut!(obj_buf.0) as usize;
        let heap_obj = from_address(obj_base);
        // SAFETY: карта и объект внутри валидных выровненных буферов.
        unsafe {
            set_instance_size(map, 24);
            assert_eq!(size_from_map_fixed(map), Some(24));
            assert_eq!(safe_size_from_map_fixed(map), Some(SafeHeapObjectSize::new(24)));
            std::ptr::write(obj_base as *mut usize, MapWord::from_map(map).ptr());
            assert_eq!(size_of_object_fixed(heap_obj), Some(24));
            set_instance_size_in_words(map, 0);
            assert_eq!(size_from_map_fixed(map), None);
            assert_eq!(size_of_object_fixed(heap_obj), None);
            set_map_word_forwarded(heap_obj, from_address(obj_base + 0x100));
            assert_eq!(size_of_object_fixed(heap_obj), None);
        }
    }
}
