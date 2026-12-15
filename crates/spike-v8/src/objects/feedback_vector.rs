//! Порт `FeedbackVector`, `ClosureFeedbackCellArray` и
//! `FeedbackMetadata` из `feedback-vector.h`, `feedback-vector-inl.h`
//! и `feedback-vector.tq` эталона R0 для 64-битной цели.
//!
//! Раскладка FeedbackVector (база HeapObject): length i32 (const)
//! @8, invocation_count i32 @12 (relaxed atomic в эталоне),
//! optional_padding u32 @16, invocation_count_before_stable u8 @20
//! (relaxed), osr_state u8 @21 plain (биты: urgency @0×3,
//! turbofan-osr @3, maglev-osr @4), flags u16 @22 plain
//! (tiering @0, osr_tiering @1, interrupt_budget_reset @2),
//! shared_function_info @24, closure_feedback_cell_array @32,
//! parent_feedback_cell @40, raw_feedback_slots[length]
//! MaybeObject @48 (relaxed load/store эталона). Заголовок 48 байт.
//! ClosureFeedbackCellArray — FixedArrayBase-раскладка (length u32
//! @8, padding @12, элементы FeedbackCell с @16). FeedbackMetadata:
//! slot_count i32 @8, create_closure_slot_count i32 @12, размер 16.
//! SynchronizedGet/Set слотов и tiering-менеджмент — слои
//! синхронизации/исполнения; здесь relaxed-доступы оригинала.


use super::tagged::{
    ClosureFeedbackCellArray, FeedbackCell, FeedbackMetadata, FeedbackVector, HeapObject, MaybeObject,
    SharedFunctionInfo, Tagged, K_HEAP_OBJECT_TAG,
};
use super::tagged_field::{WriteBarrierHook, WriteBarrierMode};
use super::tagged_member::TaggedMember;
pub use super::feedback_vector_flags::*;
use std::sync::atomic::{AtomicI32, AtomicU8, Ordering};

/// Смещение length_ в FeedbackVector.
pub const K_FV_LENGTH_OFFSET: usize = 8;
/// Смещение invocation_count_ в FeedbackVector.
pub const K_FV_INVOCATION_COUNT_OFFSET: usize = 12;
/// Смещение optional_padding_ в FeedbackVector.
pub const K_FV_PADDING_OFFSET: usize = 16;
/// Смещение invocation_count_before_stable_ в FeedbackVector.
pub const K_FV_INVOCATION_COUNT_BEFORE_STABLE_OFFSET: usize = 20;
/// Смещение osr_state_ в FeedbackVector.
pub const K_FV_OSR_STATE_OFFSET: usize = 21;
/// Смещение flags_ в FeedbackVector.
pub const K_FV_FLAGS_OFFSET: usize = 22;
/// Смещение shared_function_info_ в FeedbackVector.
pub const K_FV_SHARED_FUNCTION_INFO_OFFSET: usize = 24;
/// Смещение closure_feedback_cell_array_ в FeedbackVector.
pub const K_FV_CLOSURE_FEEDBACK_CELL_ARRAY_OFFSET: usize = 32;
/// Смещение parent_feedback_cell_ в FeedbackVector.
pub const K_FV_PARENT_FEEDBACK_CELL_OFFSET: usize = 40;
/// Смещение raw_feedback_slots в FeedbackVector.
pub const K_FV_RAW_FEEDBACK_SLOTS_OFFSET: usize = 48;
/// Размер заголовка FeedbackVector (kHeaderSize в эталоне).
pub const K_FV_HEADER_SIZE: usize = 48;
/// Максимальная длина FeedbackVector ((kMaxInt − header) / tagged size).
pub const K_FV_MAX_LENGTH: i32 = (i32::MAX - K_FV_HEADER_SIZE as i32) / 8;
/// Максимальная OSR-urgency (`kMaxOsrUrgency` в feedback-vector.h).
pub const K_MAX_OSR_URGENCY: u32 = 6;
/// Смещение length_ в ClosureFeedbackCellArray.
pub const K_CFCA_LENGTH_OFFSET: usize = 8;
/// Размер заголовка ClosureFeedbackCellArray (FixedArrayBase-раскладка).
pub const K_CFCA_HEADER_SIZE: usize = 16;
/// Смещение slot_count_ в FeedbackMetadata.
pub const K_FMD_SLOT_COUNT_OFFSET: usize = 8;
/// Смещение create_closure_slot_count_ в FeedbackMetadata.
pub const K_FMD_CREATE_CLOSURE_SLOT_COUNT_OFFSET: usize = 12;
/// Размер объекта FeedbackMetadata в байтах.
pub const K_FMD_SIZE: usize = 16;

/// Адрес объекта без тега по тегированному значению.
///
/// Вход: `ptr`. Выход: адрес в куче. Зависимости: нет. Побочные эффекты: нет.
pub(super) const fn untagged(ptr: usize) -> usize {
    ptr.wrapping_sub(K_HEAP_OBJECT_TAG)
}

/// Атомарное представление invocation_count_.
///
/// Вход: `vector`. Выход: ссылка на AtomicI32 счётчика.
/// Зависимости: [`untagged`]. Побочные эффекты: нет.
///
/// # Safety
/// Объект обязан быть валидным FeedbackVector; требование безопасности.
unsafe fn invocation_atomic<'a>(vector: Tagged<FeedbackVector>) -> &'a AtomicI32 {
    // SAFETY: контракт помощника — валидное выровненное поле счётчика.
    unsafe {
        &*((untagged(vector.ptr()) + K_FV_INVOCATION_COUNT_OFFSET) as *const AtomicI32)
    }
}

/// Атомарное представление invocation_count_before_stable_.
///
/// Вход: `vector`. Выход: ссылка на AtomicU8 счётчика.
/// Зависимости: [`untagged`]. Побочные эффекты: нет.
///
/// # Safety
/// Объект обязан быть валидным FeedbackVector; требование безопасности.
unsafe fn before_stable_atomic<'a>(vector: Tagged<FeedbackVector>) -> &'a AtomicU8 {
    // SAFETY: контракт помощника — валидное выровненное поле счётчика.
    unsafe {
        &*((untagged(vector.ptr()) + K_FV_INVOCATION_COUNT_BEFORE_STABLE_OFFSET) as *const AtomicU8)
    }
}

/// Ссылка на TaggedMember-слот FeedbackVector по смещению.
///
/// Вход: `vector`; `offset`. Выход: ссылка на член поля.
/// Зависимости: [`untagged`]. Побочные эффекты: нет.
///
/// # Safety
/// Смещение обязано указывать на валидный слот; требование безопасности.
unsafe fn member_at<'a, T>(vector: Tagged<FeedbackVector>, offset: usize) -> &'a TaggedMember<T> {
    // SAFETY: контракт помощника — валидный слот FeedbackVector.
    unsafe {
        &*((untagged(vector.ptr()) + offset) as *const TaggedMember<T>)
    }
}

/// Читает length_ обычной загрузкой i32.
///
/// Вход: `vector`. Выход: длина вектора слотов.
/// Зависимости: [`untagged`]. Побочные эффекты: нет.
///
/// # Safety
/// Объект обязан быть валидным FeedbackVector; требование безопасности.
pub unsafe fn length_of(vector: Tagged<FeedbackVector>) -> i32 {
    // SAFETY: контракт функции — валидный FeedbackVector.
    unsafe {
        std::ptr::read((untagged(vector.ptr()) + K_FV_LENGTH_OFFSET) as *const i32)
    }
}

/// Записывает length_ обычной записью (аллокационная запись эталона).
///
/// Вход: `vector`; `value`. Выход: нет.
/// Зависимости: [`untagged`]. Побочные эффекты: записывает поле.
///
/// # Safety
/// Объект обязан быть валидным изменяемым FeedbackVector; требование безопасности.
pub unsafe fn set_length_of(vector: Tagged<FeedbackVector>, value: i32) {
    // SAFETY: контракт функции — валидный изменяемый FeedbackVector.
    unsafe {
        std::ptr::write((untagged(vector.ptr()) + K_FV_LENGTH_OFFSET) as *mut i32, value);
    }
}

/// Размер объекта для заданной длины слотов с CHECK-границами эталона
/// (SizeFor: 0 ≤ length ≤ kMaxLength, паника в порте).
///
/// Вход: `length`. Выход: размер в байтах.
/// Зависимости: нет. Побочные эффекты: паника вне диапазона.
pub const fn size_for_length(length: i32) -> i32 {
    assert!(length >= 0 && length <= K_FV_MAX_LENGTH, "длина FeedbackVector вне диапазона");
    K_FV_HEADER_SIZE as i32 + length * 8
}

/// Relaxed-чтение invocation_count_ (inl эталона всегда relaxed).
///
/// Вход: `vector`. Выход: счёт вызовов.
/// Зависимости: [`invocation_atomic`]. Побочные эффекты: нет.
///
/// # Safety
/// Объект обязан быть валидным FeedbackVector; требование безопасности.
pub unsafe fn invocation_count_relaxed(vector: Tagged<FeedbackVector>) -> i32 {
    // SAFETY: контракт функции — валидный FeedbackVector.
    unsafe {
        invocation_atomic(vector).load(Ordering::Relaxed)
    }
}

/// Relaxed-запись invocation_count_.
///
/// Вход: `vector`; `value`. Выход: нет.
/// Зависимости: [`invocation_atomic`]. Побочные эффекты: записывает поле.
///
/// # Safety
/// Объект обязан быть валидным изменяемым FeedbackVector; требование безопасности.
pub unsafe fn set_invocation_count_relaxed(vector: Tagged<FeedbackVector>, value: i32) {
    // SAFETY: контракт функции — валидный изменяемый FeedbackVector.
    unsafe {
        invocation_atomic(vector).store(value, Ordering::Relaxed);
    }
}

/// Relaxed-чтение invocation_count_before_stable_.
///
/// Вход: `vector`. Выход: счёт до стабильного состояния.
/// Зависимости: [`before_stable_atomic`]. Побочные эффекты: нет.
///
/// # Safety
/// Объект обязан быть валидным FeedbackVector; требование безопасности.
pub unsafe fn invocation_count_before_stable_relaxed(vector: Tagged<FeedbackVector>) -> u8 {
    // SAFETY: контракт функции — валидный FeedbackVector.
    unsafe {
        before_stable_atomic(vector).load(Ordering::Relaxed)
    }
}

/// Relaxed-запись invocation_count_before_stable_.
///
/// Вход: `vector`; `value`. Выход: нет.
/// Зависимости: [`before_stable_atomic`]. Побочные эффекты: записывает поле.
///
/// # Safety
/// Объект обязан быть валидным изменяемым FeedbackVector; требование безопасности.
pub unsafe fn set_invocation_count_before_stable_relaxed(vector: Tagged<FeedbackVector>, value: u8) {
    // SAFETY: контракт функции — валидный изменяемый FeedbackVector.
    unsafe {
        before_stable_atomic(vector).store(value, Ordering::Relaxed);
    }
}

/// Читает osr_state_ обычной загрузкой u8.
///
/// Вход: `vector`. Выход: байт OSR-состояния.
/// Зависимости: [`untagged`]. Побочные эффекты: нет.
///
/// # Safety
/// Объект обязан быть валидным FeedbackVector; требование безопасности.
pub unsafe fn osr_state_of(vector: Tagged<FeedbackVector>) -> u8 {
    // SAFETY: контракт функции — валидный FeedbackVector.
    unsafe {
        std::ptr::read((untagged(vector.ptr()) + K_FV_OSR_STATE_OFFSET) as *const u8)
    }
}

/// Записывает osr_state_ обычной записью u8.
///
/// Вход: `vector`; `value`. Выход: нет.
/// Зависимости: [`untagged`]. Побочные эффекты: записывает поле.
///
/// # Safety
/// Объект обязан быть валидным изменяемым FeedbackVector; требование безопасности.
pub unsafe fn set_osr_state_of(vector: Tagged<FeedbackVector>, value: u8) {
    // SAFETY: контракт функции — валидный изменяемый FeedbackVector.
    unsafe {
        std::ptr::write((untagged(vector.ptr()) + K_FV_OSR_STATE_OFFSET) as *mut u8, value);
    }
}

macro_rules! fv_tagged_slot {
    ($getter:ident, $setter:ident, $ty:ty, $offset:ident) => {
        /// Читает слот FeedbackVector обычной загрузкой.
        ///
        /// Вход: `vector`. Выход: значение слота. Зависимости: [`member_at`]. Побочные эффекты: нет.
        ///
        /// # Safety
        /// Объект обязан быть валидным FeedbackVector; требование безопасности.
        pub unsafe fn $getter(vector: Tagged<FeedbackVector>) -> Tagged<$ty> {
            // SAFETY: контракт аксессора — валидный FeedbackVector.
            unsafe {
                member_at::<$ty>(vector, $offset).load()
            }
        }

        /// Записывает слот FeedbackVector с барьером.
        ///
        /// Вход: `vector`; `value`; `mode`; `barrier`. Выход: нет.
        /// Зависимости: [`member_at`]. Побочные эффекты: записывает слот и вызывает барьер.
        ///
        /// # Safety
        /// Объект обязан быть валидным FeedbackVector; требование безопасности.
        pub unsafe fn $setter<B: WriteBarrierHook>(
            vector: Tagged<FeedbackVector>,
            value: Tagged<$ty>,
            mode: WriteBarrierMode,
            barrier: &mut B,
        ) {
            // SAFETY: контракт аксессора — валидный FeedbackVector.
            unsafe {
                member_at::<$ty>(vector, $offset)
                    .store_with_barrier(vector.unchecked_cast::<HeapObject>(), value, mode, barrier);
            }
        }
    };
}

fv_tagged_slot!(shared_function_info_of, set_shared_function_info, SharedFunctionInfo, K_FV_SHARED_FUNCTION_INFO_OFFSET);
fv_tagged_slot!(closure_feedback_cell_array_of, set_closure_feedback_cell_array, ClosureFeedbackCellArray, K_FV_CLOSURE_FEEDBACK_CELL_ARRAY_OFFSET);
fv_tagged_slot!(parent_feedback_cell_of, set_parent_feedback_cell, FeedbackCell, K_FV_PARENT_FEEDBACK_CELL_OFFSET);

/// Проверяет индекс слота против длины (DCHECK_LT оригинала как assert).
///
/// Вход: `vector`; `index`. Выход: нет.
/// Зависимости: [`length_of`]. Побочные эффекты: паника вне длины.
///
/// # Safety
/// Объект обязан быть валидным FeedbackVector; требование безопасности.
unsafe fn assert_slot_in_bounds(vector: Tagged<FeedbackVector>, index: i32) {
    // SAFETY: контракт помощника — валидный FeedbackVector.
    unsafe {
        let length = length_of(vector);
        assert!(index >= 0 && index < length, "индекс feedback-слота вне длины");
    }
}

/// Relaxed-чтение слота обратной связи (raw_feedback_slots эталона).
///
/// Вход: `vector`; `index` меньше длины. Выход: maybe-значение слота.
/// Зависимости: [`assert_slot_in_bounds`], [`member_at`]. Побочные эффекты: паника вне длины.
///
/// # Safety
/// Объект обязан быть валидным FeedbackVector; требование безопасности.
pub unsafe fn raw_feedback_slot_relaxed(vector: Tagged<FeedbackVector>, index: i32) -> Tagged<MaybeObject> {
    // SAFETY: контракт функции — валидный FeedbackVector.
    unsafe {
        assert_slot_in_bounds(vector, index);
        member_at::<MaybeObject>(vector, K_FV_RAW_FEEDBACK_SLOTS_OFFSET + index as usize * 8).relaxed_load()
    }
}

/// Relaxed-запись слота обратной связи с барьером.
///
/// Вход: `vector`; `index` меньше длины; `value`; `mode`; `barrier`. Выход: нет.
/// Зависимости: [`assert_slot_in_bounds`], [`member_at`].
/// Побочные эффекты: записывает слот и вызывает барьер; паника вне длины.
///
/// # Safety
/// Объект обязан быть валидным FeedbackVector; требование безопасности.
pub unsafe fn set_raw_feedback_slot_relaxed<B: WriteBarrierHook>(
    vector: Tagged<FeedbackVector>,
    index: i32,
    value: Tagged<MaybeObject>,
    mode: WriteBarrierMode,
    barrier: &mut B,
) {
    // SAFETY: контракт функции — валидный FeedbackVector.
    unsafe {
        assert_slot_in_bounds(vector, index);
        member_at::<MaybeObject>(vector, K_FV_RAW_FEEDBACK_SLOTS_OFFSET + index as usize * 8)
            .relaxed_store_with_barrier(vector.unchecked_cast::<HeapObject>(), value, mode, barrier);
    }
}

/// Длина ClosureFeedbackCellArray (length u32 базы FixedArrayBase).
///
/// Вход: `array`. Выход: число ячеек.
/// Зависимости: [`untagged`]. Побочные эффекты: нет.
///
/// # Safety
/// Объект обязан быть валидным ClosureFeedbackCellArray; требование безопасности.
pub unsafe fn closure_length_of(array: Tagged<ClosureFeedbackCellArray>) -> u32 {
    // SAFETY: контракт функции — валидный ClosureFeedbackCellArray.
    unsafe {
        std::ptr::read((untagged(array.ptr()) + K_CFCA_LENGTH_OFFSET) as *const u32)
    }
}

/// Читает ячейку ClosureFeedbackCellArray с проверкой границы.
///
/// Вход: `array`; `index` меньше длины. Выход: ячейка.
/// Зависимости: [`closure_length_of`]. Побочные эффекты: паника вне длины.
///
/// # Safety
/// Объект обязан быть валидным ClosureFeedbackCellArray; требование безопасности.
pub unsafe fn closure_get(array: Tagged<ClosureFeedbackCellArray>, index: u32) -> Tagged<FeedbackCell> {
    // SAFETY: контракт функции — валидный ClosureFeedbackCellArray.
    unsafe {
        assert!(index < closure_length_of(array), "индекс ячейки вне длины");
        let member = &*((untagged(array.ptr()) + K_CFCA_HEADER_SIZE + index as usize * 8)
            as *const TaggedMember<FeedbackCell>);
        member.load()
    }
}

/// Записывает ячейку ClosureFeedbackCellArray с барьером и проверкой границы.
///
/// Вход: `array`; `index` меньше длины; `value`; `mode`; `barrier`. Выход: нет.
/// Зависимости: [`closure_length_of`]. Побочные эффекты: записывает слот; паника вне длины.
///
/// # Safety
/// Объект обязан быть валидным ClosureFeedbackCellArray; требование безопасности.
pub unsafe fn closure_set<B: WriteBarrierHook>(
    array: Tagged<ClosureFeedbackCellArray>,
    index: u32,
    value: Tagged<FeedbackCell>,
    mode: WriteBarrierMode,
    barrier: &mut B,
) {
    // SAFETY: контракт функции — валидный ClosureFeedbackCellArray.
    unsafe {
        assert!(index < closure_length_of(array), "индекс ячейки вне длины");
        let member = &*((untagged(array.ptr()) + K_CFCA_HEADER_SIZE + index as usize * 8)
            as *mut TaggedMember<FeedbackCell>);
        member.store_with_barrier(array.unchecked_cast::<HeapObject>(), value, mode, barrier);
    }
}

/// Читает slot_count_ FeedbackMetadata обычной загрузкой i32.
///
/// Вход: `metadata`. Выход: число слотов.
/// Зависимости: [`untagged`]. Побочные эффекты: нет.
///
/// # Safety
/// Объект обязан быть валидным FeedbackMetadata; требование безопасности.
pub unsafe fn slot_count_of(metadata: Tagged<FeedbackMetadata>) -> i32 {
    // SAFETY: контракт функции — валидный FeedbackMetadata.
    unsafe {
        std::ptr::read((untagged(metadata.ptr()) + K_FMD_SLOT_COUNT_OFFSET) as *const i32)
    }
}

/// Записывает slot_count_ обычной записью i32.
///
/// Вход: `metadata`; `value`. Выход: нет.
/// Зависимости: [`untagged`]. Побочные эффекты: записывает поле.
///
/// # Safety
/// Объект обязан быть валидным изменяемым FeedbackMetadata; требование безопасности.
pub unsafe fn set_slot_count(metadata: Tagged<FeedbackMetadata>, value: i32) {
    // SAFETY: контракт функции — валидный изменяемый FeedbackMetadata.
    unsafe {
        std::ptr::write((untagged(metadata.ptr()) + K_FMD_SLOT_COUNT_OFFSET) as *mut i32, value);
    }
}

/// Читает create_closure_slot_count_ FeedbackMetadata.
///
/// Вход: `metadata`. Выход: число слотов создания замыканий.
/// Зависимости: [`untagged`]. Побочные эффекты: нет.
///
/// # Safety
/// Объект обязан быть валидным FeedbackMetadata; требование безопасности.
pub unsafe fn create_closure_slot_count_of(metadata: Tagged<FeedbackMetadata>) -> i32 {
    // SAFETY: контракт функции — валидный FeedbackMetadata.
    unsafe {
        std::ptr::read((untagged(metadata.ptr()) + K_FMD_CREATE_CLOSURE_SLOT_COUNT_OFFSET) as *const i32)
    }
}

/// Записывает create_closure_slot_count_ обычной записью i32.
///
/// Вход: `metadata`; `value`. Выход: нет.
/// Зависимости: [`untagged`]. Побочные эффекты: записывает поле.
///
/// # Safety
/// Объект обязан быть валидным изменяемым FeedbackMetadata; требование безопасности.
pub unsafe fn set_create_closure_slot_count(metadata: Tagged<FeedbackMetadata>, value: i32) {
    // SAFETY: контракт функции — валидный изменяемый FeedbackMetadata.
    unsafe {
        std::ptr::write((untagged(metadata.ptr()) + K_FMD_CREATE_CLOSURE_SLOT_COUNT_OFFSET) as *mut i32, value);
    }
}

#[cfg(test)]
mod tests {
    use super::super::code_kind::CodeKind;
    use super::super::feedback_vector::*;
    use super::super::tagged::{
        ClosureFeedbackCellArray, FeedbackCell, FeedbackMetadata, FeedbackVector, MaybeObject, SharedFunctionInfo,
        Tagged,
    };
    use super::super::tagged_field::{NoWriteBarrier, RecordingBarrier, WriteBarrierMode};

    /// Буферы FeedbackVector (72), ClosureFeedbackCellArray (32), FeedbackMetadata (16).
    #[repr(align(8))]
    struct VectorBuffer([u8; 72]);
    #[repr(align(8))]
    struct ClosureBuffer([u8; 32]);
    #[repr(align(8))]
    struct MetadataBuffer([u8; 16]);

    /// Проверяет раскладку, счётчики, OSR-биты и слоты FeedbackVector.
    #[test]
    fn feedback_vector_fields() {
        assert_eq!(K_FV_LENGTH_OFFSET, 8);
        assert_eq!(K_FV_INVOCATION_COUNT_OFFSET, 12);
        assert_eq!(K_FV_PADDING_OFFSET, 16);
        assert_eq!(K_FV_INVOCATION_COUNT_BEFORE_STABLE_OFFSET, 20);
        assert_eq!(K_FV_OSR_STATE_OFFSET, 21);
        assert_eq!(K_FV_FLAGS_OFFSET, 22);
        assert_eq!(K_FV_SHARED_FUNCTION_INFO_OFFSET, 24);
        assert_eq!(K_FV_CLOSURE_FEEDBACK_CELL_ARRAY_OFFSET, 32);
        assert_eq!(K_FV_PARENT_FEEDBACK_CELL_OFFSET, 40);
        assert_eq!(K_FV_RAW_FEEDBACK_SLOTS_OFFSET, 48);
        assert_eq!(K_FV_HEADER_SIZE, 48);
        assert_eq!(K_FV_MAX_LENGTH, (i32::MAX - 48) / 8);
        assert_eq!(K_MAX_OSR_URGENCY, 6);
        let mut buf = VectorBuffer([0u8; 72]);
        let base = std::ptr::addr_of_mut!(buf.0) as usize;
        let vector = Tagged::<FeedbackVector>::from_heap_address(base);
        let mut barrier = RecordingBarrier::default();
        // SAFETY: объект внутри валидного выровненного буфера.
        unsafe {
            set_length_of(vector, 3);
            assert_eq!(length_of(vector), 3);
            assert_eq!(size_for_length(3), 72);
            set_invocation_count_relaxed(vector, 42);
            assert_eq!(invocation_count_relaxed(vector), 42);
            set_invocation_count_before_stable_relaxed(vector, 7);
            assert_eq!(invocation_count_before_stable_relaxed(vector), 7);
            assert_eq!(osr_urgency_of(vector), 0);
            set_osr_urgency_of(vector, 5);
            assert_eq!(osr_urgency_of(vector), 5);
            assert_eq!(osr_state_of(vector), 5);
            set_maybe_has_osr_code_of(vector, CodeKind::Maglev, true);
            assert!(maybe_has_maglev_osr_code_of(vector));
            assert!(!maybe_has_turbofan_osr_code_of(vector));
            assert!(maybe_has_optimized_osr_code_of(vector));
            set_maybe_has_osr_code_of(vector, CodeKind::TurbofanJs, true);
            assert!(maybe_has_turbofan_osr_code_of(vector));
            reset_osr_urgency_of(vector);
            assert_eq!(osr_urgency_of(vector), 0);
            request_osr_at_next_opportunity_of(vector);
            assert_eq!(osr_urgency_of(vector), 6);
            reset_osr_state_of(vector);
            assert_eq!(osr_state_of(vector), 0);
            assert!(!tiering_in_progress_of(vector));
            set_tiering_in_progress_of(vector, true);
            set_osr_tiering_in_progress_of(vector, true);
            set_interrupt_budget_reset_by_ic_change_of(vector, true);
            assert!(tiering_in_progress_of(vector));
            assert!(osr_tiering_in_progress_of(vector));
            assert!(interrupt_budget_reset_by_ic_change_of(vector));
            assert_eq!(flags_word_of(vector), 0b111);
            set_flags_word_of(vector, 0);
            assert!(!tiering_in_progress_of(vector));
            let sfi = Tagged::<SharedFunctionInfo>::from_raw(0x1101);
            set_shared_function_info(vector, sfi, WriteBarrierMode::UpdateWriteBarrier, &mut barrier);
            assert_eq!(barrier.calls, 1);
            assert_eq!(shared_function_info_of(vector), sfi);
            let closure = Tagged::<ClosureFeedbackCellArray>::from_raw(0x1102);
            set_closure_feedback_cell_array(vector, closure, WriteBarrierMode::SkipWriteBarrier, &mut NoWriteBarrier);
            assert_eq!(closure_feedback_cell_array_of(vector), closure);
            let parent = Tagged::<FeedbackCell>::from_raw(0x1103);
            set_parent_feedback_cell(vector, parent, WriteBarrierMode::SkipWriteBarrier, &mut NoWriteBarrier);
            assert_eq!(parent_feedback_cell_of(vector), parent);
            let slot = Tagged::<MaybeObject>::from_raw(0x1104);
            set_raw_feedback_slot_relaxed(vector, 2, slot, WriteBarrierMode::UpdateWriteBarrier, &mut barrier);
            assert_eq!(raw_feedback_slot_relaxed(vector, 2), slot);
            assert_eq!(std::ptr::read((base + 48 + 16) as *const usize), slot.ptr());
        }
    }

    /// Проверяет элементы ClosureFeedbackCellArray и поля FeedbackMetadata.
    #[test]
    fn closure_array_and_metadata_fields() {
        assert_eq!(K_CFCA_LENGTH_OFFSET, 8);
        assert_eq!(K_CFCA_HEADER_SIZE, 16);
        assert_eq!(K_FMD_SLOT_COUNT_OFFSET, 8);
        assert_eq!(K_FMD_CREATE_CLOSURE_SLOT_COUNT_OFFSET, 12);
        assert_eq!(K_FMD_SIZE, 16);
        let mut closure_buf = ClosureBuffer([0u8; 32]);
        let mut meta_buf = MetadataBuffer([0u8; 16]);
        let closure_base = std::ptr::addr_of_mut!(closure_buf.0) as usize;
        let closure = Tagged::<ClosureFeedbackCellArray>::from_heap_address(closure_base);
        let metadata = Tagged::<FeedbackMetadata>::from_heap_address(std::ptr::addr_of_mut!(meta_buf.0) as usize);
        let mut barrier = RecordingBarrier::default();
        // SAFETY: объекты внутри валидных выровненных буферов.
        unsafe {
            std::ptr::write((closure_base + 8) as *mut u32, 2);
            assert_eq!(closure_length_of(closure), 2);
            let cell = Tagged::<FeedbackCell>::from_raw(0x1201);
            closure_set(closure, 1, cell, WriteBarrierMode::UpdateWriteBarrier, &mut barrier);
            assert_eq!(barrier.calls, 1);
            assert_eq!(closure_get(closure, 1), cell);
            set_slot_count(metadata, 17);
            assert_eq!(slot_count_of(metadata), 17);
            set_create_closure_slot_count(metadata, 4);
            assert_eq!(create_closure_slot_count_of(metadata), 4);
        }
    }

    /// Проверяет панику size_for_length при отрицательной длине.
    #[test]
    #[should_panic]
    fn size_for_negative_length_panics() {
        let _ = size_for_length(-1);
    }
}
