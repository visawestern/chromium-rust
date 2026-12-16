//! Порт `WasmStruct`, `WasmArray`, `WasmCustomMap` и
//! `WasmCustomMapWrapper` из `wasm/wasm-objects.h` и
//! `wasm-objects-inl.h` эталона R0 для 64-битной цели.
//!
//! WasmObject — абстрактная база поверх JSReceiver (заголовок 16),
//! полей не несёт. WasmStruct: tagged-поля по сырым смещениям от
//! заголовка 16, described_rtt — слот Map по kHeaderSize для
//! descriptor-структур; instance size кодируется в Map wasm-байтах
//! (inobject_properties_start и used_or_unused поля Map словами
//! со сдвигом выравнивания 3). WasmArray: length u32 @16, padding
//! @20, payload с @24; element size — WasmByte1 карты.
//! SizeFor округляет payload до слова указателя; MaxLength —
//! RoundDown((2^30−1 − header)/element_size, 8) из Smi<4>.
//! Чтения payload (ReadValueAt/GetElement) портированы чистым
//! PayloadKind-значением без isolate-боксинга handle-ов;
//! S128-чтение — UNREACHABLE оригинала паникой.


use super::map::{
    inobject_properties_start_or_constructor_function_index as wasm_byte1_of,
    set_inobject_properties_start_or_constructor_function_index as set_wasm_byte1,
    set_used_or_unused_instance_size_in_words as set_wasm_byte2_words,
    used_or_unused_instance_size_in_words as wasm_byte2_words,
};
use super::tagged::{
    HeapObject, Map, Object, Tagged, WasmArray, WasmStruct,
    K_HEAP_OBJECT_TAG,
};
use super::tagged_field::{WriteBarrierHook, WriteBarrierMode};
use super::tagged_member::TaggedMember;

pub use super::wasm_custom_map::*;

/// Размер заголовка WasmObject (sizeof JSReceiver в эталоне).
pub const K_WASM_OBJECT_HEADER_SIZE: usize = 16;
/// Размер заголовка WasmStruct (sizeof WasmObject в эталоне).
pub const K_WASM_STRUCT_HEADER_SIZE: usize = 16;
/// Смещение length_ в WasmArray.
pub const K_WASM_ARRAY_LENGTH_OFFSET: usize = 16;
/// Смещение optional_padding_ в WasmArray.
pub const K_WASM_ARRAY_PADDING_OFFSET: usize = 20;
/// Размер заголовка WasmArray (sizeof в эталоне).
pub const K_WASM_ARRAY_HEADER_SIZE: usize = 24;
/// Смещение js_wrapper_ в WasmCustomMap (Map 72 + 0).
pub const K_WCM_JS_WRAPPER_OFFSET: usize = 72;
/// Смещение native_context_for_wrapper_ в WasmCustomMap.
pub const K_WCM_NATIVE_CONTEXT_OFFSET: usize = 80;
/// Размер заголовка WasmCustomMap (sizeof в эталоне).
pub const K_WASM_CUSTOM_MAP_HEADER_SIZE: usize = 88;
/// Смещение wrapped_ в WasmCustomMapWrapper.
pub const K_WCMW_WRAPPED_OFFSET: usize = 24;
/// Размер заголовка WasmCustomMapWrapper (sizeof JSObject + слот).
pub const K_WASM_CUSTOM_MAP_WRAPPER_HEADER_SIZE: usize = 32;

/// Вид payload-значения Wasm (подмножество CanonicalValueType,
/// нужное ReadValueAt; F16/S128 — слой типов Wasm).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PayloadKind {
    /// Целое однобайтовое.
    I8,
    /// Целое двухбайтовое.
    I16,
    /// Целое четырёхбайтовое.
    I32,
    /// Целое восьмибайтовое.
    I64,
    /// Плавающее четырёхбайтовое.
    F32,
    /// Плавающее восьмибайтовое.
    F64,
    /// Ссылочный тип.
    Ref,
}

/// Прочитанное payload-значение Wasm.
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum WasmPayloadValue {
    /// I8 как знаковое расширение.
    I8(i8),
    /// I16 как знаковое расширение.
    I16(i16),
    /// I32.
    I32(i32),
    /// I64.
    I64(i64),
    /// F32.
    F32(f32),
    /// F64.
    F64(f64),
    /// Ссылка.
    Ref(Tagged<Object>),
}

/// Адрес объекта без тега по тегированному значению.
///
/// Вход: `ptr`. Выход: адрес в куче. Зависимости: нет. Побочные эффекты: нет.
pub(super) const fn untagged(ptr: usize) -> usize {
    ptr.wrapping_sub(K_HEAP_OBJECT_TAG)
}

/// Ссылка на TaggedMember-слот по адресу объекта и смещению.
///
/// Вход: `address`; `offset`. Выход: ссылка на член поля.
/// Зависимости: нет. Побочные эффекты: нет.
///
/// # Safety
/// Смещение обязано указывать на валидный слот; требование безопасности.
pub(super) unsafe fn member_at<'a, T>(address: usize, offset: usize) -> &'a TaggedMember<T> {
    // SAFETY: контракт помощника — валидный слот объекта по смещению.
    unsafe {
        &*((address + offset) as *const TaggedMember<T>)
    }
}

/// Адрес поля WasmStruct по сырому смещению от payload
/// (RawFieldAddress эталона: header + raw_offset).
///
/// Вход: `wasm_struct`; `raw_offset` неотрицательное. Выход: адрес поля.
/// Зависимости: [`untagged`]. Побочные эффекты: паника при отрицательном смещении.
///
/// # Safety
/// Объект обязан быть валидным WasmStruct; требование безопасности.
pub unsafe fn raw_field_address_of(wasm_struct: Tagged<WasmStruct>, raw_offset: i32) -> usize {
    assert!(raw_offset >= 0, "сырое смещение поля WasmStruct отрицательно");
    untagged(wasm_struct.ptr()) + K_WASM_STRUCT_HEADER_SIZE + raw_offset as usize
}

/// Читает tagged-поле WasmStruct по сырому смещению.
///
/// Вход: `wasm_struct`; `raw_offset`. Выход: значение поля.
/// Зависимости: [`raw_field_address_of`]. Побочные эффекты: нет.
///
/// # Safety
/// Поле по смещению обязано быть tagged-слотом; требование безопасности.
pub unsafe fn get_tagged_field_value(wasm_struct: Tagged<WasmStruct>, raw_offset: i32) -> Tagged<Object> {
    // SAFETY: контракт функции — валидный tagged-слот по смещению.
    unsafe {
        let member = &*(raw_field_address_of(wasm_struct, raw_offset) as *const TaggedMember<Object>);
        member.load()
    }
}

/// Пишет tagged-поле WasmStruct по сырому смещению с барьером
/// (SetTaggedFieldValue эталона).
///
/// Вход: `wasm_struct`; `raw_offset`; `value`; `mode`; `barrier`. Выход: нет.
/// Зависимости: [`raw_field_address_of`]. Побочные эффекты: записывает слот и вызывает барьер.
///
/// # Safety
/// Поле по смещению обязано быть tagged-слотом; требование безопасности.
pub unsafe fn set_tagged_field_value<B: WriteBarrierHook>(
    wasm_struct: Tagged<WasmStruct>,
    raw_offset: i32,
    value: Tagged<Object>,
    mode: WriteBarrierMode,
    barrier: &mut B,
) {
    // SAFETY: контракт функции — валидный tagged-слот по смещению.
    unsafe {
        let member = &*(raw_field_address_of(wasm_struct, raw_offset) as *mut TaggedMember<Object>);
        member.store_with_barrier(wasm_struct.unchecked_cast::<HeapObject>(), value, mode, barrier);
    }
}

/// Читает described_rtt слот Map по kHeaderSize (described_rtt эталона).
///
/// Вход: `wasm_struct`. Выход: карта RTT descriptor-структуры.
/// Зависимости: [`member_at`]. Побочные эффекты: нет.
///
/// # Safety
/// Объект обязан быть валидным WasmStruct; требование безопасности.
pub unsafe fn described_rtt_of(wasm_struct: Tagged<WasmStruct>) -> Tagged<Map> {
    // SAFETY: контракт функции — валидный WasmStruct.
    unsafe {
        member_at::<Map>(untagged(wasm_struct.ptr()), K_WASM_STRUCT_HEADER_SIZE).load()
    }
}

/// Записывает described_rtt с барьером.
///
/// Вход: `wasm_struct`; `value`; `mode`; `barrier`. Выход: нет.
/// Зависимости: [`member_at`]. Побочные эффекты: записывает слот и вызывает барьер.
///
/// # Safety
/// Объект обязан быть валидным WasmStruct; требование безопасности.
pub unsafe fn set_described_rtt<B: WriteBarrierHook>(
    wasm_struct: Tagged<WasmStruct>,
    value: Tagged<Map>,
    mode: WriteBarrierMode,
    barrier: &mut B,
) {
    // SAFETY: контракт функции — валидный WasmStruct.
    unsafe {
        member_at::<Map>(untagged(wasm_struct.ptr()), K_WASM_STRUCT_HEADER_SIZE)
            .store_with_barrier(wasm_struct.unchecked_cast::<HeapObject>(), value, mode, barrier);
    }
}

/// Кодирует instance size структуры в wasm-байты карты словами
/// со сдвигом выравнивания указателя 3 (EncodeInstanceSizeInMap эталона).
///
/// Вход: `map`; `instance_size` неотрицательный. Выход: нет.
/// Зависимости: [`set_wasm_byte1`], [`set_wasm_byte2_words`].
/// Побочные эффекты: пишет байты карты; паника при отрицательном размере.
///
/// # Safety
/// Карта обязана быть валидной WasmStruct-картой; требование безопасности.
pub unsafe fn encode_instance_size_in_map(map: Tagged<Map>, instance_size: i32) {
    assert!(instance_size >= 0, "instance size WasmStruct отрицателен");
    // SAFETY: контракт функции — валидная WasmStruct-карта.
    unsafe {
        set_wasm_byte1(map, ((instance_size >> 3) & 0xff) as u8);
        set_wasm_byte2_words(map, (instance_size >> (8 + 3)) as u8 as i32);
    }
}

/// Декодирует instance size из wasm-байтов карты (DecodeInstanceSizeFromMap эталона).
///
/// Вход: `map`. Выход: размер экземпляра в байтах.
/// Зависимости: [`wasm_byte1_of`], [`wasm_byte2_words`]. Побочные эффекты: нет.
///
/// # Safety
/// Карта обязана быть валидной WasmStruct-картой; требование безопасности.
pub unsafe fn decode_instance_size_from_map(map: Tagged<Map>) -> i32 {
    // SAFETY: контракт функции — валидная WasmStruct-карта.
    unsafe {
        (wasm_byte2_words(map) << (8 + 3)) | (i32::from(wasm_byte1_of(map)) << 3)
    }
}

/// GC-безопасный размер структуры из карты (GcSafeSize эталона).
///
/// Вход: `map`. Выход: размер экземпляра.
/// Зависимости: [`decode_instance_size_from_map`]. Побочные эффекты: нет.
///
/// # Safety
/// Карта обязана быть валидной WasmStruct-картой; требование безопасности.
pub unsafe fn gc_safe_size_of(map: Tagged<Map>) -> i32 {
    // SAFETY: контракт функции — валидная WasmStruct-карта.
    unsafe {
        decode_instance_size_from_map(map)
    }
}

/// Длина WasmArray plain-загрузкой u32.
///
/// Вход: `array`. Выход: число элементов.
/// Зависимости: [`untagged`]. Побочные эффекты: нет.
///
/// # Safety
/// Объект обязан быть валидным WasmArray; требование безопасности.
pub unsafe fn length_of(array: Tagged<WasmArray>) -> u32 {
    // SAFETY: контракт функции — валидный WasmArray.
    unsafe {
        std::ptr::read((untagged(array.ptr()) + K_WASM_ARRAY_LENGTH_OFFSET) as *const u32)
    }
}

/// Записывает длину WasmArray plain-записью u32.
///
/// Вход: `array`; `value`. Выход: нет.
/// Зависимости: [`untagged`]. Побочные эффекты: записывает поле.
///
/// # Safety
/// Объект обязан быть валидным изменяемым WasmArray; требование безопасности.
pub unsafe fn set_length_of(array: Tagged<WasmArray>, value: u32) {
    // SAFETY: контракт функции — валидный изменяемый WasmArray.
    unsafe {
        std::ptr::write((untagged(array.ptr()) + K_WASM_ARRAY_LENGTH_OFFSET) as *mut u32, value);
    }
}

/// Кодирует размер элемента в WasmByte1 карты (EncodeElementSizeInMap эталона:
/// поле карты inobject_properties_start).
///
/// Вход: `map`; `element_size`. Выход: нет.
/// Зависимости: [`set_wasm_byte1`]. Побочные эффекты: пишет байт карты.
///
/// # Safety
/// Карта обязана быть валидной WasmArray-картой; требование безопасности.
pub unsafe fn encode_element_size_in_map(map: Tagged<Map>, element_size: i32) {
    // SAFETY: контракт функции — валидная WasmArray-карта.
    unsafe {
        set_wasm_byte1(map, element_size as u8);
    }
}

/// Декодирует размер элемента из WasmByte1 карты (DecodeElementSizeFromMap эталона).
///
/// Вход: `map`. Выход: размер элемента.
/// Зависимости: [`wasm_byte1_of`]. Побочные эффекты: нет.
///
/// # Safety
/// Карта обязана быть валидной WasmArray-картой; требование безопасности.
pub unsafe fn decode_element_size_from_map(map: Tagged<Map>) -> i32 {
    // SAFETY: контракт функции — валидная WasmArray-карта.
    unsafe {
        i32::from(wasm_byte1_of(map))
    }
}

/// Полный размер массива: заголовок плюс payload с округлением до слова
/// (SizeFor элементного размера эталона).
///
/// Вход: `element_size`; `length` неотрицательные. Выход: размер в байтах.
/// Зависимости: нет. Побочные эффекты: паника при отрицательных аргументах.
pub const fn size_for_elements(element_size: i32, length: i32) -> i32 {
    assert!(element_size >= 0 && length >= 0, "размер элемента или длина отрицательны");
    let payload = element_size * length;
    K_WASM_ARRAY_HEADER_SIZE as i32 + ((payload + 7) & !7)
}

/// Максимальная длина массива для размера элемента
/// (RoundDown((Smi<4> max − header)/element_size, слово) эталона).
///
/// Вход: `element_size` положительное. Выход: максимум длины.
/// Зависимости: нет. Побочные эффекты: паника при нулевом размере элемента.
pub const fn max_length_for_element_size(element_size: u32) -> i32 {
    assert!(element_size > 0, "размер элемента WasmArray обязан быть положительным");
    let max_smi = (1i64 << 30) - 1;
    let raw = ((max_smi - K_WASM_ARRAY_HEADER_SIZE as i64) / element_size as i64) as i32;
    (raw / 8) * 8
}

/// Смещение элемента в байтах от начала объекта
/// (element_offset эталона с проверкой индекса).
///
/// Вход: `array`; `index` не больше длины; `element_size`. Выход: смещение.
/// Зависимости: [`length_of`]. Побочные эффекты: паника вне длины.
///
/// # Safety
/// Объект обязан быть валидным WasmArray; требование безопасности.
pub unsafe fn element_offset_of(array: Tagged<WasmArray>, index: u32, element_size: i32) -> u32 {
    // SAFETY: контракт функции — валидный WasmArray.
    unsafe {
        assert!(index <= length_of(array), "индекс элемента WasmArray сверх длины");
        K_WASM_ARRAY_HEADER_SIZE as u32 + index * element_size as u32
    }
}

/// Адрес элемента WasmArray (ElementAddress эталона).
///
/// Вход: `array`; `index`; `element_size`. Выход: адрес элемента.
/// Зависимости: [`element_offset_of`], [`untagged`]. Побочные эффекты: паника вне длины.
///
/// # Safety
/// Объект обязан быть валидным WasmArray; требование безопасности.
pub unsafe fn element_address_of(array: Tagged<WasmArray>, index: u32, element_size: i32) -> usize {
    // SAFETY: контракт функции — валидный WasmArray.
    unsafe {
        untagged(array.ptr()) + element_offset_of(array, index, element_size) as usize
    }
}

/// Читает payload-значение по адресу (ReadValueAt эталона без
/// isolate-боксинга: числовые виды возвращаются значениями,
/// Ref — tagged-указателем по слоту).
///
/// Вход: `address`; `kind`. Выход: значение payload.
/// Зависимости: нет. Побочные эффекты: нет.
///
/// # Safety
/// Адрес обязан указывать на валидное значение вида kind; требование безопасности.
pub unsafe fn read_value_at_address(address: usize, kind: PayloadKind) -> WasmPayloadValue {
    // SAFETY: контракт функции — валидное значение по адресу.
    unsafe {
        match kind {
            PayloadKind::I8 => WasmPayloadValue::I8(std::ptr::read(address as *const i8)),
            PayloadKind::I16 => WasmPayloadValue::I16(std::ptr::read(address as *const i16)),
            PayloadKind::I32 => WasmPayloadValue::I32(std::ptr::read(address as *const i32)),
            PayloadKind::I64 => WasmPayloadValue::I64(std::ptr::read_unaligned(address as *const i64)),
            PayloadKind::F32 => WasmPayloadValue::F32(f32::from_bits(std::ptr::read_unaligned(address as *const u32))),
            PayloadKind::F64 => WasmPayloadValue::F64(f64::from_bits(std::ptr::read_unaligned(address as *const u64))),
            PayloadKind::Ref => {
                let member = &*(address as *const TaggedMember<Object>);
                WasmPayloadValue::Ref(member.load())
            }
        }
    }
}

/// Читает элемент массива по виду payload; None вне длины
/// (GetElement эталона возвращает undefined-handle вне диапазона —
/// здесь None слоя корней вызывающего).
///
/// Вход: `array`; `index`; `kind`; `element_size`. Выход: значение или None.
/// Зависимости: [`length_of`], [`element_address_of`], [`read_value_at_address`]. Побочные эффекты: нет.
///
/// # Safety
/// Объект обязан быть валидным WasmArray; требование безопасности.
pub unsafe fn get_element_of(
    array: Tagged<WasmArray>,
    index: u32,
    kind: PayloadKind,
    element_size: i32,
) -> Option<WasmPayloadValue> {
    // SAFETY: контракт функции — валидный WasmArray.
    unsafe {
        if index >= length_of(array) {
            return None;
        }
        Some(read_value_at_address(element_address_of(array, index, element_size), kind))
    }
}

/// Пишет tagged-элемент массива с барьером (SetTaggedElement эталона:
/// индекс не больше длины по ElementSlot-семантике оригинала).
///
/// Вход: `array`; `index` не больше длины; `value`; `mode`; `barrier`. Выход: нет.
/// Зависимости: [`length_of`], [`untagged`]. Побочные эффекты: записывает слот; паника вне длины.
///
/// # Safety
/// Объект обязан быть валидным WasmArray; требование безопасности.
pub unsafe fn set_tagged_element<B: WriteBarrierHook>(
    array: Tagged<WasmArray>,
    index: u32,
    value: Tagged<Object>,
    mode: WriteBarrierMode,
    barrier: &mut B,
) {
    // SAFETY: контракт функции — валидный WasmArray.
    unsafe {
        assert!(index <= length_of(array), "индекс tagged-элемента WasmArray сверх длины");
        let member = &*((untagged(array.ptr()) + K_WASM_ARRAY_HEADER_SIZE + index as usize * 8)
            as *mut TaggedMember<Object>);
        member.store_with_barrier(array.unchecked_cast::<HeapObject>(), value, mode, barrier);
    }
}

#[cfg(test)]
mod tests {
    use super::super::tagged::{
        Map, NativeContext, Object, Tagged, WasmArray, WasmCustomMap, WasmCustomMapWrapper, WasmStruct,
    };
    use super::super::tagged_field::{NoWriteBarrier, RecordingBarrier, WriteBarrierMode};
    use super::super::wasm_struct_array::*;

    /// Буферы WasmStruct (48), WasmArray (56), Map (72), WasmCustomMap (96), обёртки (32).
    #[repr(align(8))]
    struct StructBuffer([u8; 48]);
    #[repr(align(8))]
    struct ArrayBuffer([u8; 56]);
    #[repr(align(8))]
    struct MapBuffer([u8; 72]);
    #[repr(align(8))]
    struct CustomMapBuffer([u8; 96]);
    #[repr(align(8))]
    struct WrapperBuffer([u8; 32]);

    /// Проверяет поля WasmStruct и кодирование размера в Map.
    #[test]
    fn wasm_struct_fields_and_size_encoding() {
        assert_eq!(K_WASM_STRUCT_HEADER_SIZE, 16);
        assert_eq!(K_WASM_OBJECT_HEADER_SIZE, 16);
        let mut buf = StructBuffer([0u8; 48]);
        let mut map_buf = MapBuffer([0u8; 72]);
        let base = std::ptr::addr_of_mut!(buf.0) as usize;
        let wasm_struct = Tagged::<WasmStruct>::from_heap_address(base);
        let map = Tagged::<Map>::from_heap_address(std::ptr::addr_of_mut!(map_buf.0) as usize);
        let mut barrier = RecordingBarrier::default();
        // SAFETY: объекты внутри валидных выровненных буферов.
        unsafe {
            assert_eq!(raw_field_address_of(wasm_struct, 8), base + 24);
            let value = Tagged::<Object>::from_raw(0x2d01);
            set_tagged_field_value(wasm_struct, 8, value, WriteBarrierMode::UpdateWriteBarrier, &mut barrier);
            assert_eq!(barrier.calls, 1);
            assert_eq!(get_tagged_field_value(wasm_struct, 8), value);
            let rtt = Tagged::<Map>::from_raw(0x2d03);
            set_described_rtt(wasm_struct, rtt, WriteBarrierMode::SkipWriteBarrier, &mut NoWriteBarrier);
            assert_eq!(described_rtt_of(wasm_struct), rtt);
            encode_instance_size_in_map(map, 74560);
            assert_eq!(decode_instance_size_from_map(map), 74560);
            assert_eq!(gc_safe_size_of(map), 74560);
        }
    }

    /// Проверяет WasmArray: длину, кодирование размера элемента, payload-чтения.
    #[test]
    fn wasm_array_payloads() {
        assert_eq!(K_WASM_ARRAY_LENGTH_OFFSET, 16);
        assert_eq!(K_WASM_ARRAY_HEADER_SIZE, 24);
        assert_eq!(size_for_elements(8, 4), 56);
        assert_eq!(max_length_for_element_size(8), 134217720);
        let mut buf = ArrayBuffer([0u8; 56]);
        let mut map_buf = MapBuffer([0u8; 72]);
        let base = std::ptr::addr_of_mut!(buf.0) as usize;
        let array = Tagged::<WasmArray>::from_heap_address(base);
        let map = Tagged::<Map>::from_heap_address(std::ptr::addr_of_mut!(map_buf.0) as usize);
        let mut barrier = RecordingBarrier::default();
        // SAFETY: объекты внутри валидных выровненных буферов.
        unsafe {
            set_length_of(array, 4);
            assert_eq!(length_of(array), 4);
            encode_element_size_in_map(map, 8);
            assert_eq!(decode_element_size_from_map(map), 8);
            assert_eq!(element_offset_of(array, 2, 8), 40);
            assert_eq!(element_address_of(array, 2, 8), base + 40);
            std::ptr::write((base + 24) as *mut i64, -5);
            assert_eq!(get_element_of(array, 0, PayloadKind::I64, 8), Some(WasmPayloadValue::I64(-5)));
            std::ptr::write((base + 32) as *mut u64, 1.5f64.to_bits());
            assert_eq!(get_element_of(array, 1, PayloadKind::F64, 8), Some(WasmPayloadValue::F64(1.5)));
            assert_eq!(get_element_of(array, 4, PayloadKind::I64, 8), None);
            let reference = Tagged::<Object>::from_raw(0x2d05);
            set_tagged_element(array, 3, reference, WriteBarrierMode::UpdateWriteBarrier, &mut barrier);
            assert_eq!(get_element_of(array, 3, PayloadKind::Ref, 8), Some(WasmPayloadValue::Ref(reference)));
            std::ptr::write((base + 24) as *mut i32, 123);
            assert_eq!(get_element_of(array, 0, PayloadKind::I32, 8), Some(WasmPayloadValue::I32(123)));
        }
    }

    /// Проверяет WasmCustomMap и обёртку.
    #[test]
    fn wasm_custom_map_fields() {
        assert_eq!(K_WCM_JS_WRAPPER_OFFSET, 72);
        assert_eq!(K_WCM_NATIVE_CONTEXT_OFFSET, 80);
        assert_eq!(K_WASM_CUSTOM_MAP_HEADER_SIZE, 88);
        assert_eq!(K_WCMW_WRAPPED_OFFSET, 24);
        assert_eq!(K_WASM_CUSTOM_MAP_WRAPPER_HEADER_SIZE, 32);
        let mut buf = CustomMapBuffer([0u8; 96]);
        let mut wrap_buf = WrapperBuffer([0u8; 32]);
        let base = std::ptr::addr_of_mut!(buf.0) as usize;
        let custom = Tagged::<WasmCustomMap>::from_heap_address(base);
        let wrapper = Tagged::<WasmCustomMapWrapper>::from_heap_address(std::ptr::addr_of_mut!(wrap_buf.0) as usize);
        let mut barrier = RecordingBarrier::default();
        // SAFETY: объекты внутри валидных выровненных буферов.
        unsafe {
            let js_wrapper = Tagged::<Object>::from_raw(0x2e01);
            set_js_wrapper(custom, js_wrapper, WriteBarrierMode::UpdateWriteBarrier, &mut barrier);
            assert_eq!(barrier.calls, 1);
            assert_eq!(js_wrapper_of(custom), js_wrapper);
            let context = Tagged::<NativeContext>::from_raw(0x2e03);
            set_native_context_for_wrapper(custom, context, WriteBarrierMode::SkipWriteBarrier, &mut NoWriteBarrier);
            assert_eq!(native_context_for_wrapper_of(custom), context);
            assert_eq!(custom_raw_field_address_of(custom, 8), base + 96);
            set_wrapped(wrapper, custom, WriteBarrierMode::SkipWriteBarrier, &mut NoWriteBarrier);
            assert_eq!(wrapped_of(wrapper), custom);
        }
    }
}
