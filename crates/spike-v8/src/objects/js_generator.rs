//! Порт `JSGeneratorObject`, `JSAsyncFunctionObject`,
//! `JSAsyncGeneratorObject` и `AsyncGeneratorRequest` из
//! `objects/js-generator.h`, `.tq` и `js-generator-inl.h` эталона R0.
//!
//! JSGeneratorObject поверх JSObject (24): function JSFunction @24,
//! context @32, receiver JSAny Object-слотом @40,
//! input_or_debug_pos @48, resume_mode Smi @56 (ResumeMode enum
//! Next/Return/Throw/Rethrow = 0..3), continuation Smi @64,
//! parameters_and_registers FixedArray @72, yielded_value @80;
//! заголовок 88. Сентинелы continuation: Executing −2, Closed −1;
//! suspended — неотрицательное значение (is_suspended эталона).
//! JSAsyncFunctionObject: promise JSPromise @88,
//! await resolve/reject closures JSFunction|Undefined
//! Object-слотами @96/@104; размер 112. JSAsyncGeneratorObject:
//! queue @88, is_awaiting Smi @96; размер 104.
//! AsyncGeneratorRequest поверх Struct (8): next @8,
//! resume_mode Smi @16, value @24, promise @32; размер 40.
//! source_position()/code_offset() требуют isolate/байткода —
//! слой исполнения.


use super::smi::from_int;
use super::tagged::{
    AsyncGeneratorRequest, Context, FixedArray, HeapObject, JSAsyncFunctionObject, JSAsyncGeneratorObject, JSFunction,
    JSGeneratorObject, JSPromise, Object, Smi, Tagged, K_HEAP_OBJECT_TAG,
};
use super::tagged_field::{WriteBarrierHook, WriteBarrierMode};
use super::tagged_member::TaggedMember;

/// Смещение function_ в JSGeneratorObject.
pub const K_JGO_FUNCTION_OFFSET: usize = 24;
/// Смещение context_ в JSGeneratorObject.
pub const K_JGO_CONTEXT_OFFSET: usize = 32;
/// Смещение receiver_ в JSGeneratorObject.
pub const K_JGO_RECEIVER_OFFSET: usize = 40;
/// Смещение input_or_debug_pos_ в JSGeneratorObject.
pub const K_JGO_INPUT_OR_DEBUG_POS_OFFSET: usize = 48;
/// Смещение resume_mode_ в JSGeneratorObject.
pub const K_JGO_RESUME_MODE_OFFSET: usize = 56;
/// Смещение continuation_ в JSGeneratorObject.
pub const K_JGO_CONTINUATION_OFFSET: usize = 64;
/// Смещение parameters_and_registers_ в JSGeneratorObject.
pub const K_JGO_PARAMETERS_AND_REGISTERS_OFFSET: usize = 72;
/// Смещение yielded_value_ в JSGeneratorObject.
pub const K_JGO_YIELDED_VALUE_OFFSET: usize = 80;
/// Размер заголовка JSGeneratorObject (sizeof в эталоне).
pub const K_JS_GENERATOR_OBJECT_SIZE: usize = 88;
/// Сентинел исполняющегося генератора (kGeneratorExecuting в эталоне).
pub const K_GENERATOR_EXECUTING: i32 = -2;
/// Сентинел закрытого генератора (kGeneratorClosed в эталоне).
pub const K_GENERATOR_CLOSED: i32 = -1;
/// Смещение promise_ в JSAsyncFunctionObject.
pub const K_JAFO_PROMISE_OFFSET: usize = 88;
/// Смещение await_resolve_closure_ в JSAsyncFunctionObject.
pub const K_JAFO_AWAIT_RESOLVE_CLOSURE_OFFSET: usize = 96;
/// Смещение await_reject_closure_ в JSAsyncFunctionObject.
pub const K_JAFO_AWAIT_REJECT_CLOSURE_OFFSET: usize = 104;
/// Размер объекта JSAsyncFunctionObject.
pub const K_JS_ASYNC_FUNCTION_OBJECT_SIZE: usize = 112;
/// Смещение queue_ в JSAsyncGeneratorObject.
pub const K_JAGO_QUEUE_OFFSET: usize = 88;
/// Смещение is_awaiting_ в JSAsyncGeneratorObject.
pub const K_JAGO_IS_AWAITING_OFFSET: usize = 96;
/// Размер объекта JSAsyncGeneratorObject.
pub const K_JS_ASYNC_GENERATOR_OBJECT_SIZE: usize = 104;
/// Смещение next_ в AsyncGeneratorRequest.
pub const K_AGR_NEXT_OFFSET: usize = 8;
/// Смещение resume_mode_ в AsyncGeneratorRequest.
pub const K_AGR_RESUME_MODE_OFFSET: usize = 16;
/// Смещение value_ в AsyncGeneratorRequest.
pub const K_AGR_VALUE_OFFSET: usize = 24;
/// Смещение promise_ в AsyncGeneratorRequest.
pub const K_AGR_PROMISE_OFFSET: usize = 32;
/// Размер объекта AsyncGeneratorRequest.
pub const K_ASYNC_GENERATOR_REQUEST_SIZE: usize = 40;

/// Режим возобновления генератора (enum ResumeMode в эталоне).
#[repr(i32)]
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ResumeMode {
    /// Обычное следующее значение.
    Next = 0,
    /// Возврат.
    Return = 1,
    /// Бросок исключения.
    Throw = 2,
    /// Переброс исключения.
    Rethrow = 3,
}

impl ResumeMode {
    /// Числовое значение режима.
    pub const fn value(self) -> i32 {
        self as i32
    }

    /// Преобразует сырое значение; None вне enum эталона.
    ///
    /// Вход: `bits`. Выход: режим или None. Зависимости: нет. Побочные эффекты: нет.
    pub const fn from_bits(bits: i32) -> Option<Self> {
        match bits {
            0 => Some(ResumeMode::Next),
            1 => Some(ResumeMode::Return),
            2 => Some(ResumeMode::Throw),
            3 => Some(ResumeMode::Rethrow),
            _ => None,
        }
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

macro_rules! jg_slot {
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

jg_slot!(function_of, set_function, JSGeneratorObject, JSFunction, K_JGO_FUNCTION_OFFSET);
jg_slot!(context_of, set_context, JSGeneratorObject, Context, K_JGO_CONTEXT_OFFSET);
jg_slot!(receiver_of, set_receiver, JSGeneratorObject, Object, K_JGO_RECEIVER_OFFSET);
jg_slot!(input_or_debug_pos_of, set_input_or_debug_pos, JSGeneratorObject, Object, K_JGO_INPUT_OR_DEBUG_POS_OFFSET);
jg_slot!(parameters_and_registers_of, set_parameters_and_registers, JSGeneratorObject, FixedArray, K_JGO_PARAMETERS_AND_REGISTERS_OFFSET);
jg_slot!(yielded_value_of, set_yielded_value, JSGeneratorObject, Object, K_JGO_YIELDED_VALUE_OFFSET);
jg_slot!(promise_of, set_promise, JSAsyncFunctionObject, JSPromise, K_JAFO_PROMISE_OFFSET);
jg_slot!(await_resolve_closure_of, set_await_resolve_closure, JSAsyncFunctionObject, Object, K_JAFO_AWAIT_RESOLVE_CLOSURE_OFFSET);
jg_slot!(await_reject_closure_of, set_await_reject_closure, JSAsyncFunctionObject, Object, K_JAFO_AWAIT_REJECT_CLOSURE_OFFSET);
jg_slot!(queue_of, set_queue, JSAsyncGeneratorObject, Object, K_JAGO_QUEUE_OFFSET);
jg_slot!(next_of, set_next, AsyncGeneratorRequest, Object, K_AGR_NEXT_OFFSET);
jg_slot!(value_of, set_value, AsyncGeneratorRequest, Object, K_AGR_VALUE_OFFSET);
jg_slot!(request_promise_of, set_request_promise, AsyncGeneratorRequest, JSPromise, K_AGR_PROMISE_OFFSET);

/// Читает Smi-поле по смещению.
///
/// Вход: `address`; `offset`. Выход: значение Smi.
/// Зависимости: [`member_at`]. Побочные эффекты: нет.
///
/// # Safety
/// Смещение обязано указывать на валидный Smi-слот; требование безопасности.
unsafe fn smi_at(address: usize, offset: usize) -> i32 {
    // SAFETY: контракт помощника — валидный Smi-слот.
    unsafe {
        member_at::<Smi>(address, offset).load().value()
    }
}

/// Записывает Smi-поле без барьера.
///
/// Вход: `address`; `offset`; `value`. Выход: нет.
/// Зависимости: [`member_at`]. Побочные эффекты: записывает слот.
///
/// # Safety
/// Смещение обязано указывать на валидный изменяемый Smi-слот; требование безопасности.
unsafe fn set_smi_at(address: usize, offset: usize, value: i32) {
    // SAFETY: контракт помощника — валидный изменяемый Smi-слот.
    unsafe {
        member_at::<Smi>(address, offset).store_no_write_barrier(from_int(value));
    }
}

/// Сырое значение resume_mode_ генератора.
///
/// Вход: `generator`. Выход: сырое Smi значение.
/// Зависимости: [`smi_at`]. Побочные эффекты: нет.
///
/// # Safety
/// Объект обязан быть валидным JSGeneratorObject; требование безопасности.
pub unsafe fn resume_mode_raw_of(generator: Tagged<JSGeneratorObject>) -> i32 {
    // SAFETY: контракт функции — валидный JSGeneratorObject.
    unsafe {
        smi_at(untagged(generator.ptr()), K_JGO_RESUME_MODE_OFFSET)
    }
}

/// Записывает сырое значение resume_mode_ без барьера.
///
/// Вход: `generator`; `value`. Выход: нет.
/// Зависимости: [`set_smi_at`]. Побочные эффекты: записывает слот.
///
/// # Safety
/// Объект обязан быть валидным изменяемым JSGeneratorObject; требование безопасности.
pub unsafe fn set_resume_mode_raw(generator: Tagged<JSGeneratorObject>, value: i32) {
    // SAFETY: контракт функции — валидный изменяемый JSGeneratorObject.
    unsafe {
        set_smi_at(untagged(generator.ptr()), K_JGO_RESUME_MODE_OFFSET, value);
    }
}

/// Режим возобновления генератора или None вне enum эталона.
///
/// Вход: `generator`. Выход: ResumeMode или None.
/// Зависимости: [`resume_mode_raw_of`]. Побочные эффекты: нет.
///
/// # Safety
/// Объект обязан быть валидным JSGeneratorObject; требование безопасности.
pub unsafe fn resume_mode_of(generator: Tagged<JSGeneratorObject>) -> Option<ResumeMode> {
    // SAFETY: контракт функции — валидный JSGeneratorObject.
    unsafe {
        ResumeMode::from_bits(resume_mode_raw_of(generator))
    }
}

/// Записывает режим возобновления генератора.
///
/// Вход: `generator`; `mode`. Выход: нет.
/// Зависимости: [`set_resume_mode_raw`]. Побочные эффекты: записывает слот.
///
/// # Safety
/// Объект обязан быть валидным изменяемым JSGeneratorObject; требование безопасности.
pub unsafe fn set_resume_mode(generator: Tagged<JSGeneratorObject>, mode: ResumeMode) {
    // SAFETY: контракт функции — валидный изменяемый JSGeneratorObject.
    unsafe {
        set_resume_mode_raw(generator, mode.value());
    }
}

/// Читает continuation_ как Smi int.
///
/// Вход: `generator`. Выход: значение продолжения.
/// Зависимости: [`smi_at`]. Побочные эффекты: нет.
///
/// # Safety
/// Объект обязан быть валидным JSGeneratorObject; требование безопасности.
pub unsafe fn continuation_of(generator: Tagged<JSGeneratorObject>) -> i32 {
    // SAFETY: контракт функции — валидный JSGeneratorObject.
    unsafe {
        smi_at(untagged(generator.ptr()), K_JGO_CONTINUATION_OFFSET)
    }
}

/// Записывает continuation_ без барьера.
///
/// Вход: `generator`; `value`. Выход: нет.
/// Зависимости: [`set_smi_at`]. Побочные эффекты: записывает слот.
///
/// # Safety
/// Объект обязан быть валидным изменяемым JSGeneratorObject; требование безопасности.
pub unsafe fn set_continuation(generator: Tagged<JSGeneratorObject>, value: i32) {
    // SAFETY: контракт функции — валидный изменяемый JSGeneratorObject.
    unsafe {
        set_smi_at(untagged(generator.ptr()), K_JGO_CONTINUATION_OFFSET, value);
    }
}

/// Подвешен ли генератор: continuation неотрицателен (is_suspended эталона).
///
/// Вход: `generator`. Выход: признак подвески.
/// Зависимости: [`continuation_of`]. Побочные эффекты: нет.
///
/// # Safety
/// Объект обязан быть валидным JSGeneratorObject; требование безопасности.
pub unsafe fn is_suspended_of(generator: Tagged<JSGeneratorObject>) -> bool {
    // SAFETY: контракт функции — валидный JSGeneratorObject.
    unsafe {
        continuation_of(generator) >= 0
    }
}

/// Закрыт ли генератор: continuation равен kGeneratorClosed.
///
/// Вход: `generator`. Выход: признак закрытия.
/// Зависимости: [`continuation_of`]. Побочные эффекты: нет.
///
/// # Safety
/// Объект обязан быть валидным JSGeneratorObject; требование безопасности.
pub unsafe fn is_closed_of(generator: Tagged<JSGeneratorObject>) -> bool {
    // SAFETY: контракт функции — валидный JSGeneratorObject.
    unsafe {
        continuation_of(generator) == K_GENERATOR_CLOSED
    }
}

/// Исполняется ли генератор: continuation равен kGeneratorExecuting.
///
/// Вход: `generator`. Выход: признак исполнения.
/// Зависимости: [`continuation_of`]. Побочные эффекты: нет.
///
/// # Safety
/// Объект обязан быть валидным JSGeneratorObject; требование безопасности.
pub unsafe fn is_executing_of(generator: Tagged<JSGeneratorObject>) -> bool {
    // SAFETY: контракт функции — валидный JSGeneratorObject.
    unsafe {
        continuation_of(generator) == K_GENERATOR_EXECUTING
    }
}

/// Читает is_awaiting_ как Smi int.
///
/// Вход: `async_gen`. Выход: значение флага awaiting.
/// Зависимости: [`smi_at`]. Побочные эффекты: нет.
///
/// # Safety
/// Объект обязан быть валидным JSAsyncGeneratorObject; требование безопасности.
pub unsafe fn is_awaiting_of(async_gen: Tagged<JSAsyncGeneratorObject>) -> i32 {
    // SAFETY: контракт функции — валидный JSAsyncGeneratorObject.
    unsafe {
        smi_at(untagged(async_gen.ptr()), K_JAGO_IS_AWAITING_OFFSET)
    }
}

/// Записывает is_awaiting_ без барьера.
///
/// Вход: `async_gen`; `value`. Выход: нет.
/// Зависимости: [`set_smi_at`]. Побочные эффекты: записывает слот.
///
/// # Safety
/// Объект обязан быть валидным изменяемым JSAsyncGeneratorObject; требование безопасности.
pub unsafe fn set_is_awaiting(async_gen: Tagged<JSAsyncGeneratorObject>, value: i32) {
    // SAFETY: контракт функции — валидный изменяемый JSAsyncGeneratorObject.
    unsafe {
        set_smi_at(untagged(async_gen.ptr()), K_JAGO_IS_AWAITING_OFFSET, value);
    }
}

/// Читает resume_mode_ запроса как Smi int.
///
/// Вход: `request`. Выход: сырое значение режима.
/// Зависимости: [`smi_at`]. Побочные эффекты: нет.
///
/// # Safety
/// Объект обязан быть валидным AsyncGeneratorRequest; требование безопасности.
pub unsafe fn request_resume_mode_raw_of(request: Tagged<AsyncGeneratorRequest>) -> i32 {
    // SAFETY: контракт функции — валидный AsyncGeneratorRequest.
    unsafe {
        smi_at(untagged(request.ptr()), K_AGR_RESUME_MODE_OFFSET)
    }
}

/// Записывает resume_mode_ запроса без барьера.
///
/// Вход: `request`; `value`. Выход: нет.
/// Зависимости: [`set_smi_at`]. Побочные эффекты: записывает слот.
///
/// # Safety
/// Объект обязан быть валидным изменяемым AsyncGeneratorRequest; требование безопасности.
pub unsafe fn set_request_resume_mode_raw(request: Tagged<AsyncGeneratorRequest>, value: i32) {
    // SAFETY: контракт функции — валидный изменяемый AsyncGeneratorRequest.
    unsafe {
        set_smi_at(untagged(request.ptr()), K_AGR_RESUME_MODE_OFFSET, value);
    }
}

/// Режим возобновления запроса или None вне enum эталона.
///
/// Вход: `request`. Выход: ResumeMode или None.
/// Зависимости: [`request_resume_mode_raw_of`]. Побочные эффекты: нет.
///
/// # Safety
/// Объект обязан быть валидным AsyncGeneratorRequest; требование безопасности.
pub unsafe fn request_resume_mode_of(request: Tagged<AsyncGeneratorRequest>) -> Option<ResumeMode> {
    // SAFETY: контракт функции — валидный AsyncGeneratorRequest.
    unsafe {
        ResumeMode::from_bits(request_resume_mode_raw_of(request))
    }
}

/// Записывает режим возобновления запроса.
///
/// Вход: `request`; `mode`. Выход: нет.
/// Зависимости: [`set_request_resume_mode_raw`]. Побочные эффекты: записывает слот.
///
/// # Safety
/// Объект обязан быть валидным изменяемым AsyncGeneratorRequest; требование безопасности.
pub unsafe fn set_request_resume_mode(request: Tagged<AsyncGeneratorRequest>, mode: ResumeMode) {
    // SAFETY: контракт функции — валидный изменяемый AsyncGeneratorRequest.
    unsafe {
        set_request_resume_mode_raw(request, mode.value());
    }
}

#[cfg(test)]
mod tests {
    use super::super::js_generator::*;
    use super::super::tagged::{
        Context, FixedArray, JSAsyncFunctionObject, JSAsyncGeneratorObject, JSFunction, JSGeneratorObject,
        JSPromise, Object, Tagged, AsyncGeneratorRequest,
    };
    use super::super::tagged_field::{NoWriteBarrier, RecordingBarrier, WriteBarrierMode};

    /// Буферы JSGeneratorObject (88), JSAsyncFunctionObject (112), JSAsyncGeneratorObject (104), AsyncGeneratorRequest (40).
    #[repr(align(8))]
    struct GeneratorBuffer([u8; 88]);
    #[repr(align(8))]
    struct AsyncBuffer([u8; 112]);
    #[repr(align(8))]
    struct AsyncGenBuffer([u8; 104]);
    #[repr(align(8))]
    struct RequestBuffer([u8; 40]);

    /// Проверяет поля JSGeneratorObject и предикаты состояния.
    #[test]
    fn js_generator_object_fields() {
        assert_eq!(K_JGO_FUNCTION_OFFSET, 24);
        assert_eq!(K_JGO_CONTEXT_OFFSET, 32);
        assert_eq!(K_JGO_RECEIVER_OFFSET, 40);
        assert_eq!(K_JGO_INPUT_OR_DEBUG_POS_OFFSET, 48);
        assert_eq!(K_JGO_RESUME_MODE_OFFSET, 56);
        assert_eq!(K_JGO_CONTINUATION_OFFSET, 64);
        assert_eq!(K_JGO_PARAMETERS_AND_REGISTERS_OFFSET, 72);
        assert_eq!(K_JGO_YIELDED_VALUE_OFFSET, 80);
        assert_eq!(K_JS_GENERATOR_OBJECT_SIZE, 88);
        assert_eq!(K_GENERATOR_EXECUTING, -2);
        assert_eq!(K_GENERATOR_CLOSED, -1);
        assert_eq!(ResumeMode::Next.value(), 0);
        assert_eq!(ResumeMode::Return.value(), 1);
        assert_eq!(ResumeMode::Throw.value(), 2);
        assert_eq!(ResumeMode::Rethrow.value(), 3);
        let mut buf = GeneratorBuffer([0u8; 88]);
        let generator = Tagged::<JSGeneratorObject>::from_heap_address(std::ptr::addr_of_mut!(buf.0) as usize);
        let mut barrier = RecordingBarrier::default();
        // SAFETY: объект внутри валидного выровненного буфера.
        unsafe {
            let function = Tagged::<JSFunction>::from_raw(0x4401);
            set_function(generator, function, WriteBarrierMode::UpdateWriteBarrier, &mut barrier);
            assert_eq!(barrier.calls, 1);
            assert_eq!(function_of(generator), function);
            let context = Tagged::<Context>::from_raw(0x4403);
            set_context(generator, context, WriteBarrierMode::SkipWriteBarrier, &mut NoWriteBarrier);
            assert_eq!(context_of(generator), context);
            let receiver = Tagged::<Object>::from_raw(0x4405);
            set_receiver(generator, receiver, WriteBarrierMode::SkipWriteBarrier, &mut NoWriteBarrier);
            assert_eq!(receiver_of(generator), receiver);
            let input = Tagged::<Object>::from_raw(0x4407);
            set_input_or_debug_pos(generator, input, WriteBarrierMode::SkipWriteBarrier, &mut NoWriteBarrier);
            assert_eq!(input_or_debug_pos_of(generator), input);
            set_resume_mode(generator, ResumeMode::Throw);
            assert_eq!(resume_mode_of(generator), Some(ResumeMode::Throw));
            set_continuation(generator, 42);
            assert!(is_suspended_of(generator));
            assert!(!is_closed_of(generator));
            assert!(!is_executing_of(generator));
            set_continuation(generator, K_GENERATOR_EXECUTING);
            assert!(is_executing_of(generator));
            set_continuation(generator, K_GENERATOR_CLOSED);
            assert!(is_closed_of(generator));
            let registers = Tagged::<FixedArray>::from_raw(0x4409);
            set_parameters_and_registers(generator, registers, WriteBarrierMode::SkipWriteBarrier, &mut NoWriteBarrier);
            assert_eq!(parameters_and_registers_of(generator), registers);
            let yielded = Tagged::<Object>::from_raw(0x440b);
            set_yielded_value(generator, yielded, WriteBarrierMode::SkipWriteBarrier, &mut NoWriteBarrier);
            assert_eq!(yielded_value_of(generator), yielded);
        }
    }

    /// Проверяет JSAsyncFunctionObject и JSAsyncGeneratorObject.
    #[test]
    fn js_async_objects_fields() {
        assert_eq!(K_JAFO_PROMISE_OFFSET, 88);
        assert_eq!(K_JAFO_AWAIT_RESOLVE_CLOSURE_OFFSET, 96);
        assert_eq!(K_JAFO_AWAIT_REJECT_CLOSURE_OFFSET, 104);
        assert_eq!(K_JS_ASYNC_FUNCTION_OBJECT_SIZE, 112);
        assert_eq!(K_JAGO_QUEUE_OFFSET, 88);
        assert_eq!(K_JAGO_IS_AWAITING_OFFSET, 96);
        assert_eq!(K_JS_ASYNC_GENERATOR_OBJECT_SIZE, 104);
        let mut async_buf = AsyncBuffer([0u8; 112]);
        let mut gen_buf = AsyncGenBuffer([0u8; 104]);
        let async_fn = Tagged::<JSAsyncFunctionObject>::from_heap_address(std::ptr::addr_of_mut!(async_buf.0) as usize);
        let async_gen = Tagged::<JSAsyncGeneratorObject>::from_heap_address(std::ptr::addr_of_mut!(gen_buf.0) as usize);
        let mut barrier = RecordingBarrier::default();
        // SAFETY: объекты внутри валидных выровненных буферов.
        unsafe {
            let promise = Tagged::<JSPromise>::from_raw(0x4501);
            set_promise(async_fn, promise, WriteBarrierMode::UpdateWriteBarrier, &mut barrier);
            assert_eq!(barrier.calls, 1);
            assert_eq!(promise_of(async_fn), promise);
            let resolve = Tagged::<Object>::from_raw(0x4503);
            set_await_resolve_closure(async_fn, resolve, WriteBarrierMode::SkipWriteBarrier, &mut NoWriteBarrier);
            assert_eq!(await_resolve_closure_of(async_fn), resolve);
            let reject = Tagged::<Object>::from_raw(0x4505);
            set_await_reject_closure(async_fn, reject, WriteBarrierMode::SkipWriteBarrier, &mut NoWriteBarrier);
            assert_eq!(await_reject_closure_of(async_fn), reject);
            let queue = Tagged::<Object>::from_raw(0x4507);
            set_queue(async_gen, queue, WriteBarrierMode::SkipWriteBarrier, &mut NoWriteBarrier);
            assert_eq!(queue_of(async_gen), queue);
            set_is_awaiting(async_gen, 1);
            assert_eq!(is_awaiting_of(async_gen), 1);
            set_is_awaiting(async_gen, 0);
            assert_eq!(is_awaiting_of(async_gen), 0);
            // Базовые поля генератора видны через каст async-объекта.
            set_continuation(async_fn.unchecked_cast::<JSGeneratorObject>(), 5);
            assert!(is_suspended_of(async_fn.unchecked_cast::<JSGeneratorObject>()));
        }
    }

    /// Проверяет AsyncGeneratorRequest (Struct).
    #[test]
    fn async_generator_request_fields() {
        assert_eq!(K_AGR_NEXT_OFFSET, 8);
        assert_eq!(K_AGR_RESUME_MODE_OFFSET, 16);
        assert_eq!(K_AGR_VALUE_OFFSET, 24);
        assert_eq!(K_AGR_PROMISE_OFFSET, 32);
        assert_eq!(K_ASYNC_GENERATOR_REQUEST_SIZE, 40);
        let mut buf = RequestBuffer([0u8; 40]);
        let request = Tagged::<AsyncGeneratorRequest>::from_heap_address(std::ptr::addr_of_mut!(buf.0) as usize);
        let mut barrier = RecordingBarrier::default();
        // SAFETY: объект внутри валидного выровненного буфера.
        unsafe {
            let next = Tagged::<Object>::from_raw(0x4601);
            set_next(request, next, WriteBarrierMode::UpdateWriteBarrier, &mut barrier);
            assert_eq!(barrier.calls, 1);
            assert_eq!(next_of(request), next);
            set_request_resume_mode(request, ResumeMode::Next);
            assert_eq!(request_resume_mode_of(request), Some(ResumeMode::Next));
            let value = Tagged::<Object>::from_raw(0x4603);
            set_value(request, value, WriteBarrierMode::SkipWriteBarrier, &mut NoWriteBarrier);
            assert_eq!(value_of(request), value);
            let promise = Tagged::<JSPromise>::from_raw(0x4605);
            set_request_promise(request, promise, WriteBarrierMode::SkipWriteBarrier, &mut NoWriteBarrier);
            assert_eq!(request_promise_of(request), promise);
        }
    }

    /// Проверяет resume_mode_of None при недопустимом сыром значении.
    #[test]
    fn resume_mode_invalid_raw_is_none() {
        let mut buf = GeneratorBuffer([0u8; 88]);
        let generator = Tagged::<JSGeneratorObject>::from_heap_address(std::ptr::addr_of_mut!(buf.0) as usize);
        // SAFETY: объект валиден; сырое значение вне enum оригинала.
        unsafe {
            set_resume_mode_raw(generator, 9);
            assert_eq!(resume_mode_of(generator), None);
            assert_eq!(resume_mode_raw_of(generator), 9);
        }
    }
}
