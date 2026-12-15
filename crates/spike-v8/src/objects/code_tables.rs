//! Таблицы positions у `Code` из `code-inl.h` эталона R0: общий слот
//! source_position_table / bytecode_offset_table @16 с проверками
//! вида оригинала (вынесено из code.rs по пределу 600 строк;
//! реэкспорт оттуда). Типизированные TrustedByteArray-getter-ы
//! возвращают слот как Object — приведение относится к слою
//! доверенных массивов.

use super::code::{kind_of, position_table_of, set_position_table};
use super::code_kind::{code_kind_may_lack_source_position_table, code_kind_uses_bytecode_offset_table};
use super::tagged::{Code, Object, Tagged};
use super::tagged_field::{WriteBarrierHook, WriteBarrierMode};

/// Непуст ли position-таблица (сравнение с Smi::zero эталона).
///
/// Вход: `code`. Выход: признак непустоты. Зависимости: [`position_table_of`]. Побочные эффекты: нет.
///
/// # Safety
/// Объект обязан быть валидным Code; требование безопасности.
pub unsafe fn has_source_position_table_or_bytecode_offset_table(code: Tagged<Code>) -> bool {
    // SAFETY: контракт функции — валидный Code.
    unsafe {
        position_table_of(code).ptr() != 0
    }
}

/// Непуст ли таблица исходных позиций: слот непуст и вид не Baseline
/// (has_source_position_table эталона с DCHECK_IMPLIES как проверкой).
///
/// Вход: `code`. Выход: признак таблицы позиций.
/// Зависимости: [`has_source_position_table_or_bytecode_offset_table`], [`kind_of`].
/// Побочные эффекты: паника при нарушении инварианта оригинала.
///
/// # Safety
/// Объект обязан быть валидным Code; требование безопасности.
pub unsafe fn has_source_position_table(code: Tagged<Code>) -> bool {
    // SAFETY: контракт функции — валидный Code.
    unsafe {
        let kind = kind_of(code);
        let has_table = has_source_position_table_or_bytecode_offset_table(code)
            && !code_kind_uses_bytecode_offset_table(kind);
        assert!(
            code_kind_may_lack_source_position_table(kind) || has_table,
            "вид без права отсутствовать обязан иметь таблицу позиций"
        );
        has_table
    }
}

/// Непуст ли таблица смещений байткода: слот непуст и вид Baseline эталона.
///
/// Вход: `code`. Выход: признак таблицы. Зависимости: [`has_source_position_table_or_bytecode_offset_table`], [`kind_of`]. Побочные эффекты: нет.
///
/// # Safety
/// Объект обязан быть валидным Code; требование безопасности.
pub unsafe fn has_bytecode_offset_table(code: Tagged<Code>) -> bool {
    // SAFETY: контракт функции — валидный Code.
    unsafe {
        has_source_position_table_or_bytecode_offset_table(code)
            && code_kind_uses_bytecode_offset_table(kind_of(code))
    }
}

/// Читает таблицу исходных позиций с проверкой наличия (DCHECK эталона).
///
/// Вход: `code`. Выход: слот как Object. Зависимости: [`has_source_position_table`], [`position_table_of`].
/// Побочные эффекты: паника без таблицы позиций.
///
/// # Safety
/// Объект обязан быть валидным Code; требование безопасности.
pub unsafe fn source_position_table_of(code: Tagged<Code>) -> Tagged<Object> {
    // SAFETY: контракт функции — валидный Code.
    unsafe {
        assert!(has_source_position_table(code), "таблица исходных позиций отсутствует");
        position_table_of(code)
    }
}

/// Записывает таблицу исходных позиций (DCHECK: вид не Baseline эталона).
///
/// Вход: `code`; `value`; `mode`; `barrier`. Выход: нет.
/// Зависимости: [`kind_of`], [`set_position_table`]. Побочные эффекты: записывает слот; паника для Baseline.
///
/// # Safety
/// Объект обязан быть валидным Code; требование безопасности.
pub unsafe fn set_source_position_table<B: WriteBarrierHook>(
    code: Tagged<Code>,
    value: Tagged<Object>,
    mode: WriteBarrierMode,
    barrier: &mut B,
) {
    // SAFETY: контракт функции — валидный Code.
    unsafe {
        assert!(
            !code_kind_uses_bytecode_offset_table(kind_of(code)),
            "таблица позиций не пишется для Baseline"
        );
        set_position_table(code, value, mode, barrier);
    }
}

/// Читает таблицу смещений байткода с проверкой наличия (DCHECK эталона).
///
/// Вход: `code`. Выход: слот как Object. Зависимости: [`has_bytecode_offset_table`], [`position_table_of`].
/// Побочные эффекты: паника без таблицы смещений.
///
/// # Safety
/// Объект обязан быть валидным Code; требование безопасности.
pub unsafe fn bytecode_offset_table_of(code: Tagged<Code>) -> Tagged<Object> {
    // SAFETY: контракт функции — валидный Code.
    unsafe {
        assert!(has_bytecode_offset_table(code), "таблица смещений байткода отсутствует");
        position_table_of(code)
    }
}

/// Записывает таблицу смещений байткода (DCHECK: вид Baseline эталона).
///
/// Вход: `code`; `value`; `mode`; `barrier`. Выход: нет.
/// Зависимости: [`kind_of`], [`set_position_table`]. Побочные эффекты: записывает слот; паника вне Baseline.
///
/// # Safety
/// Объект обязан быть валидным Code; требование безопасности.
pub unsafe fn set_bytecode_offset_table<B: WriteBarrierHook>(
    code: Tagged<Code>,
    value: Tagged<Object>,
    mode: WriteBarrierMode,
    barrier: &mut B,
) {
    // SAFETY: контракт функции — валидный Code.
    unsafe {
        assert!(
            code_kind_uses_bytecode_offset_table(kind_of(code)),
            "таблица смещений пишется только для Baseline"
        );
        set_position_table(code, value, mode, barrier);
    }
}

/// Очищает position-таблицу в пустое значение (store Smi::zero эталона).
///
/// Вход: `code`. Выход: нет. Зависимости: [`member_at`]. Побочные эффекты: записывает слот.
///
/// # Safety
/// Объект обязан быть валидным изменяемым Code; требование безопасности.
pub unsafe fn clear_source_position_table_and_bytecode_offset_table(code: Tagged<Code>) {
    // SAFETY: контракт функции — валидный изменяемый Code.
    unsafe {
        set_position_table(code, Tagged::default(), WriteBarrierMode::SkipWriteBarrier, &mut super::tagged_field::NoWriteBarrier);
    }
}

