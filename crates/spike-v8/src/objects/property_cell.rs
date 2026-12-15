//! Порт полей `PropertyCell` из `v8/src/objects/property-cell.h` и
//! `property-cell-inl.h` эталона R0 для 64-битной цели.
//!
//! Соответствие имён: `name()`/`set_name` → [`name`]/[`set_name`],
//! `property_details_raw()` → [`property_details_raw`]/
//! [`property_details_raw_acquire`], `set_property_details_raw` →
//! [`set_property_details_raw`]/[`set_property_details_raw_release`],
//! `value()`/`set_value` → [`value`]/[`value_acquire`]/[`set_value`]/
//! [`set_value_release`], `dependent_code()`/`set_dependent_code` →
//! [`dependent_code`]/[`set_dependent_code`]. Раскладка: name @8,
//! property_details_raw (Smi) @16, value @24, dependent_code @32,
//! размер 40. Класс PropertyDetails (обёртка сырого Smi из
//! descriptor-array.h) и переходы Transition/PrepareForAndSetValue —
//! отдельные слои поверх этих полей.

use super::tagged::{DependentCode, HeapObject, Name, Object, PropertyCell, Smi, Tagged, K_HEAP_OBJECT_TAG};
use super::tagged_field::{WriteBarrierHook, WriteBarrierMode};
use super::tagged_member::TaggedMember;

/// Смещение name_ в PropertyCell.
pub const K_PROPERTY_CELL_NAME_OFFSET: usize = 8;
/// Смещение property_details_raw_ в PropertyCell.
pub const K_PROPERTY_CELL_DETAILS_OFFSET: usize = 16;
/// Смещение value_ в PropertyCell.
pub const K_PROPERTY_CELL_VALUE_OFFSET: usize = 24;
/// Смещение dependent_code_ в PropertyCell.
pub const K_PROPERTY_CELL_DEPENDENT_CODE_OFFSET: usize = 32;
/// Размер объекта PropertyCell в байтах.
pub const K_PROPERTY_CELL_SIZE: usize = 40;

/// Адрес объекта без тега.
///
/// Вход: `cell`. Выход: адрес в куче. Зависимости: нет. Побочные эффекты: нет.
const fn cell_address(cell: Tagged<PropertyCell>) -> usize {
    cell.ptr().wrapping_sub(K_HEAP_OBJECT_TAG)
}

/// Ссылка на TaggedMember-поле property-ячейки по смещению.
///
/// Вход: `cell`; `offset`. Выход: ссылка на член поля.
/// Зависимости: [`cell_address`]. Побочные эффекты: нет.
///
/// # Safety
/// Смещение обязано указывать на валидное поле PropertyCell; требование безопасности.
unsafe fn member_at<'a, T>(cell: Tagged<PropertyCell>, offset: usize) -> &'a TaggedMember<T> {
    // SAFETY: контракт помощника — валидное поле PropertyCell по смещению.
    unsafe {
        &*((cell_address(cell) + offset) as *const TaggedMember<T>)
    }
}

/// Читает имя глобального свойства (name() в эталоне).
///
/// Вход: `cell`. Выход: имя.
/// Зависимости: [`member_at`]. Побочные эффекты: нет.
///
/// # Safety
/// Объект обязан быть валидным PropertyCell; требование безопасности.
pub unsafe fn name(cell: Tagged<PropertyCell>) -> Tagged<Name> {
    // SAFETY: контракт функции — валидная property-ячейка.
    unsafe {
        member_at::<Name>(cell, K_PROPERTY_CELL_NAME_OFFSET).load()
    }
}

/// Записывает имя с барьером после записи.
///
/// Вход: `cell`; `value`; `mode`; `barrier`. Выход: нет.
/// Зависимости: [`member_at`]. Побочные эффекты: записывает поле и вызывает барьер.
///
/// # Safety
/// Объект обязан быть валидным PropertyCell; требование безопасности.
pub unsafe fn set_name<B: WriteBarrierHook>(
    cell: Tagged<PropertyCell>,
    value: Tagged<Name>,
    mode: WriteBarrierMode,
    barrier: &mut B,
) {
    // SAFETY: контракт функции — валидная property-ячейка.
    unsafe {
        member_at::<Name>(cell, K_PROPERTY_CELL_NAME_OFFSET)
            .store_with_barrier(cell.unchecked_cast::<HeapObject>(), value, mode, barrier);
    }
}

/// Читает сырые детали свойства обычной загрузкой.
///
/// Вход: `cell`. Выход: Smi деталей.
/// Зависимости: [`member_at`]. Побочные эффекты: нет.
///
/// # Safety
/// Объект обязан быть валидным PropertyCell; требование безопасности.
pub unsafe fn property_details_raw(cell: Tagged<PropertyCell>) -> Tagged<Smi> {
    // SAFETY: контракт функции — валидная property-ячейка.
    unsafe {
        member_at::<Smi>(cell, K_PROPERTY_CELL_DETAILS_OFFSET).load()
    }
}

/// Читает сырые детали свойства с acquire.
///
/// Вход: `cell`. Выход: Smi деталей.
/// Зависимости: [`member_at`]. Побочные эффекты: нет.
///
/// # Safety
/// Объект обязан быть валидным PropertyCell; требование безопасности.
pub unsafe fn property_details_raw_acquire(cell: Tagged<PropertyCell>) -> Tagged<Smi> {
    // SAFETY: контракт функции — валидная property-ячейка.
    unsafe {
        member_at::<Smi>(cell, K_PROPERTY_CELL_DETAILS_OFFSET).acquire_load()
    }
}

/// Записывает сырые детали свойства с барьером.
///
/// Вход: `cell`; `value`; `mode`; `barrier`. Выход: нет.
/// Зависимости: [`member_at`]. Побочные эффекты: записывает поле. Барьер для
/// Smi-поля в эталоне всё равно проходит через TaggedMember (тип поля Smi).
///
/// # Safety
/// Объект обязан быть валидным PropertyCell; требование безопасности.
pub unsafe fn set_property_details_raw<B: WriteBarrierHook>(
    cell: Tagged<PropertyCell>,
    value: Tagged<Smi>,
    mode: WriteBarrierMode,
    barrier: &mut B,
) {
    // SAFETY: контракт функции — валидная property-ячейка.
    unsafe {
        member_at::<Smi>(cell, K_PROPERTY_CELL_DETAILS_OFFSET)
            .store_with_barrier(cell.unchecked_cast::<HeapObject>(), value, mode, barrier);
    }
}

/// Записывает сырые детали свойства с release и барьером.
///
/// Вход: `cell`; `value`; `mode`; `barrier`. Выход: нет.
/// Зависимости: [`member_at`]. Побочные эффекты: записывает поле и вызывает барьер.
///
/// # Safety
/// Объект обязан быть валидным PropertyCell; требование безопасности.
pub unsafe fn set_property_details_raw_release<B: WriteBarrierHook>(
    cell: Tagged<PropertyCell>,
    value: Tagged<Smi>,
    mode: WriteBarrierMode,
    barrier: &mut B,
) {
    // SAFETY: контракт функции — валидная property-ячейка.
    unsafe {
        member_at::<Smi>(cell, K_PROPERTY_CELL_DETAILS_OFFSET)
            .release_store_with_barrier(cell.unchecked_cast::<HeapObject>(), value, mode, barrier);
    }
}

/// Читает значение глобального свойства обычной загрузкой.
///
/// Вход: `cell`. Выход: значение.
/// Зависимости: [`member_at`]. Побочные эффекты: нет.
///
/// # Safety
/// Объект обязан быть валидным PropertyCell; требование безопасности.
pub unsafe fn value(cell: Tagged<PropertyCell>) -> Tagged<Object> {
    // SAFETY: контракт функции — валидная property-ячейка.
    unsafe {
        member_at::<Object>(cell, K_PROPERTY_CELL_VALUE_OFFSET).load()
    }
}

/// Читает значение с acquire (value(AcquireLoadTag) в эталоне).
///
/// Вход: `cell`. Выход: значение.
/// Зависимости: [`member_at`]. Побочные эффекты: нет.
///
/// # Safety
/// Объект обязан быть валидным PropertyCell; требование безопасности.
pub unsafe fn value_acquire(cell: Tagged<PropertyCell>) -> Tagged<Object> {
    // SAFETY: контракт функции — валидная property-ячейка.
    unsafe {
        member_at::<Object>(cell, K_PROPERTY_CELL_VALUE_OFFSET).acquire_load()
    }
}

/// Записывает значение с барьером.
///
/// Вход: `cell`; `value`; `mode`; `barrier`. Выход: нет.
/// Зависимости: [`member_at`]. Побочные эффекты: записывает поле и вызывает барьер.
///
/// # Safety
/// Объект обязан быть валидным PropertyCell; требование безопасности.
pub unsafe fn set_value<B: WriteBarrierHook>(
    cell: Tagged<PropertyCell>,
    value: Tagged<Object>,
    mode: WriteBarrierMode,
    barrier: &mut B,
) {
    // SAFETY: контракт функции — валидная property-ячейка.
    unsafe {
        member_at::<Object>(cell, K_PROPERTY_CELL_VALUE_OFFSET)
            .store_with_barrier(cell.unchecked_cast::<HeapObject>(), value, mode, barrier);
    }
}

/// Записывает значение с release и барьером.
///
/// Вход: `cell`; `value`; `mode`; `barrier`. Выход: нет.
/// Зависимости: [`member_at`]. Побочные эффекты: записывает поле и вызывает барьер.
///
/// # Safety
/// Объект обязан быть валидным PropertyCell; требование безопасности.
pub unsafe fn set_value_release<B: WriteBarrierHook>(
    cell: Tagged<PropertyCell>,
    value: Tagged<Object>,
    mode: WriteBarrierMode,
    barrier: &mut B,
) {
    // SAFETY: контракт функции — валидная property-ячейка.
    unsafe {
        member_at::<Object>(cell, K_PROPERTY_CELL_VALUE_OFFSET)
            .release_store_with_barrier(cell.unchecked_cast::<HeapObject>(), value, mode, barrier);
    }
}

/// Читает зависимый код ячейки.
///
/// Вход: `cell`. Выход: зависимый код.
/// Зависимости: [`member_at`]. Побочные эффекты: нет.
///
/// # Safety
/// Объект обязан быть валидным PropertyCell; требование безопасности.
pub unsafe fn dependent_code(cell: Tagged<PropertyCell>) -> Tagged<DependentCode> {
    // SAFETY: контракт функции — валидная property-ячейка.
    unsafe {
        member_at::<DependentCode>(cell, K_PROPERTY_CELL_DEPENDENT_CODE_OFFSET).load()
    }
}

/// Записывает зависимый код с барьером.
///
/// Вход: `cell`; `value`; `mode`; `barrier`. Выход: нет.
/// Зависимости: [`member_at`]. Побочные эффекты: записывает поле и вызывает барьер.
///
/// # Safety
/// Объект обязан быть валидным PropertyCell; требование безопасности.
pub unsafe fn set_dependent_code<B: WriteBarrierHook>(
    cell: Tagged<PropertyCell>,
    value: Tagged<DependentCode>,
    mode: WriteBarrierMode,
    barrier: &mut B,
) {
    // SAFETY: контракт функции — валидная property-ячейка.
    unsafe {
        member_at::<DependentCode>(cell, K_PROPERTY_CELL_DEPENDENT_CODE_OFFSET)
            .store_with_barrier(cell.unchecked_cast::<HeapObject>(), value, mode, barrier);
    }
}

#[cfg(test)]
mod tests {
    use super::super::property_cell::*;
    use super::super::smi::from_int;
    use super::super::tagged::{DependentCode, Name, Object, PropertyCell, Tagged};
    use super::super::tagged_field::{NoWriteBarrier, RecordingBarrier, WriteBarrierMode};

    /// Выровненный буфер property-ячейки на 40 байтов.
    #[repr(align(8))]
    struct CellBuffer([u8; 40]);

    /// Проверяет поля PropertyCell по смещениям раскладки заголовка.
    #[test]
    fn property_cell_fields() {
        assert_eq!(K_PROPERTY_CELL_NAME_OFFSET, 8);
        assert_eq!(K_PROPERTY_CELL_DETAILS_OFFSET, 16);
        assert_eq!(K_PROPERTY_CELL_VALUE_OFFSET, 24);
        assert_eq!(K_PROPERTY_CELL_DEPENDENT_CODE_OFFSET, 32);
        assert_eq!(K_PROPERTY_CELL_SIZE, 40);
        let mut buf = CellBuffer([0u8; 40]);
        let base = std::ptr::addr_of_mut!(buf.0) as usize;
        let cell = Tagged::<PropertyCell>::from_heap_address(base);
        let mut barrier = RecordingBarrier::default();
        // SAFETY: ячейка внутри валидного выровненного буфера.
        unsafe {
            let name_value = Tagged::<Name>::from_raw(0x2001);
            set_name(cell, name_value, WriteBarrierMode::UpdateWriteBarrier, &mut barrier);
            assert_eq!(barrier.calls, 1);
            assert_eq!(name(cell), name_value);
            set_property_details_raw(cell, from_int(77), WriteBarrierMode::SkipWriteBarrier, &mut NoWriteBarrier);
            assert_eq!(property_details_raw(cell).value(), 77);
            assert_eq!(property_details_raw_acquire(cell).value(), 77);
            let value_value = Tagged::<Object>::from_raw(from_int(5).ptr());
            set_value(cell, value_value, WriteBarrierMode::SkipWriteBarrier, &mut NoWriteBarrier);
            assert_eq!(value(cell), value_value);
            set_value_release(cell, Tagged::<Object>::from_raw(from_int(6).ptr()), WriteBarrierMode::SkipWriteBarrier, &mut NoWriteBarrier);
            assert_eq!(value_acquire(cell).ptr(), from_int(6).ptr());
            let code = Tagged::<DependentCode>::from_heap_address(0x5000);
            set_dependent_code(cell, code, WriteBarrierMode::SkipWriteBarrier, &mut NoWriteBarrier);
            assert_eq!(dependent_code(cell), code);
            assert_eq!(std::ptr::read((base + 8) as *const usize), name_value.ptr());
            assert_eq!(std::ptr::read((base + 16) as *const usize), from_int(77).ptr());
            assert_eq!(std::ptr::read((base + 24) as *const usize), from_int(6).ptr());
            assert_eq!(std::ptr::read((base + 32) as *const usize), code.ptr());
        }
    }
}
