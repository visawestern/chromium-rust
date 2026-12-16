//! `WasmImportData` из `wasm/wasm-objects.h` эталона R0 (вынесено из
//! wasm_function_data.rs по пределу 600 строк; реэкспорт оттуда).
//! Раскладка поверх TrustedObject (8): protected_importing_instance_data
//! @8, native_context @16, callable @24, wrapper_budget @32,
//! sig UnalignedValueMember @40, bit_field u32 @48 (Suspend бит 0),
//! optional_padding @52; размер 56.

use super::tagged::{HeapObject, Object, Tagged, WasmImportData, WasmTrustedInstanceData};
use super::tagged_field::{WriteBarrierHook, WriteBarrierMode};
use super::wasm_function_data::{
    member_at, untagged, SuspendField, WasmSuspend, K_WID_BIT_FIELD_OFFSET, K_WID_IMPORTING_INSTANCE_DATA_OFFSET,
    K_WID_PADDING_OFFSET, K_WID_SIG_OFFSET,
};

/// Задан ли importing_instance_data: protected-слот не null
/// (has_importing_instance_data эталона).
///
/// Вход: `import_data`. Выход: признак наличия.
/// Зависимости: [`member_at`]. Побочные эффекты: нет.
///
/// # Safety
/// Объект обязан быть валидным WasmImportData; требование безопасности.
pub unsafe fn has_importing_instance_data_of(import_data: Tagged<WasmImportData>) -> bool {
    // SAFETY: контракт функции — валидный WasmImportData.
    unsafe {
        member_at::<Object>(untagged(import_data.ptr()), K_WID_IMPORTING_INSTANCE_DATA_OFFSET).load().ptr() != 0
    }
}

/// Читает importing_instance_data с проверкой наличия
/// (DCHECK has_importing_instance_data эталона).
///
/// Вход: `import_data`. Выход: доверенные данные импортирующего экземпляра.
/// Зависимости: [`member_at`], [`has_importing_instance_data_of`]. Побочные эффекты: паника при пустом слоте.
///
/// # Safety
/// Объект обязан быть валидным WasmImportData; требование безопасности.
pub unsafe fn importing_instance_data_of(import_data: Tagged<WasmImportData>) -> Tagged<WasmTrustedInstanceData> {
    // SAFETY: контракт функции — валидный WasmImportData.
    unsafe {
        assert!(has_importing_instance_data_of(import_data), "importing_instance_data отсутствует");
        member_at::<WasmTrustedInstanceData>(untagged(import_data.ptr()), K_WID_IMPORTING_INSTANCE_DATA_OFFSET).load()
    }
}

/// Записывает importing_instance_data с барьером.
///
/// Вход: `import_data`; `value`; `mode`; `barrier`. Выход: нет.
/// Зависимости: [`member_at`]. Побочные эффекты: записывает слот и вызывает барьер.
///
/// # Safety
/// Объект обязан быть валидным WasmImportData; требование безопасности.
pub unsafe fn set_importing_instance_data<B: WriteBarrierHook>(
    import_data: Tagged<WasmImportData>,
    value: Tagged<WasmTrustedInstanceData>,
    mode: WriteBarrierMode,
    barrier: &mut B,
) {
    // SAFETY: контракт функции — валидный WasmImportData.
    unsafe {
        member_at::<WasmTrustedInstanceData>(untagged(import_data.ptr()), K_WID_IMPORTING_INSTANCE_DATA_OFFSET)
            .store_with_barrier(import_data.unchecked_cast::<HeapObject>(), value, mode, barrier);
    }
}

/// Очищает importing_instance_data в null без барьера
/// (clear_importing_instance_data эталона).
///
/// Вход: `import_data`. Выход: нет.
/// Зависимости: [`member_at`]. Побочные эффекты: записывает слот.
///
/// # Safety
/// Объект обязан быть валидным изменяемым WasmImportData; требование безопасности.
pub unsafe fn clear_importing_instance_data(import_data: Tagged<WasmImportData>) {
    // SAFETY: контракт функции — валидный изменяемый WasmImportData.
    unsafe {
        member_at::<Object>(untagged(import_data.ptr()), K_WID_IMPORTING_INSTANCE_DATA_OFFSET)
            .store_no_write_barrier(Tagged::default());
    }
}

/// Читает sig_ невыровненным чтением usize (UnalignedValueMember эталона;
/// разыменование CanonicalSig — слой типов Wasm).
///
/// Вход: `import_data`. Выход: адресное слово сигнатуры.
/// Зависимости: [`untagged`]. Побочные эффекты: нет.
///
/// # Safety
/// Объект обязан быть валидным WasmImportData; требование безопасности.
pub unsafe fn sig_of(import_data: Tagged<WasmImportData>) -> usize {
    // SAFETY: контракт функции — валидный WasmImportData.
    unsafe {
        std::ptr::read_unaligned((untagged(import_data.ptr()) + K_WID_SIG_OFFSET) as *const usize)
    }
}

/// Записывает sig_ невыровненной записью usize.
///
/// Вход: `import_data`; `value`. Выход: нет.
/// Зависимости: [`untagged`]. Побочные эффекты: записывает поле.
///
/// # Safety
/// Объект обязан быть валидным изменяемым WasmImportData; требование безопасности.
pub unsafe fn set_sig(import_data: Tagged<WasmImportData>, value: usize) {
    // SAFETY: контракт функции — валидный изменяемый WasmImportData.
    unsafe {
        std::ptr::write_unaligned((untagged(import_data.ptr()) + K_WID_SIG_OFFSET) as *mut usize, value);
    }
}

/// Читает bit_field_ plain-загрузкой u32.
///
/// Вход: `import_data`. Выход: битовое поле.
/// Зависимости: [`untagged`]. Побочные эффекты: нет.
///
/// # Safety
/// Объект обязан быть валидным WasmImportData; требование безопасности.
pub unsafe fn bit_field_of(import_data: Tagged<WasmImportData>) -> u32 {
    // SAFETY: контракт функции — валидный WasmImportData.
    unsafe {
        std::ptr::read((untagged(import_data.ptr()) + K_WID_BIT_FIELD_OFFSET) as *const u32)
    }
}

/// Записывает bit_field_ plain-записью u32.
///
/// Вход: `import_data`; `value`. Выход: нет.
/// Зависимости: [`untagged`]. Побочные эффекты: записывает поле.
///
/// # Safety
/// Объект обязан быть валидным изменяемым WasmImportData; требование безопасности.
pub unsafe fn set_bit_field(import_data: Tagged<WasmImportData>, value: u32) {
    // SAFETY: контракт функции — валидный изменяемый WasmImportData.
    unsafe {
        std::ptr::write((untagged(import_data.ptr()) + K_WID_BIT_FIELD_OFFSET) as *mut u32, value);
    }
}

/// Suspend-режим из бита 0 bit_field (suspend эталона).
///
/// Вход: `import_data`. Выход: Suspend-битовое значение.
/// Зависимости: [`bit_field_of`]. Побочные эффекты: нет.
///
/// # Safety
/// Объект обязан быть валидным WasmImportData; требование безопасности.
pub unsafe fn suspend_of(import_data: Tagged<WasmImportData>) -> WasmSuspend {
    // SAFETY: контракт функции — валидный WasmImportData.
    unsafe {
        SuspendField::decode(bit_field_of(import_data))
    }
}

/// Записывает Suspend-бит с сохранением остальных битов.
///
/// Вход: `import_data`; `value`. Выход: нет.
/// Зависимости: [`bit_field_of`], [`set_bit_field`]. Побочные эффекты: записывает поле.
///
/// # Safety
/// Объект обязан быть валидным изменяемым WasmImportData; требование безопасности.
pub unsafe fn set_suspend(import_data: Tagged<WasmImportData>, value: WasmSuspend) {
    // SAFETY: контракт функции — валидный изменяемый WasmImportData.
    unsafe {
        set_bit_field(import_data, SuspendField::update(bit_field_of(import_data), value));
    }
}

/// Читает optional_padding_ plain-загрузкой u32.
///
/// Вход: `import_data`. Выход: слово паддинга.
/// Зависимости: [`untagged`]. Побочные эффекты: нет.
///
/// # Safety
/// Объект обязан быть валидным WasmImportData; требование безопасности.
pub unsafe fn padding_of_import(import_data: Tagged<WasmImportData>) -> u32 {
    // SAFETY: контракт функции — валидный WasmImportData.
    unsafe {
        std::ptr::read((untagged(import_data.ptr()) + K_WID_PADDING_OFFSET) as *const u32)
    }
}

/// Записывает optional_padding_ plain-записью u32.
///
/// Вход: `import_data`; `value`. Выход: нет.
/// Зависимости: [`untagged`]. Побочные эффекты: записывает поле.
///
/// # Safety
/// Объект обязан быть валидным изменяемым WasmImportData; требование безопасности.
pub unsafe fn set_padding_of_import(import_data: Tagged<WasmImportData>, value: u32) {
    // SAFETY: контракт функции — валидный изменяемый WasmImportData.
    unsafe {
        std::ptr::write((untagged(import_data.ptr()) + K_WID_PADDING_OFFSET) as *mut u32, value);
    }
}

