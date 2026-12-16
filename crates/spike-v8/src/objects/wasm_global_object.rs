//! Storage-доступы `WasmGlobalObject` из `wasm-objects-inl.h`
//! эталона R0 (вынесено из wasm_memory_global.rs по пределу 600 строк;
//! реэкспорт оттуда). Поля заголовка глобала остаются в модуле памяти.

use super::tagged::{HeapObject, Object, Tagged, WasmGlobalObject};
use super::tagged_field::{WriteBarrierHook, WriteBarrierMode};
use super::tagged_member::TaggedMember;
use super::wasm_memory_global::{buffer_of, offset_of, untagged};

/// Смещение trusted_data_ в WasmGlobalObject.
pub const K_WGO_TRUSTED_DATA_OFFSET: usize = 24;
/// Смещение buffer_ в WasmGlobalObject.
pub const K_WGO_BUFFER_OFFSET: usize = 32;
/// Смещение offset_ в WasmGlobalObject.
pub const K_WGO_OFFSET_OFFSET: usize = 40;
/// Смещение raw_type_ в WasmGlobalObject.
pub const K_WGO_RAW_TYPE_OFFSET: usize = 48;
/// Смещение is_mutable_ в WasmGlobalObject.
pub const K_WGO_IS_MUTABLE_OFFSET: usize = 56;
/// Размер заголовка WasmGlobalObject (sizeof в эталоне).
pub const K_WASM_GLOBAL_OBJECT_HEADER_SIZE: usize = 64;

/// Читает сырое слово trusted_data_ (без разрешения trusted-таблицей).
///
/// Вход: `global`. Выход: слово слота trusted-указателя.
/// Зависимости: [`untagged`]. Побочные эффекты: нет.
///
/// # Safety
/// Объект обязан быть валидным WasmGlobalObject; требование безопасности.
pub unsafe fn trusted_data_slot_word(global: Tagged<WasmGlobalObject>) -> u64 {
    // SAFETY: контракт функции — валидный WasmGlobalObject, слот на 8 байтов внутри.
    unsafe {
        std::ptr::read((untagged(global.ptr()) + K_WGO_TRUSTED_DATA_OFFSET) as *const u64)
    }
}

/// Записывает сырое слово trusted_data_.
///
/// Вход: `global`; `word`. Выход: нет.
/// Зависимости: [`untagged`]. Побочные эффекты: записывает слот.
///
/// # Safety
/// Объект обязан быть валидным изменяемым WasmGlobalObject; требование безопасности.
pub unsafe fn set_trusted_data_slot_word(global: Tagged<WasmGlobalObject>, word: u64) {
    // SAFETY: контракт функции — валидный изменяемый WasmGlobalObject.
    unsafe {
        std::ptr::write((untagged(global.ptr()) + K_WGO_TRUSTED_DATA_OFFSET) as *mut u64, word);
    }
}

/// Адрес storage глобала: tagged-указатель буфера плюс offset
/// (storage() эталона; проверки границ буфера — слой типов Wasm).
///
/// Вход: `global`. Выход: адрес значения в буфере.
/// Зависимости: [`buffer_of`], [`offset_of`]. Побочные эффекты: нет.
///
/// # Safety
/// Объект обязан быть валидным WasmGlobalObject; требование безопасности.
pub unsafe fn storage_address_of(global: Tagged<WasmGlobalObject>) -> usize {
    // SAFETY: контракт функции — валидный WasmGlobalObject.
    unsafe {
        buffer_of(global).ptr().wrapping_add(offset_of(global) as usize)
    }
}

/// Читает i32 по storage невыровненным чтением (GetI32 эталона без
/// проверок ValueType — слой типов Wasm).
///
/// Вход: `global`. Выход: значение i32.
/// Зависимости: [`storage_address_of`]. Побочные эффекты: нет.
///
/// # Safety
/// Storage обязан содержать i32 глобала; требование безопасности.
pub unsafe fn get_i32_of(global: Tagged<WasmGlobalObject>) -> i32 {
    // SAFETY: контракт функции — storage содержит i32.
    unsafe {
        std::ptr::read_unaligned(storage_address_of(global) as *const i32)
    }
}

/// Пишет i32 по storage невыровненной записью (SetI32 эталона).
///
/// Вход: `global`; `value`. Выход: нет.
/// Зависимости: [`storage_address_of`]. Побочные эффекты: записывает storage.
///
/// # Safety
/// Storage обязан содержать i32 глобала; требование безопасности.
pub unsafe fn set_i32_of(global: Tagged<WasmGlobalObject>, value: i32) {
    // SAFETY: контракт функции — storage содержит i32.
    unsafe {
        std::ptr::write_unaligned(storage_address_of(global) as *mut i32, value);
    }
}

/// Читает i64 по storage невыровненным чтением (GetI64 эталона).
///
/// Вход: `global`. Выход: значение i64.
/// Зависимости: [`storage_address_of`]. Побочные эффекты: нет.
///
/// # Safety
/// Storage обязан содержать i64 глобала; требование безопасности.
pub unsafe fn get_i64_of(global: Tagged<WasmGlobalObject>) -> i64 {
    // SAFETY: контракт функции — storage содержит i64.
    unsafe {
        std::ptr::read_unaligned(storage_address_of(global) as *const i64)
    }
}

/// Пишет i64 по storage невыровненной записью (SetI64 эталона).
///
/// Вход: `global`; `value`. Выход: нет.
/// Зависимости: [`storage_address_of`]. Побочные эффекты: записывает storage.
///
/// # Safety
/// Storage обязан содержать i64 глобала; требование безопасности.
pub unsafe fn set_i64_of(global: Tagged<WasmGlobalObject>, value: i64) {
    // SAFETY: контракт функции — storage содержит i64.
    unsafe {
        std::ptr::write_unaligned(storage_address_of(global) as *mut i64, value);
    }
}

/// Читает f32 по storage из битов u32 невыровненным чтением (GetF32 эталона).
///
/// Вход: `global`. Выход: значение f32.
/// Зависимости: [`storage_address_of`]. Побочные эффекты: нет.
///
/// # Safety
/// Storage обязан содержать f32 глобала; требование безопасности.
pub unsafe fn get_f32_of(global: Tagged<WasmGlobalObject>) -> f32 {
    // SAFETY: контракт функции — storage содержит f32.
    unsafe {
        f32::from_bits(std::ptr::read_unaligned(storage_address_of(global) as *const u32))
    }
}

/// Пишет f32 по storage битами невыровненной записью (SetF32 эталона).
///
/// Вход: `global`; `value`. Выход: нет.
/// Зависимости: [`storage_address_of`]. Побочные эффекты: записывает storage.
///
/// # Safety
/// Storage обязан содержать f32 глобала; требование безопасности.
pub unsafe fn set_f32_of(global: Tagged<WasmGlobalObject>, value: f32) {
    // SAFETY: контракт функции — storage содержит f32.
    unsafe {
        std::ptr::write_unaligned(storage_address_of(global) as *mut u32, value.to_bits());
    }
}

/// Читает f64 по storage из битов u64 невыровненным чтением (GetF64 эталона).
///
/// Вход: `global`. Выход: значение f64.
/// Зависимости: [`storage_address_of`]. Побочные эффекты: нет.
///
/// # Safety
/// Storage обязан содержать f64 глобала; требование безопасности.
pub unsafe fn get_f64_of(global: Tagged<WasmGlobalObject>) -> f64 {
    // SAFETY: контракт функции — storage содержит f64.
    unsafe {
        f64::from_bits(std::ptr::read_unaligned(storage_address_of(global) as *const u64))
    }
}

/// Пишет f64 по storage битами невыровненной записью (SetF64 эталона).
///
/// Вход: `global`; `value`. Выход: нет.
/// Зависимости: [`storage_address_of`]. Побочные эффекты: записывает storage.
///
/// # Safety
/// Storage обязан содержать f64 глобала; требование безопасности.
pub unsafe fn set_f64_of(global: Tagged<WasmGlobalObject>, value: f64) {
    // SAFETY: контракт функции — storage содержит f64.
    unsafe {
        std::ptr::write_unaligned(storage_address_of(global) as *mut u64, value.to_bits());
    }
}

/// Читает ref-значение слотом по storage (GetRef эталона).
///
/// Вход: `global`. Выход: объектная ссылка.
/// Зависимости: [`storage_address_of`]. Побочные эффекты: нет.
///
/// # Safety
/// Storage обязан содержать ref-слот глобала; требование безопасности.
pub unsafe fn get_ref_of(global: Tagged<WasmGlobalObject>) -> Tagged<Object> {
    // SAFETY: контракт функции — storage содержит ref-слот.
    unsafe {
        let member = &*(storage_address_of(global) as *const TaggedMember<Object>);
        member.load()
    }
}

/// Пишет ref-значение relaxed-записью по storage с барьером на буфер
/// (SetRef эталона: relaxed store плюс WriteBarrier на буфер).
///
/// Вход: `global`; `value`; `mode`; `barrier`. Выход: нет.
/// Зависимости: [`storage_address_of`], [`buffer_of`].
/// Побочные эффекты: записывает storage и вызывает барьер.
///
/// # Safety
/// Storage обязан содержать ref-слот глобала; требование безопасности.
pub unsafe fn set_ref_of<B: WriteBarrierHook>(
    global: Tagged<WasmGlobalObject>,
    value: Tagged<Object>,
    mode: WriteBarrierMode,
    barrier: &mut B,
) {
    // SAFETY: контракт функции — storage содержит ref-слот.
    unsafe {
        let member = &*(storage_address_of(global) as *mut TaggedMember<Object>);
        member.relaxed_store_with_barrier(buffer_of(global).unchecked_cast::<HeapObject>(), value, mode, barrier);
    }
}

