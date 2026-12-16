//! Порт `Microtask`, `CallbackTask`, `CallableTask`,
//! `AsyncResumeTask`, `PromiseReactionJobTask` (с подклассами
//! Fulfill/Reject) и `PromiseResolveThenableJobTask` из
//! `objects/microtask.h`, `microtask-inl.h`, `promise.h` эталона R0.
//!
//! Microtask поверх Struct (8) с continuation-preserved embedder
//! data первым полем целевой сборки (реестр gn true): размер базы
//! 16. CallbackTask: callback Foreign @16, data @24; размер 32.
//! CallableTask: callable JSReceiver @16, context NativeContext
//! @24; размер 32. AsyncResumeTask: generator @16, value @24,
//! kind Smi @32 (Yield 0/AsyncFunctionAwait 1); размер 40.
//! PromiseReactionJobTask поверх Microtask: argument @16,
//! context @24, handler @32, promise_or_capability @40; размер 48
//! равен PromiseReaction (morph in-memory совместимость эталона).
//! PromiseResolveThenableJobTask: context @16,
//! promise_to_resolve @24, thenable @32, then @40; размер 48.
//! Handler/promise_or_capability объединения — Object-слотами
//! (типы JSCallable/генератора/capability — вызывающие слои).
//! Выполнение задач и очередь микрозадач — слои исполнения.


use super::smi::from_int;
use super::tagged::{
    AsyncResumeTask, CallbackTask, CallableTask, Context, Foreign, HeapObject, JSGeneratorObject, JSPromise, JSReceiver,
    Microtask, NativeContext, Object, PromiseFulfillReactionJobTask, PromiseReactionJobTask,
    PromiseRejectReactionJobTask, PromiseResolveThenableJobTask, Smi, Tagged, K_HEAP_OBJECT_TAG,
};
use super::tagged_field::{WriteBarrierHook, WriteBarrierMode};
use super::tagged_member::TaggedMember;

/// Смещение continuation_preserved_embedder_data_ в Microtask.
pub const K_MICROTASK_EMBEDDER_DATA_OFFSET: usize = 8;
/// Размер базы Microtask в целевой сборке.
pub const K_MICROTASK_SIZE: usize = 16;
/// Смещение callback_ в CallbackTask.
pub const K_CT_CALLBACK_OFFSET: usize = 16;
/// Смещение data_ в CallbackTask.
pub const K_CT_DATA_OFFSET: usize = 24;
/// Размер объекта CallbackTask.
pub const K_CALLBACK_TASK_SIZE: usize = 32;
/// Смещение callable_ в CallableTask.
pub const K_CLT_CALLABLE_OFFSET: usize = 16;
/// Смещение context_ в CallableTask.
pub const K_CLT_CONTEXT_OFFSET: usize = 24;
/// Размер объекта CallableTask.
pub const K_CALLABLE_TASK_SIZE: usize = 32;
/// Смещение generator_ в AsyncResumeTask.
pub const K_ART_GENERATOR_OFFSET: usize = 16;
/// Смещение value_ в AsyncResumeTask.
pub const K_ART_VALUE_OFFSET: usize = 24;
/// Смещение kind_ в AsyncResumeTask.
pub const K_ART_KIND_OFFSET: usize = 32;
/// Размер объекта AsyncResumeTask.
pub const K_ASYNC_RESUME_TASK_SIZE: usize = 40;
/// Смещение argument_ в PromiseReactionJobTask.
pub const K_PRJT_ARGUMENT_OFFSET: usize = 16;
/// Смещение context_ в PromiseReactionJobTask.
pub const K_PRJT_CONTEXT_OFFSET: usize = 24;
/// Смещение handler_ в PromiseReactionJobTask.
pub const K_PRJT_HANDLER_OFFSET: usize = 32;
/// Смещение promise_or_capability_ в PromiseReactionJobTask.
pub const K_PRJT_PROMISE_OR_CAPABILITY_OFFSET: usize = 40;
/// Размер объекта PromiseReactionJobTask.
pub const K_PROMISE_REACTION_JOB_TASK_SIZE: usize = 48;
/// Равенство размеров PromiseReaction и PromiseReactionJobTask эталона.
pub const K_PROMISE_REACTION_SIZE_EQUAL: bool = true;
/// Смещение context_ в PromiseResolveThenableJobTask.
pub const K_PRTJT_CONTEXT_OFFSET: usize = 16;
/// Смещение promise_to_resolve_ в PromiseResolveThenableJobTask.
pub const K_PRTJT_PROMISE_TO_RESOLVE_OFFSET: usize = 24;
/// Смещение thenable_ в PromiseResolveThenableJobTask.
pub const K_PRTJT_THENABLE_OFFSET: usize = 32;
/// Смещение then_ в PromiseResolveThenableJobTask.
pub const K_PRTJT_THEN_OFFSET: usize = 40;
/// Размер объекта PromiseResolveThenableJobTask.
pub const K_PROMISE_RESOLVE_THENABLE_JOB_TASK_SIZE: usize = 48;

/// Вид возобновления async-задачи (enum Kind в эталоне).
#[repr(i32)]
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum AsyncResumeKind {
    /// Async generator yield.
    Yield = 0,
    /// Async function await.
    AsyncFunctionAwait = 1,
}

impl AsyncResumeKind {
    /// Числовое значение вида.
    pub const fn value(self) -> i32 {
        self as i32
    }

    /// Преобразует сырое значение; None вне enum эталона.
    ///
    /// Вход: `bits`. Выход: вид или None. Зависимости: нет. Побочные эффекты: нет.
    pub const fn from_bits(bits: i32) -> Option<Self> {
        match bits {
            0 => Some(AsyncResumeKind::Yield),
            1 => Some(AsyncResumeKind::AsyncFunctionAwait),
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

macro_rules! mt_slot {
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

mt_slot!(embedder_data_of, set_embedder_data, Microtask, Object, K_MICROTASK_EMBEDDER_DATA_OFFSET);
mt_slot!(callback_of, set_callback, CallbackTask, Foreign, K_CT_CALLBACK_OFFSET);
mt_slot!(data_of, set_data, CallbackTask, Object, K_CT_DATA_OFFSET);
mt_slot!(callable_of, set_callable, CallableTask, JSReceiver, K_CLT_CALLABLE_OFFSET);
mt_slot!(callable_context_of, set_callable_context, CallableTask, NativeContext, K_CLT_CONTEXT_OFFSET);
mt_slot!(generator_of, set_generator, AsyncResumeTask, JSGeneratorObject, K_ART_GENERATOR_OFFSET);
mt_slot!(value_of, set_value, AsyncResumeTask, Object, K_ART_VALUE_OFFSET);
mt_slot!(argument_of, set_argument, PromiseReactionJobTask, Object, K_PRJT_ARGUMENT_OFFSET);
mt_slot!(job_context_of, set_job_context, PromiseReactionJobTask, Context, K_PRJT_CONTEXT_OFFSET);
mt_slot!(handler_of, set_handler, PromiseReactionJobTask, Object, K_PRJT_HANDLER_OFFSET);
mt_slot!(promise_or_capability_of, set_promise_or_capability, PromiseReactionJobTask, Object, K_PRJT_PROMISE_OR_CAPABILITY_OFFSET);
mt_slot!(thenable_context_of, set_thenable_context, PromiseResolveThenableJobTask, Context, K_PRTJT_CONTEXT_OFFSET);
mt_slot!(promise_to_resolve_of, set_promise_to_resolve, PromiseResolveThenableJobTask, JSPromise, K_PRTJT_PROMISE_TO_RESOLVE_OFFSET);
mt_slot!(thenable_of, set_thenable, PromiseResolveThenableJobTask, JSReceiver, K_PRTJT_THENABLE_OFFSET);
mt_slot!(then_of, set_then, PromiseResolveThenableJobTask, JSReceiver, K_PRTJT_THEN_OFFSET);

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

/// Сырое значение kind_ AsyncResumeTask.
///
/// Вход: `task`. Выход: сырое значение вида.
/// Зависимости: [`smi_at`]. Побочные эффекты: нет.
///
/// # Safety
/// Объект обязан быть валидным AsyncResumeTask; требование безопасности.
pub unsafe fn kind_raw_of(task: Tagged<AsyncResumeTask>) -> i32 {
    // SAFETY: контракт функции — валидный AsyncResumeTask.
    unsafe {
        smi_at(untagged(task.ptr()), K_ART_KIND_OFFSET)
    }
}

/// Записывает сырое значение kind_ без барьера.
///
/// Вход: `task`; `value`. Выход: нет.
/// Зависимости: [`set_smi_at`]. Побочные эффекты: записывает слот.
///
/// # Safety
/// Объект обязан быть валидным изменяемым AsyncResumeTask; требование безопасности.
pub unsafe fn set_kind_raw(task: Tagged<AsyncResumeTask>, value: i32) {
    // SAFETY: контракт функции — валидный изменяемый AsyncResumeTask.
    unsafe {
        set_smi_at(untagged(task.ptr()), K_ART_KIND_OFFSET, value);
    }
}

/// Вид возобновления как enum или паника вне диапазона эталона
/// (kind() эталона возвращает enum из сырого Smi).
///
/// Вход: `task`. Выход: AsyncResumeKind.
/// Зависимости: [`kind_raw_of`]. Побочные эффекты: паника при недопустимом значении.
///
/// # Safety
/// Объект обязан быть валидным AsyncResumeTask; требование безопасности.
pub unsafe fn kind_of(task: Tagged<AsyncResumeTask>) -> AsyncResumeKind {
    // SAFETY: контракт функции — валидный AsyncResumeTask.
    unsafe {
        AsyncResumeKind::from_bits(kind_raw_of(task)).expect("kind AsyncResumeTask вне enum эталона")
    }
}

/// Записывает вид возобновления через сырое значение.
///
/// Вход: `task`; `kind`. Выход: нет.
/// Зависимости: [`set_kind_raw`]. Побочные эффекты: записывает слот.
///
/// # Safety
/// Объект обязан быть валидным изменяемым AsyncResumeTask; требование безопасности.
pub unsafe fn set_kind(task: Tagged<AsyncResumeTask>, kind: AsyncResumeKind) {
    // SAFETY: контракт функции — валидный изменяемый AsyncResumeTask.
    unsafe {
        set_kind_raw(task, kind.value());
    }
}

/// Представляет Fulfill-подкласс как базовую задачу теми же битами.
///
/// Вход: `fulfill`. Выход: PromiseReactionJobTask.
/// Зависимости: нет. Побочные эффекты: нет.
pub const fn fulfill_to_job(fulfill: Tagged<PromiseFulfillReactionJobTask>) -> Tagged<PromiseReactionJobTask> {
    fulfill.unchecked_cast()
}

/// Представляет Reject-подкласс как базовую задачу теми же битами.
///
/// Вход: `reject`. Выход: PromiseReactionJobTask.
/// Зависимости: нет. Побочные эффекты: нет.
pub const fn reject_to_job(reject: Tagged<PromiseRejectReactionJobTask>) -> Tagged<PromiseReactionJobTask> {
    reject.unchecked_cast()
}

#[cfg(test)]
mod tests {
    use super::super::microtask::*;
    use super::super::tagged::{
        Context, Foreign, JSGeneratorObject, JSPromise, JSReceiver, Microtask, NativeContext, Object,
        PromiseFulfillReactionJobTask, PromiseReactionJobTask, PromiseRejectReactionJobTask,
        PromiseResolveThenableJobTask, Tagged, AsyncResumeTask, CallbackTask, CallableTask,
    };
    use super::super::tagged_field::{NoWriteBarrier, RecordingBarrier, WriteBarrierMode};

    /// Буферы микрозадач: база 16, callback/callable 32, async resume 40, reaction job 48, thenable 48.
    #[repr(align(8))]
    struct BaseBuffer([u8; 16]);
    #[repr(align(8))]
    struct PairBuffer([u8; 32]);
    #[repr(align(8))]
    struct ResumeBuffer([u8; 40]);
    #[repr(align(8))]
    struct JobBuffer([u8; 48]);

    /// Проверяет базу Microtask и Callback/Callable задачи.
    #[test]
    fn microtask_base_and_variants() {
        assert_eq!(K_MICROTASK_EMBEDDER_DATA_OFFSET, 8);
        assert_eq!(K_MICROTASK_SIZE, 16);
        assert_eq!(K_CT_CALLBACK_OFFSET, 16);
        assert_eq!(K_CT_DATA_OFFSET, 24);
        assert_eq!(K_CALLBACK_TASK_SIZE, 32);
        assert_eq!(K_CLT_CALLABLE_OFFSET, 16);
        assert_eq!(K_CLT_CONTEXT_OFFSET, 24);
        assert_eq!(K_CALLABLE_TASK_SIZE, 32);
        let mut base_buf = BaseBuffer([0u8; 16]);
        let mut pair_buf = PairBuffer([0u8; 32]);
        let base_task = Tagged::<Microtask>::from_heap_address(std::ptr::addr_of_mut!(base_buf.0) as usize);
        let callback_task = Tagged::<CallbackTask>::from_heap_address(std::ptr::addr_of_mut!(pair_buf.0) as usize);
        let mut barrier = RecordingBarrier::default();
        // SAFETY: объекты внутри валидных выровненных буферов.
        unsafe {
            let embedder = Tagged::<Object>::from_raw(0x4a01);
            set_embedder_data(base_task, embedder, WriteBarrierMode::UpdateWriteBarrier, &mut barrier);
            assert_eq!(barrier.calls, 1);
            assert_eq!(embedder_data_of(base_task), embedder);
            let callback = Tagged::<Foreign>::from_raw(0x4a03);
            set_callback(callback_task, callback, WriteBarrierMode::SkipWriteBarrier, &mut NoWriteBarrier);
            assert_eq!(callback_of(callback_task), callback);
            let data = Tagged::<Object>::from_raw(0x4a05);
            set_data(callback_task, data, WriteBarrierMode::SkipWriteBarrier, &mut NoWriteBarrier);
            assert_eq!(data_of(callback_task), data);
            let callable_task = Tagged::<CallableTask>::from_heap_address(std::ptr::addr_of_mut!(pair_buf.0) as usize);
            let callable = Tagged::<JSReceiver>::from_raw(0x4a07);
            set_callable(callable_task, callable, WriteBarrierMode::SkipWriteBarrier, &mut NoWriteBarrier);
            assert_eq!(callable_of(callable_task), callable);
            let context = Tagged::<NativeContext>::from_raw(0x4a09);
            set_callable_context(callable_task, context, WriteBarrierMode::SkipWriteBarrier, &mut NoWriteBarrier);
            assert_eq!(callable_context_of(callable_task), context);
        }
    }

    /// Проверяет AsyncResumeTask и kind enum.
    #[test]
    fn async_resume_task_fields() {
        assert_eq!(K_ART_GENERATOR_OFFSET, 16);
        assert_eq!(K_ART_VALUE_OFFSET, 24);
        assert_eq!(K_ART_KIND_OFFSET, 32);
        assert_eq!(K_ASYNC_RESUME_TASK_SIZE, 40);
        assert_eq!(AsyncResumeKind::Yield.value(), 0);
        assert_eq!(AsyncResumeKind::AsyncFunctionAwait.value(), 1);
        let mut buf = ResumeBuffer([0u8; 40]);
        let task = Tagged::<AsyncResumeTask>::from_heap_address(std::ptr::addr_of_mut!(buf.0) as usize);
        let mut barrier = RecordingBarrier::default();
        // SAFETY: объект внутри валидного выровненного буфера.
        unsafe {
            let generator = Tagged::<JSGeneratorObject>::from_raw(0x4b01);
            set_generator(task, generator, WriteBarrierMode::UpdateWriteBarrier, &mut barrier);
            assert_eq!(barrier.calls, 1);
            assert_eq!(generator_of(task), generator);
            let value = Tagged::<Object>::from_raw(0x4b03);
            set_value(task, value, WriteBarrierMode::SkipWriteBarrier, &mut NoWriteBarrier);
            assert_eq!(value_of(task), value);
            set_kind(task, AsyncResumeKind::Yield);
            assert_eq!(kind_of(task), AsyncResumeKind::Yield);
            set_kind(task, AsyncResumeKind::AsyncFunctionAwait);
            assert_eq!(kind_of(task), AsyncResumeKind::AsyncFunctionAwait);
            assert_eq!(kind_raw_of(task), 1);
        }
    }

    /// Проверяет PromiseReactionJobTask и подклассы, thenable job.
    #[test]
    fn promise_reaction_job_tasks() {
        assert_eq!(K_PRJT_ARGUMENT_OFFSET, 16);
        assert_eq!(K_PRJT_CONTEXT_OFFSET, 24);
        assert_eq!(K_PRJT_HANDLER_OFFSET, 32);
        assert_eq!(K_PRJT_PROMISE_OR_CAPABILITY_OFFSET, 40);
        assert_eq!(K_PROMISE_REACTION_JOB_TASK_SIZE, 48);
        assert_eq!(
            super::super::js_promise::K_PROMISE_REACTION_SIZE,
            K_PROMISE_REACTION_JOB_TASK_SIZE
        );
        assert_eq!(K_PRTJT_CONTEXT_OFFSET, 16);
        assert_eq!(K_PRTJT_PROMISE_TO_RESOLVE_OFFSET, 24);
        assert_eq!(K_PRTJT_THENABLE_OFFSET, 32);
        assert_eq!(K_PRTJT_THEN_OFFSET, 40);
        assert_eq!(K_PROMISE_RESOLVE_THENABLE_JOB_TASK_SIZE, 48);
        let mut job_buf = JobBuffer([0u8; 48]);
        let mut then_buf = JobBuffer([0u8; 48]);
        let job = Tagged::<PromiseReactionJobTask>::from_heap_address(std::ptr::addr_of_mut!(job_buf.0) as usize);
        let fulfill = Tagged::<PromiseFulfillReactionJobTask>::from_raw(job.ptr());
        let reject = Tagged::<PromiseRejectReactionJobTask>::from_raw(job.ptr());
        let thenable_job = Tagged::<PromiseResolveThenableJobTask>::from_heap_address(std::ptr::addr_of_mut!(then_buf.0) as usize);
        let mut barrier = RecordingBarrier::default();
        // SAFETY: объекты внутри валидных выровненных буферов.
        unsafe {
            let argument = Tagged::<Object>::from_raw(0x4c01);
            set_argument(job, argument, WriteBarrierMode::UpdateWriteBarrier, &mut barrier);
            assert_eq!(barrier.calls, 1);
            assert_eq!(argument_of(job), argument);
            let context = Tagged::<Context>::from_raw(0x4c03);
            set_job_context(job, context, WriteBarrierMode::SkipWriteBarrier, &mut NoWriteBarrier);
            assert_eq!(job_context_of(job), context);
            let handler = Tagged::<Object>::from_raw(0x4c05);
            set_handler(job, handler, WriteBarrierMode::SkipWriteBarrier, &mut NoWriteBarrier);
            assert_eq!(handler_of(job), handler);
            let capability = Tagged::<Object>::from_raw(0x4c07);
            set_promise_or_capability(job, capability, WriteBarrierMode::SkipWriteBarrier, &mut NoWriteBarrier);
            assert_eq!(promise_or_capability_of(job), capability);
            assert_eq!(fulfill_to_job(fulfill), job);
            assert_eq!(reject_to_job(reject), job);
            let thenable_context = Tagged::<Context>::from_raw(0x4c09);
            set_thenable_context(thenable_job, thenable_context, WriteBarrierMode::SkipWriteBarrier, &mut NoWriteBarrier);
            assert_eq!(thenable_context_of(thenable_job), thenable_context);
            let promise = Tagged::<JSPromise>::from_raw(0x4c0b);
            set_promise_to_resolve(thenable_job, promise, WriteBarrierMode::SkipWriteBarrier, &mut NoWriteBarrier);
            assert_eq!(promise_to_resolve_of(thenable_job), promise);
            let thenable = Tagged::<JSReceiver>::from_raw(0x4c0d);
            set_thenable(thenable_job, thenable, WriteBarrierMode::SkipWriteBarrier, &mut NoWriteBarrier);
            assert_eq!(thenable_of(thenable_job), thenable);
            let then_fn = Tagged::<JSReceiver>::from_raw(0x4c0f);
            set_then(thenable_job, then_fn, WriteBarrierMode::SkipWriteBarrier, &mut NoWriteBarrier);
            assert_eq!(then_of(thenable_job), then_fn);
        }
    }
}
