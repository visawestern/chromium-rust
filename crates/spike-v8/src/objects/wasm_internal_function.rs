//! `WasmInternalFunction` и `WasmFuncRef` из `wasm/wasm-objects.h`
//! эталона R0 (вынесено из wasm_dispatch_table.rs по пределу 600 строк;
//! реэкспорт оттуда). Раскладка поверх ExposedTrustedObject (8):
//! protected_implicit_arg @8, external @16, function_index Smi @24,
//! raw_call_target u32 @32, padding @36, sig адресное слово @40;
//! размер 48. WasmFuncRef поверх HeapObject: trusted_internal
//! trusted-слот @8; размер 16.

use super::smi::from_int;
use super::tagged::{HeapObject, JSFunction, Object, Smi, Tagged, WasmFuncRef, WasmInternalFunction, K_HEAP_OBJECT_TAG};
use super::tagged_field::{WriteBarrierHook, WriteBarrierMode};
use super::tagged_member::TaggedMember;
use std::sync::atomic::{AtomicU64, Ordering};

use super::wasm_dispatch_table::{K_WFR_TRUSTED_INTERNAL_OFFSET, K_WIF_EXTERNAL_OFFSET, K_WIF_FUNCTION_INDEX_OFFSET, K_WIF_IMPLICIT_ARG_OFFSET, K_WIF_PADDING_OFFSET, K_WIF_RAW_CALL_TARGET_OFFSET, K_WIF_SIG_OFFSET};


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

/// Читает implicit_arg_ защищённой загрузкой.
///
/// Вход: `internal`. Выход: implicit argument объектом.
/// Зависимости: [`member_at`]. Побочные эффекты: паника при пустом слоте.
///
/// # Safety
/// Объект обязан быть валидным WasmInternalFunction; требование безопасности.
pub unsafe fn internal_implicit_arg_of(internal: Tagged<WasmInternalFunction>) -> Tagged<Object> {
    // SAFETY: контракт функции — валидный WasmInternalFunction.
    unsafe {
        assert!(has_implicit_arg_of(internal), "implicit_arg отсутствует");
        member_at::<Object>(untagged(internal.ptr()), K_WIF_IMPLICIT_ARG_OFFSET).load()
    }
}

/// Записывает implicit_arg_ с барьером.
///
/// Вход: `internal`; `value`; `mode`; `barrier`. Выход: нет.
/// Зависимости: [`member_at`]. Побочные эффекты: записывает слот и вызывает барьер.
///
/// # Safety
/// Объект обязан быть валидным WasmInternalFunction; требование безопасности.
pub unsafe fn set_implicit_arg<B: WriteBarrierHook>(
    internal: Tagged<WasmInternalFunction>,
    value: Tagged<Object>,
    mode: WriteBarrierMode,
    barrier: &mut B,
) {
    // SAFETY: контракт функции — валидный WasmInternalFunction.
    unsafe {
        member_at::<Object>(untagged(internal.ptr()), K_WIF_IMPLICIT_ARG_OFFSET)
            .store_with_barrier(internal.unchecked_cast::<HeapObject>(), value, mode, barrier);
    }
}

/// Задан ли implicit_arg: слот не null (has_implicit_arg эталона).
///
/// Вход: `internal`. Выход: признак наличия.
/// Зависимости: [`member_at`]. Побочные эффекты: нет.
///
/// # Safety
/// Объект обязан быть валидным WasmInternalFunction; требование безопасности.
pub unsafe fn has_implicit_arg_of(internal: Tagged<WasmInternalFunction>) -> bool {
    // SAFETY: контракт функции — валидный WasmInternalFunction.
    unsafe {
        member_at::<Object>(untagged(internal.ptr()), K_WIF_IMPLICIT_ARG_OFFSET).load().ptr() != 0
    }
}

/// Очищает implicit_arg_ в null без барьера (clear_implicit_arg эталона).
///
/// Вход: `internal`. Выход: нет.
/// Зависимости: [`member_at`]. Побочные эффекты: записывает слот.
///
/// # Safety
/// Объект обязан быть валидным изменяемым WasmInternalFunction; требование безопасности.
pub unsafe fn clear_implicit_arg(internal: Tagged<WasmInternalFunction>) {
    // SAFETY: контракт функции — валидный изменяемый WasmInternalFunction.
    unsafe {
        member_at::<Object>(untagged(internal.ptr()), K_WIF_IMPLICIT_ARG_OFFSET)
            .store_no_write_barrier(Tagged::default());
    }
}

/// Читает external_ обычной загрузкой (JSFunction|Undefined как Object).
///
/// Вход: `internal`. Выход: внешний JSFunction или undefined-слот.
/// Зависимости: [`member_at`]. Побочные эффекты: нет.
///
/// # Safety
/// Объект обязан быть валидным WasmInternalFunction; требование безопасности.
pub unsafe fn external_of(internal: Tagged<WasmInternalFunction>) -> Tagged<Object> {
    // SAFETY: контракт функции — валидный WasmInternalFunction.
    unsafe {
        member_at::<Object>(untagged(internal.ptr()), K_WIF_EXTERNAL_OFFSET).load()
    }
}

/// Записывает external_ с барьером.
///
/// Вход: `internal`; `value`; `mode`; `barrier`. Выход: нет.
/// Зависимости: [`member_at`]. Побочные эффекты: записывает слот и вызывает барьер.
///
/// # Safety
/// Объект обязан быть валидным WasmInternalFunction; требование безопасности.
pub unsafe fn set_external<B: WriteBarrierHook>(
    internal: Tagged<WasmInternalFunction>,
    value: Tagged<Object>,
    mode: WriteBarrierMode,
    barrier: &mut B,
) {
    // SAFETY: контракт функции — валидный WasmInternalFunction.
    unsafe {
        member_at::<Object>(untagged(internal.ptr()), K_WIF_EXTERNAL_OFFSET)
            .store_with_barrier(internal.unchecked_cast::<HeapObject>(), value, mode, barrier);
    }
}

/// Возвращает внешний JSFunction при установленном external
/// (try_get_external эталона; undefined предоставляет слой корней).
///
/// Вход: `internal`; `undefined`. Выход: JSFunction или None.
/// Зависимости: [`external_of`]. Побочные эффекты: нет.
///
/// # Safety
/// Объект обязан быть валидным WasmInternalFunction; требование безопасности.
pub unsafe fn try_get_external_of(internal: Tagged<WasmInternalFunction>, undefined: Tagged<Object>) -> Option<Tagged<JSFunction>> {
    // SAFETY: контракт функции — валидный WasmInternalFunction.
    unsafe {
        let external = external_of(internal);
        if external.ptr() == undefined.ptr() {
            None
        } else {
            Some(external.unchecked_cast::<JSFunction>())
        }
    }
}

/// Читает function_index_ как Smi int.
///
/// Вход: `internal`. Выход: индекс функции.
/// Зависимости: [`member_at`]. Побочные эффекты: нет.
///
/// # Safety
/// Объект обязан быть валидным WasmInternalFunction; требование безопасности.
pub unsafe fn function_index_of(internal: Tagged<WasmInternalFunction>) -> i32 {
    // SAFETY: контракт функции — валидный WasmInternalFunction.
    unsafe {
        member_at::<Smi>(untagged(internal.ptr()), K_WIF_FUNCTION_INDEX_OFFSET).load().value()
    }
}

/// Записывает function_index_ Smi без барьера
/// (store_no_write_barrier эталона).
///
/// Вход: `internal`; `value`. Выход: нет.
/// Зависимости: [`member_at`]. Побочные эффекты: записывает слот.
///
/// # Safety
/// Объект обязан быть валидным изменяемым WasmInternalFunction; требование безопасности.
pub unsafe fn set_function_index(internal: Tagged<WasmInternalFunction>, value: i32) {
    // SAFETY: контракт функции — валидный изменяемый WasmInternalFunction.
    unsafe {
        member_at::<Smi>(untagged(internal.ptr()), K_WIF_FUNCTION_INDEX_OFFSET)
            .store_no_write_barrier(from_int(value));
    }
}

/// Читает raw_call_target_ plain-загрузкой u32.
///
/// Вход: `internal`. Выход: сырой целевой адрес вызова.
/// Зависимости: [`untagged`]. Побочные эффекты: нет.
///
/// # Safety
/// Объект обязан быть валидным WasmInternalFunction; требование безопасности.
pub unsafe fn raw_call_target_of(internal: Tagged<WasmInternalFunction>) -> u32 {
    // SAFETY: контракт функции — валидный WasmInternalFunction.
    unsafe {
        std::ptr::read((untagged(internal.ptr()) + K_WIF_RAW_CALL_TARGET_OFFSET) as *const u32)
    }
}

/// Записывает raw_call_target_ plain-записью u32.
///
/// Вход: `internal`; `value`. Выход: нет.
/// Зависимости: [`untagged`]. Побочные эффекты: записывает поле.
///
/// # Safety
/// Объект обязан быть валидным изменяемым WasmInternalFunction; требование безопасности.
pub unsafe fn set_raw_call_target(internal: Tagged<WasmInternalFunction>, value: u32) {
    // SAFETY: контракт функции — валидный изменяемый WasmInternalFunction.
    unsafe {
        std::ptr::write((untagged(internal.ptr()) + K_WIF_RAW_CALL_TARGET_OFFSET) as *mut u32, value);
    }
}

/// Читает optional_padding_ plain-загрузкой u32.
///
/// Вход: `internal`. Выход: слово паддинга.
/// Зависимости: [`untagged`]. Побочные эффекты: нет.
///
/// # Safety
/// Объект обязан быть валидным WasmInternalFunction; требование безопасности.
pub unsafe fn padding_of_internal(internal: Tagged<WasmInternalFunction>) -> u32 {
    // SAFETY: контракт функции — валидный WasmInternalFunction.
    unsafe {
        std::ptr::read((untagged(internal.ptr()) + K_WIF_PADDING_OFFSET) as *const u32)
    }
}

/// Записывает optional_padding_ plain-записью u32.
///
/// Вход: `internal`; `value`. Выход: нет.
/// Зависимости: [`untagged`]. Побочные эффекты: записывает поле.
///
/// # Safety
/// Объект обязан быть валидным изменяемым WasmInternalFunction; требование безопасности.
pub unsafe fn set_padding_of_internal(internal: Tagged<WasmInternalFunction>, value: u32) {
    // SAFETY: контракт функции — валидный изменяемый WasmInternalFunction.
    unsafe {
        std::ptr::write((untagged(internal.ptr()) + K_WIF_PADDING_OFFSET) as *mut u32, value);
    }
}

/// Читает sig_ невыровненным чтением usize (UnalignedValueMember эталона;
/// разыменование CanonicalSig — слой типов Wasm).
///
/// Вход: `internal`. Выход: адресное слово сигнатуры.
/// Зависимости: [`untagged`]. Побочные эффекты: нет.
///
/// # Safety
/// Объект обязан быть валидным WasmInternalFunction; требование безопасности.
pub unsafe fn sig_address_of(internal: Tagged<WasmInternalFunction>) -> usize {
    // SAFETY: контракт функции — валидный WasmInternalFunction.
    unsafe {
        std::ptr::read_unaligned((untagged(internal.ptr()) + K_WIF_SIG_OFFSET) as *const usize)
    }
}

/// Записывает sig_ невыровненной записью usize.
///
/// Вход: `internal`; `value`. Выход: нет.
/// Зависимости: [`untagged`]. Побочные эффекты: записывает поле.
///
/// # Safety
/// Объект обязан быть валидным изменяемым WasmInternalFunction; требование безопасности.
pub unsafe fn set_sig(internal: Tagged<WasmInternalFunction>, value: usize) {
    // SAFETY: контракт функции — валидный изменяемый WasmInternalFunction.
    unsafe {
        std::ptr::write_unaligned((untagged(internal.ptr()) + K_WIF_SIG_OFFSET) as *mut usize, value);
    }
}

/// Читает сырое слово trusted_internal_ в WasmFuncRef
/// (без разрешения indirect pointer таблицей песочницы).
///
/// Вход: `func_ref`. Выход: слово слота trusted-указателя.
/// Зависимости: [`untagged`]. Побочные эффекты: нет.
///
/// # Safety
/// Объект обязан быть валидным WasmFuncRef; требование безопасности.
pub unsafe fn trusted_internal_slot_word(func_ref: Tagged<WasmFuncRef>) -> u64 {
    // SAFETY: контракт функции — валидный WasmFuncRef, слот на 8 байтов внутри.
    unsafe {
        std::ptr::read((untagged(func_ref.ptr()) + K_WFR_TRUSTED_INTERNAL_OFFSET) as *const u64)
    }
}

/// Acquire-чтение сырого слова trusted_internal_.
///
/// Вход: `func_ref`. Выход: слово слота trusted-указателя.
/// Зависимости: [`untagged`]. Побочные эффекты: нет.
///
/// # Safety
/// Объект обязан быть валидным WasmFuncRef; требование безопасности.
pub unsafe fn trusted_internal_acquire_word(func_ref: Tagged<WasmFuncRef>) -> u64 {
    // SAFETY: контракт функции — валидный WasmFuncRef.
    unsafe {
        let atomic = &*((untagged(func_ref.ptr()) + K_WFR_TRUSTED_INTERNAL_OFFSET) as *const AtomicU64);
        atomic.load(Ordering::Acquire)
    }
}

/// Записывает сырое слово trusted_internal_.
///
/// Вход: `func_ref`; `word`. Выход: нет.
/// Зависимости: [`untagged`]. Побочные эффекты: записывает слот.
///
/// # Safety
/// Объект обязан быть валидным изменяемым WasmFuncRef; требование безопасности.
pub unsafe fn set_trusted_internal_slot_word(func_ref: Tagged<WasmFuncRef>, word: u64) {
    // SAFETY: контракт функции — валидный изменяемый WasmFuncRef.
    unsafe {
        std::ptr::write((untagged(func_ref.ptr()) + K_WFR_TRUSTED_INTERNAL_OFFSET) as *mut u64, word);
    }
}

/// Задан ли internal: слот непуст (has_internal эталона).
///
/// Вход: `func_ref`. Выход: признак наличия.
/// Зависимости: [`trusted_internal_slot_word`]. Побочные эффекты: нет.
///
/// # Safety
/// Объект обязан быть валидным WasmFuncRef; требование безопасности.
pub unsafe fn has_internal_of(func_ref: Tagged<WasmFuncRef>) -> bool {
    // SAFETY: контракт функции — валидный WasmFuncRef.
    unsafe {
        trusted_internal_slot_word(func_ref) != 0
    }
}

/// Очищает trusted_internal_ в ноль (clear_internal эталона).
///
/// Вход: `func_ref`. Выход: нет.
/// Зависимости: [`set_trusted_internal_slot_word`]. Побочные эффекты: записывает слот.
///
/// # Safety
/// Объект обязан быть валидным изменяемым WasmFuncRef; требование безопасности.
pub unsafe fn clear_internal(func_ref: Tagged<WasmFuncRef>) {
    // SAFETY: контракт функции — валидный изменяемый WasmFuncRef.
    unsafe {
        set_trusted_internal_slot_word(func_ref, 0);
    }
}

