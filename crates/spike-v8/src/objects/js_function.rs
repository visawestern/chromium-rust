//! Порт полей `JSFunction`, `JSFunctionWithPrototype`, `JSBoundFunction`
//! и `JSWrappedFunction` из `js-function.h`, `js-function-inl.h` и
//! `js-function.tq` эталона R0 для 64-битной цели.
//!
//! База всех четырёх — JSObject с заголовком 24 байта
//! (`Internals::kJSObjectHeaderSize` = 3 * kApiTaggedSize: map,
//! properties, elements — Torque-цепочка JSReceiver/JSObject, слой
//! которых здесь не дублируется). Раскладка JSFunction:
//! dispatch_handle u32 @24 (relaxed/acquire, сырые биты без разрешения
//! таблицей JS-dispatch — слой sandbox), padding u32 @28,
//! shared_function_info @32 (relaxed-чтение, release-запись inl),
//! context @40 (plain/relaxed/acquire, запись plain/release),
//! raw_feedback_cell @48 (plain/acquire, запись plain/release);
//! размер без прототипа 56, с прототипом — prototype_or_initial_map
//! @56 (release/acquire), размер 64. JSFunctionWithoutPrototype —
//! пустой Torque-подкласс JSFunction, а JSClassConstructor помечен
//! @doNotGenerateCast (генерирует JSFunction): отдельные маркёры им
//! не заведены, доступ — приведением к JSFunction. Раскладка
//! JSBoundFunction: bound_target_function @24, bound_this @32,
//! bound_arguments @40, размер 48. Раскладка JSWrappedFunction:
//! wrapped_target_function @24, context @32, размер 40.
//! Code-акцессоры (code/instruction_start), tiering и бюджет
//! прерываний живут в code/isolate-слоях js-function-inl.h и здесь
//! не переносятся.


use super::tagged::{
    Context, FeedbackCell, FixedArray, HeapObject, JSBoundFunction, JSCallable, JSFunction, JSFunctionWithPrototype,
    JSWrappedFunction, NativeContext, Object, PrototypeOrInitialMap, SharedFunctionInfo, Tagged, K_HEAP_OBJECT_TAG,
};
use super::tagged_field::{WriteBarrierHook, WriteBarrierMode};
use super::tagged_member::TaggedMember;
use std::sync::atomic::{AtomicU32, Ordering};
/// Размер заголовка JSObject (`Internals::kJSObjectHeaderSize`, 3 тега).
pub const K_JS_OBJECT_HEADER_SIZE: usize = 24;
/// Смещение dispatch_handle_ в JSFunction.
pub const K_JS_FUNCTION_DISPATCH_HANDLE_OFFSET: usize = 24;
/// Смещение padding_ в JSFunction.
pub const K_JS_FUNCTION_PADDING_OFFSET: usize = 28;
/// Смещение shared_function_info_ в JSFunction.
pub const K_JS_FUNCTION_SHARED_FUNCTION_INFO_OFFSET: usize = 32;
/// Смещение context_ в JSFunction.
pub const K_JS_FUNCTION_CONTEXT_OFFSET: usize = 40;
/// Смещение feedback_cell_ в JSFunction.
pub const K_JS_FUNCTION_FEEDBACK_CELL_OFFSET: usize = 48;
/// Размер JSFunction без прототипа (JSFunctionWithoutPrototype::kHeaderSize).
pub const K_JS_FUNCTION_SIZE: usize = 56;
/// Смещение prototype_or_initial_map_ в JSFunctionWithPrototype.
pub const K_JS_FUNCTION_WITH_PROTOTYPE_PROTOTYPE_OR_INITIAL_MAP_OFFSET: usize = 56;
/// Размер JSFunctionWithPrototype в байтах.
pub const K_JS_FUNCTION_WITH_PROTOTYPE_SIZE: usize = 64;
/// Смещение bound_target_function_ в JSBoundFunction.
pub const K_JS_BOUND_FUNCTION_BOUND_TARGET_FUNCTION_OFFSET: usize = 24;
/// Смещение bound_this_ в JSBoundFunction.
pub const K_JS_BOUND_FUNCTION_BOUND_THIS_OFFSET: usize = 32;
/// Смещение bound_arguments_ в JSBoundFunction.
pub const K_JS_BOUND_FUNCTION_BOUND_ARGUMENTS_OFFSET: usize = 40;
/// Размер JSBoundFunction в байтах.
pub const K_JS_BOUND_FUNCTION_SIZE: usize = 48;
/// Смещение wrapped_target_function_ в JSWrappedFunction.
pub const K_JS_WRAPPED_FUNCTION_WRAPPED_TARGET_FUNCTION_OFFSET: usize = 24;
/// Смещение context_ в JSWrappedFunction.
pub const K_JS_WRAPPED_FUNCTION_CONTEXT_OFFSET: usize = 32;
/// Размер JSWrappedFunction в байтах.
pub const K_JS_WRAPPED_FUNCTION_SIZE: usize = 40;
/// Адрес объекта без тега по тегированному значению.
///
/// Вход: `ptr`. Выход: адрес в куче. Зависимости: нет. Побочные эффекты: нет.
const fn untagged(ptr: usize) -> usize {
    ptr.wrapping_sub(K_HEAP_OBJECT_TAG)
}
/// Ссылка на TaggedMember-поле по адресу объекта и смещению.
///
/// Вход: `address`; `offset`. Выход: ссылка на член поля.
/// Зависимости: нет. Побочные эффекты: нет.
///
/// # Safety
/// Смещение обязано указывать на валидное TaggedMember-поле; требование безопасности.
unsafe fn member_at<'a, T>(address: usize, offset: usize) -> &'a TaggedMember<T> {
    // SAFETY: контракт помощника — валидное поле объекта по смещению.
    unsafe {
        &*((address + offset) as *const TaggedMember<T>)
    }
}
/// Атомарное представление dispatch_handle_ JSFunction.
///
/// Вход: `function`. Выход: ссылка на AtomicU32 хендла.
/// Зависимости: [`untagged`]. Побочные эффекты: нет.
///
/// # Safety
/// Объект обязан быть валидным JSFunction; требование безопасности.
unsafe fn dispatch_atomic<'a>(function: Tagged<JSFunction>) -> &'a AtomicU32 {
    // SAFETY: контракт помощника — валидное выровненное поле хендла.
    unsafe {
        &*((untagged(function.ptr()) + K_JS_FUNCTION_DISPATCH_HANDLE_OFFSET) as *const AtomicU32)
    }
}

/// Relaxed-чтение сырых бит dispatch handle (dispatch_handle() эталона;
/// разрешение таблицей JS-dispatch — слой sandbox).
///
/// Вход: `function`. Выход: биты хендла. Зависимости: [`dispatch_atomic`]. Побочные эффекты: нет.
///
/// # Safety
/// Объект обязан быть валидным JSFunction; требование безопасности.
pub unsafe fn dispatch_handle_bits(function: Tagged<JSFunction>) -> u32 {
    // SAFETY: контракт функции — валидный JSFunction.
    unsafe {
        dispatch_atomic(function).load(Ordering::Relaxed)
    }
}

/// Acquire-чтение сырых бит dispatch handle (dispatch_handle(AcquireLoadTag) эталона).
///
/// Вход: `function`. Выход: биты хендла. Зависимости: [`dispatch_atomic`]. Побочные эффекты: нет.
///
/// # Safety
/// Объект обязан быть валидным JSFunction; требование безопасности.
pub unsafe fn dispatch_handle_bits_acquire(function: Tagged<JSFunction>) -> u32 {
    // SAFETY: контракт функции — валидный JSFunction.
    unsafe {
        dispatch_atomic(function).load(Ordering::Acquire)
    }
}

/// Записывает сырые биты dispatch handle relaxed-записью
/// (set_dispatch_handle эталона без разрешения таблицей).
///
/// Вход: `function`; `bits`. Выход: нет.
/// Зависимости: [`dispatch_atomic`]. Побочные эффекты: записывает поле.
///
/// # Safety
/// Объект обязан быть валидным изменяемым JSFunction; требование безопасности.
pub unsafe fn set_dispatch_handle_bits(function: Tagged<JSFunction>, bits: u32) {
    // SAFETY: контракт функции — валидный изменяемый JSFunction.
    unsafe {
        dispatch_atomic(function).store(bits, Ordering::Relaxed);
    }
}

/// Сбрасывает dispatch handle relaxed-очисткой в ноль (clear_dispatch_handle эталона).
///
/// Вход: `function`. Выход: нет. Зависимости: [`dispatch_atomic`]. Побочные эффекты: записывает поле.
///
/// # Safety
/// Объект обязан быть валидным изменяемым JSFunction; требование безопасности.
pub unsafe fn clear_dispatch_handle(function: Tagged<JSFunction>) {
    // SAFETY: контракт функции — валидный изменяемый JSFunction.
    unsafe {
        dispatch_atomic(function).store(super::feedback_cell::K_NULL_JS_DISPATCH_HANDLE, Ordering::Relaxed);
    }
}

/// Читает padding_ обычной загрузкой u32 (поле стабильной раскладки эталона).
///
/// Вход: `function`. Выход: биты паддинга.
/// Зависимости: [`untagged`]. Побочные эффекты: нет.
///
/// # Safety
/// Объект обязан быть валидным JSFunction; требование безопасности.
pub unsafe fn padding_bits(function: Tagged<JSFunction>) -> u32 {
    // SAFETY: контракт функции — валидный JSFunction.
    unsafe {
        std::ptr::read((untagged(function.ptr()) + K_JS_FUNCTION_PADDING_OFFSET) as *const u32)
    }
}

/// Записывает padding_ обычной записью u32.
///
/// Вход: `function`; `bits`. Выход: нет.
/// Зависимости: [`untagged`]. Побочные эффекты: записывает поле.
///
/// # Safety
/// Объект обязан быть валидным изменяемым JSFunction; требование безопасности.
pub unsafe fn set_padding_bits(function: Tagged<JSFunction>, bits: u32) {
    // SAFETY: контракт функции — валидный изменяемый JSFunction.
    unsafe {
        std::ptr::write((untagged(function.ptr()) + K_JS_FUNCTION_PADDING_OFFSET) as *mut u32, bits);
    }
}

/// Relaxed-чтение shared_function_info_ (shared() в эталоне).
///
/// Вход: `function`. Выход: SFI функции.
/// Зависимости: [`member_at`]. Побочные эффекты: нет.
///
/// # Safety
/// Объект обязан быть валидным JSFunction; требование безопасности.
pub unsafe fn shared_of(function: Tagged<JSFunction>) -> Tagged<SharedFunctionInfo> {
    // SAFETY: контракт функции — валидный JSFunction.
    unsafe {
        member_at::<SharedFunctionInfo>(untagged(function.ptr()), K_JS_FUNCTION_SHARED_FUNCTION_INFO_OFFSET).relaxed_load()
    }
}

/// Записывает shared_function_info_ release-записью с барьером (set_shared эталона).
///
/// Вход: `function`; `value`; `mode`; `barrier`. Выход: нет.
/// Зависимости: [`member_at`]. Побочные эффекты: записывает поле и вызывает барьер.
///
/// # Safety
/// Объект обязан быть валидным JSFunction; требование безопасности.
pub unsafe fn set_shared<B: WriteBarrierHook>(
    function: Tagged<JSFunction>,
    value: Tagged<SharedFunctionInfo>,
    mode: WriteBarrierMode,
    barrier: &mut B,
) {
    // SAFETY: контракт функции — валидный JSFunction.
    unsafe {
        member_at::<SharedFunctionInfo>(untagged(function.ptr()), K_JS_FUNCTION_SHARED_FUNCTION_INFO_OFFSET)
            .release_store_with_barrier(function.unchecked_cast::<HeapObject>(), value, mode, barrier);
    }
}

/// Читает context_ обычной загрузкой.
///
/// Вход: `function`. Выход: контекст функции.
/// Зависимости: [`member_at`]. Побочные эффекты: нет.
///
/// # Safety
/// Объект обязан быть валидным JSFunction; требование безопасности.
pub unsafe fn context_of(function: Tagged<JSFunction>) -> Tagged<Context> {
    // SAFETY: контракт функции — валидный JSFunction.
    unsafe {
        member_at::<Context>(untagged(function.ptr()), K_JS_FUNCTION_CONTEXT_OFFSET).load()
    }
}

/// Читает context_ с relaxed (context(RelaxedLoadTag) эталона).
///
/// Вход: `function`. Выход: контекст функции.
/// Зависимости: [`member_at`]. Побочные эффекты: нет.
///
/// # Safety
/// Объект обязан быть валидным JSFunction; требование безопасности.
pub unsafe fn context_relaxed(function: Tagged<JSFunction>) -> Tagged<Context> {
    // SAFETY: контракт функции — валидный JSFunction.
    unsafe {
        member_at::<Context>(untagged(function.ptr()), K_JS_FUNCTION_CONTEXT_OFFSET).relaxed_load()
    }
}

/// Читает context_ с acquire (context(AcquireLoadTag) эталона).
///
/// Вход: `function`. Выход: контекст функции.
/// Зависимости: [`member_at`]. Побочные эффекты: нет.
///
/// # Safety
/// Объект обязан быть валидным JSFunction; требование безопасности.
pub unsafe fn context_acquire(function: Tagged<JSFunction>) -> Tagged<Context> {
    // SAFETY: контракт функции — валидный JSFunction.
    unsafe {
        member_at::<Context>(untagged(function.ptr()), K_JS_FUNCTION_CONTEXT_OFFSET).acquire_load()
    }
}

/// Записывает context_ с барьером.
///
/// Вход: `function`; `value`; `mode`; `barrier`. Выход: нет.
/// Зависимости: [`member_at`]. Побочные эффекты: записывает поле и вызывает барьер.
///
/// # Safety
/// Объект обязан быть валидным JSFunction; требование безопасности.
pub unsafe fn set_context<B: WriteBarrierHook>(
    function: Tagged<JSFunction>,
    value: Tagged<Context>,
    mode: WriteBarrierMode,
    barrier: &mut B,
) {
    // SAFETY: контракт функции — валидный JSFunction.
    unsafe {
        member_at::<Context>(untagged(function.ptr()), K_JS_FUNCTION_CONTEXT_OFFSET)
            .store_with_barrier(function.unchecked_cast::<HeapObject>(), value, mode, barrier);
    }
}

/// Записывает context_ release-записью с барьером.
///
/// Вход: `function`; `value`; `mode`; `barrier`. Выход: нет.
/// Зависимости: [`member_at`]. Побочные эффекты: записывает поле и вызывает барьер.
///
/// # Safety
/// Объект обязан быть валидным JSFunction; требование безопасности.
pub unsafe fn set_context_release<B: WriteBarrierHook>(
    function: Tagged<JSFunction>,
    value: Tagged<Context>,
    mode: WriteBarrierMode,
    barrier: &mut B,
) {
    // SAFETY: контракт функции — валидный JSFunction.
    unsafe {
        member_at::<Context>(untagged(function.ptr()), K_JS_FUNCTION_CONTEXT_OFFSET)
            .release_store_with_barrier(function.unchecked_cast::<HeapObject>(), value, mode, barrier);
    }
}

/// Читает feedback_cell_ обычной загрузкой (raw_feedback_cell эталона).
///
/// Вход: `function`. Выход: ячейка обратной связи.
/// Зависимости: [`member_at`]. Побочные эффекты: нет.
///
/// # Safety
/// Объект обязан быть валидным JSFunction; требование безопасности.
pub unsafe fn raw_feedback_cell(function: Tagged<JSFunction>) -> Tagged<FeedbackCell> {
    // SAFETY: контракт функции — валидный JSFunction.
    unsafe {
        member_at::<FeedbackCell>(untagged(function.ptr()), K_JS_FUNCTION_FEEDBACK_CELL_OFFSET).load()
    }
}

/// Читает feedback_cell_ с acquire (raw_feedback_cell с AcquireLoadTag эталона).
///
/// Вход: `function`. Выход: ячейка обратной связи.
/// Зависимости: [`member_at`]. Побочные эффекты: нет.
///
/// # Safety
/// Объект обязан быть валидным JSFunction; требование безопасности.
pub unsafe fn raw_feedback_cell_acquire(function: Tagged<JSFunction>) -> Tagged<FeedbackCell> {
    // SAFETY: контракт функции — валидный JSFunction.
    unsafe {
        member_at::<FeedbackCell>(untagged(function.ptr()), K_JS_FUNCTION_FEEDBACK_CELL_OFFSET).acquire_load()
    }
}

/// Записывает feedback_cell_ с барьером.
///
/// Вход: `function`; `value`; `mode`; `barrier`. Выход: нет.
/// Зависимости: [`member_at`]. Побочные эффекты: записывает поле и вызывает барьер.
///
/// # Safety
/// Объект обязан быть валидным JSFunction; требование безопасности.
pub unsafe fn set_raw_feedback_cell<B: WriteBarrierHook>(
    function: Tagged<JSFunction>,
    value: Tagged<FeedbackCell>,
    mode: WriteBarrierMode,
    barrier: &mut B,
) {
    // SAFETY: контракт функции — валидный JSFunction.
    unsafe {
        member_at::<FeedbackCell>(untagged(function.ptr()), K_JS_FUNCTION_FEEDBACK_CELL_OFFSET)
            .store_with_barrier(function.unchecked_cast::<HeapObject>(), value, mode, barrier);
    }
}

/// Записывает feedback_cell_ release-записью с барьером.
///
/// Вход: `function`; `value`; `mode`; `barrier`. Выход: нет.
/// Зависимости: [`member_at`]. Побочные эффекты: записывает поле и вызывает барьер.
///
/// # Safety
/// Объект обязан быть валидным JSFunction; требование безопасности.
pub unsafe fn set_raw_feedback_cell_release<B: WriteBarrierHook>(
    function: Tagged<JSFunction>,
    value: Tagged<FeedbackCell>,
    mode: WriteBarrierMode,
    barrier: &mut B,
) {
    // SAFETY: контракт функции — валидный JSFunction.
    unsafe {
        member_at::<FeedbackCell>(untagged(function.ptr()), K_JS_FUNCTION_FEEDBACK_CELL_OFFSET)
            .release_store_with_barrier(function.unchecked_cast::<HeapObject>(), value, mode, barrier);
    }
}

/// Читает prototype_or_initial_map_ обычной загрузкой.
///
/// Вход: `function`. Выход: значение объединения прототипа/карты.
/// Зависимости: [`member_at`]. Побочные эффекты: нет.
///
/// # Safety
/// Объект обязан быть валидным JSFunctionWithPrototype; требование безопасности.
pub unsafe fn prototype_or_initial_map(function: Tagged<JSFunctionWithPrototype>) -> Tagged<PrototypeOrInitialMap> {
    // SAFETY: контракт функции — валидный JSFunctionWithPrototype.
    unsafe {
        member_at::<PrototypeOrInitialMap>(
            untagged(function.ptr()),
            K_JS_FUNCTION_WITH_PROTOTYPE_PROTOTYPE_OR_INITIAL_MAP_OFFSET,
        )
        .load()
    }
}

/// Читает prototype_or_initial_map_ с acquire (release-acquire аксессор эталона).
///
/// Вход: `function`. Выход: значение объединения прототипа/карты.
/// Зависимости: [`member_at`]. Побочные эффекты: нет.
///
/// # Safety
/// Объект обязан быть валидным JSFunctionWithPrototype; требование безопасности.
pub unsafe fn prototype_or_initial_map_acquire(
    function: Tagged<JSFunctionWithPrototype>,
) -> Tagged<PrototypeOrInitialMap> {
    // SAFETY: контракт функции — валидный JSFunctionWithPrototype.
    unsafe {
        member_at::<PrototypeOrInitialMap>(
            untagged(function.ptr()),
            K_JS_FUNCTION_WITH_PROTOTYPE_PROTOTYPE_OR_INITIAL_MAP_OFFSET,
        )
        .acquire_load()
    }
}

/// Записывает prototype_or_initial_map_ с барьером.
///
/// Вход: `function`; `value`; `mode`; `barrier`. Выход: нет.
/// Зависимости: [`member_at`]. Побочные эффекты: записывает поле и вызывает барьер.
///
/// # Safety
/// Объект обязан быть валидным JSFunctionWithPrototype; требование безопасности.
pub unsafe fn set_prototype_or_initial_map<B: WriteBarrierHook>(
    function: Tagged<JSFunctionWithPrototype>,
    value: Tagged<PrototypeOrInitialMap>,
    mode: WriteBarrierMode,
    barrier: &mut B,
) {
    // SAFETY: контракт функции — валидный JSFunctionWithPrototype.
    unsafe {
        member_at::<PrototypeOrInitialMap>(
            untagged(function.ptr()),
            K_JS_FUNCTION_WITH_PROTOTYPE_PROTOTYPE_OR_INITIAL_MAP_OFFSET,
        )
        .store_with_barrier(function.unchecked_cast::<HeapObject>(), value, mode, barrier);
    }
}

/// Записывает prototype_or_initial_map_ release-записью с барьером.
///
/// Вход: `function`; `value`; `mode`; `barrier`. Выход: нет.
/// Зависимости: [`member_at`]. Побочные эффекты: записывает поле и вызывает барьер.
///
/// # Safety
/// Объект обязан быть валидным JSFunctionWithPrototype; требование безопасности.
pub unsafe fn set_prototype_or_initial_map_release<B: WriteBarrierHook>(
    function: Tagged<JSFunctionWithPrototype>,
    value: Tagged<PrototypeOrInitialMap>,
    mode: WriteBarrierMode,
    barrier: &mut B,
) {
    // SAFETY: контракт функции — валидный JSFunctionWithPrototype.
    unsafe {
        member_at::<PrototypeOrInitialMap>(
            untagged(function.ptr()),
            K_JS_FUNCTION_WITH_PROTOTYPE_PROTOTYPE_OR_INITIAL_MAP_OFFSET,
        )
        .release_store_with_barrier(function.unchecked_cast::<HeapObject>(), value, mode, barrier);
    }
}

macro_rules! host_tagged_field {
    ($getter:ident, $setter:ident, $host:ty, $ty:ty, $offset:ident) => {
        /// Читает поле обычной загрузкой.
        ///
        /// Вход: `owner`. Выход: значение поля. Зависимости: [`member_at`]. Побочные эффекты: нет.
        ///
        /// # Safety
        /// Объект обязан быть валидным владельцем поля; требование безопасности.
        pub unsafe fn $getter(owner: Tagged<$host>) -> Tagged<$ty> {
            // SAFETY: контракт аксессора — валидный владелец поля.
            unsafe {
                member_at::<$ty>(untagged(owner.ptr()), $offset).load()
            }
        }

        /// Записывает поле с барьером.
        ///
        /// Вход: `owner`; `value`; `mode`; `barrier`. Выход: нет.
        /// Зависимости: [`member_at`]. Побочные эффекты: записывает поле и вызывает барьер.
        ///
        /// # Safety
        /// Объект обязан быть валидным владельцем поля; требование безопасности.
        pub unsafe fn $setter<B: WriteBarrierHook>(
            owner: Tagged<$host>,
            value: Tagged<$ty>,
            mode: WriteBarrierMode,
            barrier: &mut B,
        ) {
            // SAFETY: контракт аксессора — валидный владелец поля.
            unsafe {
                member_at::<$ty>(untagged(owner.ptr()), $offset)
                    .store_with_barrier(owner.unchecked_cast::<HeapObject>(), value, mode, barrier);
            }
        }
    };
}

host_tagged_field!(bound_target_function, set_bound_target_function, JSBoundFunction, JSCallable, K_JS_BOUND_FUNCTION_BOUND_TARGET_FUNCTION_OFFSET);
host_tagged_field!(bound_this, set_bound_this, JSBoundFunction, Object, K_JS_BOUND_FUNCTION_BOUND_THIS_OFFSET);
host_tagged_field!(bound_arguments, set_bound_arguments, JSBoundFunction, FixedArray, K_JS_BOUND_FUNCTION_BOUND_ARGUMENTS_OFFSET);
host_tagged_field!(wrapped_target_function, set_wrapped_target_function, JSWrappedFunction, JSCallable, K_JS_WRAPPED_FUNCTION_WRAPPED_TARGET_FUNCTION_OFFSET);
host_tagged_field!(wrapped_context_of, set_wrapped_context, JSWrappedFunction, NativeContext, K_JS_WRAPPED_FUNCTION_CONTEXT_OFFSET);

#[cfg(test)]
mod tests {
    use super::super::js_function::*;
    use super::super::tagged::{
        Context, FeedbackCell, FixedArray, JSBoundFunction, JSCallable, JSFunction, JSFunctionWithPrototype,
        JSWrappedFunction, NativeContext, Object, PrototypeOrInitialMap, SharedFunctionInfo, Tagged,
    };
    use super::super::tagged_field::{NoWriteBarrier, RecordingBarrier, WriteBarrierMode};

    /// Буферы JSFunctionWithPrototype (64), JSBoundFunction (48), JSWrappedFunction (40).
    #[repr(align(8))]
    struct WithProtoBuffer([u8; 64]);
    #[repr(align(8))]
    struct BoundBuffer([u8; 48]);
    #[repr(align(8))]
    struct WrappedBuffer([u8; 40]);

    /// Проверяет раскладку и аксессоры JSFunction и JSFunctionWithPrototype.
    #[test]
    fn js_function_fields() {
        assert_eq!(K_JS_OBJECT_HEADER_SIZE, 24);
        assert_eq!(K_JS_FUNCTION_DISPATCH_HANDLE_OFFSET, 24);
        assert_eq!(K_JS_FUNCTION_PADDING_OFFSET, 28);
        assert_eq!(K_JS_FUNCTION_SHARED_FUNCTION_INFO_OFFSET, 32);
        assert_eq!(K_JS_FUNCTION_CONTEXT_OFFSET, 40);
        assert_eq!(K_JS_FUNCTION_FEEDBACK_CELL_OFFSET, 48);
        assert_eq!(K_JS_FUNCTION_SIZE, 56);
        assert_eq!(K_JS_FUNCTION_WITH_PROTOTYPE_PROTOTYPE_OR_INITIAL_MAP_OFFSET, 56);
        assert_eq!(K_JS_FUNCTION_WITH_PROTOTYPE_SIZE, 64);
        let mut buf = WithProtoBuffer([0u8; 64]);
        let base = std::ptr::addr_of_mut!(buf.0) as usize;
        let function = Tagged::<JSFunction>::from_heap_address(base);
        let with_proto = Tagged::<JSFunctionWithPrototype>::from_heap_address(base);
        let mut barrier = RecordingBarrier::default();
        // SAFETY: объект внутри валидного выровненного буфера.
        unsafe {
            assert_eq!(dispatch_handle_bits(function), 0);
            set_dispatch_handle_bits(function, 0x5151);
            assert_eq!(dispatch_handle_bits(function), 0x5151);
            assert_eq!(dispatch_handle_bits_acquire(function), 0x5151);
            clear_dispatch_handle(function);
            assert_eq!(dispatch_handle_bits(function), 0);
            set_padding_bits(function, 0x7777);
            assert_eq!(padding_bits(function), 0x7777);
            let sfi = Tagged::<SharedFunctionInfo>::from_raw(0xa101);
            set_shared(function, sfi, WriteBarrierMode::UpdateWriteBarrier, &mut barrier);
            assert_eq!(barrier.calls, 1);
            assert_eq!(shared_of(function), sfi);
            let ctx = Tagged::<Context>::from_raw(0xa102);
            set_context(function, ctx, WriteBarrierMode::SkipWriteBarrier, &mut NoWriteBarrier);
            assert_eq!(context_of(function), ctx);
            assert_eq!(context_relaxed(function), ctx);
            let ctx2 = Tagged::<Context>::from_raw(0xa103);
            set_context_release(function, ctx2, WriteBarrierMode::UpdateWriteBarrier, &mut barrier);
            assert_eq!(context_acquire(function), ctx2);
            let cell = Tagged::<FeedbackCell>::from_raw(0xa104);
            set_raw_feedback_cell(function, cell, WriteBarrierMode::SkipWriteBarrier, &mut NoWriteBarrier);
            assert_eq!(raw_feedback_cell(function), cell);
            let cell2 = Tagged::<FeedbackCell>::from_raw(0xa105);
            set_raw_feedback_cell_release(function, cell2, WriteBarrierMode::SkipWriteBarrier, &mut NoWriteBarrier);
            assert_eq!(raw_feedback_cell_acquire(function), cell2);
            let proto = Tagged::<PrototypeOrInitialMap>::from_raw(0xa106);
            set_prototype_or_initial_map(with_proto, proto, WriteBarrierMode::SkipWriteBarrier, &mut NoWriteBarrier);
            assert_eq!(prototype_or_initial_map(with_proto), proto);
            let proto2 = Tagged::<PrototypeOrInitialMap>::from_raw(0xa107);
            set_prototype_or_initial_map_release(with_proto, proto2, WriteBarrierMode::SkipWriteBarrier, &mut NoWriteBarrier);
            assert_eq!(prototype_or_initial_map_acquire(with_proto), proto2);
        }
    }

    /// Проверяет поля JSBoundFunction и JSWrappedFunction.
    #[test]
    fn js_bound_and_wrapped_function_fields() {
        assert_eq!(K_JS_BOUND_FUNCTION_BOUND_TARGET_FUNCTION_OFFSET, 24);
        assert_eq!(K_JS_BOUND_FUNCTION_BOUND_THIS_OFFSET, 32);
        assert_eq!(K_JS_BOUND_FUNCTION_BOUND_ARGUMENTS_OFFSET, 40);
        assert_eq!(K_JS_BOUND_FUNCTION_SIZE, 48);
        assert_eq!(K_JS_WRAPPED_FUNCTION_WRAPPED_TARGET_FUNCTION_OFFSET, 24);
        assert_eq!(K_JS_WRAPPED_FUNCTION_CONTEXT_OFFSET, 32);
        assert_eq!(K_JS_WRAPPED_FUNCTION_SIZE, 40);
        let mut bound_buf = BoundBuffer([0u8; 48]);
        let mut wrapped_buf = WrappedBuffer([0u8; 40]);
        let bound = Tagged::<JSBoundFunction>::from_heap_address(std::ptr::addr_of_mut!(bound_buf.0) as usize);
        let wrapped = Tagged::<JSWrappedFunction>::from_heap_address(std::ptr::addr_of_mut!(wrapped_buf.0) as usize);
        let mut barrier = RecordingBarrier::default();
        // SAFETY: объекты внутри валидных выровненных буферов.
        unsafe {
            let target = Tagged::<JSCallable>::from_raw(0xb101);
            set_bound_target_function(bound, target, WriteBarrierMode::UpdateWriteBarrier, &mut barrier);
            assert_eq!(barrier.calls, 1);
            assert_eq!(bound_target_function(bound), target);
            let this_value = Tagged::<Object>::from_raw(0xb102);
            set_bound_this(bound, this_value, WriteBarrierMode::SkipWriteBarrier, &mut NoWriteBarrier);
            assert_eq!(bound_this(bound), this_value);
            let args = Tagged::<FixedArray>::from_raw(0xb103);
            set_bound_arguments(bound, args, WriteBarrierMode::SkipWriteBarrier, &mut NoWriteBarrier);
            assert_eq!(bound_arguments(bound), args);
            let wrapped_target = Tagged::<JSCallable>::from_raw(0xb104);
            set_wrapped_target_function(wrapped, wrapped_target, WriteBarrierMode::SkipWriteBarrier, &mut NoWriteBarrier);
            assert_eq!(wrapped_target_function(wrapped), wrapped_target);
            let native_ctx = Tagged::<NativeContext>::from_raw(0xb105);
            set_wrapped_context(wrapped, native_ctx, WriteBarrierMode::UpdateWriteBarrier, &mut barrier);
            assert_eq!(wrapped_context_of(wrapped), native_ctx);
        }
    }
}
