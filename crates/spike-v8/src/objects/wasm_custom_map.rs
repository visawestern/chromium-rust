//! `WasmCustomMap` и `WasmCustomMapWrapper` из `wasm-objects.h`
//! эталона R0 (вынесено из wasm_struct_array.rs по пределу 600 строк;
//! реэкспорт оттуда). Раскладка поверх Map (72): js_wrapper @72,
//! native_context_for_wrapper @80, заголовок 88; обёртка поверх
//! JSObject (24): wrapped @24, заголовок 32.

use super::tagged::{HeapObject, NativeContext, Object, Tagged, WasmCustomMap, WasmCustomMapWrapper};
use super::tagged_field::{WriteBarrierHook, WriteBarrierMode};
use super::wasm_struct_array::{
    member_at, untagged, K_WASM_CUSTOM_MAP_HEADER_SIZE, K_WCM_JS_WRAPPER_OFFSET, K_WCM_NATIVE_CONTEXT_OFFSET,
    K_WCMW_WRAPPED_OFFSET,
};

/// Читает js_wrapper_ обычной загрузкой (js_wrapper эталона).
///
/// Вход: `custom_map`. Выход: обёртка или null-значение объединением.
/// Зависимости: [`member_at`]. Побочные эффекты: нет.
///
/// # Safety
/// Объект обязан быть валидным WasmCustomMap; требование безопасности.
pub unsafe fn js_wrapper_of(custom_map: Tagged<WasmCustomMap>) -> Tagged<Object> {
    // SAFETY: контракт функции — валидный WasmCustomMap.
    unsafe {
        member_at::<Object>(untagged(custom_map.ptr()), K_WCM_JS_WRAPPER_OFFSET).load()
    }
}

/// Записывает js_wrapper_ с барьером.
///
/// Вход: `custom_map`; `value`; `mode`; `barrier`. Выход: нет.
/// Зависимости: [`member_at`]. Побочные эффекты: записывает слот и вызывает барьер.
///
/// # Safety
/// Объект обязан быть валидным WasmCustomMap; требование безопасности.
pub unsafe fn set_js_wrapper<B: WriteBarrierHook>(
    custom_map: Tagged<WasmCustomMap>,
    value: Tagged<Object>,
    mode: WriteBarrierMode,
    barrier: &mut B,
) {
    // SAFETY: контракт функции — валидный WasmCustomMap.
    unsafe {
        member_at::<Object>(untagged(custom_map.ptr()), K_WCM_JS_WRAPPER_OFFSET)
            .store_with_barrier(custom_map.unchecked_cast::<HeapObject>(), value, mode, barrier);
    }
}

/// Читает native_context_for_wrapper_ обычной загрузкой.
///
/// Вход: `custom_map`. Выход: нативный контекст обёртки.
/// Зависимости: [`member_at`]. Побочные эффекты: нет.
///
/// # Safety
/// Объект обязан быть валидным WasmCustomMap; требование безопасности.
pub unsafe fn native_context_for_wrapper_of(custom_map: Tagged<WasmCustomMap>) -> Tagged<NativeContext> {
    // SAFETY: контракт функции — валидный WasmCustomMap.
    unsafe {
        member_at::<NativeContext>(untagged(custom_map.ptr()), K_WCM_NATIVE_CONTEXT_OFFSET).load()
    }
}

/// Записывает native_context_for_wrapper_ с барьером.
///
/// Вход: `custom_map`; `value`; `mode`; `barrier`. Выход: нет.
/// Зависимости: [`member_at`]. Побочные эффекты: записывает слот и вызывает барьер.
///
/// # Safety
/// Объект обязан быть валидным WasmCustomMap; требование безопасности.
pub unsafe fn set_native_context_for_wrapper<B: WriteBarrierHook>(
    custom_map: Tagged<WasmCustomMap>,
    value: Tagged<NativeContext>,
    mode: WriteBarrierMode,
    barrier: &mut B,
) {
    // SAFETY: контракт функции — валидный WasmCustomMap.
    unsafe {
        member_at::<NativeContext>(untagged(custom_map.ptr()), K_WCM_NATIVE_CONTEXT_OFFSET)
            .store_with_barrier(custom_map.unchecked_cast::<HeapObject>(), value, mode, barrier);
    }
}

/// Адрес поля WasmCustomMap по сырому смещению от заголовка 88
/// (RawFieldAddress эталона).
///
/// Вход: `custom_map`; `raw_offset` неотрицательное. Выход: адрес поля.
/// Зависимости: [`untagged`]. Побочные эффекты: паника при отрицательном смещении.
///
/// # Safety
/// Объект обязан быть валидным WasmCustomMap; требование безопасности.
pub unsafe fn custom_raw_field_address_of(custom_map: Tagged<WasmCustomMap>, raw_offset: i32) -> usize {
    assert!(raw_offset >= 0, "сырое смещение поля WasmCustomMap отрицательно");
    untagged(custom_map.ptr()) + K_WASM_CUSTOM_MAP_HEADER_SIZE + raw_offset as usize
}

/// Читает wrapped_ обычной загрузкой.
///
/// Вход: `wrapper`. Выход: обёрнутая кастомная карта.
/// Зависимости: [`member_at`]. Побочные эффекты: нет.
///
/// # Safety
/// Объект обязан быть валидным WasmCustomMapWrapper; требование безопасности.
pub unsafe fn wrapped_of(wrapper: Tagged<WasmCustomMapWrapper>) -> Tagged<WasmCustomMap> {
    // SAFETY: контракт функции — валидный WasmCustomMapWrapper.
    unsafe {
        member_at::<WasmCustomMap>(untagged(wrapper.ptr()), K_WCMW_WRAPPED_OFFSET).load()
    }
}

/// Записывает wrapped_ с барьером.
///
/// Вход: `wrapper`; `value`; `mode`; `barrier`. Выход: нет.
/// Зависимости: [`member_at`]. Побочные эффекты: записывает слот и вызывает барьер.
///
/// # Safety
/// Объект обязан быть валидным WasmCustomMapWrapper; требование безопасности.
pub unsafe fn set_wrapped<B: WriteBarrierHook>(
    wrapper: Tagged<WasmCustomMapWrapper>,
    value: Tagged<WasmCustomMap>,
    mode: WriteBarrierMode,
    barrier: &mut B,
) {
    // SAFETY: контракт функции — валидный WasmCustomMapWrapper.
    unsafe {
        member_at::<WasmCustomMap>(untagged(wrapper.ptr()), K_WCMW_WRAPPED_OFFSET)
            .store_with_barrier(wrapper.unchecked_cast::<HeapObject>(), value, mode, barrier);
    }
}

