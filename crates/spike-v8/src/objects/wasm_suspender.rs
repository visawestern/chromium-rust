//! Порт `WasmCapiFunctionData`, `WasmSuspenderObject`,
//! `WasmResumeData`, `WasmSuspendingObject`,
//! `WasmContinuationObject`, `WasmStackObject`,
//! `WasmFastApiCallData` и `WasmStringViewIter` из
//! `wasm/wasm-objects.h` и `wasm-objects-inl.h` эталона R0.
//!
//! Раскладки: CapiFunctionData продолжает WasmFunctionData (32)
//! embedder_data @32, размер 40. SuspenderObject поверх
//! ExposedTrustedObject (8): stack external-слот @8 сырым словом,
//! parent protected @16, promise @24, resume @32, reject @40;
//! размер 48. ResumeData поверх HeapObject: trusted_suspender
//! trusted-слот @8 сырым словом, on_resume Smi @16; размер 24.
//! SuspendingObject поверх JSObject (24): callable @24; размер 32.
//! ContinuationObject поверх HeapObject: stack_obj @8; размер 16.
//! StackObject поверх HeapObject: stack external @8; размер 16.
//! FastApiCallData поверх HeapObject: signature @8, callback_data
//! @16, cached_map @24; размер 32. StringViewIter поверх
//! HeapObject: string @8, offset u32 @16, padding @20; размер 24.
//! Инициализация стеков и suspend/resume операции — слои Wasm.


use super::smi::from_int;
use super::tagged::{
    HeapObject, JSReceiver, MaybeObject, Object, Smi, String, Tagged, WasmCapiFunctionData, WasmContinuationObject,
    WasmFastApiCallData, WasmResumeData, WasmStackObject, WasmStringViewIter, WasmSuspendingObject,
    WasmSuspenderObject, K_HEAP_OBJECT_TAG,
};
use super::tagged_field::{WriteBarrierHook, WriteBarrierMode};
use super::tagged_member::TaggedMember;

/// Смещение embedder_data_ в WasmCapiFunctionData.
pub const K_WCFD_EMBEDDER_DATA_OFFSET: usize = 32;
/// Размер объекта WasmCapiFunctionData (kSize в эталоне).
pub const K_WASM_CAPI_FUNCTION_DATA_SIZE: usize = 40;
/// Смещение stack_ в WasmSuspenderObject.
pub const K_WSO_STACK_OFFSET: usize = 8;
/// Смещение parent_ в WasmSuspenderObject.
pub const K_WSO_PARENT_OFFSET: usize = 16;
/// Смещение promise_ в WasmSuspenderObject.
pub const K_WSO_PROMISE_OFFSET: usize = 24;
/// Смещение resume_ в WasmSuspenderObject.
pub const K_WSO_RESUME_OFFSET: usize = 32;
/// Смещение reject_ в WasmSuspenderObject.
pub const K_WSO_REJECT_OFFSET: usize = 40;
/// Размер объекта WasmSuspenderObject (kSize в эталоне).
pub const K_WASM_SUSPENDER_OBJECT_SIZE: usize = 48;
/// Смещение trusted_suspender_ в WasmResumeData.
pub const K_WRD_TRUSTED_SUSPENDER_OFFSET: usize = 8;
/// Смещение on_resume_ в WasmResumeData.
pub const K_WRD_ON_RESUME_OFFSET: usize = 16;
/// Размер объекта WasmResumeData (kSize в эталоне).
pub const K_WASM_RESUME_DATA_SIZE: usize = 24;
/// Смещение callable_ в WasmSuspendingObject.
pub const K_WSUO_CALLABLE_OFFSET: usize = 24;
/// Размер объекта WasmSuspendingObject (kHeaderSize в эталоне).
pub const K_WASM_SUSPENDING_OBJECT_SIZE: usize = 32;
/// Смещение stack_obj_ в WasmContinuationObject.
pub const K_WCO_STACK_OBJ_OFFSET: usize = 8;
/// Размер объекта WasmContinuationObject (kSize в эталоне).
pub const K_WASM_CONTINUATION_OBJECT_SIZE: usize = 16;
/// Смещение stack_ в WasmStackObject.
pub const K_WSTO_STACK_OFFSET: usize = 8;
/// Размер объекта WasmStackObject (kSize в эталоне).
pub const K_WASM_STACK_OBJECT_SIZE: usize = 16;
/// Смещение signature_ в WasmFastApiCallData.
pub const K_WFACD_SIGNATURE_OFFSET: usize = 8;
/// Смещение callback_data_ в WasmFastApiCallData.
pub const K_WFACD_CALLBACK_DATA_OFFSET: usize = 16;
/// Смещение cached_map_ в WasmFastApiCallData.
pub const K_WFACD_CACHED_MAP_OFFSET: usize = 24;
/// Размер объекта WasmFastApiCallData (sizeof в эталоне).
pub const K_WASM_FAST_API_CALL_DATA_SIZE: usize = 32;
/// Смещение string_ в WasmStringViewIter.
pub const K_WSVI_STRING_OFFSET: usize = 8;
/// Смещение offset_ в WasmStringViewIter.
pub const K_WSVI_OFFSET_OFFSET: usize = 16;
/// Смещение optional_padding_ в WasmStringViewIter.
pub const K_WSVI_PADDING_OFFSET: usize = 20;
/// Размер объекта WasmStringViewIter (sizeof в эталоне).
pub const K_WASM_STRING_VIEW_ITER_SIZE: usize = 24;

/// Состояние подвески стека Wasm (enum State в эталоне).
#[repr(i32)]
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum WasmSuspenderState {
    /// Неактивен.
    Inactive = 0,
    /// Активен.
    Active = 1,
    /// Подвешен.
    Suspended = 2,
}

impl WasmSuspenderState {
    /// Числовое значение состояния.
    pub const fn value(self) -> i32 {
        self as i32
    }
}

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

macro_rules! ws_slot {
    ($getter:ident, $setter:ident, $host:ty, $ty:ty, $offset:ident) => {
        /// Читает слот обычной загрузкой.
        ///
        /// Вход: `info`. Выход: значение слота. Зависимости: [`member_at`]. Побочные эффекты: нет.
        ///
        /// # Safety
        /// Объект обязан быть валидным владельцем слота; требование безопасности.
        pub unsafe fn $getter(info: Tagged<$host>) -> Tagged<$ty> {
            // SAFETY: контракт аксессора — валидный владелец слота.
            unsafe {
                member_at::<$ty>(untagged(info.ptr()), $offset).load()
            }
        }

        /// Записывает слот с барьером.
        ///
        /// Вход: `info`; `value`; `mode`; `barrier`. Выход: нет.
        /// Зависимости: [`member_at`]. Побочные эффекты: записывает слот и вызывает барьер.
        ///
        /// # Safety
        /// Объект обязан быть валидным владельцем слота; требование безопасности.
        pub unsafe fn $setter<B: WriteBarrierHook>(
            info: Tagged<$host>,
            value: Tagged<$ty>,
            mode: WriteBarrierMode,
            barrier: &mut B,
        ) {
            // SAFETY: контракт аксессора — валидный владелец слота.
            unsafe {
                member_at::<$ty>(untagged(info.ptr()), $offset)
                    .store_with_barrier(info.unchecked_cast::<HeapObject>(), value, mode, barrier);
            }
        }
    };
}

macro_rules! ws_raw_word {
    ($getter:ident, $setter:ident, $host:ty, $offset:ident) => {
        /// Читает сырое слово слота plain-загрузкой.
        ///
        /// Вход: `info`. Выход: слово слота. Зависимости: [`untagged`]. Побочные эффекты: нет.
        ///
        /// # Safety
        /// Объект обязан быть валидным владельцем слота; требование безопасности.
        pub unsafe fn $getter(info: Tagged<$host>) -> u64 {
            // SAFETY: контракт аксессора — валидный владелец слота.
            unsafe {
                std::ptr::read((untagged(info.ptr()) + $offset) as *const u64)
            }
        }

        /// Записывает сырое слово слота plain-записью.
        ///
        /// Вход: `info`; `word`. Выход: нет. Зависимости: [`untagged`]. Побочные эффекты: записывает слот.
        ///
        /// # Safety
        /// Объект обязан быть валидным изменяемым владельцем слота; требование безопасности.
        pub unsafe fn $setter(info: Tagged<$host>, word: u64) {
            // SAFETY: контракт аксессора — валидный изменяемый владелец слота.
            unsafe {
                std::ptr::write((untagged(info.ptr()) + $offset) as *mut u64, word);
            }
        }
    };
}

ws_slot!(embedder_data_of, set_embedder_data, WasmCapiFunctionData, Object, K_WCFD_EMBEDDER_DATA_OFFSET);
ws_slot!(promise_of, set_promise, WasmSuspenderObject, Object, K_WSO_PROMISE_OFFSET);
ws_slot!(resume_of, set_resume, WasmSuspenderObject, Object, K_WSO_RESUME_OFFSET);
ws_slot!(reject_of, set_reject, WasmSuspenderObject, Object, K_WSO_REJECT_OFFSET);
ws_slot!(callable_of, set_callable, WasmSuspendingObject, JSReceiver, K_WSUO_CALLABLE_OFFSET);
ws_slot!(stack_obj_of, set_stack_obj, WasmContinuationObject, WasmStackObject, K_WCO_STACK_OBJ_OFFSET);
ws_slot!(signature_of, set_signature, WasmFastApiCallData, HeapObject, K_WFACD_SIGNATURE_OFFSET);
ws_slot!(callback_data_of, set_callback_data, WasmFastApiCallData, Object, K_WFACD_CALLBACK_DATA_OFFSET);
ws_slot!(cached_map_of, set_cached_map, WasmFastApiCallData, MaybeObject, K_WFACD_CACHED_MAP_OFFSET);
ws_slot!(string_of, set_string, WasmStringViewIter, String, K_WSVI_STRING_OFFSET);

ws_raw_word!(stack_slot_word, set_stack_slot_word, WasmSuspenderObject, K_WSO_STACK_OFFSET);
ws_raw_word!(trusted_suspender_slot_word, set_trusted_suspender_slot_word, WasmResumeData, K_WRD_TRUSTED_SUSPENDER_OFFSET);
ws_raw_word!(stack_slot_word_stack_object, set_stack_slot_word_stack_object, WasmStackObject, K_WSTO_STACK_OFFSET);

/// Задан ли parent: protected-слот не null (has_parent эталона).
///
/// Вход: `suspender`. Выход: признак наличия.
/// Зависимости: [`member_at`]. Побочные эффекты: нет.
///
/// # Safety
/// Объект обязан быть валидным WasmSuspenderObject; требование безопасности.
pub unsafe fn has_parent_of(suspender: Tagged<WasmSuspenderObject>) -> bool {
    // SAFETY: контракт функции — валидный WasmSuspenderObject.
    unsafe {
        member_at::<Object>(untagged(suspender.ptr()), K_WSO_PARENT_OFFSET).load().ptr() != 0
    }
}

/// Читает parent с проверкой наличия (parent эталона).
///
/// Вход: `suspender`. Выход: родительский suspender.
/// Зависимости: [`member_at`], [`has_parent_of`]. Побочные эффекты: паника при пустом слоте.
///
/// # Safety
/// Объект обязан быть валидным WasmSuspenderObject; требование безопасности.
pub unsafe fn parent_of(suspender: Tagged<WasmSuspenderObject>) -> Tagged<WasmSuspenderObject> {
    // SAFETY: контракт функции — валидный WasmSuspenderObject.
    unsafe {
        assert!(has_parent_of(suspender), "parent отсутствует");
        member_at::<WasmSuspenderObject>(untagged(suspender.ptr()), K_WSO_PARENT_OFFSET).load()
    }
}

/// Записывает parent с барьером.
///
/// Вход: `suspender`; `value`; `mode`; `barrier`. Выход: нет.
/// Зависимости: [`member_at`]. Побочные эффекты: записывает слот и вызывает барьер.
///
/// # Safety
/// Объект обязан быть валидным WasmSuspenderObject; требование безопасности.
pub unsafe fn set_parent<B: WriteBarrierHook>(
    suspender: Tagged<WasmSuspenderObject>,
    value: Tagged<WasmSuspenderObject>,
    mode: WriteBarrierMode,
    barrier: &mut B,
) {
    // SAFETY: контракт функции — валидный WasmSuspenderObject.
    unsafe {
        member_at::<WasmSuspenderObject>(untagged(suspender.ptr()), K_WSO_PARENT_OFFSET)
            .store_with_barrier(suspender.unchecked_cast::<HeapObject>(), value, mode, barrier);
    }
}

/// Очищает parent в null без барьера (clear_parent эталона).
///
/// Вход: `suspender`. Выход: нет.
/// Зависимости: [`member_at`]. Побочные эффекты: записывает слот.
///
/// # Safety
/// Объект обязан быть валидным изменяемым WasmSuspenderObject; требование безопасности.
pub unsafe fn clear_parent(suspender: Tagged<WasmSuspenderObject>) {
    // SAFETY: контракт функции — валидный изменяемый WasmSuspenderObject.
    unsafe {
        member_at::<Object>(untagged(suspender.ptr()), K_WSO_PARENT_OFFSET).store_no_write_barrier(Tagged::default());
    }
}

/// Задан ли trusted_suspender: слот не null (has_trusted_suspender эталона).
///
/// Вход: `resume`. Выход: признак наличия.
/// Зависимости: [`trusted_suspender_slot_word`]. Побочные эффекты: нет.
///
/// # Safety
/// Объект обязан быть валидным WasmResumeData; требование безопасности.
pub unsafe fn has_trusted_suspender_of(resume: Tagged<WasmResumeData>) -> bool {
    // SAFETY: контракт функции — валидный WasmResumeData.
    unsafe {
        trusted_suspender_slot_word(resume) != 0
    }
}

/// Очищает trusted_suspender в ноль (clear_trusted_suspender эталона).
///
/// Вход: `resume`. Выход: нет.
/// Зависимости: [`set_trusted_suspender_slot_word`]. Побочные эффекты: записывает слот.
///
/// # Safety
/// Объект обязан быть валидным изменяемым WasmResumeData; требование безопасности.
pub unsafe fn clear_trusted_suspender(resume: Tagged<WasmResumeData>) {
    // SAFETY: контракт функции — валидный изменяемый WasmResumeData.
    unsafe {
        set_trusted_suspender_slot_word(resume, 0);
    }
}

/// Читает on_resume_ как Smi int.
///
/// Вход: `resume`. Выход: значение resume.
/// Зависимости: [`member_at`]. Побочные эффекты: нет.
///
/// # Safety
/// Объект обязан быть валидным WasmResumeData; требование безопасности.
pub unsafe fn on_resume_of(resume: Tagged<WasmResumeData>) -> i32 {
    // SAFETY: контракт функции — валидный WasmResumeData.
    unsafe {
        member_at::<Smi>(untagged(resume.ptr()), K_WRD_ON_RESUME_OFFSET).load().value()
    }
}

/// Записывает on_resume_ Smi без барьера.
///
/// Вход: `resume`; `value`. Выход: нет.
/// Зависимости: [`member_at`]. Побочные эффекты: записывает слот.
///
/// # Safety
/// Объект обязан быть валидным изменяемым WasmResumeData; требование безопасности.
pub unsafe fn set_on_resume(resume: Tagged<WasmResumeData>, value: i32) {
    // SAFETY: контракт функции — валидный изменяемый WasmResumeData.
    unsafe {
        member_at::<Smi>(untagged(resume.ptr()), K_WRD_ON_RESUME_OFFSET).store_no_write_barrier(from_int(value));
    }
}

/// Читает offset_ plain-загрузкой u32.
///
/// Вход: `iter`. Выход: смещение итератора.
/// Зависимости: [`untagged`]. Побочные эффекты: нет.
///
/// # Safety
/// Объект обязан быть валидным WasmStringViewIter; требование безопасности.
pub unsafe fn offset_of(iter: Tagged<WasmStringViewIter>) -> u32 {
    // SAFETY: контракт функции — валидный WasmStringViewIter.
    unsafe {
        std::ptr::read((untagged(iter.ptr()) + K_WSVI_OFFSET_OFFSET) as *const u32)
    }
}

/// Записывает offset_ plain-записью u32.
///
/// Вход: `iter`; `value`. Выход: нет.
/// Зависимости: [`untagged`]. Побочные эффекты: записывает поле.
///
/// # Safety
/// Объект обязан быть валидным изменяемым WasmStringViewIter; требование безопасности.
pub unsafe fn set_offset(iter: Tagged<WasmStringViewIter>, value: u32) {
    // SAFETY: контракт функции — валидный изменяемый WasmStringViewIter.
    unsafe {
        std::ptr::write((untagged(iter.ptr()) + K_WSVI_OFFSET_OFFSET) as *mut u32, value);
    }
}

/// Читает optional_padding_ plain-загрузкой u32.
///
/// Вход: `iter`. Выход: слово паддинга.
/// Зависимости: [`untagged`]. Побочные эффекты: нет.
///
/// # Safety
/// Объект обязан быть валидным WasmStringViewIter; требование безопасности.
pub unsafe fn padding_of_iter(iter: Tagged<WasmStringViewIter>) -> u32 {
    // SAFETY: контракт функции — валидный WasmStringViewIter.
    unsafe {
        std::ptr::read((untagged(iter.ptr()) + K_WSVI_PADDING_OFFSET) as *const u32)
    }
}

/// Записывает optional_padding_ plain-записью u32.
///
/// Вход: `iter`; `value`. Выход: нет.
/// Зависимости: [`untagged`]. Побочные эффекты: записывает поле.
///
/// # Safety
/// Объект обязан быть валидным изменяемым WasmStringViewIter; требование безопасности.
pub unsafe fn set_padding_of_iter(iter: Tagged<WasmStringViewIter>, value: u32) {
    // SAFETY: контракт функции — валидный изменяемый WasmStringViewIter.
    unsafe {
        std::ptr::write((untagged(iter.ptr()) + K_WSVI_PADDING_OFFSET) as *mut u32, value);
    }
}

#[cfg(test)]
mod tests {
    use super::super::tagged::{
        HeapObject, JSReceiver, MaybeObject, Object, String, Tagged, WasmCapiFunctionData, WasmContinuationObject,
        WasmFastApiCallData, WasmResumeData, WasmStackObject, WasmStringViewIter, WasmSuspendingObject,
        WasmSuspenderObject,
    };
    use super::super::tagged_field::{NoWriteBarrier, RecordingBarrier, WriteBarrierMode};
    use super::super::wasm_suspender::*;

    /// Буферы классов suspender-семейства.
    #[repr(align(8))]
    struct CapiBuffer([u8; 40]);
    #[repr(align(8))]
    struct SuspenderBuffer([u8; 48]);
    #[repr(align(8))]
    struct ResumeBuffer([u8; 24]);
    #[repr(align(8))]
    struct SmallBuffer([u8; 32]);

    /// Проверяет WasmCapiFunctionData поверх WasmFunctionData.
    #[test]
    fn wasm_capi_function_data_fields() {
        assert_eq!(K_WCFD_EMBEDDER_DATA_OFFSET, 32);
        assert_eq!(K_WASM_CAPI_FUNCTION_DATA_SIZE, 40);
        let mut buf = CapiBuffer([0u8; 40]);
        let capi = Tagged::<WasmCapiFunctionData>::from_heap_address(std::ptr::addr_of_mut!(buf.0) as usize);
        let mut barrier = RecordingBarrier::default();
        // SAFETY: объект внутри валидного выровненного буфера.
        unsafe {
            let embedder = Tagged::<Object>::from_raw(0x3301);
            set_embedder_data(capi, embedder, WriteBarrierMode::UpdateWriteBarrier, &mut barrier);
            assert_eq!(barrier.calls, 1);
            assert_eq!(embedder_data_of(capi), embedder);
        }
    }

    /// Проверяет поля WasmSuspenderObject и enum состояний.
    #[test]
    fn wasm_suspender_object_fields() {
        assert_eq!(K_WSO_STACK_OFFSET, 8);
        assert_eq!(K_WSO_PARENT_OFFSET, 16);
        assert_eq!(K_WSO_PROMISE_OFFSET, 24);
        assert_eq!(K_WSO_RESUME_OFFSET, 32);
        assert_eq!(K_WSO_REJECT_OFFSET, 40);
        assert_eq!(K_WASM_SUSPENDER_OBJECT_SIZE, 48);
        assert_eq!(WasmSuspenderState::Inactive.value(), 0);
        assert_eq!(WasmSuspenderState::Active.value(), 1);
        assert_eq!(WasmSuspenderState::Suspended.value(), 2);
        let mut buf = SuspenderBuffer([0u8; 48]);
        let suspender = Tagged::<WasmSuspenderObject>::from_heap_address(std::ptr::addr_of_mut!(buf.0) as usize);
        let mut barrier = RecordingBarrier::default();
        // SAFETY: объект внутри валидного выровненного буфера.
        unsafe {
            set_stack_slot_word(suspender, 0xaaaa_0b00);
            assert_eq!(stack_slot_word(suspender), 0xaaaa_0b00);
            assert!(!has_parent_of(suspender));
            let parent = Tagged::<WasmSuspenderObject>::from_raw(0x3303);
            set_parent(suspender, parent, WriteBarrierMode::UpdateWriteBarrier, &mut barrier);
            assert_eq!(barrier.calls, 1);
            assert!(has_parent_of(suspender));
            assert_eq!(parent_of(suspender), parent);
            let promise = Tagged::<Object>::from_raw(0x3305);
            set_promise(suspender, promise, WriteBarrierMode::SkipWriteBarrier, &mut NoWriteBarrier);
            assert_eq!(promise_of(suspender), promise);
            let resume = Tagged::<Object>::from_raw(0x3307);
            set_resume(suspender, resume, WriteBarrierMode::SkipWriteBarrier, &mut NoWriteBarrier);
            assert_eq!(resume_of(suspender), resume);
            let reject = Tagged::<Object>::from_raw(0x3309);
            set_reject(suspender, reject, WriteBarrierMode::SkipWriteBarrier, &mut NoWriteBarrier);
            assert_eq!(reject_of(suspender), reject);
            clear_parent(suspender);
            assert!(!has_parent_of(suspender));
        }
    }

    /// Проверяет WasmResumeData, Suspend­ingObject, Continuation, Stack, FastApi и StringViewIter.
    #[test]
    fn wasm_resume_and_aux_objects() {
        assert_eq!(K_WRD_TRUSTED_SUSPENDER_OFFSET, 8);
        assert_eq!(K_WRD_ON_RESUME_OFFSET, 16);
        assert_eq!(K_WASM_RESUME_DATA_SIZE, 24);
        assert_eq!(K_WSUO_CALLABLE_OFFSET, 24);
        assert_eq!(K_WASM_SUSPENDING_OBJECT_SIZE, 32);
        assert_eq!(K_WCO_STACK_OBJ_OFFSET, 8);
        assert_eq!(K_WASM_CONTINUATION_OBJECT_SIZE, 16);
        assert_eq!(K_WSTO_STACK_OFFSET, 8);
        assert_eq!(K_WASM_STACK_OBJECT_SIZE, 16);
        assert_eq!(K_WFACD_SIGNATURE_OFFSET, 8);
        assert_eq!(K_WFACD_CALLBACK_DATA_OFFSET, 16);
        assert_eq!(K_WFACD_CACHED_MAP_OFFSET, 24);
        assert_eq!(K_WASM_FAST_API_CALL_DATA_SIZE, 32);
        assert_eq!(K_WSVI_STRING_OFFSET, 8);
        assert_eq!(K_WSVI_OFFSET_OFFSET, 16);
        assert_eq!(K_WASM_STRING_VIEW_ITER_SIZE, 24);
        let mut resume_buf = ResumeBuffer([0u8; 24]);
        let mut small_buf = SmallBuffer([0u8; 32]);
        let resume = Tagged::<WasmResumeData>::from_heap_address(std::ptr::addr_of_mut!(resume_buf.0) as usize);
        let suspending = Tagged::<WasmSuspendingObject>::from_heap_address(std::ptr::addr_of_mut!(small_buf.0) as usize);
        let mut barrier = RecordingBarrier::default();
        // SAFETY: объекты внутри валидных выровненных буферов.
        unsafe {
            assert!(!has_trusted_suspender_of(resume));
            set_trusted_suspender_slot_word(resume, 0xbbbb_0c00);
            assert!(has_trusted_suspender_of(resume));
            assert_eq!(trusted_suspender_slot_word(resume), 0xbbbb_0c00);
            set_on_resume(resume, 7);
            assert_eq!(on_resume_of(resume), 7);
            let callable = Tagged::<JSReceiver>::from_raw(0x3401);
            set_callable(suspending, callable, WriteBarrierMode::UpdateWriteBarrier, &mut barrier);
            assert_eq!(callable_of(suspending), callable);
            clear_trusted_suspender(resume);
            assert!(!has_trusted_suspender_of(resume));
        }
        let mut cont_buf = SmallBuffer([0u8; 32]);
        let mut stack_buf = SmallBuffer([0u8; 32]);
        let continuation = Tagged::<WasmContinuationObject>::from_heap_address(std::ptr::addr_of_mut!(cont_buf.0) as usize);
        let stack_object = Tagged::<WasmStackObject>::from_heap_address(std::ptr::addr_of_mut!(stack_buf.0) as usize);
        // SAFETY: объекты внутри валидных выровненных буферов.
        unsafe {
            set_stack_obj(continuation, stack_object, WriteBarrierMode::SkipWriteBarrier, &mut NoWriteBarrier);
            assert_eq!(stack_obj_of(continuation), stack_object);
            set_stack_slot_word_stack_object(stack_object, 0xcccc_0d00);
            assert_eq!(stack_slot_word_stack_object(stack_object), 0xcccc_0d00);
        }
        let mut fast_buf = SmallBuffer([0u8; 32]);
        let fast = Tagged::<WasmFastApiCallData>::from_heap_address(std::ptr::addr_of_mut!(fast_buf.0) as usize);
        // SAFETY: объект внутри валидного выровненного буфера.
        unsafe {
            let signature = Tagged::<HeapObject>::from_raw(0x3405);
            set_signature(fast, signature, WriteBarrierMode::SkipWriteBarrier, &mut NoWriteBarrier);
            assert_eq!(signature_of(fast), signature);
            let callback = Tagged::<Object>::from_raw(0x3407);
            set_callback_data(fast, callback, WriteBarrierMode::SkipWriteBarrier, &mut NoWriteBarrier);
            assert_eq!(callback_data_of(fast), callback);
            let cached = Tagged::<MaybeObject>::from_raw(0x3409);
            set_cached_map(fast, cached, WriteBarrierMode::SkipWriteBarrier, &mut NoWriteBarrier);
            assert_eq!(cached_map_of(fast), cached);
        }
        let mut iter_buf = SmallBuffer([0u8; 32]);
        let iter = Tagged::<WasmStringViewIter>::from_heap_address(std::ptr::addr_of_mut!(iter_buf.0) as usize);
        // SAFETY: объект внутри валидного выровненного буфера.
        unsafe {
            let string = Tagged::<String>::from_raw(0x340b);
            set_string(iter, string, WriteBarrierMode::SkipWriteBarrier, &mut NoWriteBarrier);
            assert_eq!(string_of(iter), string);
            set_offset(iter, 42);
            assert_eq!(offset_of(iter), 42);
            set_padding_of_iter(iter, 0x7777);
            assert_eq!(padding_of_iter(iter), 0x7777);
        }
    }
}
