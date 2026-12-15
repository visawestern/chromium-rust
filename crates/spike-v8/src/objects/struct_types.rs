//! Порт `Tuple2` и `ClassPositions` из `v8/src/objects/struct.h` и
//! `struct-inl.h` эталона R0 для 64-битной цели.
//!
//! Соответствие имён: Tuple2 → [`value1`]/[`value1_relaxed`]/
//! [`value1_acquire`]/[`set_value1`]/[`set_value1_relaxed`]/
//! [`set_value1_release`] и пара для value2 только plain/relaxed как в
//! заголовке оригинала; ClassPositions → [`start`]/[`set_start`]/
//! [`end`]/[`set_end`] с Smi-хранилищем. Раскладка обоих: база Struct
//! (map-слово) @0, первое поле @8, второе @16, размер 24.

use super::smi::from_int;
use super::tagged::{ClassPositions, HeapObject, Object, Smi, Tagged, Tuple2, K_HEAP_OBJECT_TAG};
use super::tagged_field::{WriteBarrierHook, WriteBarrierMode};
use super::tagged_member::TaggedMember;

/// Смещение value1_ в Tuple2.
pub const K_TUPLE2_VALUE1_OFFSET: usize = 8;
/// Смещение value2_ в Tuple2.
pub const K_TUPLE2_VALUE2_OFFSET: usize = 16;
/// Размер объекта Tuple2 в байтах.
pub const K_TUPLE2_SIZE: usize = 24;
/// Смещение start_ в ClassPositions.
pub const K_CLASS_POSITIONS_START_OFFSET: usize = 8;
/// Смещение end_ в ClassPositions.
pub const K_CLASS_POSITIONS_END_OFFSET: usize = 16;
/// Размер объекта ClassPositions в байтах.
pub const K_CLASS_POSITIONS_SIZE: usize = 24;

/// Адрес tuple без тега.
///
/// Вход: `tuple`. Выход: адрес в куче. Зависимости: нет. Побочные эффекты: нет.
const fn tuple_address(tuple: Tagged<Tuple2>) -> usize {
    tuple.ptr().wrapping_sub(K_HEAP_OBJECT_TAG)
}

/// Адрес позиций без тега.
///
/// Вход: `positions`. Выход: адрес в куче. Зависимости: нет. Побочные эффекты: нет.
const fn positions_address(positions: Tagged<ClassPositions>) -> usize {
    positions.ptr().wrapping_sub(K_HEAP_OBJECT_TAG)
}

/// Ссылка на поле Tuple2 по смещению.
///
/// Вход: `tuple`; `offset`. Выход: ссылка на член поля.
/// Зависимости: [`tuple_address`]. Побочные эффекты: нет.
///
/// # Safety
/// Смещение обязано указывать на валидное поле Tuple2; требование безопасности.
unsafe fn tuple_member_at<'a>(tuple: Tagged<Tuple2>, offset: usize) -> &'a TaggedMember<Object> {
    // SAFETY: контракт помощника — валидное поле Tuple2 по смещению.
    unsafe {
        &*((tuple_address(tuple) + offset) as *const TaggedMember<Object>)
    }
}

/// Ссылка на Smi-поле ClassPositions по смещению.
///
/// Вход: `positions`; `offset`. Выход: ссылка на член поля.
/// Зависимости: [`positions_address`]. Побочные эффекты: нет.
///
/// # Safety
/// Смещение обязано указывать на валидное поле ClassPositions; требование безопасности.
unsafe fn positions_member_at<'a>(positions: Tagged<ClassPositions>, offset: usize) -> &'a TaggedMember<Smi> {
    // SAFETY: контракт помощника — валидное поле ClassPositions по смещению.
    unsafe {
        &*((positions_address(positions) + offset) as *const TaggedMember<Smi>)
    }
}

/// Читает value1 обычной загрузкой (value1() в эталоне).
///
/// Вход: `tuple`. Выход: первое значение.
/// Зависимости: [`tuple_member_at`]. Побочные эффекты: нет.
///
/// # Safety
/// Объект обязан быть валидным Tuple2; требование безопасности.
pub unsafe fn value1(tuple: Tagged<Tuple2>) -> Tagged<Object> {
    // SAFETY: контракт функции — валидный tuple.
    unsafe {
        tuple_member_at(tuple, K_TUPLE2_VALUE1_OFFSET).load()
    }
}

/// Читает value1 relaxed-загрузкой.
///
/// Вход: `tuple`. Выход: первое значение.
/// Зависимости: [`tuple_member_at`]. Побочные эффекты: нет.
///
/// # Safety
/// Объект обязан быть валидным Tuple2; требование безопасности.
pub unsafe fn value1_relaxed(tuple: Tagged<Tuple2>) -> Tagged<Object> {
    // SAFETY: контракт функции — валидный tuple.
    unsafe {
        tuple_member_at(tuple, K_TUPLE2_VALUE1_OFFSET).relaxed_load()
    }
}

/// Читает value1 с acquire.
///
/// Вход: `tuple`. Выход: первое значение.
/// Зависимости: [`tuple_member_at`]. Побочные эффекты: нет.
///
/// # Safety
/// Объект обязан быть валидным Tuple2; требование безопасности.
pub unsafe fn value1_acquire(tuple: Tagged<Tuple2>) -> Tagged<Object> {
    // SAFETY: контракт функции — валидный tuple.
    unsafe {
        tuple_member_at(tuple, K_TUPLE2_VALUE1_OFFSET).acquire_load()
    }
}

/// Записывает value1 с барьером (plain store оригинала).
///
/// Вход: `tuple`; `value`; `mode`; `barrier`. Выход: нет.
/// Зависимости: [`tuple_member_at`]. Побочные эффекты: записывает поле и вызывает барьер.
///
/// # Safety
/// Объект обязан быть валидным Tuple2; требование безопасности.
pub unsafe fn set_value1<B: WriteBarrierHook>(
    tuple: Tagged<Tuple2>,
    value: Tagged<Object>,
    mode: WriteBarrierMode,
    barrier: &mut B,
) {
    // SAFETY: контракт функции — валидный tuple.
    unsafe {
        tuple_member_at(tuple, K_TUPLE2_VALUE1_OFFSET)
            .store_with_barrier(tuple.unchecked_cast::<HeapObject>(), value, mode, barrier);
    }
}

/// Записывает value1 relaxed-записью с барьером.
///
/// Вход: `tuple`; `value`; `mode`; `barrier`. Выход: нет.
/// Зависимости: [`tuple_member_at`]. Побочные эффекты: записывает поле и вызывает барьер.
///
/// # Safety
/// Объект обязан быть валидным Tuple2; требование безопасности.
pub unsafe fn set_value1_relaxed<B: WriteBarrierHook>(
    tuple: Tagged<Tuple2>,
    value: Tagged<Object>,
    mode: WriteBarrierMode,
    barrier: &mut B,
) {
    // SAFETY: контракт функции — валидный tuple.
    unsafe {
        tuple_member_at(tuple, K_TUPLE2_VALUE1_OFFSET)
            .relaxed_store_with_barrier(tuple.unchecked_cast::<HeapObject>(), value, mode, barrier);
    }
}

/// Записывает value1 release-записью с барьером.
///
/// Вход: `tuple`; `value`; `mode`; `barrier`. Выход: нет.
/// Зависимости: [`tuple_member_at`]. Побочные эффекты: записывает поле и вызывает барьер.
///
/// # Safety
/// Объект обязан быть валидным Tuple2; требование безопасности.
pub unsafe fn set_value1_release<B: WriteBarrierHook>(
    tuple: Tagged<Tuple2>,
    value: Tagged<Object>,
    mode: WriteBarrierMode,
    barrier: &mut B,
) {
    // SAFETY: контракт функции — валидный tuple.
    unsafe {
        tuple_member_at(tuple, K_TUPLE2_VALUE1_OFFSET)
            .release_store_with_barrier(tuple.unchecked_cast::<HeapObject>(), value, mode, barrier);
    }
}

/// Читает value2 обычной загрузкой (value2() в эталоне).
///
/// Вход: `tuple`. Выход: второе значение.
/// Зависимости: [`tuple_member_at`]. Побочные эффекты: нет.
///
/// # Safety
/// Объект обязан быть валидным Tuple2; требование безопасности.
pub unsafe fn value2(tuple: Tagged<Tuple2>) -> Tagged<Object> {
    // SAFETY: контракт функции — валидный tuple.
    unsafe {
        tuple_member_at(tuple, K_TUPLE2_VALUE2_OFFSET).load()
    }
}

/// Читает value2 relaxed-загрузкой.
///
/// Вход: `tuple`. Выход: второе значение.
/// Зависимости: [`tuple_member_at`]. Побочные эффекты: нет.
///
/// # Safety
/// Объект обязан быть валидным Tuple2; требование безопасности.
pub unsafe fn value2_relaxed(tuple: Tagged<Tuple2>) -> Tagged<Object> {
    // SAFETY: контракт функции — валидный tuple.
    unsafe {
        tuple_member_at(tuple, K_TUPLE2_VALUE2_OFFSET).relaxed_load()
    }
}

/// Записывает value2 с барьером (plain store оригинала).
///
/// Вход: `tuple`; `value`; `mode`; `barrier`. Выход: нет.
/// Зависимости: [`tuple_member_at`]. Побочные эффекты: записывает поле и вызывает барьер.
///
/// # Safety
/// Объект обязан быть валидным Tuple2; требование безопасности.
pub unsafe fn set_value2<B: WriteBarrierHook>(
    tuple: Tagged<Tuple2>,
    value: Tagged<Object>,
    mode: WriteBarrierMode,
    barrier: &mut B,
) {
    // SAFETY: контракт функции — валидный tuple.
    unsafe {
        tuple_member_at(tuple, K_TUPLE2_VALUE2_OFFSET)
            .store_with_barrier(tuple.unchecked_cast::<HeapObject>(), value, mode, barrier);
    }
}

/// Записывает value2 relaxed-записью с барьером.
///
/// Вход: `tuple`; `value`; `mode`; `barrier`. Выход: нет.
/// Зависимости: [`tuple_member_at`]. Побочные эффекты: записывает поле и вызывает барьер.
///
/// # Safety
/// Объект обязан быть валидным Tuple2; требование безопасности.
pub unsafe fn set_value2_relaxed<B: WriteBarrierHook>(
    tuple: Tagged<Tuple2>,
    value: Tagged<Object>,
    mode: WriteBarrierMode,
    barrier: &mut B,
) {
    // SAFETY: контракт функции — валидный tuple.
    unsafe {
        tuple_member_at(tuple, K_TUPLE2_VALUE2_OFFSET)
            .relaxed_store_with_barrier(tuple.unchecked_cast::<HeapObject>(), value, mode, barrier);
    }
}

/// Читает start_ как значение Smi (start() в эталоне).
///
/// Вход: `positions`. Выход: значение начала.
/// Зависимости: [`positions_member_at`]. Побочные эффекты: нет.
///
/// # Safety
/// Объект обязан быть валидным ClassPositions; требование безопасности.
pub unsafe fn start(positions: Tagged<ClassPositions>) -> i32 {
    // SAFETY: контракт функции — валидные позиции.
    unsafe {
        positions_member_at(positions, K_CLASS_POSITIONS_START_OFFSET).load().value()
    }
}

/// Записывает start_ как Smi plain-записью (set_start в эталоне без барьера).
///
/// Вход: `positions`; `value`. Выход: нет.
/// Зависимости: [`positions_member_at`], [`from_int`]. Побочные эффекты: записывает поле.
///
/// # Safety
/// Объект обязан быть валидным изменяемым ClassPositions; требование безопасности.
pub unsafe fn set_start(positions: Tagged<ClassPositions>, value: i32) {
    // SAFETY: контракт функции — валидные изменяемые позиции.
    unsafe {
        positions_member_at(positions, K_CLASS_POSITIONS_START_OFFSET)
            .store_no_write_barrier(from_int(value));
    }
}

/// Читает end_ как значение Smi (end() в эталоне).
///
/// Вход: `positions`. Выход: значение конца.
/// Зависимости: [`positions_member_at`]. Побочные эффекты: нет.
///
/// # Safety
/// Объект обязан быть валидным ClassPositions; требование безопасности.
pub unsafe fn end(positions: Tagged<ClassPositions>) -> i32 {
    // SAFETY: контракт функции — валидные позиции.
    unsafe {
        positions_member_at(positions, K_CLASS_POSITIONS_END_OFFSET).load().value()
    }
}

/// Записывает end_ как Smi plain-записью (set_end в эталоне без барьера).
///
/// Вход: `positions`; `value`. Выход: нет.
/// Зависимости: [`positions_member_at`], [`from_int`]. Побочные эффекты: записывает поле.
///
/// # Safety
/// Объект обязан быть валидным изменяемым ClassPositions; требование безопасности.
pub unsafe fn set_end(positions: Tagged<ClassPositions>, value: i32) {
    // SAFETY: контракт функции — валидные изменяемые позиции.
    unsafe {
        positions_member_at(positions, K_CLASS_POSITIONS_END_OFFSET)
            .store_no_write_barrier(from_int(value));
    }
}

#[cfg(test)]
mod tests {
    use super::super::smi::from_int;
    use super::super::struct_types::*;
    use super::super::tagged::{ClassPositions, Object, Tagged, Tuple2};
    use super::super::tagged_field::{NoWriteBarrier, RecordingBarrier, WriteBarrierMode};

    /// Выровненные буферы пары и позиций класса на 24 байта.
    #[repr(align(8))]
    struct PairBuffer([u8; 24]);

    /// Проверяет Tuple2 доступы всеми порядками оригинала.
    #[test]
    fn tuple2_values_and_orders() {
        assert_eq!(K_TUPLE2_VALUE1_OFFSET, 8);
        assert_eq!(K_TUPLE2_VALUE2_OFFSET, 16);
        assert_eq!(K_TUPLE2_SIZE, 24);
        let mut buf = PairBuffer([0u8; 24]);
        let base = std::ptr::addr_of_mut!(buf.0) as usize;
        let tuple = Tagged::<Tuple2>::from_heap_address(base);
        let mut barrier = RecordingBarrier::default();
        // SAFETY: объект внутри валидного выровненного буфера.
        unsafe {
            set_value1(tuple, Tagged::<Object>::from_raw(from_int(1).ptr()), WriteBarrierMode::UpdateWriteBarrier, &mut barrier);
            assert_eq!(barrier.calls, 1);
            assert_eq!(value1(tuple).ptr(), from_int(1).ptr());
            set_value1_relaxed(tuple, Tagged::<Object>::from_raw(from_int(2).ptr()), WriteBarrierMode::SkipWriteBarrier, &mut NoWriteBarrier);
            assert_eq!(value1_relaxed(tuple).ptr(), from_int(2).ptr());
            assert_eq!(value1_acquire(tuple).ptr(), from_int(2).ptr());
            set_value1_release(tuple, Tagged::<Object>::from_raw(from_int(3).ptr()), WriteBarrierMode::SkipWriteBarrier, &mut NoWriteBarrier);
            assert_eq!(value1(tuple).ptr(), from_int(3).ptr());
            set_value2(tuple, Tagged::<Object>::from_raw(from_int(4).ptr()), WriteBarrierMode::SkipWriteBarrier, &mut NoWriteBarrier);
            assert_eq!(value2(tuple).ptr(), from_int(4).ptr());
            set_value2_relaxed(tuple, Tagged::<Object>::from_raw(from_int(5).ptr()), WriteBarrierMode::SkipWriteBarrier, &mut NoWriteBarrier);
            assert_eq!(value2_relaxed(tuple).ptr(), from_int(5).ptr());
            assert_eq!(std::ptr::read((base + 8) as *const usize), from_int(3).ptr());
            assert_eq!(std::ptr::read((base + 16) as *const usize), from_int(5).ptr());
        }
    }

    /// Проверяет ClassPositions Smi-поля start/end.
    #[test]
    fn class_positions_smi_fields() {
        assert_eq!(K_CLASS_POSITIONS_START_OFFSET, 8);
        assert_eq!(K_CLASS_POSITIONS_END_OFFSET, 16);
        assert_eq!(K_CLASS_POSITIONS_SIZE, 24);
        let mut buf = PairBuffer([0u8; 24]);
        let base = std::ptr::addr_of_mut!(buf.0) as usize;
        let positions = Tagged::<ClassPositions>::from_heap_address(base);
        // SAFETY: объект внутри валидного выровненного буфера.
        unsafe {
            set_start(positions, -12);
            set_end(positions, 345);
            assert_eq!(start(positions), -12);
            assert_eq!(end(positions), 345);
            assert_eq!(std::ptr::read((base + 8) as *const usize), from_int(-12).ptr());
            assert_eq!(std::ptr::read((base + 16) as *const usize), from_int(345).ptr());
        }
    }
}
