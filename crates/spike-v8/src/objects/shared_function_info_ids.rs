//! Поля идентификации SharedFunctionInfo из shared-function-info.h
//! эталона R0: literal id, unique id, age и feedback slot
//! (вынесено из shared_function_info.rs по пределу 600 строк; реэкспорт оттуда).

use super::shared_function_info::K_SFI_UNIQUE_ID_OFFSET;
use super::shared_function_info_fields::{age_atomic, feedback_slot_atomic, info_address, literal_id_atomic};
use super::tagged::{SharedFunctionInfo, Tagged};
use std::sync::atomic::Ordering;

/// Relaxed-чтение function_literal_id_.
///
/// Вход: `info`. Выход: id литерала функции.
/// Зависимости: [`literal_id_atomic`]. Побочные эффекты: нет.
///
/// # Safety
/// Объект обязан быть валидным SharedFunctionInfo; требование безопасности.
pub unsafe fn function_literal_id(info: Tagged<SharedFunctionInfo>) -> i32 {
    // SAFETY: контракт функции — валидный SFI.
    unsafe {
        literal_id_atomic(info).load(Ordering::Relaxed)
    }
}

/// Relaxed-запись function_literal_id_.
///
/// Вход: `info`; `value`. Выход: нет.
/// Зависимости: [`literal_id_atomic`]. Побочные эффекты: записывает поле.
///
/// # Safety
/// Объект обязан быть валидным изменяемым SharedFunctionInfo; требование безопасности.
pub unsafe fn set_function_literal_id(info: Tagged<SharedFunctionInfo>, value: i32) {
    // SAFETY: контракт функции — валидный изменяемый SFI.
    unsafe {
        literal_id_atomic(info).store(value, Ordering::Relaxed);
    }
}

/// Читает unique_id_ обычной загрузкой i32.
///
/// Вход: `info`. Выход: уникальный id.
/// Зависимости: [`info_address`]. Побочные эффекты: нет.
///
/// # Safety
/// Объект обязан быть валидным SharedFunctionInfo; требование безопасности.
pub unsafe fn unique_id(info: Tagged<SharedFunctionInfo>) -> i32 {
    // SAFETY: контракт функции — валидный SFI.
    unsafe {
        std::ptr::read((info_address(info) + K_SFI_UNIQUE_ID_OFFSET) as *const i32)
    }
}

/// Записывает unique_id_ обычной записью i32.
///
/// Вход: `info`; `value`. Выход: нет.
/// Зависимости: [`info_address`]. Побочные эффекты: записывает поле.
///
/// # Safety
/// Объект обязан быть валидным изменяемым SharedFunctionInfo; требование безопасности.
pub unsafe fn set_unique_id(info: Tagged<SharedFunctionInfo>, value: i32) {
    // SAFETY: контракт функции — валидный изменяемый SFI.
    unsafe {
        std::ptr::write((info_address(info) + K_SFI_UNIQUE_ID_OFFSET) as *mut i32, value);
    }
}

/// Relaxed-чтение age_.
///
/// Вход: `info`. Выход: возраст.
/// Зависимости: [`age_atomic`]. Побочные эффекты: нет.
///
/// # Safety
/// Объект обязан быть валидным SharedFunctionInfo; требование безопасности.
pub unsafe fn age(info: Tagged<SharedFunctionInfo>) -> u16 {
    // SAFETY: контракт функции — валидный SFI.
    unsafe {
        age_atomic(info).load(Ordering::Relaxed)
    }
}

/// Relaxed-запись age_.
///
/// Вход: `info`; `value`. Выход: нет.
/// Зависимости: [`age_atomic`]. Побочные эффекты: записывает поле.
///
/// # Safety
/// Объект обязан быть валидным изменяемым SharedFunctionInfo; требование безопасности.
pub unsafe fn set_age(info: Tagged<SharedFunctionInfo>, value: u16) {
    // SAFETY: контракт функции — валидный изменяемый SFI.
    unsafe {
        age_atomic(info).store(value, Ordering::Relaxed);
    }
}

/// CAS возраста с возвратом прежнего фактического значения
/// (CompareExchangeAge эталона: expected обновляется на входе, здесь
/// возвращается фактическое прежнее).
///
/// Вход: `info`; `expected`; `new`. Выход: прежнее значение поля.
/// Зависимости: [`age_atomic`]. Побочные эффекты: возможная запись.
///
/// # Safety
/// Объект обязан быть валидным SharedFunctionInfo; требование безопасности.
pub unsafe fn compare_exchange_age(info: Tagged<SharedFunctionInfo>, expected: u16, new: u16) -> u16 {
    // SAFETY: контракт функции — валидный SFI.
    unsafe {
        age_atomic(info)
            .compare_exchange(expected, new, Ordering::Relaxed, Ordering::Relaxed)
            .unwrap_or_else(|actual| actual)
    }
}

/// Relaxed-чтение feedback_slot_.
///
/// Вход: `info`. Выход: слот обратной связи.
/// Зависимости: [`feedback_slot_atomic`]. Побочные эффекты: нет.
///
/// # Safety
/// Объект обязан быть валидным SharedFunctionInfo; требование безопасности.
pub unsafe fn feedback_slot(info: Tagged<SharedFunctionInfo>) -> u16 {
    // SAFETY: контракт функции — валидный SFI.
    unsafe {
        feedback_slot_atomic(info).load(Ordering::Relaxed)
    }
}

/// Relaxed-запись feedback_slot_.
///
/// Вход: `info`; `value`. Выход: нет.
/// Зависимости: [`feedback_slot_atomic`]. Побочные эффекты: записывает поле.
///
/// # Safety
/// Объект обязан быть валидным изменяемым SharedFunctionInfo; требование безопасности.
pub unsafe fn set_feedback_slot(info: Tagged<SharedFunctionInfo>, value: u16) {
    // SAFETY: контракт функции — валидный изменяемый SFI.
    unsafe {
        feedback_slot_atomic(info).store(value, Ordering::Relaxed);
    }
}

