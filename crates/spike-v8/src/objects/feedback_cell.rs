//! Порт `FeedbackCell` из `feedback-cell.h`, `feedback-cell-inl.h` и
//! `feedback-cell.tq` эталона R0 для 64-битной цели.
//!
//! Раскладка (база Struct — map-слово): value @8 (plain/acquire,
//! запись plain/release), dispatch_handle u32 @16 (relaxed; установка
//! только из null-хендла по DCHECK оригинала, сброс relaxed-очисткой),
//! interrupt_budget i32 @20; размер 24. Разрешение хендла таблицей
//! JS-dispatch — слой sandbox/isolate. reset_feedback_vector и
//! IncrementClosureCount требуют FeedbackVector/корней/Isolate и
//! относятся к следующим слоям.


use super::tagged::{FeedbackCell, FeedbackCellValue, HeapObject, Tagged, K_HEAP_OBJECT_TAG};
use super::tagged_field::{WriteBarrierHook, WriteBarrierMode};
use super::tagged_member::TaggedMember;
use std::sync::atomic::{AtomicU32, Ordering};

/// Смещение value_ в FeedbackCell.
pub const K_FEEDBACK_CELL_VALUE_OFFSET: usize = 8;
/// Смещение dispatch_handle_ в FeedbackCell.
pub const K_FEEDBACK_CELL_DISPATCH_HANDLE_OFFSET: usize = 16;
/// Смещение interrupt_budget_ в FeedbackCell.
pub const K_FEEDBACK_CELL_INTERRUPT_BUDGET_OFFSET: usize = 20;
/// Размер объекта FeedbackCell в байтах.
pub const K_FEEDBACK_CELL_SIZE: usize = 24;
/// Нулевой JS-dispatch хендл (`kNullJSDispatchHandle(0)` в globals.h).
pub const K_NULL_JS_DISPATCH_HANDLE: u32 = 0;

/// Адрес объекта FeedbackCell без тега.
///
/// Вход: `cell`. Выход: адрес в куче. Зависимости: нет. Побочные эффекты: нет.
const fn cell_address(cell: Tagged<FeedbackCell>) -> usize {
    cell.ptr().wrapping_sub(K_HEAP_OBJECT_TAG)
}

/// Ссылка на TaggedMember-поле value_.
///
/// Вход: `cell`. Выход: ссылка на член поля.
/// Зависимости: [`cell_address`]. Побочные эффекты: нет.
///
/// # Safety
/// Объект обязан быть валидным FeedbackCell; требование безопасности.
unsafe fn value_member<'a>(cell: Tagged<FeedbackCell>) -> &'a TaggedMember<FeedbackCellValue> {
    // SAFETY: контракт помощника — валидный FeedbackCell.
    unsafe {
        &*((cell_address(cell) + K_FEEDBACK_CELL_VALUE_OFFSET) as *const TaggedMember<FeedbackCellValue>)
    }
}

/// Атомарное представление dispatch_handle_.
///
/// Вход: `cell`. Выход: ссылка на AtomicU32 хендла.
/// Зависимости: [`cell_address`]. Побочные эффекты: нет.
///
/// # Safety
/// Объект обязан быть валидным FeedbackCell; требование безопасности.
unsafe fn dispatch_atomic<'a>(cell: Tagged<FeedbackCell>) -> &'a AtomicU32 {
    // SAFETY: контракт помощника — валидное выровненное поле хендла.
    unsafe {
        &*((cell_address(cell) + K_FEEDBACK_CELL_DISPATCH_HANDLE_OFFSET) as *const AtomicU32)
    }
}

/// Читает value_ обычной загрузкой.
///
/// Вход: `cell`. Выход: значение ячейки объединением.
/// Зависимости: [`value_member`]. Побочные эффекты: нет.
///
/// # Safety
/// Объект обязан быть валидным FeedbackCell; требование безопасности.
pub unsafe fn value_of(cell: Tagged<FeedbackCell>) -> Tagged<FeedbackCellValue> {
    // SAFETY: контракт функции — валидный FeedbackCell.
    unsafe {
        value_member(cell).load()
    }
}

/// Читает value_ с acquire.
///
/// Вход: `cell`. Выход: значение ячейки объединением.
/// Зависимости: [`value_member`]. Побочные эффекты: нет.
///
/// # Safety
/// Объект обязан быть валидным FeedbackCell; требование безопасности.
pub unsafe fn value_acquire(cell: Tagged<FeedbackCell>) -> Tagged<FeedbackCellValue> {
    // SAFETY: контракт функции — валидный FeedbackCell.
    unsafe {
        value_member(cell).acquire_load()
    }
}

/// Записывает value_ с барьером.
///
/// Вход: `cell`; `value`; `mode`; `barrier`. Выход: нет.
/// Зависимости: [`value_member`]. Побочные эффекты: записывает поле и вызывает барьер.
///
/// # Safety
/// Объект обязан быть валидным FeedbackCell; требование безопасности.
pub unsafe fn set_value<B: WriteBarrierHook>(
    cell: Tagged<FeedbackCell>,
    value: Tagged<FeedbackCellValue>,
    mode: WriteBarrierMode,
    barrier: &mut B,
) {
    // SAFETY: контракт функции — валидный FeedbackCell.
    unsafe {
        value_member(cell).store_with_barrier(cell.unchecked_cast::<HeapObject>(), value, mode, barrier);
    }
}

/// Записывает value_ release-записью с барьером.
///
/// Вход: `cell`; `value`; `mode`; `barrier`. Выход: нет.
/// Зависимости: [`value_member`]. Побочные эффекты: записывает поле и вызывает барьер.
///
/// # Safety
/// Объект обязан быть валидным FeedbackCell; требование безопасности.
pub unsafe fn set_value_release<B: WriteBarrierHook>(
    cell: Tagged<FeedbackCell>,
    value: Tagged<FeedbackCellValue>,
    mode: WriteBarrierMode,
    barrier: &mut B,
) {
    // SAFETY: контракт функции — валидный FeedbackCell.
    unsafe {
        value_member(cell).release_store_with_barrier(cell.unchecked_cast::<HeapObject>(), value, mode, barrier);
    }
}

/// Relaxed-чтение сырых бит dispatch_handle_ (JSDispatchHandle как u32;
/// разрешение таблицей — слой sandbox).
///
/// Вход: `cell`. Выход: биты хендла. Зависимости: [`dispatch_atomic`]. Побочные эффекты: нет.
///
/// # Safety
/// Объект обязан быть валидным FeedbackCell; требование безопасности.
pub unsafe fn dispatch_handle_bits(cell: Tagged<FeedbackCell>) -> u32 {
    // SAFETY: контракт функции — валидный FeedbackCell.
    unsafe {
        dispatch_atomic(cell).load(Ordering::Relaxed)
    }
}

/// Устанавливает dispatch handle только из null-состояния
/// (DCHECK_EQ оригинала как always-active проверка), relaxed-запись.
///
/// Вход: `cell`; `bits`. Выход: нет.
/// Зависимости: [`dispatch_atomic`], [`dispatch_handle_bits`].
/// Побочные эффекты: записывает поле; паника при ненулевом текущем.
///
/// # Safety
/// Объект обязан быть валидным изменяемым FeedbackCell; требование безопасности.
pub unsafe fn set_dispatch_handle_bits(cell: Tagged<FeedbackCell>, bits: u32) {
    // SAFETY: контракт функции — валидный изменяемый FeedbackCell.
    unsafe {
        assert_eq!(
            dispatch_handle_bits(cell),
            K_NULL_JS_DISPATCH_HANDLE,
            "dispatch handle ячейки уже установлен"
        );
        dispatch_atomic(cell).store(bits, Ordering::Relaxed);
    }
}

/// Сбрасывает dispatch handle relaxed-очисткой в null (clear_dispatch_handle эталона).
///
/// Вход: `cell`. Выход: нет. Зависимости: [`dispatch_atomic`]. Побочные эффекты: записывает поле.
///
/// # Safety
/// Объект обязан быть валидным изменяемым FeedbackCell; требование безопасности.
pub unsafe fn clear_dispatch_handle(cell: Tagged<FeedbackCell>) {
    // SAFETY: контракт функции — валидный изменяемый FeedbackCell.
    unsafe {
        dispatch_atomic(cell).store(K_NULL_JS_DISPATCH_HANDLE, Ordering::Relaxed);
    }
}

/// Читает interrupt_budget_ обычной загрузкой i32.
///
/// Вход: `cell`. Выход: бюджет прерываний.
/// Зависимости: [`cell_address`]. Побочные эффекты: нет.
///
/// # Safety
/// Объект обязан быть валидным FeedbackCell; требование безопасности.
pub unsafe fn interrupt_budget(cell: Tagged<FeedbackCell>) -> i32 {
    // SAFETY: контракт функции — валидный FeedbackCell.
    unsafe {
        std::ptr::read((cell_address(cell) + K_FEEDBACK_CELL_INTERRUPT_BUDGET_OFFSET) as *const i32)
    }
}

/// Записывает interrupt_budget_ обычной записью i32.
///
/// Вход: `cell`; `value`. Выход: нет.
/// Зависимости: [`cell_address`]. Побочные эффекты: записывает поле.
///
/// # Safety
/// Объект обязан быть валидным изменяемым FeedbackCell; требование безопасности.
pub unsafe fn set_interrupt_budget(cell: Tagged<FeedbackCell>, value: i32) {
    // SAFETY: контракт функции — валидный изменяемый FeedbackCell.
    unsafe {
        std::ptr::write(
            (cell_address(cell) + K_FEEDBACK_CELL_INTERRUPT_BUDGET_OFFSET) as *mut i32,
            value,
        );
    }
}

/// Сбрасывает interrupt_budget_ в ноль (clear_interrupt_budget эталона).
///
/// Вход: `cell`. Выход: нет. Зависимости: [`set_interrupt_budget`]. Побочные эффекты: записывает поле.
///
/// # Safety
/// Объект обязан быть валидным изменяемым FeedbackCell; требование безопасности.
pub unsafe fn clear_interrupt_budget(cell: Tagged<FeedbackCell>) {
    // SAFETY: контракт функции — валидный изменяемый FeedbackCell.
    unsafe {
        set_interrupt_budget(cell, 0);
    }
}

#[cfg(test)]
mod tests {
    use super::super::feedback_cell::*;
    use super::super::tagged::{FeedbackCell, FeedbackCellValue, Tagged};
    use super::super::tagged_field::{NoWriteBarrier, RecordingBarrier, WriteBarrierMode};

    /// Буфер FeedbackCell на 24 байта.
    #[repr(align(8))]
    struct Buffer([u8; 24]);

    /// Проверяет поля FeedbackCell: value, dispatch handle и interrupt budget.
    #[test]
    fn feedback_cell_fields() {
        assert_eq!(K_FEEDBACK_CELL_VALUE_OFFSET, 8);
        assert_eq!(K_FEEDBACK_CELL_DISPATCH_HANDLE_OFFSET, 16);
        assert_eq!(K_FEEDBACK_CELL_INTERRUPT_BUDGET_OFFSET, 20);
        assert_eq!(K_FEEDBACK_CELL_SIZE, 24);
        assert_eq!(K_NULL_JS_DISPATCH_HANDLE, 0);
        let mut buf = Buffer([0u8; 24]);
        let base = std::ptr::addr_of_mut!(buf.0) as usize;
        let cell = Tagged::<FeedbackCell>::from_heap_address(base);
        let mut barrier = RecordingBarrier::default();
        // SAFETY: объект внутри валидного выровненного буфера.
        unsafe {
            assert_eq!(dispatch_handle_bits(cell), K_NULL_JS_DISPATCH_HANDLE);
            let value = Tagged::<FeedbackCellValue>::from_raw(0x9101);
            set_value(cell, value, WriteBarrierMode::UpdateWriteBarrier, &mut barrier);
            assert_eq!(barrier.calls, 1);
            assert_eq!(value_of(cell), value);
            let value2 = Tagged::<FeedbackCellValue>::from_raw(0x9102);
            set_value_release(cell, value2, WriteBarrierMode::SkipWriteBarrier, &mut NoWriteBarrier);
            assert_eq!(value_acquire(cell), value2);
            set_dispatch_handle_bits(cell, 0x4242);
            assert_eq!(dispatch_handle_bits(cell), 0x4242);
            assert_eq!(std::ptr::read((base + 16) as *const u32), 0x4242);
            clear_dispatch_handle(cell);
            assert_eq!(dispatch_handle_bits(cell), 0);
            set_dispatch_handle_bits(cell, 7);
            assert_eq!(dispatch_handle_bits(cell), 7);
            set_interrupt_budget(cell, -5);
            assert_eq!(interrupt_budget(cell), -5);
            clear_interrupt_budget(cell);
            assert_eq!(interrupt_budget(cell), 0);
        }
    }

    /// Проверяет панику set_dispatch_handle_bits при ненулевом текущем хендле.
    #[test]
    #[should_panic]
    fn set_dispatch_handle_bits_non_null_panics() {
        let mut buf = Buffer([0u8; 24]);
        let cell = Tagged::<FeedbackCell>::from_heap_address(std::ptr::addr_of_mut!(buf.0) as usize);
        // SAFETY: объект валиден; паника ожидаема по DCHECK оригинала.
        unsafe {
            set_dispatch_handle_bits(cell, 1);
            set_dispatch_handle_bits(cell, 2);
        }
    }
}
