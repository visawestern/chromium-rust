//! Порт базы `JSReceiver` и `JSObject` из `js-objects.h` и
//! `js-objects-inl.h` эталона R0 для 64-битной цели.
//!
//! Раскладка: JSReceiver добавляет properties_or_hash (объединение
//! SwissNameDictionary|FixedArrayBase|PropertyArray|Smi|GlobalDictionary)
//! @8, размер заголовка 16; JSObject добавляет elements
//! (FixedArrayBase) @16, заголовок 24 байта
//! (`Internals::kJSObjectHeaderSize` = 3 тега — та же константа,
//! от которой JSFunction считает свои поля в js_function.rs).
//! JSObjectWithEmbedderSlots и JSAPIObjectWithEmbedderSlots имеют
//! тот же заголовок 24: embedder-слоты лежат за заголовком в
//! in-object области свойств. Режимы оригинала: properties —
//! plain и relaxed load, plain и relaxed store; elements — plain
//! и relaxed load, relaxed store. Property-доступы (GetProperty и
//! транзишены maps) — слои объектов/исполнения и здесь не переносятся.


use super::tagged::{FixedArrayBase, HeapObject, JSObject, JSReceiver, PropertiesOrHash, Tagged, K_HEAP_OBJECT_TAG};
use super::tagged_field::{WriteBarrierHook, WriteBarrierMode};
use super::tagged_member::TaggedMember;

/// Смещение properties_or_hash_ в JSReceiver.
pub const K_JS_RECEIVER_PROPERTIES_OR_HASH_OFFSET: usize = 8;
/// Размер заголовка JSReceiver (map + properties_or_hash).
pub const K_JS_RECEIVER_HEADER_SIZE: usize = 16;
/// Смещение elements_ в JSObject.
pub const K_JS_OBJECT_ELEMENTS_OFFSET: usize = 16;
/// Размер заголовка JSObject (`Internals::kJSObjectHeaderSize`).
pub const K_JS_OBJECT_HEADER_SIZE: usize = 24;
/// Заголовок JSObjectWithEmbedderSlots совпадает с JSObject в эталоне.
pub const K_JS_OBJECT_WITH_EMBEDDER_SLOTS_HEADER_SIZE: usize = 24;
/// Заголовок JSAPIObjectWithEmbedderSlots совпадает с JSObject в эталоне.
pub const K_JS_API_OBJECT_WITH_EMBEDDER_SLOTS_HEADER_SIZE: usize = 24;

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

/// Читает properties_or_hash_ обычной загрузкой (raw_properties_or_hash эталона).
///
/// Вход: `receiver`. Выход: объединение свойств/хеша.
/// Зависимости: [`member_at`]. Побочные эффекты: нет.
///
/// # Safety
/// Объект обязан быть валидным JSReceiver; требование безопасности.
pub unsafe fn raw_properties_or_hash_of(receiver: Tagged<JSReceiver>) -> Tagged<PropertiesOrHash> {
    // SAFETY: контракт функции — валидный JSReceiver.
    unsafe {
        member_at::<PropertiesOrHash>(untagged(receiver.ptr()), K_JS_RECEIVER_PROPERTIES_OR_HASH_OFFSET).load()
    }
}

/// Читает properties_or_hash_ с relaxed (raw_properties_or_hash(RelaxedLoadTag) эталона).
///
/// Вход: `receiver`. Выход: объединение свойств/хеша.
/// Зависимости: [`member_at`]. Побочные эффекты: нет.
///
/// # Safety
/// Объект обязан быть валидным JSReceiver; требование безопасности.
pub unsafe fn raw_properties_or_hash_relaxed(receiver: Tagged<JSReceiver>) -> Tagged<PropertiesOrHash> {
    // SAFETY: контракт функции — валидный JSReceiver.
    unsafe {
        member_at::<PropertiesOrHash>(untagged(receiver.ptr()), K_JS_RECEIVER_PROPERTIES_OR_HASH_OFFSET).relaxed_load()
    }
}

/// Записывает properties_or_hash_ с барьером.
///
/// Вход: `receiver`; `value`; `mode`; `barrier`. Выход: нет.
/// Зависимости: [`member_at`]. Побочные эффекты: записывает слот и вызывает барьер.
///
/// # Safety
/// Объект обязан быть валидным JSReceiver; требование безопасности.
pub unsafe fn set_raw_properties_or_hash<B: WriteBarrierHook>(
    receiver: Tagged<JSReceiver>,
    value: Tagged<PropertiesOrHash>,
    mode: WriteBarrierMode,
    barrier: &mut B,
) {
    // SAFETY: контракт функции — валидный JSReceiver.
    unsafe {
        member_at::<PropertiesOrHash>(untagged(receiver.ptr()), K_JS_RECEIVER_PROPERTIES_OR_HASH_OFFSET)
            .store_with_barrier(receiver.unchecked_cast::<HeapObject>(), value, mode, barrier);
    }
}

/// Записывает properties_or_hash_ relaxed-записью с барьером
/// (set_raw_properties_or_hash с RelaxedStoreTag эталона).
///
/// Вход: `receiver`; `value`; `mode`; `barrier`. Выход: нет.
/// Зависимости: [`member_at`]. Побочные эффекты: записывает слот и вызывает барьер.
///
/// # Safety
/// Объект обязан быть валидным JSReceiver; требование безопасности.
pub unsafe fn set_raw_properties_or_hash_relaxed<B: WriteBarrierHook>(
    receiver: Tagged<JSReceiver>,
    value: Tagged<PropertiesOrHash>,
    mode: WriteBarrierMode,
    barrier: &mut B,
) {
    // SAFETY: контракт функции — валидный JSReceiver.
    unsafe {
        member_at::<PropertiesOrHash>(untagged(receiver.ptr()), K_JS_RECEIVER_PROPERTIES_OR_HASH_OFFSET)
            .relaxed_store_with_barrier(receiver.unchecked_cast::<HeapObject>(), value, mode, barrier);
    }
}

/// Читает elements_ обычной загрузкой.
///
/// Вход: `object`. Выход: элементы объекта.
/// Зависимости: [`member_at`]. Побочные эффекты: нет.
///
/// # Safety
/// Объект обязан быть валидным JSObject; требование безопасности.
pub unsafe fn elements_of(object: Tagged<JSObject>) -> Tagged<FixedArrayBase> {
    // SAFETY: контракт функции — валидный JSObject.
    unsafe {
        member_at::<FixedArrayBase>(untagged(object.ptr()), K_JS_OBJECT_ELEMENTS_OFFSET).load()
    }
}

/// Читает elements_ с relaxed (elements(RelaxedLoadTag) эталона).
///
/// Вход: `object`. Выход: элементы объекта.
/// Зависимости: [`member_at`]. Побочные эффекты: нет.
///
/// # Safety
/// Объект обязан быть валидным JSObject; требование безопасности.
pub unsafe fn elements_relaxed(object: Tagged<JSObject>) -> Tagged<FixedArrayBase> {
    // SAFETY: контракт функции — валидный JSObject.
    unsafe {
        member_at::<FixedArrayBase>(untagged(object.ptr()), K_JS_OBJECT_ELEMENTS_OFFSET).relaxed_load()
    }
}

/// Записывает elements_ relaxed-записью с барьером (set_elements эталона
/// использует Relaxed_Store в inl).
///
/// Вход: `object`; `value`; `mode`; `barrier`. Выход: нет.
/// Зависимости: [`member_at`]. Побочные эффекты: записывает слот и вызывает барьер.
///
/// # Safety
/// Объект обязан быть валидным JSObject; требование безопасности.
pub unsafe fn set_elements_of<B: WriteBarrierHook>(
    object: Tagged<JSObject>,
    value: Tagged<FixedArrayBase>,
    mode: WriteBarrierMode,
    barrier: &mut B,
) {
    // SAFETY: контракт функции — валидный JSObject.
    unsafe {
        member_at::<FixedArrayBase>(untagged(object.ptr()), K_JS_OBJECT_ELEMENTS_OFFSET)
            .relaxed_store_with_barrier(object.unchecked_cast::<HeapObject>(), value, mode, barrier);
    }
}

#[cfg(test)]
mod tests {
    use super::super::js_object::*;
    use super::super::tagged::{FixedArrayBase, JSObject, JSReceiver, PropertiesOrHash, Tagged};
    use super::super::tagged_field::{NoWriteBarrier, RecordingBarrier, WriteBarrierMode};

    /// Буфер JSObject на 24 байта (map + properties_or_hash + elements).
    #[repr(align(8))]
    struct Buffer([u8; 24]);

    /// Проверяет заголовки JSReceiver/JSObject и слоты полей.
    #[test]
    fn js_receiver_and_object_fields() {
        assert_eq!(K_JS_RECEIVER_PROPERTIES_OR_HASH_OFFSET, 8);
        assert_eq!(K_JS_RECEIVER_HEADER_SIZE, 16);
        assert_eq!(K_JS_OBJECT_ELEMENTS_OFFSET, 16);
        assert_eq!(K_JS_OBJECT_HEADER_SIZE, 24);
        assert_eq!(K_JS_OBJECT_WITH_EMBEDDER_SLOTS_HEADER_SIZE, 24);
        assert_eq!(K_JS_API_OBJECT_WITH_EMBEDDER_SLOTS_HEADER_SIZE, 24);
        let mut buf = Buffer([0u8; 24]);
        let base = std::ptr::addr_of_mut!(buf.0) as usize;
        let receiver = Tagged::<JSReceiver>::from_heap_address(base);
        let object = Tagged::<JSObject>::from_heap_address(base);
        let mut barrier = RecordingBarrier::default();
        // SAFETY: объект внутри валидного выровненного буфера.
        unsafe {
            let props = Tagged::<PropertiesOrHash>::from_raw(0x1501);
            set_raw_properties_or_hash(receiver, props, WriteBarrierMode::UpdateWriteBarrier, &mut barrier);
            assert_eq!(barrier.calls, 1);
            assert_eq!(raw_properties_or_hash_of(receiver), props);
            assert_eq!(raw_properties_or_hash_relaxed(receiver), props);
            let props2 = Tagged::<PropertiesOrHash>::from_raw(0x1502);
            set_raw_properties_or_hash_relaxed(receiver, props2, WriteBarrierMode::SkipWriteBarrier, &mut NoWriteBarrier);
            assert_eq!(raw_properties_or_hash_of(receiver), props2);
            assert_eq!(std::ptr::read((base + 8) as *const usize), props2.ptr());
            let elements = Tagged::<FixedArrayBase>::from_raw(0x1503);
            set_elements_of(object, elements, WriteBarrierMode::UpdateWriteBarrier, &mut barrier);
            assert_eq!(elements_of(object), elements);
            assert_eq!(elements_relaxed(object), elements);
            assert_eq!(std::ptr::read((base + 16) as *const usize), elements.ptr());
            // Тот же слот виден через представление JSReceiver/JSObject друг в друге.
            assert_eq!(elements_of(receiver.unchecked_cast::<JSObject>()), elements);
        }
    }
}
