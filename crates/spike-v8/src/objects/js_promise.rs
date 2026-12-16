//! Порт `JSPromise`, `PromiseCapability` и `PromiseReaction` из
//! `objects/js-promise.h`, `.tq`, `js-promise-inl.h`, `promise.h`
//! и `promise-inl.h` эталона R0 для 64-битной цели.
//!
//! JSPromise поверх JSObjectWithEmbedderSlots (24):
//! reactions_or_result @24 (Zero|PromiseReaction|JSAny как Object),
//! flags SmiTagged @32: status 2 бита (Pending 0/Fulfilled 1/
//! Rejected 2 из v8::Promise), is_native_resolver_invoked @2,
//! has_handler @3, is_silent @4, async_task_id 26 бит @5
//! (kInvalidAsyncTaskId = 0, GetNextAsyncTaskId инкрементит с
//! маской и пропуском нуля). SetStatus оригинала требует Pending
//! и не-Pending нового значения — проверки активны всегда здесь.
//! Fulfill/Reject/Resolve с isolate — слои исполнения.
//! PromiseCapability поверх Struct (8): promise @8, resolve @16,
//! reject @24; размер 32. PromiseReaction поверх Struct с
//! continuation-preserved embedder data первым полем целевой
//! сборки (реестр gn v8_enable_continuation_preserved_embedder_data
//! = true): embedder_data @8, next @16, reject_handler @24,
//! fulfill_handler @32, promise_or_capability @40; размер 48.


use super::smi::from31_bit_pattern;
use super::tagged::{
    HeapObject, JSReceiver, JSPromise, Object, PromiseCapability, PromiseReaction, Smi, Tagged, K_HEAP_OBJECT_TAG,
};
use super::tagged_field::{WriteBarrierHook, WriteBarrierMode};
use super::tagged_member::TaggedMember;
use crate::base::bit_field::{BitField, BitFieldValue};

/// Смещение reactions_or_result_ в JSPromise.
pub const K_JSP_REACTIONS_OR_RESULT_OFFSET: usize = 24;
/// Смещение flags_ в JSPromise.
pub const K_JSP_FLAGS_OFFSET: usize = 32;
/// Размер заголовка JSPromise (sizeof в эталоне).
pub const K_JS_PROMISE_HEADER_SIZE: usize = 40;
/// Недействительный async task id (kInvalidAsyncTaskId в эталоне).
pub const K_INVALID_ASYNC_TASK_ID: u32 = 0;
/// Смещение promise_ в PromiseCapability.
pub const K_PC_PROMISE_OFFSET: usize = 8;
/// Смещение resolve_ в PromiseCapability.
pub const K_PC_RESOLVE_OFFSET: usize = 16;
/// Смещение reject_ в PromiseCapability.
pub const K_PC_REJECT_OFFSET: usize = 24;
/// Размер объекта PromiseCapability.
pub const K_PROMISE_CAPABILITY_SIZE: usize = 32;
/// Смещение continuation_preserved_embedder_data_ в PromiseReaction.
pub const K_PR_CONTINUATION_PRESERVED_EMBEDDER_DATA_OFFSET: usize = 8;
/// Смещение next_ в PromiseReaction.
pub const K_PR_NEXT_OFFSET: usize = 16;
/// Смещение reject_handler_ в PromiseReaction.
pub const K_PR_REJECT_HANDLER_OFFSET: usize = 24;
/// Смещение fulfill_handler_ в PromiseReaction.
pub const K_PR_FULFILL_HANDLER_OFFSET: usize = 32;
/// Смещение promise_or_capability_ в PromiseReaction.
pub const K_PR_PROMISE_OR_CAPABILITY_OFFSET: usize = 40;
/// Размер объекта PromiseReaction в целевой сборке.
pub const K_PROMISE_REACTION_SIZE: usize = 48;

/// Состояние промиса (v8::Promise::PromiseState в эталоне).
#[repr(u32)]
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PromiseState {
    /// Ожидает разрешения.
    Pending = 0,
    /// Исполнен.
    Fulfilled = 1,
    /// Отклонён.
    Rejected = 2,
}

impl PromiseState {
    /// Числовое значение состояния.
    pub const fn value(self) -> u32 {
        self as u32
    }
}

impl BitFieldValue<u32> for PromiseState {
    /// Преобразует состояние в базовое слово.
    fn to_base(self) -> u32 {
        self.value()
    }

    /// Преобразует слово обратно; недопустимые паникуют.
    fn from_base(value: u32) -> Self {
        match value {
            0 => PromiseState::Pending,
            1 => PromiseState::Fulfilled,
            2 => PromiseState::Rejected,
            _ => panic!("недопустимое PromiseState из битового поля: {value}"),
        }
    }
}

/// Тип реакции промиса (enum Type в эталоне).
#[repr(u32)]
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ReactionType {
    /// Исполнение.
    Fulfill = 0,
    /// Отклонение.
    Reject = 1,
}

impl ReactionType {
    /// Числовое значение типа.
    pub const fn value(self) -> u32 {
        self as u32
    }
}

/// Поле статуса JSPromise (сдвиг 0 размер 2).
pub type StatusBits = BitField<PromiseState, u32, 0, 2>;
/// Бит is_native_resolver_invoked (сдвиг 2).
pub type IsNativeResolverInvokedBit = BitField<bool, u32, 2, 1>;
/// Бит has_handler (сдвиг 3).
pub type HasHandlerBit = BitField<bool, u32, 3, 1>;
/// Бит is_silent (сдвиг 4).
pub type IsSilentBit = BitField<bool, u32, 4, 1>;
/// Поле async_task_id (сдвиг 5 размер 26).
pub type AsyncTaskIdBits = BitField<u32, u32, 5, 26>;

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

macro_rules! jsp_slot {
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

jsp_slot!(reactions_or_result_of, set_reactions_or_result, JSPromise, Object, K_JSP_REACTIONS_OR_RESULT_OFFSET);
jsp_slot!(capability_promise_of, set_capability_promise, PromiseCapability, JSReceiver, K_PC_PROMISE_OFFSET);
jsp_slot!(resolve_of, set_resolve, PromiseCapability, Object, K_PC_RESOLVE_OFFSET);
jsp_slot!(reject_of, set_reject, PromiseCapability, Object, K_PC_REJECT_OFFSET);
jsp_slot!(
    continuation_preserved_embedder_data_of,
    set_continuation_preserved_embedder_data,
    PromiseReaction,
    Object,
    K_PR_CONTINUATION_PRESERVED_EMBEDDER_DATA_OFFSET
);
jsp_slot!(next_of, set_next, PromiseReaction, Object, K_PR_NEXT_OFFSET);
jsp_slot!(reject_handler_of, set_reject_handler, PromiseReaction, Object, K_PR_REJECT_HANDLER_OFFSET);
jsp_slot!(fulfill_handler_of, set_fulfill_handler, PromiseReaction, Object, K_PR_FULFILL_HANDLER_OFFSET);
jsp_slot!(promise_or_capability_of, set_promise_or_capability, PromiseReaction, Object, K_PR_PROMISE_OR_CAPABILITY_OFFSET);

/// Читает flags_ как Smi int.
///
/// Вход: `promise`. Выход: упакованные флаги.
/// Зависимости: [`member_at`]. Побочные эффекты: нет.
///
/// # Safety
/// Объект обязан быть валидным JSPromise; требование безопасности.
pub unsafe fn flags_of(promise: Tagged<JSPromise>) -> i32 {
    // SAFETY: контракт функции — валидный JSPromise.
    unsafe {
        member_at::<Smi>(untagged(promise.ptr()), K_JSP_FLAGS_OFFSET).load().value()
    }
}

/// Записывает flags_ из 31-битного паттерна без барьера
/// (set_flags эталона с Smi::From31BitPattern).
///
/// Вход: `promise`; `value`. Выход: нет.
/// Зависимости: [`member_at`]. Побочные эффекты: записывает слот.
///
/// # Safety
/// Объект обязан быть валидным изменяемым JSPromise; требование безопасности.
pub unsafe fn set_flags(promise: Tagged<JSPromise>, value: i32) {
    // SAFETY: контракт функции — валидный изменяемый JSPromise.
    unsafe {
        member_at::<Smi>(untagged(promise.ptr()), K_JSP_FLAGS_OFFSET).store_no_write_barrier(from31_bit_pattern(value));
    }
}

macro_rules! jsp_flag {
    ($getter:ident, $setter:ident, $bit:ty) => {
        /// Читает булев бит flags JSPromise.
        ///
        /// Вход: `promise`. Выход: значение бита. Зависимости: [`flags_of`]. Побочные эффекты: нет.
        ///
        /// # Safety
        /// Объект обязан быть валидным JSPromise; требование безопасности.
        pub unsafe fn $getter(promise: Tagged<JSPromise>) -> bool {
            // SAFETY: контракт аксессора — валидный JSPromise.
            unsafe {
                <$bit>::decode(flags_of(promise) as u32)
            }
        }

        /// Записывает булев бит flags сохранением остальных битов.
        ///
        /// Вход: `promise`; `value`. Выход: нет.
        /// Зависимости: [`flags_of`], [`set_flags`]. Побочные эффекты: записывает флаги.
        ///
        /// # Safety
        /// Объект обязан быть валидным изменяемым JSPromise; требование безопасности.
        pub unsafe fn $setter(promise: Tagged<JSPromise>, value: bool) {
            // SAFETY: контракт аксессора — валидный изменяемый JSPromise.
            unsafe {
                set_flags(promise, <$bit>::update(flags_of(promise) as u32, value) as i32);
            }
        }
    };
}

jsp_flag!(is_native_resolver_invoked_of, set_is_native_resolver_invoked, IsNativeResolverInvokedBit);
jsp_flag!(has_handler_of, set_has_handler, HasHandlerBit);
jsp_flag!(is_silent_of, set_is_silent, IsSilentBit);

/// Статус промиса из поля StatusBits (status() эталона).
///
/// Вход: `promise`. Выход: состояние.
/// Зависимости: [`flags_of`]. Побочные эффекты: паника при недопустимых битах статуса.
///
/// # Safety
/// Объект обязан быть валидным JSPromise; требование безопасности.
pub unsafe fn status_of(promise: Tagged<JSPromise>) -> PromiseState {
    // SAFETY: контракт функции — валидный JSPromise.
    unsafe {
        StatusBits::decode(flags_of(promise) as u32)
    }
}

/// Устанавливает статус с проверками dcheck оригинала как assert:
/// текущий статус обязан быть Pending, новый — не Pending.
///
/// Вход: `promise`; `status` не Pending. Выход: нет.
/// Зависимости: [`status_of`], [`set_flags`].
/// Побочные эффекты: записывает флаги; паника при нарушении переходов.
///
/// # Safety
/// Объект обязан быть валидным изменяемым JSPromise; требование безопасности.
pub unsafe fn set_status(promise: Tagged<JSPromise>, status: PromiseState) {
    // SAFETY: контракт функции — валидный изменяемый JSPromise.
    unsafe {
        assert_eq!(status_of(promise), PromiseState::Pending, "set_status только из Pending");
        assert!(status != PromiseState::Pending, "set_status в Pending запрещён");
        set_flags(promise, StatusBits::update(flags_of(promise) as u32, status) as i32);
    }
}

/// Результат settled-промиса тем же слотом (result() эталона с DCHECK).
///
/// Вход: `promise`. Выход: результат.
/// Зависимости: [`reactions_or_result_of`], [`status_of`]. Побочные эффекты: паника при Pending.
///
/// # Safety
/// Объект обязан быть валидным settled JSPromise; требование безопасности.
pub unsafe fn result_of(promise: Tagged<JSPromise>) -> Tagged<Object> {
    // SAFETY: контракт функции — settled JSPromise.
    unsafe {
        assert!(status_of(promise) != PromiseState::Pending, "result доступен только settled-промису");
        reactions_or_result_of(promise)
    }
}

/// Реакции pending-промиса тем же слотом (reactions() эталона с DCHECK).
///
/// Вход: `promise`. Выход: реакции.
/// Зависимости: [`reactions_or_result_of`], [`status_of`]. Побочные эффекты: паника вне Pending.
///
/// # Safety
/// Объект обязан быть валидным pending JSPromise; требование безопасности.
pub unsafe fn reactions_of(promise: Tagged<JSPromise>) -> Tagged<Object> {
    // SAFETY: контракт функции — pending JSPromise.
    unsafe {
        assert_eq!(status_of(promise), PromiseState::Pending, "reactions доступны только pending-промису");
        reactions_or_result_of(promise)
    }
}

/// Async task id из поля флагов.
///
/// Вход: `promise`. Выход: идентификатор задачи.
/// Зависимости: [`flags_of`]. Побочные эффекты: нет.
///
/// # Safety
/// Объект обязан быть валидным JSPromise; требование безопасности.
pub unsafe fn async_task_id_of(promise: Tagged<JSPromise>) -> u32 {
    // SAFETY: контракт функции — валидный JSPromise.
    unsafe {
        AsyncTaskIdBits::decode(flags_of(promise) as u32)
    }
}

/// Задан ли async task id: значение не равно недопустимому нулю.
///
/// Вход: `promise`. Выход: признак заданности.
/// Зависимости: [`async_task_id_of`]. Побочные эффекты: нет.
///
/// # Safety
/// Объект обязан быть валидным JSPromise; требование безопасности.
pub unsafe fn has_async_task_id_of(promise: Tagged<JSPromise>) -> bool {
    // SAFETY: контракт функции — валидный JSPromise.
    unsafe {
        async_task_id_of(promise) != K_INVALID_ASYNC_TASK_ID
    }
}

/// Записывает async task id в поле флагов сохранением остальных битов.
///
/// Вход: `promise`; `id`. Выход: нет.
/// Зависимости: [`flags_of`], [`set_flags`]. Побочные эффекты: записывает флаги.
///
/// # Safety
/// Объект обязан быть валидным изменяемым JSPromise; требование безопасности.
pub unsafe fn set_async_task_id(promise: Tagged<JSPromise>, id: u32) {
    // SAFETY: контракт функции — валидный изменяемый JSPromise.
    unsafe {
        set_flags(promise, AsyncTaskIdBits::update(flags_of(promise) as u32, id) as i32);
    }
}

/// Следующий валидный async task id: инкремент с маской поля
/// и пропуском недопустимого нуля (GetNextAsyncTaskId эталона).
///
/// Вход: `current`. Выход: следующий идентификатор.
/// Зависимости: нет. Побочные эффекты: нет.
pub const fn get_next_async_task_id(current: u32) -> u32 {
    let mut id = current;
    loop {
        id = id.wrapping_add(1) & AsyncTaskIdBits::MAX;
        if id != K_INVALID_ASYNC_TASK_ID {
            return id;
        }
    }
}

#[cfg(test)]
mod tests {
    use super::super::js_promise::*;
    use super::super::smi::from_int;
    use super::super::tagged::{
        JSPromise, JSReceiver, Object, PromiseCapability, PromiseReaction, Tagged,
    };
    use super::super::tagged_field::{NoWriteBarrier, RecordingBarrier, WriteBarrierMode};

    /// Буферы JSPromise (40), PromiseCapability (32), PromiseReaction (48).
    #[repr(align(8))]
    struct PromiseBuffer([u8; 40]);
    #[repr(align(8))]
    struct CapabilityBuffer([u8; 32]);
    #[repr(align(8))]
    struct ReactionBuffer([u8; 48]);

    /// Проверяет JSPromise: reactions_or_result, flags, статус и async task id.
    #[test]
    fn js_promise_fields_and_flags() {
        assert_eq!(K_JSP_REACTIONS_OR_RESULT_OFFSET, 24);
        assert_eq!(K_JSP_FLAGS_OFFSET, 32);
        assert_eq!(K_JS_PROMISE_HEADER_SIZE, 40);
        assert_eq!(K_INVALID_ASYNC_TASK_ID, 0);
        assert_eq!(PromiseState::Pending.value(), 0);
        assert_eq!(PromiseState::Fulfilled.value(), 1);
        assert_eq!(PromiseState::Rejected.value(), 2);
        let mut buf = PromiseBuffer([0u8; 40]);
        let base = std::ptr::addr_of_mut!(buf.0) as usize;
        let promise = Tagged::<JSPromise>::from_heap_address(base);
        let mut barrier = RecordingBarrier::default();
        // SAFETY: объект внутри валидного выровненного буфера.
        unsafe {
            let reactions = Tagged::<Object>::from_raw(0x4701);
            set_reactions_or_result(promise, reactions, WriteBarrierMode::UpdateWriteBarrier, &mut barrier);
            assert_eq!(barrier.calls, 1);
            assert_eq!(reactions_or_result_of(promise), reactions);
            assert_eq!(status_of(promise), PromiseState::Pending);
            assert_eq!(reactions_of(promise), reactions);
            assert!(!has_handler_of(promise));
            assert!(!is_silent_of(promise));
            assert!(!is_native_resolver_invoked_of(promise));
            assert!(!has_async_task_id_of(promise));
            set_has_handler(promise, true);
            set_is_silent(promise, true);
            set_is_native_resolver_invoked(promise, true);
            assert!(has_handler_of(promise));
            assert!(is_silent_of(promise));
            assert!(is_native_resolver_invoked_of(promise));
            set_async_task_id(promise, 12345);
            assert!(has_async_task_id_of(promise));
            assert_eq!(async_task_id_of(promise), 12345);
            assert_eq!(flags_of(promise), (12345 << 5) | 0b11100);
            set_status(promise, PromiseState::Fulfilled);
            assert_eq!(status_of(promise), PromiseState::Fulfilled);
            assert_eq!(result_of(promise), reactions);
            assert_eq!(get_next_async_task_id(0), 1);
            assert_eq!(get_next_async_task_id((1 << 26) - 1), 1);
            assert_eq!(get_next_async_task_id(41), 42);
            set_flags(promise, 0b101);
            assert_eq!(flags_of(promise), 0b101);
            assert_eq!(status_of(promise), PromiseState::Fulfilled);
        }
    }

    /// Проверяет PromiseCapability.
    #[test]
    fn promise_capability_fields() {
        assert_eq!(K_PC_PROMISE_OFFSET, 8);
        assert_eq!(K_PC_RESOLVE_OFFSET, 16);
        assert_eq!(K_PC_REJECT_OFFSET, 24);
        assert_eq!(K_PROMISE_CAPABILITY_SIZE, 32);
        let mut buf = CapabilityBuffer([0u8; 32]);
        let capability = Tagged::<PromiseCapability>::from_heap_address(std::ptr::addr_of_mut!(buf.0) as usize);
        let mut barrier = RecordingBarrier::default();
        // SAFETY: объект внутри валидного выровненного буфера.
        unsafe {
            let promise = Tagged::<JSReceiver>::from_raw(0x4801);
            set_capability_promise(capability, promise, WriteBarrierMode::UpdateWriteBarrier, &mut barrier);
            assert_eq!(barrier.calls, 1);
            assert_eq!(capability_promise_of(capability), promise);
            let resolve = Tagged::<Object>::from_raw(0x4803);
            set_resolve(capability, resolve, WriteBarrierMode::SkipWriteBarrier, &mut NoWriteBarrier);
            assert_eq!(resolve_of(capability), resolve);
            let reject = Tagged::<Object>::from_raw(0x4805);
            set_reject(capability, reject, WriteBarrierMode::SkipWriteBarrier, &mut NoWriteBarrier);
            assert_eq!(reject_of(capability), reject);
        }
    }

    /// Проверяет PromiseReaction с continuation-preserved полем первым.
    #[test]
    fn promise_reaction_fields() {
        assert_eq!(K_PR_CONTINUATION_PRESERVED_EMBEDDER_DATA_OFFSET, 8);
        assert_eq!(K_PR_NEXT_OFFSET, 16);
        assert_eq!(K_PR_REJECT_HANDLER_OFFSET, 24);
        assert_eq!(K_PR_FULFILL_HANDLER_OFFSET, 32);
        assert_eq!(K_PR_PROMISE_OR_CAPABILITY_OFFSET, 40);
        assert_eq!(K_PROMISE_REACTION_SIZE, 48);
        assert_eq!(ReactionType::Fulfill.value(), 0);
        assert_eq!(ReactionType::Reject.value(), 1);
        let mut buf = ReactionBuffer([0u8; 48]);
        let reaction = Tagged::<PromiseReaction>::from_heap_address(std::ptr::addr_of_mut!(buf.0) as usize);
        let mut barrier = RecordingBarrier::default();
        // SAFETY: объект внутри валидного выровненного буфера.
        unsafe {
            let embedder = Tagged::<Object>::from_raw(0x4901);
            set_continuation_preserved_embedder_data(reaction, embedder, WriteBarrierMode::UpdateWriteBarrier, &mut barrier);
            assert_eq!(barrier.calls, 1);
            assert_eq!(continuation_preserved_embedder_data_of(reaction), embedder);
            let next = Tagged::<Object>::from_raw(from_int(0).ptr());
            set_next(reaction, next, WriteBarrierMode::SkipWriteBarrier, &mut NoWriteBarrier);
            assert_eq!(next_of(reaction), next);
            let reject_handler = Tagged::<Object>::from_raw(0x4903);
            set_reject_handler(reaction, reject_handler, WriteBarrierMode::SkipWriteBarrier, &mut NoWriteBarrier);
            assert_eq!(reject_handler_of(reaction), reject_handler);
            let fulfill_handler = Tagged::<Object>::from_raw(0x4905);
            set_fulfill_handler(reaction, fulfill_handler, WriteBarrierMode::SkipWriteBarrier, &mut NoWriteBarrier);
            assert_eq!(fulfill_handler_of(reaction), fulfill_handler);
            let capability = Tagged::<Object>::from_raw(0x4907);
            set_promise_or_capability(reaction, capability, WriteBarrierMode::SkipWriteBarrier, &mut NoWriteBarrier);
            assert_eq!(promise_or_capability_of(reaction), capability);
        }
    }

    /// Проверяет панику set_status из не-pending состояния (dcheck оригинала).
    #[test]
    #[should_panic]
    fn set_status_twice_panics() {
        let mut buf = PromiseBuffer([0u8; 40]);
        let promise = Tagged::<JSPromise>::from_heap_address(std::ptr::addr_of_mut!(buf.0) as usize);
        // SAFETY: объект валиден; паника ожидаема по dcheck оригинала.
        unsafe {
            set_status(promise, PromiseState::Fulfilled);
            set_status(promise, PromiseState::Rejected);
        }
    }
}
