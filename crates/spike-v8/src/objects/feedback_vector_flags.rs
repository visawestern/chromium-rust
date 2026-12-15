//! Биты OSR-состояния и флагов `FeedbackVector` из `feedback-vector.tq`
//! и `feedback-vector-inl.h` эталона R0 (вынесено из feedback_vector.rs
//! по пределу 600 строк; реэкспорт оттуда).
//!
//! osr_state u8: osr_urgency @0 (3 бита, максимум 6), turbofan-osr @3,
//! maglev-osr @4. flags u16: tiering_in_progress @0,
//! osr_tiering_in_progress @1, interrupt_budget_reset_by_ic_change @2.

use super::code_kind::CodeKind;
use super::feedback_vector::{osr_state_of, set_osr_state_of, untagged, K_FV_FLAGS_OFFSET, K_MAX_OSR_URGENCY};
use super::tagged::{FeedbackVector, Tagged};
use crate::base::bit_field::BitField;

/// Поле osr_urgency в osr_state (сдвиг 0 размер 3).
pub type OsrUrgencyBits = BitField<u32, u8, 0, 3>;
/// Бит maybe_has_turbofan_osr_code в osr_state (сдвиг 3).
pub type MaybeHasTurbofanOsrCodeBit = BitField<bool, u8, 3, 1>;
/// Бит maybe_has_maglev_osr_code в osr_state (сдвиг 4).
pub type MaybeHasMaglevOsrCodeBit = BitField<bool, u8, 4, 1>;
/// Бит tiering_in_progress в flags (сдвиг 0).
pub type TieringInProgressBit = BitField<bool, u16, 0, 1>;
/// Бит osr_tiering_in_progress в flags (сдвиг 1).
pub type OsrTieringInProgressBit = BitField<bool, u16, 1, 1>;
/// Бит interrupt_budget_reset_by_ic_change в flags (сдвиг 2).
pub type InterruptBudgetResetByIcChangeBit = BitField<bool, u16, 2, 1>;

/// OSR-urgency из битового поля osr_state.
///
/// Вход: `vector`. Выход: уровень срочности OSR.
/// Зависимости: [`osr_state_of`]. Побочные эффекты: нет.
///
/// # Safety
/// Объект обязан быть валидным FeedbackVector; требование безопасности.
pub unsafe fn osr_urgency_of(vector: Tagged<FeedbackVector>) -> u32 {
    // SAFETY: контракт функции — валидный FeedbackVector.
    unsafe {
        OsrUrgencyBits::decode(osr_state_of(vector))
    }
}

/// Записывает OSR-urgency с проверкой максимума эталона
/// (DCHECK 0 ≤ urgency ≤ kMaxOsrUrgency как always-active проверка).
///
/// Вход: `vector`; `urgency` не больше 6. Выход: нет.
/// Зависимости: [`osr_state_of`], [`set_osr_state_of`].
/// Побочные эффекты: записывает поле; паника сверх максимума.
///
/// # Safety
/// Объект обязан быть валидным изменяемым FeedbackVector; требование безопасности.
pub unsafe fn set_osr_urgency_of(vector: Tagged<FeedbackVector>, urgency: u32) {
    assert!(urgency <= K_MAX_OSR_URGENCY, "osr urgency сверх максимума");
    // SAFETY: контракт функции — валидный изменяемый FeedbackVector.
    unsafe {
        set_osr_state_of(vector, OsrUrgencyBits::update(osr_state_of(vector), urgency));
    }
}

/// Сбрасывает OSR-urgency в ноль (reset_osr_urgency эталона).
///
/// Вход: `vector`. Выход: нет.
/// Зависимости: [`set_osr_urgency_of`]. Побочные эффекты: записывает поле.
///
/// # Safety
/// Объект обязан быть валидным изменяемым FeedbackVector; требование безопасности.
pub unsafe fn reset_osr_urgency_of(vector: Tagged<FeedbackVector>) {
    // SAFETY: контракт функции — валидный изменяемый FeedbackVector.
    unsafe {
        set_osr_urgency_of(vector, 0);
    }
}

/// Запрашивает OSR при ближайшей возможности (RequestOsrAtNextOpportunity эталона).
///
/// Вход: `vector`. Выход: нет.
/// Зависимости: [`set_osr_urgency_of`]. Побочные эффекты: записывает поле.
///
/// # Safety
/// Объект обязан быть валидным изменяемым FeedbackVector; требование безопасности.
pub unsafe fn request_osr_at_next_opportunity_of(vector: Tagged<FeedbackVector>) {
    // SAFETY: контракт функции — валидный изменяемый FeedbackVector.
    unsafe {
        set_osr_urgency_of(vector, K_MAX_OSR_URGENCY);
    }
}

/// Сбрасывает всё OSR-состояние в ноль (reset_osr_state эталона).
///
/// Вход: `vector`. Выход: нет.
/// Зависимости: [`set_osr_state_of`]. Побочные эффекты: записывает поле.
///
/// # Safety
/// Объект обязан быть валидным изменяемым FeedbackVector; требование безопасности.
pub unsafe fn reset_osr_state_of(vector: Tagged<FeedbackVector>) {
    // SAFETY: контракт функции — валидный изменяемый FeedbackVector.
    unsafe {
        set_osr_state_of(vector, 0);
    }
}

/// Бит наличия TurboFan OSR-кода в osr_state.
///
/// Вход: `vector`. Выход: признак бита.
/// Зависимости: [`osr_state_of`]. Побочные эффекты: нет.
///
/// # Safety
/// Объект обязан быть валидным FeedbackVector; требование безопасности.
pub unsafe fn maybe_has_turbofan_osr_code_of(vector: Tagged<FeedbackVector>) -> bool {
    // SAFETY: контракт функции — валидный FeedbackVector.
    unsafe {
        MaybeHasTurbofanOsrCodeBit::decode(osr_state_of(vector))
    }
}

/// Бит наличия Maglev OSR-кода в osr_state.
///
/// Вход: `vector`. Выход: признак бита.
/// Зависимости: [`osr_state_of`]. Побочные эффекты: нет.
///
/// # Safety
/// Объект обязан быть валидным FeedbackVector; требование безопасности.
pub unsafe fn maybe_has_maglev_osr_code_of(vector: Tagged<FeedbackVector>) -> bool {
    // SAFETY: контракт функции — валидный FeedbackVector.
    unsafe {
        MaybeHasMaglevOsrCodeBit::decode(osr_state_of(vector))
    }
}

/// Есть ли оптимизированный OSR-код любого tier (объединение битов эталона).
///
/// Вход: `vector`. Выход: признак любого бита.
/// Зависимости: [`maybe_has_maglev_osr_code_of`], [`maybe_has_turbofan_osr_code_of`].
/// Побочные эффекты: нет.
///
/// # Safety
/// Объект обязан быть валидным FeedbackVector; требование безопасности.
pub unsafe fn maybe_has_optimized_osr_code_of(vector: Tagged<FeedbackVector>) -> bool {
    // SAFETY: контракт функции — валидный FeedbackVector.
    unsafe {
        maybe_has_maglev_osr_code_of(vector) || maybe_has_turbofan_osr_code_of(vector)
    }
}

/// Устанавливает бит наличия OSR-кода по виду tier
/// (set_maybe_has_optimized_osr_code эталона; CHECK-и флагов
/// maglev_osr/arch — конфигурационный слой и здесь не проверяются).
///
/// Вход: `vector`; `kind` Maglev или TurbofanJs; `value`. Выход: нет.
/// Зависимости: [`osr_state_of`], [`set_osr_state_of`].
/// Побочные эффекты: записывает поле; прочие виды без эффекта.
///
/// # Safety
/// Объект обязан быть валидным изменяемым FeedbackVector; требование безопасности.
pub unsafe fn set_maybe_has_osr_code_of(vector: Tagged<FeedbackVector>, kind: CodeKind, value: bool) {
    // SAFETY: контракт функции — валидный изменяемый FeedbackVector.
    unsafe {
        match kind {
            CodeKind::Maglev => {
                set_osr_state_of(vector, MaybeHasMaglevOsrCodeBit::update(osr_state_of(vector), value));
            }
            CodeKind::TurbofanJs => {
                set_osr_state_of(vector, MaybeHasTurbofanOsrCodeBit::update(osr_state_of(vector), value));
            }
            _ => {}
        }
    }
}

/// Читает flags_ обычной загрузкой u16.
///
/// Вход: `vector`. Выход: слово флагов.
/// Зависимости: [`untagged`]. Побочные эффекты: нет.
///
/// # Safety
/// Объект обязан быть валидным FeedbackVector; требование безопасности.
pub unsafe fn flags_word_of(vector: Tagged<FeedbackVector>) -> u16 {
    // SAFETY: контракт функции — валидный FeedbackVector.
    unsafe {
        std::ptr::read((untagged(vector.ptr()) + K_FV_FLAGS_OFFSET) as *const u16)
    }
}

/// Записывает flags_ обычной записью u16.
///
/// Вход: `vector`; `value`. Выход: нет.
/// Зависимости: [`untagged`]. Побочные эффекты: записывает поле.
///
/// # Safety
/// Объект обязан быть валидным изменяемым FeedbackVector; требование безопасности.
pub unsafe fn set_flags_word_of(vector: Tagged<FeedbackVector>, value: u16) {
    // SAFETY: контракт функции — валидный изменяемый FeedbackVector.
    unsafe {
        std::ptr::write((untagged(vector.ptr()) + K_FV_FLAGS_OFFSET) as *mut u16, value);
    }
}

macro_rules! flag_bit {
    ($getter:ident, $setter:ident, $bit:ty) => {
        /// Читает булев бит flags FeedbackVector.
        ///
        /// Вход: `vector`. Выход: значение бита. Зависимости: [`flags_word_of`]. Побочные эффекты: нет.
        ///
        /// # Safety
        /// Объект обязан быть валидным FeedbackVector; требование безопасности.
        pub unsafe fn $getter(vector: Tagged<FeedbackVector>) -> bool {
            // SAFETY: контракт аксессора — валидный FeedbackVector.
            unsafe {
                <$bit>::decode(flags_word_of(vector))
            }
        }

        /// Записывает булев бит flags сохранением остальных битов.
        ///
        /// Вход: `vector`; `value`. Выход: нет.
        /// Зависимости: [`flags_word_of`], [`set_flags_word_of`]. Побочные эффекты: записывает поле.
        ///
        /// # Safety
        /// Объект обязан быть валидным изменяемым FeedbackVector; требование безопасности.
        pub unsafe fn $setter(vector: Tagged<FeedbackVector>, value: bool) {
            // SAFETY: контракт аксессора — валидный изменяемый FeedbackVector.
            unsafe {
                set_flags_word_of(vector, <$bit>::update(flags_word_of(vector), value));
            }
        }
    };
}

flag_bit!(tiering_in_progress_of, set_tiering_in_progress_of, TieringInProgressBit);
flag_bit!(osr_tiering_in_progress_of, set_osr_tiering_in_progress_of, OsrTieringInProgressBit);
flag_bit!(interrupt_budget_reset_by_ic_change_of, set_interrupt_budget_reset_by_ic_change_of, InterruptBudgetResetByIcChangeBit);

