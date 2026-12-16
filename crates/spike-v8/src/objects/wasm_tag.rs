//! Порт `WasmTagObject` и `WasmExceptionTag` из
//! `wasm/wasm-objects.h` и `wasm-objects-inl.h` эталона R0 для
//! 64-битной цели.
//!
//! WasmTagObject поверх JSObject (24): tag @24, canonical_type_index
//! Smi @32, trusted_data trusted-слот @40; заголовок 48.
//! TrustedData-доступы оригинала разрешают indirect pointer
//! таблицей песочницы — здесь слот читается сырым словом и
//! типизированный геттер приводит биты напрямую (слой песочницы).
//! WasmExceptionTag поверх Struct (8): index Smi @8; размер 16.


use super::smi::from_int;
use super::tagged::{HeapObject, Smi, Tagged, WasmExceptionTag, WasmTagObject, WasmTrustedInstanceData, K_HEAP_OBJECT_TAG};
use super::tagged_field::{WriteBarrierHook, WriteBarrierMode};
use super::tagged_member::TaggedMember;
use std::sync::atomic::{AtomicU64, Ordering};

/// Смещение tag_ в WasmTagObject.
pub const K_WTO_TAG_OFFSET: usize = 24;
/// Смещение canonical_type_index_ в WasmTagObject.
pub const K_WTO_CANONICAL_TYPE_INDEX_OFFSET: usize = 32;
/// Смещение trusted_data_ в WasmTagObject.
pub const K_WTO_TRUSTED_DATA_OFFSET: usize = 40;
/// Размер заголовка WasmTagObject (sizeof в эталоне).
pub const K_WASM_TAG_OBJECT_HEADER_SIZE: usize = 48;
/// Смещение index_ в WasmExceptionTag.
pub const K_WET_INDEX_OFFSET: usize = 8;
/// Размер объекта WasmExceptionTag в байтах.
pub const K_WASM_EXCEPTION_TAG_SIZE: usize = 16;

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

/// Читает tag_ обычной загрузкой.
///
/// Вход: `tag_object`. Выход: объект тега.
/// Зависимости: [`member_at`]. Побочные эффекты: нет.
///
/// # Safety
/// Объект обязан быть валидным WasmTagObject; требование безопасности.
pub unsafe fn tag_of(tag_object: Tagged<WasmTagObject>) -> Tagged<HeapObject> {
    // SAFETY: контракт функции — валидный WasmTagObject.
    unsafe {
        member_at::<HeapObject>(untagged(tag_object.ptr()), K_WTO_TAG_OFFSET).load()
    }
}

/// Записывает tag_ с барьером.
///
/// Вход: `tag_object`; `value`; `mode`; `barrier`. Выход: нет.
/// Зависимости: [`member_at`]. Побочные эффекты: записывает слот и вызывает барьер.
///
/// # Safety
/// Объект обязан быть валидным WasmTagObject; требование безопасности.
pub unsafe fn set_tag<B: WriteBarrierHook>(
    tag_object: Tagged<WasmTagObject>,
    value: Tagged<HeapObject>,
    mode: WriteBarrierMode,
    barrier: &mut B,
) {
    // SAFETY: контракт функции — валидный WasmTagObject.
    unsafe {
        member_at::<HeapObject>(untagged(tag_object.ptr()), K_WTO_TAG_OFFSET)
            .store_with_barrier(tag_object.unchecked_cast::<HeapObject>(), value, mode, barrier);
    }
}

/// Читает canonical_type_index_ как Smi int.
///
/// Вход: `tag_object`. Выход: канонический индекс типа.
/// Зависимости: [`member_at`]. Побочные эффекты: нет.
///
/// # Safety
/// Объект обязан быть валидным WasmTagObject; требование безопасности.
pub unsafe fn canonical_type_index_of(tag_object: Tagged<WasmTagObject>) -> i32 {
    // SAFETY: контракт функции — валидный WasmTagObject.
    unsafe {
        member_at::<Smi>(untagged(tag_object.ptr()), K_WTO_CANONICAL_TYPE_INDEX_OFFSET).load().value()
    }
}

/// Записывает canonical_type_index_ Smi без барьера.
///
/// Вход: `tag_object`; `value`. Выход: нет.
/// Зависимости: [`member_at`]. Побочные эффекты: записывает слот.
///
/// # Safety
/// Объект обязан быть валидным изменяемым WasmTagObject; требование безопасности.
pub unsafe fn set_canonical_type_index(tag_object: Tagged<WasmTagObject>, value: i32) {
    // SAFETY: контракт функции — валидный изменяемый WasmTagObject.
    unsafe {
        member_at::<Smi>(untagged(tag_object.ptr()), K_WTO_CANONICAL_TYPE_INDEX_OFFSET)
            .store_no_write_barrier(from_int(value));
    }
}

/// Атомарное представление trusted_data слота.
///
/// Вход: `tag_object`. Выход: ссылка на AtomicU64 слота.
/// Зависимости: [`untagged`]. Побочные эффекты: нет.
///
/// # Safety
/// Объект обязан быть валидным WasmTagObject; требование безопасности.
unsafe fn trusted_data_atomic<'a>(tag_object: Tagged<WasmTagObject>) -> &'a AtomicU64 {
    // SAFETY: контракт помощника — валидное выровненное поле слота.
    unsafe {
        &*((untagged(tag_object.ptr()) + K_WTO_TRUSTED_DATA_OFFSET) as *const AtomicU64)
    }
}

/// Читает сырое слово trusted_data_ (без разрешения trusted-таблицей).
///
/// Вход: `tag_object`. Выход: слово слота trusted-указателя.
/// Зависимости: [`untagged`]. Побочные эффекты: нет.
///
/// # Safety
/// Объект обязан быть валидным WasmTagObject; требование безопасности.
pub unsafe fn trusted_data_slot_word(tag_object: Tagged<WasmTagObject>) -> u64 {
    // SAFETY: контракт функции — валидный WasmTagObject, слот на 8 байтов внутри.
    unsafe {
        std::ptr::read((untagged(tag_object.ptr()) + K_WTO_TRUSTED_DATA_OFFSET) as *const u64)
    }
}

/// Acquire-чтение сырого слова trusted_data_ (AcquireLoadTag оригинала).
///
/// Вход: `tag_object`. Выход: слово слота trusted-указателя.
/// Зависимости: [`trusted_data_atomic`]. Побочные эффекты: нет.
///
/// # Safety
/// Объект обязан быть валидным WasmTagObject; требование безопасности.
pub unsafe fn trusted_data_acquire_word(tag_object: Tagged<WasmTagObject>) -> u64 {
    // SAFETY: контракт функции — валидный WasmTagObject.
    unsafe {
        trusted_data_atomic(tag_object).load(Ordering::Acquire)
    }
}

/// Записывает сырое слово trusted_data_.
///
/// Вход: `tag_object`; `word`. Выход: нет.
/// Зависимости: [`untagged`]. Побочные эффекты: записывает слот.
///
/// # Safety
/// Объект обязан быть валидным изменяемым WasmTagObject; требование безопасности.
pub unsafe fn set_trusted_data_slot_word(tag_object: Tagged<WasmTagObject>, word: u64) {
    // SAFETY: контракт функции — валидный изменяемый WasmTagObject.
    unsafe {
        std::ptr::write((untagged(tag_object.ptr()) + K_WTO_TRUSTED_DATA_OFFSET) as *mut u64, word);
    }
}

/// Типизированный trusted_data прямым приведением битов слота
/// (trusted_data эталона; разрешение indirect pointer — слой песочницы).
///
/// Вход: `tag_object`. Выход: trusted data теми же битами.
/// Зависимости: [`trusted_data_slot_word`]. Побочные эффекты: нет.
///
/// # Safety
/// Слот обязан содержать WasmTrustedInstanceData; требование безопасности.
pub unsafe fn trusted_data_of(tag_object: Tagged<WasmTagObject>) -> Tagged<WasmTrustedInstanceData> {
    // SAFETY: контракт функции — слот содержит trusted data.
    unsafe {
        Tagged::<WasmTrustedInstanceData>::from_raw(trusted_data_slot_word(tag_object) as usize)
    }
}

/// Записывает trusted_data типизированным значением с барьером
/// (set_trusted_data эталона plain-вариант).
///
/// Вход: `tag_object`; `value`; `mode`; `barrier`. Выход: нет.
/// Зависимости: [`member_at`]. Побочные эффекты: записывает слот и вызывает барьер.
///
/// # Safety
/// Объект обязан быть валидным WasmTagObject; требование безопасности.
pub unsafe fn set_trusted_data<B: WriteBarrierHook>(
    tag_object: Tagged<WasmTagObject>,
    value: Tagged<WasmTrustedInstanceData>,
    mode: WriteBarrierMode,
    barrier: &mut B,
) {
    // SAFETY: контракт функции — валидный WasmTagObject.
    unsafe {
        member_at::<super::tagged::Object>(untagged(tag_object.ptr()), K_WTO_TRUSTED_DATA_OFFSET)
            .store_with_barrier(
                tag_object.unchecked_cast::<HeapObject>(),
                value.unchecked_cast::<super::tagged::Object>(),
                mode,
                barrier,
            );
    }
}

/// Читает index_ WasmExceptionTag как Smi int.
///
/// Вход: `tag`. Выход: индекс тега исключения.
/// Зависимости: [`member_at`]. Побочные эффекты: нет.
///
/// # Safety
/// Объект обязан быть валидным WasmExceptionTag; требование безопасности.
pub unsafe fn index_of(tag: Tagged<WasmExceptionTag>) -> i32 {
    // SAFETY: контракт функции — валидный WasmExceptionTag.
    unsafe {
        member_at::<Smi>(untagged(tag.ptr()), K_WET_INDEX_OFFSET).load().value()
    }
}

/// Записывает index_ Smi без барьера.
///
/// Вход: `tag`; `value`. Выход: нет.
/// Зависимости: [`member_at`]. Побочные эффекты: записывает слот.
///
/// # Safety
/// Объект обязан быть валидным изменяемым WasmExceptionTag; требование безопасности.
pub unsafe fn set_index(tag: Tagged<WasmExceptionTag>, value: i32) {
    // SAFETY: контракт функции — валидный изменяемый WasmExceptionTag.
    unsafe {
        member_at::<Smi>(untagged(tag.ptr()), K_WET_INDEX_OFFSET).store_no_write_barrier(from_int(value));
    }
}

#[cfg(test)]
mod tests {
    use super::super::tagged::{HeapObject, Tagged, WasmExceptionTag, WasmTagObject, WasmTrustedInstanceData};
    use super::super::tagged_field::{NoWriteBarrier, RecordingBarrier, WriteBarrierMode};
    use super::super::wasm_tag::*;

    /// Буферы WasmTagObject (48) и WasmExceptionTag (16).
    #[repr(align(8))]
    struct TagBuffer([u8; 48]);
    #[repr(align(8))]
    struct ExceptionTagBuffer([u8; 16]);

    /// Проверяет поля WasmTagObject.
    #[test]
    fn wasm_tag_object_fields() {
        assert_eq!(K_WTO_TAG_OFFSET, 24);
        assert_eq!(K_WTO_CANONICAL_TYPE_INDEX_OFFSET, 32);
        assert_eq!(K_WTO_TRUSTED_DATA_OFFSET, 40);
        assert_eq!(K_WASM_TAG_OBJECT_HEADER_SIZE, 48);
        let mut buf = TagBuffer([0u8; 48]);
        let base = std::ptr::addr_of_mut!(buf.0) as usize;
        let tag_object = Tagged::<WasmTagObject>::from_heap_address(base);
        let mut barrier = RecordingBarrier::default();
        // SAFETY: объект внутри валидного выровненного буфера.
        unsafe {
            let tag = Tagged::<HeapObject>::from_raw(0x2f01);
            set_tag(tag_object, tag, WriteBarrierMode::UpdateWriteBarrier, &mut barrier);
            assert_eq!(barrier.calls, 1);
            assert_eq!(tag_of(tag_object), tag);
            set_canonical_type_index(tag_object, 77);
            assert_eq!(canonical_type_index_of(tag_object), 77);
            set_trusted_data_slot_word(tag_object, 0xaaaa_0700);
            assert_eq!(trusted_data_slot_word(tag_object), 0xaaaa_0700);
            assert_eq!(trusted_data_acquire_word(tag_object), 0xaaaa_0700);
            let trusted = Tagged::<WasmTrustedInstanceData>::from_raw(0x2f03);
            set_trusted_data(tag_object, trusted, WriteBarrierMode::SkipWriteBarrier, &mut NoWriteBarrier);
            assert_eq!(trusted_data_of(tag_object), trusted);
            assert_eq!(std::ptr::read((base + 24) as *const usize), tag.ptr());
        }
    }

    /// Проверяет индекс WasmExceptionTag.
    #[test]
    fn wasm_exception_tag_index() {
        assert_eq!(K_WET_INDEX_OFFSET, 8);
        assert_eq!(K_WASM_EXCEPTION_TAG_SIZE, 16);
        let mut buf = ExceptionTagBuffer([0u8; 16]);
        let tag = Tagged::<WasmExceptionTag>::from_heap_address(std::ptr::addr_of_mut!(buf.0) as usize);
        // SAFETY: объект внутри валидного выровненного буфера.
        unsafe {
            assert_eq!(index_of(tag), 0);
            set_index(tag, 42);
            assert_eq!(index_of(tag), 42);
        }
    }
}
