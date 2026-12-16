//! `JSArrayBufferView`, `JSTypedArray` и `JSDataView` из
//! `js-array-buffer.tq` эталона R0 (вынесено из js_array_buffer.rs
//! по пределу 600 строк; реэкспорт оттуда). Раскладки поверх
//! JSAPIObjectWithEmbedderSlots (24): view — buffer @24, bit_field
//! @32, padding @36, raw_byte_offset @40, raw_byte_length @48,
//! заголовок 56; typed array — raw_length @56, external_pointer
//! сырым словом @64, base_pointer @72, заголовок 80; data view —
//! data_pointer сырым словом @56, заголовок 64.

use super::js_array_buffer::{base_pointer_of, untagged, IsBackedByRabBit, IsLengthTrackingBit, K_JABV_BIT_FIELD_OFFSET};
use super::tagged::{JSArrayBufferView, JSTypedArray, Tagged};


/// Читает bit_field_ вида plain-загрузкой u32.
///
/// Вход: `view`. Выход: слово флагов вида.
/// Зависимости: [`untagged`]. Побочные эффекты: нет.
///
/// # Safety
/// Объект обязан быть валидным JSArrayBufferView; требование безопасности.
pub unsafe fn view_bit_field_of(view: Tagged<JSArrayBufferView>) -> u32 {
    // SAFETY: контракт функции — валидный JSArrayBufferView.
    unsafe {
        std::ptr::read((untagged(view.ptr()) + K_JABV_BIT_FIELD_OFFSET) as *const u32)
    }
}

/// Записывает bit_field_ вида plain-записью u32.
///
/// Вход: `view`; `value`. Выход: нет.
/// Зависимости: [`untagged`]. Побочные эффекты: записывает поле.
///
/// # Safety
/// Объект обязан быть валидным изменяемым JSArrayBufferView; требование безопасности.
pub unsafe fn set_view_bit_field(view: Tagged<JSArrayBufferView>, value: u32) {
    // SAFETY: контракт функции — валидный изменяемый JSArrayBufferView.
    unsafe {
        std::ptr::write((untagged(view.ptr()) + K_JABV_BIT_FIELD_OFFSET) as *mut u32, value);
    }
}

macro_rules! jabv_flag {
    ($getter:ident, $setter:ident, $bit:ty) => {
        /// Читает бит bit_field_ вида.
        ///
        /// Вход: `view`. Выход: значение бита. Зависимости: [`view_bit_field_of`]. Побочные эффекты: нет.
        ///
        /// # Safety
        /// Объект обязан быть валидным JSArrayBufferView; требование безопасности.
        pub unsafe fn $getter(view: Tagged<JSArrayBufferView>) -> bool {
            // SAFETY: контракт аксессора — валидный JSArrayBufferView.
            unsafe {
                <$bit>::decode(view_bit_field_of(view))
            }
        }

        /// Записывает бит bit_field_ вида сохранением остальных битов.
        ///
        /// Вход: `view`; `value`. Выход: нет.
        /// Зависимости: [`view_bit_field_of`], [`set_view_bit_field`]. Побочные эффекты: записывает поле.
        ///
        /// # Safety
        /// Объект обязан быть валидным изменяемым JSArrayBufferView; требование безопасности.
        pub unsafe fn $setter(view: Tagged<JSArrayBufferView>, value: bool) {
            // SAFETY: контракт аксессора — валидный изменяемый JSArrayBufferView.
            unsafe {
                set_view_bit_field(view, <$bit>::update(view_bit_field_of(view), value));
            }
        }
    };
}

jabv_flag!(is_length_tracking_of, set_is_length_tracking, IsLengthTrackingBit);
jabv_flag!(is_backed_by_rab_of, set_is_backed_by_rab, IsBackedByRabBit);

/// Переменная ли длина вида: length_tracking или backed_by_rab
/// (IsVariableLengthJSArrayBufferView Torque-макро эталона).
///
/// Вход: `view`. Выход: признак переменной длины.
/// Зависимости: [`is_length_tracking_of`], [`is_backed_by_rab_of`]. Побочные эффекты: нет.
///
/// # Safety
/// Объект обязан быть валидным JSArrayBufferView; требование безопасности.
pub unsafe fn is_variable_length_of(view: Tagged<JSArrayBufferView>) -> bool {
    // SAFETY: контракт функции — валидный JSArrayBufferView.
    unsafe {
        is_length_tracking_of(view) || is_backed_by_rab_of(view)
    }
}

/// На куче ли typed array: base_pointer не равен Smi::zero
/// (is_on_heap эталона; Smi-нуль — адрес 0 в порте тегов).
///
/// Вход: `typed`. Выход: признак on-heap.
/// Зависимости: [`base_pointer_of`]. Побочные эффекты: нет.
///
/// # Safety
/// Объект обязан быть валидным JSTypedArray; требование безопасности.
pub unsafe fn is_on_heap_of(typed: Tagged<JSTypedArray>) -> bool {
    // SAFETY: контракт функции — валидный JSTypedArray.
    unsafe {
        base_pointer_of(typed).ptr() != 0
    }
}

