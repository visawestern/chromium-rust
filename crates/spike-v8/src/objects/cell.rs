//! Порт `Cell` из `v8/src/objects/cell.h` и `cell-inl.h` эталона R0 для
//! 64-битной цели.
//!
//! Соответствие имён: `maybe_value()` → [`maybe_value`],
//! `maybe_value(RelaxedLoadTag)` → [`maybe_value_relaxed`],
//! `set_maybe_value` → [`set_maybe_value`], strong `value()` → [`value`],
//! `value(RelaxedLoadTag)` → [`value_relaxed`], `set_value` →
//! [`set_value`]. Раскладка: maybe_value_ @8, размер 16. Strong-доступы
//! проверяют, что значение не слабое (DCHECK IsObject оригинала как
//! всегда активный assert порта).

use super::tagged::{Cell, HeapObject, MaybeObject, Object, Tagged, K_HEAP_OBJECT_TAG, K_HEAP_OBJECT_TAG_MASK};
use super::tagged_field::{WriteBarrierHook, WriteBarrierMode};
use super::tagged_member::TaggedMember;

/// Смещение maybe_value_ в Cell.
pub const K_CELL_MAYBE_VALUE_OFFSET: usize = 8;
/// Размер объекта Cell в байтах.
pub const K_CELL_SIZE: usize = 16;

/// Адрес объекта без тега.
///
/// Вход: `cell`. Выход: адрес в куче. Зависимости: нет. Побочные эффекты: нет.
const fn cell_address(cell: Tagged<Cell>) -> usize {
    cell.ptr().wrapping_sub(K_HEAP_OBJECT_TAG)
}

/// Ссылка на поле maybe_value_ ячейки.
///
/// Вход: `cell`. Выход: ссылка на член поля.
/// Зависимости: [`cell_address`]. Побочные эффекты: нет.
///
/// # Safety
/// Объект обязан быть валидным Cell; требование безопасности.
unsafe fn value_member<'a>(cell: Tagged<Cell>) -> &'a TaggedMember<MaybeObject> {
    // SAFETY: контракт помощника — валидное поле Cell по смещению 8.
    unsafe {
        &*((cell_address(cell) + K_CELL_MAYBE_VALUE_OFFSET) as *const TaggedMember<MaybeObject>)
    }
}

/// Проверяет, что значение не является слабой ссылкой (strong-контракт).
///
/// Вход: `value`. Выход: нет; паника при слабом теге.
/// Зависимости: нет. Побочные эффекты: паника при нарушении.
fn assert_strong(value: Tagged<MaybeObject>) {
    assert!(
        value.unchecked_cast::<Object>().is_smi()
            || (value.ptr() & K_HEAP_OBJECT_TAG_MASK) == K_HEAP_OBJECT_TAG,
        "Cell::value требует сильное значение"
    );
}

/// Читает maybe_value обычной загрузкой (maybe_value() в эталоне).
///
/// Вход: `cell`. Выход: возможно слабое значение.
/// Зависимости: [`value_member`]. Побочные эффекты: нет.
///
/// # Safety
/// Объект обязан быть валидным Cell; требование безопасности.
pub unsafe fn maybe_value(cell: Tagged<Cell>) -> Tagged<MaybeObject> {
    // SAFETY: контракт функции — валидная ячейка.
    unsafe {
        value_member(cell).load()
    }
}

/// Читает maybe_value relaxed-загрузкой.
///
/// Вход: `cell`. Выход: возможно слабое значение.
/// Зависимости: [`value_member`]. Побочные эффекты: нет.
///
/// # Safety
/// Объект обязан быть валидным Cell; требование безопасности.
pub unsafe fn maybe_value_relaxed(cell: Tagged<Cell>) -> Tagged<MaybeObject> {
    // SAFETY: контракт функции — валидная ячейка.
    unsafe {
        value_member(cell).relaxed_load()
    }
}

/// Записывает maybe_value с барьером после записи.
///
/// Вход: `cell`; `value`; `mode`; `barrier`. Выход: нет.
/// Зависимости: [`value_member`]. Побочные эффекты: записывает поле и вызывает барьер.
///
/// # Safety
/// Объект обязан быть валидным Cell; требование безопасности.
pub unsafe fn set_maybe_value<B: WriteBarrierHook>(
    cell: Tagged<Cell>,
    value: Tagged<MaybeObject>,
    mode: WriteBarrierMode,
    barrier: &mut B,
) {
    // SAFETY: контракт функции — валидная ячейка.
    unsafe {
        value_member(cell).store_with_barrier(cell.unchecked_cast::<HeapObject>(), value, mode, barrier);
    }
}

/// Читает сильное значение ячейки (value() в эталоне с DCHECK IsObject).
///
/// Вход: `cell`. Выход: значение как Object.
/// Зависимости: [`maybe_value`], [`assert_strong`]. Побочные эффекты: нет.
///
/// # Safety
/// Объект обязан быть валидным Cell с сильным значением; требование безопасности.
pub unsafe fn value(cell: Tagged<Cell>) -> Tagged<Object> {
    // SAFETY: контракт функции — валидная ячейка с сильным значением.
    unsafe {
        let maybe = maybe_value(cell);
        assert_strong(maybe);
        maybe.unchecked_cast()
    }
}

/// Читает сильное значение relaxed-загрузкой.
///
/// Вход: `cell`. Выход: значение как Object.
/// Зависимости: [`maybe_value_relaxed`], [`assert_strong`]. Побочные эффекты: нет.
///
/// # Safety
/// Объект обязан быть валидным Cell с сильным значением; требование безопасности.
pub unsafe fn value_relaxed(cell: Tagged<Cell>) -> Tagged<Object> {
    // SAFETY: контракт функции — валидная ячейка с сильным значением.
    unsafe {
        let maybe = maybe_value_relaxed(cell);
        assert_strong(maybe);
        maybe.unchecked_cast()
    }
}

/// Записывает сильное значение через maybe_value (set_value эталона).
///
/// Вход: `cell`; `value`; `mode`; `barrier`. Выход: нет.
/// Зависимости: [`set_maybe_value`]. Побочные эффекты: записывает поле и вызывает барьер.
///
/// # Safety
/// Объект обязан быть валидным Cell; требование безопасности.
pub unsafe fn set_value<B: WriteBarrierHook>(
    cell: Tagged<Cell>,
    value: Tagged<Object>,
    mode: WriteBarrierMode,
    barrier: &mut B,
) {
    // SAFETY: контракт функции — валидная ячейка.
    unsafe {
        set_maybe_value(cell, value.unchecked_cast(), mode, barrier);
    }
}

#[cfg(test)]
mod tests {
    use super::super::cell::*;
    use super::super::smi::from_int;
    use super::super::tagged::{Cell, MaybeObject, Object, Tagged};
    use super::super::tagged_field::{NoWriteBarrier, RecordingBarrier, WriteBarrierMode};

    /// Выровненный буфер ячейки на 16 байтов.
    #[repr(align(8))]
    struct CellBuffer([u8; 16]);

    /// Проверяет maybe_value/value доступы ячейки и барьер записи.
    #[test]
    fn cell_value_access() {
        assert_eq!(K_CELL_MAYBE_VALUE_OFFSET, 8);
        assert_eq!(K_CELL_SIZE, 16);
        let mut buf = CellBuffer([0u8; 16]);
        let base = std::ptr::addr_of_mut!(buf.0) as usize;
        let cell = Tagged::<Cell>::from_heap_address(base);
        let mut barrier = RecordingBarrier::default();
        // SAFETY: ячейка внутри валидного выровненного буфера.
        unsafe {
            set_maybe_value(cell, Tagged::<MaybeObject>::from_raw(0x1003), WriteBarrierMode::UpdateWriteBarrier, &mut barrier);
            assert_eq!(barrier.calls, 1);
            assert_eq!(maybe_value(cell).ptr(), 0x1003);
            assert_eq!(maybe_value_relaxed(cell).ptr(), 0x1003);
            set_value(cell, Tagged::<Object>::from_raw(from_int(9).ptr()), WriteBarrierMode::SkipWriteBarrier, &mut NoWriteBarrier);
            assert_eq!(value(cell).ptr(), from_int(9).ptr());
            assert_eq!(value_relaxed(cell).ptr(), from_int(9).ptr());
            assert_eq!(std::ptr::read((base + 8) as *const usize), from_int(9).ptr());
        }
    }

    /// Проверяет панику strong-доступа при слабой ссылке.
    #[test]
    #[should_panic]
    fn cell_value_weak_panics() {
        let mut buf = CellBuffer([0u8; 16]);
        let cell = Tagged::<Cell>::from_heap_address(std::ptr::addr_of_mut!(buf.0) as usize);
        // SAFETY: ячейка валидна, но значение слабое — паника ожидаема.
        unsafe {
            set_maybe_value(cell, Tagged::<MaybeObject>::from_raw(0x1003), WriteBarrierMode::SkipWriteBarrier, &mut NoWriteBarrier);
            let _ = value(cell);
        }
    }
}
