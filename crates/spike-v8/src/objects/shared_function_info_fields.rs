//! Поля SharedFunctionInfo по смещениям раскладки из shared-function-info.h
//! эталона R0 (вынесено из shared_function_info.rs по пределу 600 строк;
//! реэкспорт оттуда).

use super::shared_function_info::{
    K_DONT_ADAPT_ARGUMENTS_SENTINEL, K_JS_ARGC_RECEIVER_SLOTS, K_SFI_AGE_OFFSET, K_SFI_EXPECTED_NOF_PROPERTIES_OFFSET,
    K_SFI_FEEDBACK_SLOT_OFFSET, K_SFI_FLAGS2_OFFSET, K_SFI_FLAGS_OFFSET, K_SFI_FORMAL_PARAMETER_COUNT_OFFSET,
    K_SFI_FUNCTION_LITERAL_ID_OFFSET, K_SFI_FUNCTION_TOKEN_OFFSET_OFFSET, K_SFI_LENGTH_OFFSET,
    K_SFI_NAME_OR_SCOPE_INFO_OFFSET, K_SFI_OUTER_SCOPE_INFO_OFFSET, K_SFI_SCRIPT_OFFSET, K_SFI_TRUSTED_DATA_OFFSET,
    K_SFI_UNTRUSTED_DATA_OFFSET,
};
use super::tagged::{
    HeapObject, NameOrScopeInfo, Object, OuterScopeInfoOrFeedbackMetadata, SharedFunctionInfo, Tagged,
    K_HEAP_OBJECT_TAG,
};
use super::tagged_field::{WriteBarrierHook, WriteBarrierMode};
use super::tagged_member::TaggedMember;
use std::sync::atomic::{AtomicI32, AtomicU16, AtomicU32, Ordering};

/// Адрес объекта без тега.
///
/// Вход: `info`. Выход: адрес в куче. Зависимости: нет. Побочные эффекты: нет.
pub(super) const fn info_address(info: Tagged<SharedFunctionInfo>) -> usize {
    info.ptr().wrapping_sub(K_HEAP_OBJECT_TAG)
}

/// Ссылка на TaggedMember-поле по смещению.
///
/// Вход: `info`; `offset`. Выход: ссылка на член поля.
/// Зависимости: [`info_address`]. Побочные эффекты: нет.
///
/// # Safety
/// Смещение обязано указывать на валидное поле SharedFunctionInfo; требование безопасности.
pub(super) unsafe fn member_at<'a, T>(info: Tagged<SharedFunctionInfo>, offset: usize) -> &'a TaggedMember<T> {
    // SAFETY: контракт помощника — валидное поле SFI по смещению.
    unsafe {
        &*((info_address(info) + offset) as *const TaggedMember<T>)
    }
}

/// Атомарное представление flags_.
///
/// Вход: `info`. Выход: ссылка на AtomicU32 флагов.
/// Зависимости: [`info_address`]. Побочные эффекты: нет.
///
/// # Safety
/// Объект обязан быть валидным SharedFunctionInfo; требование безопасности.
pub(super) unsafe fn flags_atomic<'a>(info: Tagged<SharedFunctionInfo>) -> &'a AtomicU32 {
    // SAFETY: контракт помощника — валидное выровненное поле флагов.
    unsafe {
        &*((info_address(info) + K_SFI_FLAGS_OFFSET) as *const AtomicU32)
    }
}

/// Атомарное представление function_literal_id_.
///
/// Вход: `info`. Выход: ссылка на AtomicI32.
/// Зависимости: [`info_address`]. Побочные эффекты: нет.
///
/// # Safety
/// Объект обязан быть валидным SharedFunctionInfo; требование безопасности.
pub(super) unsafe fn literal_id_atomic<'a>(info: Tagged<SharedFunctionInfo>) -> &'a AtomicI32 {
    // SAFETY: контракт помощника — валидное выровненное поле id.
    unsafe {
        &*((info_address(info) + K_SFI_FUNCTION_LITERAL_ID_OFFSET) as *const AtomicI32)
    }
}

/// Атомарное представление age_.
///
/// Вход: `info`. Выход: ссылка на AtomicU16 возраста.
/// Зависимости: [`info_address`]. Побочные эффекты: нет.
///
/// # Safety
/// Объект обязан быть валидным SharedFunctionInfo; требование безопасности.
pub(super) unsafe fn age_atomic<'a>(info: Tagged<SharedFunctionInfo>) -> &'a AtomicU16 {
    // SAFETY: контракт помощника — валидное выровненное поле возраста.
    unsafe {
        &*((info_address(info) + K_SFI_AGE_OFFSET) as *const AtomicU16)
    }
}

/// Атомарное представление feedback_slot_.
///
/// Вход: `info`. Выход: ссылка на AtomicU16 слота.
/// Зависимости: [`info_address`]. Побочные эффекты: нет.
///
/// # Safety
/// Объект обязан быть валидным SharedFunctionInfo; требование безопасности.
pub(super) unsafe fn feedback_slot_atomic<'a>(info: Tagged<SharedFunctionInfo>) -> &'a AtomicU16 {
    // SAFETY: контракт помощника — валидное выровненное поле слота.
    unsafe {
        &*((info_address(info) + K_SFI_FEEDBACK_SLOT_OFFSET) as *const AtomicU16)
    }
}

/// Сырой указатель на u16 поле по смещению.
///
/// Вход: `info`; `offset`. Выход: указатель на поле.
/// Зависимости: [`info_address`]. Побочные эффекты: нет.
///
/// # Safety
/// Смещение обязано указывать на валидное u16 поле; требование безопасности.
pub(super) unsafe fn u16_ptr_at(info: Tagged<SharedFunctionInfo>, offset: usize) -> *mut u16 {
    (info_address(info) + offset) as *mut u16
}

/// Сырой указатель на u8 поле по смещению.
///
/// Вход: `info`; `offset`. Выход: указатель на поле.
/// Зависимости: [`info_address`]. Побочные эффекты: нет.
///
/// # Safety
/// Смещение обязано указывать на валидное u8 поле; требование безопасности.
pub(super) unsafe fn u8_ptr_at(info: Tagged<SharedFunctionInfo>, offset: usize) -> *mut u8 {
    (info_address(info) + offset) as *mut u8
}

/// Читает сырое слово trusted-слота (без разрешения таблицей песочницы).
///
/// Вход: `info`. Выход: слово слота.
/// Зависимости: [`info_address`]. Побочные эффекты: нет.
///
/// # Safety
/// Объект обязан быть валидным SharedFunctionInfo; требование безопасности.
pub unsafe fn trusted_data_slot_word(info: Tagged<SharedFunctionInfo>) -> u64 {
    // SAFETY: контракт функции — валидный объект, слот на 8 байтов внутри.
    unsafe {
        std::ptr::read((info_address(info) + K_SFI_TRUSTED_DATA_OFFSET) as *const u64)
    }
}

/// Записывает сырое слово trusted-слота.
///
/// Вход: `info`; `word`. Выход: нет.
/// Зависимости: [`info_address`]. Побочные эффекты: записывает слот.
///
/// # Safety
/// Объект обязан быть валидным изменяемым SharedFunctionInfo; требование безопасности.
pub unsafe fn set_trusted_data_slot_word(info: Tagged<SharedFunctionInfo>, word: u64) {
    // SAFETY: контракт функции — валидный изменяемый объект.
    unsafe {
        std::ptr::write((info_address(info) + K_SFI_TRUSTED_DATA_OFFSET) as *mut u64, word);
    }
}

/// Читает untrusted_function_data_ обычной загрузкой.
///
/// Вход: `info`. Выход: значение поля.
/// Зависимости: [`member_at`]. Побочные эффекты: нет.
///
/// # Safety
/// Объект обязан быть валидным SharedFunctionInfo; требование безопасности.
pub unsafe fn untrusted_function_data(info: Tagged<SharedFunctionInfo>) -> Tagged<Object> {
    // SAFETY: контракт функции — валидный SFI.
    unsafe {
        member_at::<Object>(info, K_SFI_UNTRUSTED_DATA_OFFSET).load()
    }
}

/// Записывает untrusted_function_data_ с барьером.
///
/// Вход: `info`; `value`; `mode`; `barrier`. Выход: нет.
/// Зависимости: [`member_at`]. Побочные эффекты: записывает поле и вызывает барьер.
///
/// # Safety
/// Объект обязан быть валидным SharedFunctionInfo; требование безопасности.
pub unsafe fn set_untrusted_function_data<B: WriteBarrierHook>(
    info: Tagged<SharedFunctionInfo>,
    value: Tagged<Object>,
    mode: WriteBarrierMode,
    barrier: &mut B,
) {
    // SAFETY: контракт функции — валидный SFI.
    unsafe {
        member_at::<Object>(info, K_SFI_UNTRUSTED_DATA_OFFSET)
            .store_with_barrier(info.unchecked_cast::<HeapObject>(), value, mode, barrier);
    }
}

/// Читает name_or_scope_info_ обычной загрузкой.
///
/// Вход: `info`. Выход: значение объединения.
/// Зависимости: [`member_at`]. Побочные эффекты: нет.
///
/// # Safety
/// Объект обязан быть валидным SharedFunctionInfo; требование безопасности.
pub unsafe fn name_or_scope_info(info: Tagged<SharedFunctionInfo>) -> Tagged<NameOrScopeInfo> {
    // SAFETY: контракт функции — валидный SFI.
    unsafe {
        member_at::<NameOrScopeInfo>(info, K_SFI_NAME_OR_SCOPE_INFO_OFFSET).load()
    }
}

/// Читает name_or_scope_info_ с acquire (release-acquire аксессор эталона).
///
/// Вход: `info`. Выход: значение объединения.
/// Зависимости: [`member_at`]. Побочные эффекты: нет.
///
/// # Safety
/// Объект обязан быть валидным SharedFunctionInfo; требование безопасности.
pub unsafe fn name_or_scope_info_acquire(info: Tagged<SharedFunctionInfo>) -> Tagged<NameOrScopeInfo> {
    // SAFETY: контракт функции — валидный SFI.
    unsafe {
        member_at::<NameOrScopeInfo>(info, K_SFI_NAME_OR_SCOPE_INFO_OFFSET).acquire_load()
    }
}

/// Записывает name_or_scope_info_ release-записью с барьером.
///
/// Вход: `info`; `value`; `mode`; `barrier`. Выход: нет.
/// Зависимости: [`member_at`]. Побочные эффекты: записывает поле и вызывает барьер.
///
/// # Safety
/// Объект обязан быть валидным SharedFunctionInfo; требование безопасности.
pub unsafe fn set_name_or_scope_info<B: WriteBarrierHook>(
    info: Tagged<SharedFunctionInfo>,
    value: Tagged<NameOrScopeInfo>,
    mode: WriteBarrierMode,
    barrier: &mut B,
) {
    // SAFETY: контракт функции — валидный SFI.
    unsafe {
        member_at::<NameOrScopeInfo>(info, K_SFI_NAME_OR_SCOPE_INFO_OFFSET)
            .release_store_with_barrier(info.unchecked_cast::<HeapObject>(), value, mode, barrier);
    }
}

/// Читает outer_scope_info_or_feedback_metadata_ обычной загрузкой.
///
/// Вход: `info`. Выход: значение объединения.
/// Зависимости: [`member_at`]. Побочные эффекты: нет.
///
/// # Safety
/// Объект обязан быть валидным SharedFunctionInfo; требование безопасности.
pub unsafe fn outer_scope_info_or_feedback_metadata(
    info: Tagged<SharedFunctionInfo>,
) -> Tagged<OuterScopeInfoOrFeedbackMetadata> {
    // SAFETY: контракт функции — валидный SFI.
    unsafe {
        member_at::<OuterScopeInfoOrFeedbackMetadata>(info, K_SFI_OUTER_SCOPE_INFO_OFFSET).load()
    }
}

/// Читает outer_scope_info_or_feedback_metadata_ с acquire.
///
/// Вход: `info`. Выход: значение объединения.
/// Зависимости: [`member_at`]. Побочные эффекты: нет.
///
/// # Safety
/// Объект обязан быть валидным SharedFunctionInfo; требование безопасности.
pub unsafe fn outer_scope_info_or_feedback_metadata_acquire(
    info: Tagged<SharedFunctionInfo>,
) -> Tagged<OuterScopeInfoOrFeedbackMetadata> {
    // SAFETY: контракт функции — валидный SFI.
    unsafe {
        member_at::<OuterScopeInfoOrFeedbackMetadata>(info, K_SFI_OUTER_SCOPE_INFO_OFFSET).acquire_load()
    }
}

/// Записывает outer_scope_info_or_feedback_metadata_ с барьером.
///
/// Вход: `info`; `value`; `mode`; `barrier`. Выход: нет.
/// Зависимости: [`member_at`]. Побочные эффекты: записывает поле и вызывает барьер.
///
/// # Safety
/// Объект обязан быть валидным SharedFunctionInfo; требование безопасности.
pub unsafe fn set_outer_scope_info_or_feedback_metadata<B: WriteBarrierHook>(
    info: Tagged<SharedFunctionInfo>,
    value: Tagged<OuterScopeInfoOrFeedbackMetadata>,
    mode: WriteBarrierMode,
    barrier: &mut B,
) {
    // SAFETY: контракт функции — валидный SFI.
    unsafe {
        member_at::<OuterScopeInfoOrFeedbackMetadata>(info, K_SFI_OUTER_SCOPE_INFO_OFFSET)
            .store_with_barrier(info.unchecked_cast::<HeapObject>(), value, mode, barrier);
    }
}

/// Читает script_ обычной загрузкой как HeapObject.
///
/// Вход: `info`. Выход: скрипт или null-значение поля.
/// Зависимости: [`member_at`]. Побочные эффекты: нет.
///
/// # Safety
/// Объект обязан быть валидным SharedFunctionInfo; требование безопасности.
pub unsafe fn script_of(info: Tagged<SharedFunctionInfo>) -> Tagged<HeapObject> {
    // SAFETY: контракт функции — валидный SFI.
    unsafe {
        member_at::<HeapObject>(info, K_SFI_SCRIPT_OFFSET).load()
    }
}

/// Читает script_ с acquire.
///
/// Вход: `info`. Выход: скрипт.
/// Зависимости: [`member_at`]. Побочные эффекты: нет.
///
/// # Safety
/// Объект обязан быть валидным SharedFunctionInfo; требование безопасности.
pub unsafe fn script_acquire(info: Tagged<SharedFunctionInfo>) -> Tagged<HeapObject> {
    // SAFETY: контракт функции — валидный SFI.
    unsafe {
        member_at::<HeapObject>(info, K_SFI_SCRIPT_OFFSET).acquire_load()
    }
}

/// Записывает script_ release-записью с барьером.
///
/// Вход: `info`; `value`; `mode`; `barrier`. Выход: нет.
/// Зависимости: [`member_at`]. Побочные эффекты: записывает поле и вызывает барьер.
///
/// # Safety
/// Объект обязан быть валидным SharedFunctionInfo; требование безопасности.
pub unsafe fn set_script<B: WriteBarrierHook>(
    info: Tagged<SharedFunctionInfo>,
    value: Tagged<HeapObject>,
    mode: WriteBarrierMode,
    barrier: &mut B,
) {
    // SAFETY: контракт функции — валидный SFI.
    unsafe {
        member_at::<HeapObject>(info, K_SFI_SCRIPT_OFFSET)
            .release_store_with_barrier(info.unchecked_cast::<HeapObject>(), value, mode, barrier);
    }
}

/// Читает raw_script_ как Object тем же слотом (десериализация в эталоне).
///
/// Вход: `info`. Выход: сырое значение слота.
/// Зависимости: [`member_at`]. Побочные эффекты: нет.
///
/// # Safety
/// Объект обязан быть валидным SharedFunctionInfo; требование безопасности.
pub unsafe fn raw_script(info: Tagged<SharedFunctionInfo>) -> Tagged<Object> {
    // SAFETY: контракт функции — валидный SFI.
    unsafe {
        member_at::<Object>(info, K_SFI_SCRIPT_OFFSET).load()
    }
}

/// Записывает raw_script release-записью с барьером.
///
/// Вход: `info`; `value`; `mode`; `barrier`. Выход: нет.
/// Зависимости: [`member_at`]. Побочные эффекты: записывает поле и вызывает барьер.
///
/// # Safety
/// Объект обязан быть валидным SharedFunctionInfo; требование безопасности.
pub unsafe fn set_raw_script<B: WriteBarrierHook>(
    info: Tagged<SharedFunctionInfo>,
    value: Tagged<Object>,
    mode: WriteBarrierMode,
    barrier: &mut B,
) {
    // SAFETY: контракт функции — валидный SFI.
    unsafe {
        member_at::<Object>(info, K_SFI_SCRIPT_OFFSET)
            .release_store_with_barrier(info.unchecked_cast::<HeapObject>(), value, mode, barrier);
    }
}

/// Читает length_ обычной загрузкой u16.
///
/// Вход: `info`. Выход: длина функции в параметрах.
/// Зависимости: [`u16_ptr_at`]. Побочные эффекты: нет.
///
/// # Safety
/// Объект обязан быть валидным SharedFunctionInfo; требование безопасности.
pub unsafe fn length_field(info: Tagged<SharedFunctionInfo>) -> u16 {
    // SAFETY: контракт функции — валидный SFI.
    unsafe {
        std::ptr::read(u16_ptr_at(info, K_SFI_LENGTH_OFFSET))
    }
}

/// Записывает length_ обычной записью u16.
///
/// Вход: `info`; `value`. Выход: нет.
/// Зависимости: [`u16_ptr_at`]. Побочные эффекты: записывает поле.
///
/// # Safety
/// Объект обязан быть валидным изменяемым SharedFunctionInfo; требование безопасности.
pub unsafe fn set_length_field(info: Tagged<SharedFunctionInfo>, value: u16) {
    // SAFETY: контракт функции — валидный изменяемый SFI.
    unsafe {
        std::ptr::write(u16_ptr_at(info, K_SFI_LENGTH_OFFSET), value);
    }
}

/// Читает formal_parameter_count_ обычной загрузкой u16.
///
/// Вход: `info`. Выход: счёт формальных параметров со слотом приёмника.
/// Зависимости: [`u16_ptr_at`]. Побочные эффекты: нет.
///
/// # Safety
/// Объект обязан быть валидным SharedFunctionInfo; требование безопасности.
pub unsafe fn formal_parameter_count(info: Tagged<SharedFunctionInfo>) -> u16 {
    // SAFETY: контракт функции — валидный SFI.
    unsafe {
        std::ptr::read(u16_ptr_at(info, K_SFI_FORMAL_PARAMETER_COUNT_OFFSET))
    }
}

/// Записывает formal_parameter_count_ обычной записью u16.
///
/// Вход: `info`; `value`. Выход: нет.
/// Зависимости: [`u16_ptr_at`]. Побочные эффекты: записывает поле.
///
/// # Safety
/// Объект обязан быть валидным изменяемым SharedFunctionInfo; требование безопасности.
pub unsafe fn set_formal_parameter_count(info: Tagged<SharedFunctionInfo>, value: u16) {
    // SAFETY: контракт функции — валидный изменяемый SFI.
    unsafe {
        std::ptr::write(u16_ptr_at(info, K_SFI_FORMAL_PARAMETER_COUNT_OFFSET), value);
    }
}

/// Внутренний счёт с приёмником равен хранимому полю (inl оригинала).
///
/// Вход: `info`. Выход: formal_parameter_count.
/// Зависимости: [`formal_parameter_count`]. Побочные эффекты: нет.
///
/// # Safety
/// Объект обязан быть валидным SharedFunctionInfo; требование безопасности.
pub unsafe fn internal_formal_parameter_count_with_receiver(info: Tagged<SharedFunctionInfo>) -> u16 {
    // SAFETY: контракт функции — валидный SFI.
    unsafe {
        formal_parameter_count(info)
    }
}

/// Внутренний счёт без приёмника: поле минус слот приёмника, сентинел сохраняется.
///
/// Вход: `info`. Выход: счёт без приёмника.
/// Зависимости: [`formal_parameter_count`]. Побочные эффекты: нет.
///
/// # Safety
/// Объект обязан быть валидным SharedFunctionInfo; требование безопасности.
pub unsafe fn internal_formal_parameter_count_without_receiver(info: Tagged<SharedFunctionInfo>) -> u16 {
    // SAFETY: контракт функции — валидный SFI.
    unsafe {
        let count = formal_parameter_count(info);
        if count == K_DONT_ADAPT_ARGUMENTS_SENTINEL {
            count
        } else {
            count - K_JS_ARGC_RECEIVER_SLOTS
        }
    }
}

/// Записывает внутренний счёт с проверкой слота приёмника (DCHECK оригинала как assert).
///
/// Вход: `info`; `value` не меньше 1. Выход: нет.
/// Зависимости: [`set_formal_parameter_count`]. Побочные эффекты: записывает поле; паника при нарушении.
///
/// # Safety
/// Объект обязан быть валидным изменяемым SharedFunctionInfo; требование безопасности.
pub unsafe fn set_internal_formal_parameter_count(info: Tagged<SharedFunctionInfo>, value: i32) {
    assert!(value >= i32::from(K_JS_ARGC_RECEIVER_SLOTS), "internal formal count обязан включать слот приёмника");
    // SAFETY: контракт функции — валидный изменяемый SFI.
    unsafe {
        set_formal_parameter_count(info, value as u16);
    }
}

/// Помечает функцию неадаптируемой установкой сентинела (DontAdaptArguments).
///
/// Вход: `info`. Выход: нет.
/// Зависимости: [`set_formal_parameter_count`]. Побочные эффекты: записывает поле.
///
/// # Safety
/// Объект обязан быть валидным изменяемым SharedFunctionInfo; требование безопасности.
pub unsafe fn dont_adapt_arguments(info: Tagged<SharedFunctionInfo>) {
    // SAFETY: контракт функции — валидный изменяемый SFI.
    unsafe {
        set_formal_parameter_count(info, K_DONT_ADAPT_ARGUMENTS_SENTINEL);
    }
}

/// Читает function_token_offset_ обычной загрузкой u16.
///
/// Вход: `info`. Выход: смещение токена функции.
/// Зависимости: [`u16_ptr_at`]. Побочные эффекты: нет.
///
/// # Safety
/// Объект обязан быть валидным SharedFunctionInfo; требование безопасности.
pub unsafe fn function_token_offset(info: Tagged<SharedFunctionInfo>) -> u16 {
    // SAFETY: контракт функции — валидный SFI.
    unsafe {
        std::ptr::read(u16_ptr_at(info, K_SFI_FUNCTION_TOKEN_OFFSET_OFFSET))
    }
}

/// Записывает function_token_offset_ обычной записью u16.
///
/// Вход: `info`; `value`. Выход: нет.
/// Зависимости: [`u16_ptr_at`]. Побочные эффекты: записывает поле.
///
/// # Safety
/// Объект обязан быть валидным изменяемым SharedFunctionInfo; требование безопасности.
pub unsafe fn set_function_token_offset(info: Tagged<SharedFunctionInfo>, value: u16) {
    // SAFETY: контракт функции — валидный изменяемый SFI.
    unsafe {
        std::ptr::write(u16_ptr_at(info, K_SFI_FUNCTION_TOKEN_OFFSET_OFFSET), value);
    }
}

/// Читает expected_nof_properties_ обычной загрузкой u8.
///
/// Вход: `info`. Выход: оценка числа свойств.
/// Зависимости: [`u8_ptr_at`]. Побочные эффекты: нет.
///
/// # Safety
/// Объект обязан быть валидным SharedFunctionInfo; требование безопасности.
pub unsafe fn expected_nof_properties(info: Tagged<SharedFunctionInfo>) -> u8 {
    // SAFETY: контракт функции — валидный SFI.
    unsafe {
        std::ptr::read(u8_ptr_at(info, K_SFI_EXPECTED_NOF_PROPERTIES_OFFSET))
    }
}

/// Записывает expected_nof_properties_ обычной записью u8.
///
/// Вход: `info`; `value`. Выход: нет.
/// Зависимости: [`u8_ptr_at`]. Побочные эффекты: записывает поле.
///
/// # Safety
/// Объект обязан быть валидным изменяемым SharedFunctionInfo; требование безопасности.
pub unsafe fn set_expected_nof_properties(info: Tagged<SharedFunctionInfo>, value: u8) {
    // SAFETY: контракт функции — валидный изменяемый SFI.
    unsafe {
        std::ptr::write(u8_ptr_at(info, K_SFI_EXPECTED_NOF_PROPERTIES_OFFSET), value);
    }
}

/// Читает flags2_ обычной загрузкой u8.
///
/// Вход: `info`. Выход: значение flags2.
/// Зависимости: [`u8_ptr_at`]. Побочные эффекты: нет.
///
/// # Safety
/// Объект обязан быть валидным SharedFunctionInfo; требование безопасности.
pub unsafe fn flags2(info: Tagged<SharedFunctionInfo>) -> u8 {
    // SAFETY: контракт функции — валидный SFI.
    unsafe {
        std::ptr::read(u8_ptr_at(info, K_SFI_FLAGS2_OFFSET))
    }
}

/// Записывает flags2_ обычной записью u8.
///
/// Вход: `info`; `value`. Выход: нет.
/// Зависимости: [`u8_ptr_at`]. Побочные эффекты: записывает поле.
///
/// # Safety
/// Объект обязан быть валидным изменяемым SharedFunctionInfo; требование безопасности.
pub unsafe fn set_flags2(info: Tagged<SharedFunctionInfo>, value: u8) {
    // SAFETY: контракт функции — валидный изменяемый SFI.
    unsafe {
        std::ptr::write(u8_ptr_at(info, K_SFI_FLAGS2_OFFSET), value);
    }
}

/// Relaxed-загрузка flags_ (DECL_RELAXED_INT32_ACCESSORS в эталоне).
///
/// Вход: `info`. Выход: слово флагов.
/// Зависимости: [`flags_atomic`]. Побочные эффекты: нет.
///
/// # Safety
/// Объект обязан быть валидным SharedFunctionInfo; требование безопасности.
pub unsafe fn flags_relaxed(info: Tagged<SharedFunctionInfo>) -> u32 {
    // SAFETY: контракт функции — валидный SFI.
    unsafe {
        flags_atomic(info).load(Ordering::Relaxed)
    }
}

/// Relaxed-запись flags_.
///
/// Вход: `info`; `value`. Выход: нет.
/// Зависимости: [`flags_atomic`]. Побочные эффекты: записывает флаги.
///
/// # Safety
/// Объект обязан быть валидным изменяемым SharedFunctionInfo; требование безопасности.
pub unsafe fn set_flags_relaxed(info: Tagged<SharedFunctionInfo>, value: u32) {
    // SAFETY: контракт функции — валидный изменяемый SFI.
    unsafe {
        flags_atomic(info).store(value, Ordering::Relaxed);
    }
}

