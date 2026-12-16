//! Порт `WasmTypeInfo` и `WasmNull` из `wasm/wasm-objects.h` и
//! `wasm-objects-inl.h` эталона R0 для 64-битной цели.
//!
//! Раскладка WasmTypeInfo (база HeapObject): canonical_type u32 @8,
//! canonical_element_type u32 @12, supertypes_length Smi @16,
//! supertypes Object[length] с @24 (kSupertypesOffset = заголовок).
//! Доступы plain по inl эталона с барьером на записи слотов.
//! WasmNull в целевой схеме без static roots имеет размер
//! sizeof(HeapObject) = 8 и собственных полей не несёт.
//! Декодирование CanonicalValueType/CanonicalTypeIndex из сырого
//! битового поля — слой типов Wasm.


use super::smi::from_int;
use super::tagged::{HeapObject, Object, Smi, Tagged, WasmTypeInfo, K_HEAP_OBJECT_TAG};
use super::tagged_field::{WriteBarrierHook, WriteBarrierMode};
use super::tagged_member::TaggedMember;

/// Смещение canonical_type_ в WasmTypeInfo.
pub const K_WTI_CANONICAL_TYPE_OFFSET: usize = 8;
/// Смещение canonical_element_type_ в WasmTypeInfo.
pub const K_WTI_CANONICAL_ELEMENT_TYPE_OFFSET: usize = 12;
/// Смещение supertypes_length_ в WasmTypeInfo.
pub const K_WTI_SUPERTYPES_LENGTH_OFFSET: usize = 16;
/// Смещение supertypes в WasmTypeInfo (kSupertypesOffset в эталоне).
pub const K_WTI_SUPERTYPES_OFFSET: usize = 24;
/// Размер заголовка WasmTypeInfo (kHeaderSize в эталоне).
pub const K_WASM_TYPE_INFO_HEADER_SIZE: usize = 24;
/// Размер WasmNull без static roots (sizeof(HeapObject) в эталоне).
pub const K_WASM_NULL_SIZE: usize = 8;

/// Адрес объекта WasmTypeInfo без тега.
///
/// Вход: `info`. Выход: адрес в куче. Зависимости: нет. Побочные эффекты: нет.
const fn info_address(info: Tagged<WasmTypeInfo>) -> usize {
    info.ptr().wrapping_sub(K_HEAP_OBJECT_TAG)
}

/// Ссылка на TaggedMember-слот по смещению.
///
/// Вход: `info`; `offset`. Выход: ссылка на член поля.
/// Зависимости: [`info_address`]. Побочные эффекты: нет.
///
/// # Safety
/// Смещение обязано указывать на валидный слот; требование безопасности.
unsafe fn member_at<'a, T>(info: Tagged<WasmTypeInfo>, offset: usize) -> &'a TaggedMember<T> {
    // SAFETY: контракт помощника — валидный слот WasmTypeInfo.
    unsafe {
        &*((info_address(info) + offset) as *const TaggedMember<T>)
    }
}

/// Читает canonical_type_ обычной загрузкой u32.
///
/// Вход: `info`. Выход: сырое каноническое значение типа.
/// Зависимости: [`info_address`]. Побочные эффекты: нет.
///
/// # Safety
/// Объект обязан быть валидным WasmTypeInfo; требование безопасности.
pub unsafe fn canonical_type_of(info: Tagged<WasmTypeInfo>) -> u32 {
    // SAFETY: контракт функции — валидный WasmTypeInfo.
    unsafe {
        std::ptr::read((info_address(info) + K_WTI_CANONICAL_TYPE_OFFSET) as *const u32)
    }
}

/// Записывает canonical_type_ обычной записью u32.
///
/// Вход: `info`; `value`. Выход: нет.
/// Зависимости: [`info_address`]. Побочные эффекты: записывает поле.
///
/// # Safety
/// Объект обязан быть валидным изменяемым WasmTypeInfo; требование безопасности.
pub unsafe fn set_canonical_type_of(info: Tagged<WasmTypeInfo>, value: u32) {
    // SAFETY: контракт функции — валидный изменяемый WasmTypeInfo.
    unsafe {
        std::ptr::write((info_address(info) + K_WTI_CANONICAL_TYPE_OFFSET) as *mut u32, value);
    }
}

/// Читает canonical_element_type_ обычной загрузкой u32.
///
/// Вход: `info`. Выход: сырой канонический тип элемента.
/// Зависимости: [`info_address`]. Побочные эффекты: нет.
///
/// # Safety
/// Объект обязан быть валидным WasmTypeInfo; требование безопасности.
pub unsafe fn canonical_element_type_of(info: Tagged<WasmTypeInfo>) -> u32 {
    // SAFETY: контракт функции — валидный WasmTypeInfo.
    unsafe {
        std::ptr::read((info_address(info) + K_WTI_CANONICAL_ELEMENT_TYPE_OFFSET) as *const u32)
    }
}

/// Записывает canonical_element_type_ обычной записью u32.
///
/// Вход: `info`; `value`. Выход: нет.
/// Зависимости: [`info_address`]. Побочные эффекты: записывает поле.
///
/// # Safety
/// Объект обязан быть валидным изменяемым WasmTypeInfo; требование безопасности.
pub unsafe fn set_canonical_element_type_of(info: Tagged<WasmTypeInfo>, value: u32) {
    // SAFETY: контракт функции — валидный изменяемый WasmTypeInfo.
    unsafe {
        std::ptr::write((info_address(info) + K_WTI_CANONICAL_ELEMENT_TYPE_OFFSET) as *mut u32, value);
    }
}

/// Читает supertypes_length_ как Smi int.
///
/// Вход: `info`. Выход: число supertypes.
/// Зависимости: [`member_at`]. Побочные эффекты: нет.
///
/// # Safety
/// Объект обязан быть валидным WasmTypeInfo; требование безопасности.
pub unsafe fn supertypes_length_of(info: Tagged<WasmTypeInfo>) -> i32 {
    // SAFETY: контракт функции — валидный WasmTypeInfo.
    unsafe {
        member_at::<Smi>(info, K_WTI_SUPERTYPES_LENGTH_OFFSET).load().value()
    }
}

/// Записывает supertypes_length_ Smi без барьера.
///
/// Вход: `info`; `value`. Выход: нет.
/// Зависимости: [`member_at`]. Побочные эффекты: записывает слот.
///
/// # Safety
/// Объект обязан быть валидным изменяемым WasmTypeInfo; требование безопасности.
pub unsafe fn set_supertypes_length_of(info: Tagged<WasmTypeInfo>, value: i32) {
    // SAFETY: контракт функции — валидный изменяемый WasmTypeInfo.
    unsafe {
        member_at::<Smi>(info, K_WTI_SUPERTYPES_LENGTH_OFFSET).store_no_write_barrier(from_int(value));
    }
}

/// Ссылка на supertype-слот с проверкой длины (DCHECK_lt эталона как assert).
///
/// Вход: `info`; `index` меньше supertypes_length. Выход: ссылка на слот.
/// Зависимости: [`member_at`], [`supertypes_length_of`]. Побочные эффекты: паника вне длины.
///
/// # Safety
/// Объект обязан быть валидным WasmTypeInfo; требование безопасности.
unsafe fn supertype_member<'a>(info: Tagged<WasmTypeInfo>, index: u32) -> &'a TaggedMember<Object> {
    // SAFETY: контракт помощника — валидный WasmTypeInfo.
    unsafe {
        assert!(index < supertypes_length_of(info) as u32, "индекс supertype вне длины");
        member_at(info, K_WTI_SUPERTYPES_OFFSET + index as usize * 8)
    }
}

/// Читает supertype по индексу обычной загрузкой.
///
/// Вход: `info`; `index` меньше длины. Выход: элемент supertypes.
/// Зависимости: [`supertype_member`]. Побочные эффекты: паника вне длины.
///
/// # Safety
/// Объект обязан быть валидным WasmTypeInfo; требование безопасности.
pub unsafe fn supertypes_of(info: Tagged<WasmTypeInfo>, index: u32) -> Tagged<Object> {
    // SAFETY: контракт функции — валидный WasmTypeInfo.
    unsafe {
        supertype_member(info, index).load()
    }
}

/// Записывает supertype с барьером.
///
/// Вход: `info`; `index` меньше длины; `value`; `mode`; `barrier`. Выход: нет.
/// Зависимости: [`supertype_member`]. Побочные эффекты: записывает слот; паника вне длины.
///
/// # Safety
/// Объект обязан быть валидным WasmTypeInfo; требование безопасности.
pub unsafe fn set_supertypes_of<B: WriteBarrierHook>(
    info: Tagged<WasmTypeInfo>,
    index: u32,
    value: Tagged<Object>,
    mode: WriteBarrierMode,
    barrier: &mut B,
) {
    // SAFETY: контракт функции — валидный WasmTypeInfo.
    unsafe {
        supertype_member(info, index)
            .store_with_barrier(info.unchecked_cast::<HeapObject>(), value, mode, barrier);
    }
}

/// Размер объекта для заданного числа supertypes (SizeFor эталона).
///
/// Вход: `length` неотрицательная. Выход: размер в байтах.
/// Зависимости: нет. Побочные эффекты: паника при отрицательной длине.
pub const fn size_for_supertypes(length: i32) -> i32 {
    assert!(length >= 0, "число supertypes отрицательно");
    K_WASM_TYPE_INFO_HEADER_SIZE as i32 + length * 8
}

/// Выделенный размер по хранимой длине (AllocatedSize эталона).
///
/// Вход: `info`. Выход: размер в байтах.
/// Зависимости: [`supertypes_length_of`], [`size_for_supertypes`]. Побочные эффекты: нет.
///
/// # Safety
/// Объект обязан быть валидным WasmTypeInfo; требование безопасности.
pub unsafe fn allocated_size_of(info: Tagged<WasmTypeInfo>) -> i32 {
    // SAFETY: контракт функции — валидный WasmTypeInfo.
    unsafe {
        size_for_supertypes(supertypes_length_of(info))
    }
}

#[cfg(test)]
mod tests {
    use super::super::tagged::{Object, Tagged, WasmTypeInfo};
    use super::super::tagged_field::{NoWriteBarrier, RecordingBarrier, WriteBarrierMode};
    use super::super::wasm_type_info::*;

    /// Буфер WasmTypeInfo: заголовок 24 + 3 supertype-слота.
    #[repr(align(8))]
    struct Buffer([u8; 48]);

    /// Проверяет поля WasmTypeInfo и размер за supertypes.
    #[test]
    fn wasm_type_info_fields() {
        assert_eq!(K_WTI_CANONICAL_TYPE_OFFSET, 8);
        assert_eq!(K_WTI_CANONICAL_ELEMENT_TYPE_OFFSET, 12);
        assert_eq!(K_WTI_SUPERTYPES_LENGTH_OFFSET, 16);
        assert_eq!(K_WTI_SUPERTYPES_OFFSET, 24);
        assert_eq!(K_WASM_TYPE_INFO_HEADER_SIZE, 24);
        assert_eq!(K_WASM_NULL_SIZE, 8);
        assert_eq!(size_for_supertypes(3), 48);
        assert_eq!(size_for_supertypes(0), 24);
        let mut buf = Buffer([0u8; 48]);
        let base = std::ptr::addr_of_mut!(buf.0) as usize;
        let info = Tagged::<WasmTypeInfo>::from_heap_address(base);
        let mut barrier = RecordingBarrier::default();
        // SAFETY: объект внутри валидного выровненного буфера.
        unsafe {
            set_canonical_type_of(info, 0x1122_3344);
            assert_eq!(canonical_type_of(info), 0x1122_3344);
            set_canonical_element_type_of(info, 0x5566_7788);
            assert_eq!(canonical_element_type_of(info), 0x5566_7788);
            set_supertypes_length_of(info, 3);
            assert_eq!(supertypes_length_of(info), 3);
            assert_eq!(allocated_size_of(info), 48);
            let super0 = Tagged::<Object>::from_raw(0x2901);
            set_supertypes_of(info, 0, super0, WriteBarrierMode::UpdateWriteBarrier, &mut barrier);
            assert_eq!(barrier.calls, 1);
            assert_eq!(supertypes_of(info, 0), super0);
            let super2 = Tagged::<Object>::from_raw(0x2903);
            set_supertypes_of(info, 2, super2, WriteBarrierMode::SkipWriteBarrier, &mut NoWriteBarrier);
            assert_eq!(supertypes_of(info, 2), super2);
            assert_eq!(std::ptr::read((base + 8) as *const u32), 0x1122_3344);
        }
    }

    /// Проверяет панику supertypes вне длины.
    #[test]
    #[should_panic]
    fn supertypes_out_of_bounds_panics() {
        let mut buf = Buffer([0u8; 48]);
        let info = Tagged::<WasmTypeInfo>::from_heap_address(std::ptr::addr_of_mut!(buf.0) as usize);
        // SAFETY: объект валиден; паника ожидаема по границе supertypes.
        unsafe {
            set_supertypes_length_of(info, 1);
            let _ = supertypes_of(info, 1);
        }
    }
}
