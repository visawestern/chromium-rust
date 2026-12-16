//! Порт `WasmMemoryObject` и `WasmGlobalObject` из
//! `wasm/wasm-objects.h` и `wasm-objects-inl.h` эталона R0 для
//! 64-битной цели поверх базы JSObject (заголовок 24 байта).
//!
//! WasmMemoryObject: array_buffer @24 и managed_backing_store @32
//! Object-слотами (JSArrayBuffer|Undefined и CppGCManaged-слои),
//! maximum_pages Smi @40 (K_WMEM_NO_MAXIMUM = −1), instances
//! WeakArrayList @48, address_type u8 @56 и паддинги флагов
//! @57/@58/@60; заголовок 64. WasmGlobalObject: trusted_data
//! trusted-слот @24 сырым словом, buffer @32 (ByteArray|FixedArray
//! как Object), offset Smi @40, raw_type Smi @48, is_mutable Smi
//! @56; заголовок 64. Storage глобала — tagged-указатель буфера
//! плюс offset: числовые геттеры/сеттеры читают невыровненные
//! значения по storage без проверок типа ValueType (слой типов
//! Wasm), ref-доступы — слотом по storage с барьером на буфер.
//! Grow/RefreshBuffer и New — фабричный слой.


pub use super::wasm_global_object::*;

use super::smi::from_int;
use super::tagged::{HeapObject, Object, Smi, Tagged, WasmGlobalObject, WasmMemoryObject, WeakArrayList, K_HEAP_OBJECT_TAG};
use super::tagged_field::{WriteBarrierHook, WriteBarrierMode};
use super::tagged_member::TaggedMember;
use super::wasm_objects::AddressType;

/// Смещение array_buffer_ в WasmMemoryObject.
pub const K_WMEM_ARRAY_BUFFER_OFFSET: usize = 24;
/// Смещение managed_backing_store_ в WasmMemoryObject.
pub const K_WMEM_MANAGED_BACKING_STORE_OFFSET: usize = 32;
/// Смещение maximum_pages_ в WasmMemoryObject.
pub const K_WMEM_MAXIMUM_PAGES_OFFSET: usize = 40;
/// Смещение instances_ в WasmMemoryObject.
pub const K_WMEM_INSTANCES_OFFSET: usize = 48;
/// Смещение address_type_ в WasmMemoryObject.
pub const K_WMEM_ADDRESS_TYPE_OFFSET: usize = 56;
/// Размер заголовка WasmMemoryObject (sizeof в эталоне).
pub const K_WASM_MEMORY_OBJECT_HEADER_SIZE: usize = 64;
/// Сентинел отсутствия максимума памяти (kNoMaximum в эталоне).
pub const K_WMEM_NO_MAXIMUM: i32 = -1;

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
unsafe fn member_at<'a, T>(address: usize, offset: usize) -> &'a TaggedMember<T> {
    // SAFETY: контракт помощника — валидный слот объекта по смещению.
    unsafe {
        &*((address + offset) as *const TaggedMember<T>)
    }
}

macro_rules! wasm_slot {
    ($getter:ident, $setter:ident, $host:ty, $ty:ty, $offset:ident) => {
        /// Читает слот обычной загрузкой.
        ///
        /// Вход: `info`. Выход: значение слота. Зависимости: [`member_at`]. Побочные эффекты: нет.
        ///
        /// # Safety
        /// Объект обязан быть валидным владельцем слота; требование безопасности.
        pub unsafe fn $getter(info: Tagged<$host>) -> Tagged<$ty> {
            // SAFETY: контракт аксессора — валидный владелец слота.
            unsafe {
                member_at::<$ty>(untagged(info.ptr()), $offset).load()
            }
        }

        /// Записывает слот с барьером.
        ///
        /// Вход: `info`; `value`; `mode`; `barrier`. Выход: нет.
        /// Зависимости: [`member_at`]. Побочные эффекты: записывает слот и вызывает барьер.
        ///
        /// # Safety
        /// Объект обязан быть валидным владельцем слота; требование безопасности.
        pub unsafe fn $setter<B: WriteBarrierHook>(
            info: Tagged<$host>,
            value: Tagged<$ty>,
            mode: WriteBarrierMode,
            barrier: &mut B,
        ) {
            // SAFETY: контракт аксессора — валидный владелец слота.
            unsafe {
                member_at::<$ty>(untagged(info.ptr()), $offset)
                    .store_with_barrier(info.unchecked_cast::<HeapObject>(), value, mode, barrier);
            }
        }
    };
}

wasm_slot!(array_buffer_of, set_array_buffer, WasmMemoryObject, Object, K_WMEM_ARRAY_BUFFER_OFFSET);
wasm_slot!(
    managed_backing_store_of,
    set_managed_backing_store,
    WasmMemoryObject,
    Object,
    K_WMEM_MANAGED_BACKING_STORE_OFFSET
);
wasm_slot!(instances_of, set_instances, WasmMemoryObject, WeakArrayList, K_WMEM_INSTANCES_OFFSET);
wasm_slot!(buffer_of, set_buffer, WasmGlobalObject, Object, K_WGO_BUFFER_OFFSET);

/// Читает Smi-поле Wasm-объекта по смещению.
///
/// Вход: `address`; `offset`. Выход: значение Smi.
/// Зависимости: [`member_at`]. Побочные эффекты: нет.
///
/// # Safety
/// Смещение обязано указывать на валидный Smi-слот; требование безопасности.
pub(super) unsafe fn smi_at(address: usize, offset: usize) -> i32 {
    // SAFETY: контракт помощника — валидный Smi-слот.
    unsafe {
        member_at::<Smi>(address, offset).load().value()
    }
}

/// Записывает Smi-поле Wasm-объекта без барьера.
///
/// Вход: `address`; `offset`; `value`. Выход: нет.
/// Зависимости: [`member_at`]. Побочные эффекты: записывает слот.
///
/// # Safety
/// Смещение обязано указывать на валидный изменяемый Smi-слот; требование безопасности.
pub(super) unsafe fn set_smi_at(address: usize, offset: usize, value: i32) {
    // SAFETY: контракт помощника — валидный изменяемый Smi-слот.
    unsafe {
        member_at::<Smi>(address, offset).store_no_write_barrier(from_int(value));
    }
}

/// Читает maximum_pages_ как Smi int.
///
/// Вход: `memory`. Выход: максимум страниц или K_WMEM_NO_MAXIMUM.
/// Зависимости: [`smi_at`]. Побочные эффекты: нет.
///
/// # Safety
/// Объект обязан быть валидным WasmMemoryObject; требование безопасности.
pub unsafe fn maximum_pages_of(memory: Tagged<WasmMemoryObject>) -> i32 {
    // SAFETY: контракт функции — валидный WasmMemoryObject.
    unsafe {
        smi_at(untagged(memory.ptr()), K_WMEM_MAXIMUM_PAGES_OFFSET)
    }
}

/// Записывает maximum_pages_ Smi без барьера.
///
/// Вход: `memory`; `value`. Выход: нет.
/// Зависимости: [`set_smi_at`]. Побочные эффекты: записывает слот.
///
/// # Safety
/// Объект обязан быть валидным изменяемым WasmMemoryObject; требование безопасности.
pub unsafe fn set_maximum_pages(memory: Tagged<WasmMemoryObject>, value: i32) {
    // SAFETY: контракт функции — валидный изменяемый WasmMemoryObject.
    unsafe {
        set_smi_at(untagged(memory.ptr()), K_WMEM_MAXIMUM_PAGES_OFFSET, value);
    }
}

/// Задан ли максимум страниц (has_maximum_pages эталона: значение ≥ 0).
///
/// Вход: `memory`. Выход: признак максимума.
/// Зависимости: [`maximum_pages_of`]. Побочные эффекты: нет.
///
/// # Safety
/// Объект обязан быть валидным WasmMemoryObject; требование безопасности.
pub unsafe fn has_maximum_pages_of(memory: Tagged<WasmMemoryObject>) -> bool {
    // SAFETY: контракт функции — валидный WasmMemoryObject.
    unsafe {
        maximum_pages_of(memory) >= 0
    }
}

/// Читает offset_ глобала как Smi int.
///
/// Вход: `global`. Выход: смещение значения в буфере.
/// Зависимости: [`smi_at`]. Побочные эффекты: нет.
///
/// # Safety
/// Объект обязан быть валидным WasmGlobalObject; требование безопасности.
pub unsafe fn offset_of(global: Tagged<WasmGlobalObject>) -> i32 {
    // SAFETY: контракт функции — валидный WasmGlobalObject.
    unsafe {
        smi_at(untagged(global.ptr()), K_WGO_OFFSET_OFFSET)
    }
}

/// Записывает offset_ Smi без барьера.
///
/// Вход: `global`; `value`. Выход: нет.
/// Зависимости: [`set_smi_at`]. Побочные эффекты: записывает слот.
///
/// # Safety
/// Объект обязан быть валидным изменяемым WasmGlobalObject; требование безопасности.
pub unsafe fn set_offset(global: Tagged<WasmGlobalObject>, value: i32) {
    // SAFETY: контракт функции — валидный изменяемый WasmGlobalObject.
    unsafe {
        set_smi_at(untagged(global.ptr()), K_WGO_OFFSET_OFFSET, value);
    }
}

/// Читает raw_type_ глобала как Smi int.
///
/// Вход: `global`. Выход: сырой тип.
/// Зависимости: [`smi_at`]. Побочные эффекты: нет.
///
/// # Safety
/// Объект обязан быть валидным WasmGlobalObject; требование безопасности.
pub unsafe fn raw_type_of(global: Tagged<WasmGlobalObject>) -> i32 {
    // SAFETY: контракт функции — валидный WasmGlobalObject.
    unsafe {
        smi_at(untagged(global.ptr()), K_WGO_RAW_TYPE_OFFSET)
    }
}

/// Записывает raw_type_ Smi без барьера.
///
/// Вход: `global`; `value`. Выход: нет.
/// Зависимости: [`set_smi_at`]. Побочные эффекты: записывает слот.
///
/// # Safety
/// Объект обязан быть валидным изменяемым WasmGlobalObject; требование безопасности.
pub unsafe fn set_raw_type(global: Tagged<WasmGlobalObject>, value: i32) {
    // SAFETY: контракт функции — валидный изменяемый WasmGlobalObject.
    unsafe {
        set_smi_at(untagged(global.ptr()), K_WGO_RAW_TYPE_OFFSET, value);
    }
}

/// Читает is_mutable_ глобала как Smi int (оригинал возвращает int).
///
/// Вход: `global`. Выход: флаг мутабельности числом.
/// Зависимости: [`smi_at`]. Побочные эффекты: нет.
///
/// # Safety
/// Объект обязан быть валидным WasmGlobalObject; требование безопасности.
pub unsafe fn is_mutable_of(global: Tagged<WasmGlobalObject>) -> i32 {
    // SAFETY: контракт функции — валидный WasmGlobalObject.
    unsafe {
        smi_at(untagged(global.ptr()), K_WGO_IS_MUTABLE_OFFSET)
    }
}

/// Записывает is_mutable_ Smi без барьера.
///
/// Вход: `global`; `value`. Выход: нет.
/// Зависимости: [`set_smi_at`]. Побочные эффекты: записывает слот.
///
/// # Safety
/// Объект обязан быть валидным изменяемым WasmGlobalObject; требование безопасности.
pub unsafe fn set_is_mutable(global: Tagged<WasmGlobalObject>, value: i32) {
    // SAFETY: контракт функции — валидный изменяемый WasmGlobalObject.
    unsafe {
        set_smi_at(untagged(global.ptr()), K_WGO_IS_MUTABLE_OFFSET, value);
    }
}

macro_rules! wasm_flags_byte {
    ($getter:ident, $setter:ident, $ty:ty, $delta:expr) => {
        /// Читает байтовое поле флагов WasmMemoryObject plain-загрузкой.
        ///
        /// Вход: `memory`. Выход: значение поля. Зависимости: [`untagged`]. Побочные эффекты: нет.
        ///
        /// # Safety
        /// Объект обязан быть валидным WasmMemoryObject; требование безопасности.
        pub unsafe fn $getter(memory: Tagged<WasmMemoryObject>) -> $ty {
            // SAFETY: контракт аксессора — валидный WasmMemoryObject.
            unsafe {
                std::ptr::read((untagged(memory.ptr()) + K_WMEM_ADDRESS_TYPE_OFFSET + $delta) as *const $ty)
            }
        }

        /// Записывает байтовое поле флагов plain-записью.
        ///
        /// Вход: `memory`; `value`. Выход: нет. Зависимости: [`untagged`]. Побочные эффекты: записывает поле.
        ///
        /// # Safety
        /// Объект обязан быть валидным изменяемым WasmMemoryObject; требование безопасности.
        pub unsafe fn $setter(memory: Tagged<WasmMemoryObject>, value: $ty) {
            // SAFETY: контракт аксессора — валидный изменяемый WasmMemoryObject.
            unsafe {
                std::ptr::write((untagged(memory.ptr()) + K_WMEM_ADDRESS_TYPE_OFFSET + $delta) as *mut $ty, value);
            }
        }
    };
}

macro_rules! wasm_address_type {
    ($getter:ident, $setter:ident, $host:ty, $offset:ident) => {
        /// Читает address_type_ с преобразованием байта в enum.
        ///
        /// Вход: `info`. Выход: тип адреса. Зависимости: нет. Побочные эффекты: паника при недопустимом байте.
        ///
        /// # Safety
        /// Объект обязан быть валидным владельцем поля; требование безопасности.
        pub unsafe fn $getter(info: Tagged<$host>) -> AddressType {
            // SAFETY: контракт аксессора — валидный владелец поля.
            unsafe {
                AddressType::from_bits(std::ptr::read((untagged(info.ptr()) + $offset) as *const u8))
            }
        }

        /// Записывает address_type_ байтом enum.
        ///
        /// Вход: `info`; `value`. Выход: нет. Зависимости: нет. Побочные эффекты: записывает поле.
        ///
        /// # Safety
        /// Объект обязан быть валидным изменяемым владельцем поля; требование безопасности.
        pub unsafe fn $setter(info: Tagged<$host>, value: AddressType) {
            // SAFETY: контракт аксессора — валидный изменяемый владелец поля.
            unsafe {
                std::ptr::write((untagged(info.ptr()) + $offset) as *mut u8, value.value());
            }
        }
    };
}

wasm_address_type!(address_type_of, set_address_type, WasmMemoryObject, K_WMEM_ADDRESS_TYPE_OFFSET);
wasm_flags_byte!(padding_for_flags_0_of, set_padding_for_flags_0, u8, 1);
wasm_flags_byte!(padding_for_flags_1_of, set_padding_for_flags_1, u16, 2);
wasm_flags_byte!(padding_for_flags_2_of, set_padding_for_flags_2, u32, 4);

/// Память 64-битного адресного типа (is_memory64 эталона).
///
/// Вход: `memory`. Выход: признак I64.
/// Зависимости: [`address_type_of`]. Побочные эффекты: нет.
///
/// # Safety
/// Объект обязан быть валидным WasmMemoryObject; требование безопасности.
pub unsafe fn is_memory64_of(memory: Tagged<WasmMemoryObject>) -> bool {
    // SAFETY: контракт функции — валидный WasmMemoryObject.
    unsafe {
        address_type_of(memory) == AddressType::I64
    }
}


#[cfg(test)]
mod tests {
    use super::super::tagged::{ByteArray, Object, Tagged, WeakArrayList, WasmGlobalObject, WasmMemoryObject};
    use super::super::tagged_field::{NoWriteBarrier, RecordingBarrier, WriteBarrierMode};
    use super::super::wasm_memory_global::*;
    use super::super::wasm_objects::AddressType;

    /// Буферы WasmMemoryObject (64), WasmGlobalObject (64), ByteArray (32).
    #[repr(align(8))]
    struct MemoryBuffer([u8; 64]);
    #[repr(align(8))]
    struct GlobalBuffer([u8; 64]);
    #[repr(align(8))]
    struct BytesBuffer([u8; 32]);

    /// Проверяет поля WasmMemoryObject.
    #[test]
    fn wasm_memory_object_fields() {
        assert_eq!(K_WMEM_ARRAY_BUFFER_OFFSET, 24);
        assert_eq!(K_WMEM_MANAGED_BACKING_STORE_OFFSET, 32);
        assert_eq!(K_WMEM_MAXIMUM_PAGES_OFFSET, 40);
        assert_eq!(K_WMEM_INSTANCES_OFFSET, 48);
        assert_eq!(K_WMEM_ADDRESS_TYPE_OFFSET, 56);
        assert_eq!(K_WASM_MEMORY_OBJECT_HEADER_SIZE, 64);
        assert_eq!(K_WMEM_NO_MAXIMUM, -1);
        let mut buf = MemoryBuffer([0u8; 64]);
        let base = std::ptr::addr_of_mut!(buf.0) as usize;
        let memory = Tagged::<WasmMemoryObject>::from_heap_address(base);
        let mut barrier = RecordingBarrier::default();
        // SAFETY: объект внутри валидного выровненного буфера.
        unsafe {
            let buffer = Tagged::<Object>::from_raw(0x2c01);
            set_array_buffer(memory, buffer, WriteBarrierMode::UpdateWriteBarrier, &mut barrier);
            assert_eq!(barrier.calls, 1);
            assert_eq!(array_buffer_of(memory), buffer);
            let backing = Tagged::<Object>::from_raw(0x2c03);
            set_managed_backing_store(memory, backing, WriteBarrierMode::SkipWriteBarrier, &mut NoWriteBarrier);
            assert_eq!(managed_backing_store_of(memory), backing);
            set_maximum_pages(memory, K_WMEM_NO_MAXIMUM);
            assert_eq!(maximum_pages_of(memory), -1);
            assert!(!has_maximum_pages_of(memory));
            set_maximum_pages(memory, 12);
            assert_eq!(maximum_pages_of(memory), 12);
            assert!(has_maximum_pages_of(memory));
            let instances = Tagged::<WeakArrayList>::from_raw(0x2c05);
            set_instances(memory, instances, WriteBarrierMode::SkipWriteBarrier, &mut NoWriteBarrier);
            assert_eq!(instances_of(memory), instances);
            assert_eq!(address_type_of(memory), AddressType::I32);
            assert!(!is_memory64_of(memory));
            set_address_type(memory, AddressType::I64);
            assert!(is_memory64_of(memory));
            set_padding_for_flags_0(memory, 0x11);
            set_padding_for_flags_1(memory, 0x2233);
            set_padding_for_flags_2(memory, 0x44556677);
            assert_eq!(padding_for_flags_0_of(memory), 0x11);
            assert_eq!(padding_for_flags_1_of(memory), 0x2233);
            assert_eq!(padding_for_flags_2_of(memory), 0x44556677);
        }
    }

    /// Проверяет поля WasmGlobalObject и storage-доступы значений.
    #[test]
    fn wasm_global_object_storage() {
        assert_eq!(K_WGO_TRUSTED_DATA_OFFSET, 24);
        assert_eq!(K_WGO_BUFFER_OFFSET, 32);
        assert_eq!(K_WGO_OFFSET_OFFSET, 40);
        assert_eq!(K_WGO_RAW_TYPE_OFFSET, 48);
        assert_eq!(K_WGO_IS_MUTABLE_OFFSET, 56);
        assert_eq!(K_WASM_GLOBAL_OBJECT_HEADER_SIZE, 64);
        let mut buf = GlobalBuffer([0u8; 64]);
        let mut bytes_buf = BytesBuffer([0u8; 32]);
        let base = std::ptr::addr_of_mut!(buf.0) as usize;
        let bytes_base = std::ptr::addr_of_mut!(bytes_buf.0) as usize;
        let global = Tagged::<WasmGlobalObject>::from_heap_address(base);
        let bytes = Tagged::<ByteArray>::from_heap_address(bytes_base);
        let mut barrier = RecordingBarrier::default();
        // SAFETY: объекты внутри валидных выровненных буферов.
        unsafe {
            set_trusted_data_slot_word(global, 0xaaaa_0300);
            assert_eq!(trusted_data_slot_word(global), 0xaaaa_0300);
            set_buffer(global, bytes.unchecked_cast::<Object>(), WriteBarrierMode::SkipWriteBarrier, &mut NoWriteBarrier);
            assert_eq!(buffer_of(global), bytes.unchecked_cast::<Object>());
            // Смещение storage: tagged-указатель буфера + 15 даёт первый байт данных.
            set_offset(global, 15);
            assert_eq!(offset_of(global), 15);
            assert_eq!(storage_address_of(global), bytes_base + 16);
            set_i32_of(global, 0x1122_3344);
            assert_eq!(get_i32_of(global), 0x1122_3344);
            set_i64_of(global, -77);
            assert_eq!(get_i64_of(global), -77);
            set_f32_of(global, 1.5f32);
            assert_eq!(get_f32_of(global), 1.5f32);
            set_f64_of(global, -2.25f64);
            assert_eq!(get_f64_of(global), -2.25f64);
            set_raw_type(global, 42);
            assert_eq!(raw_type_of(global), 42);
            set_is_mutable(global, 1);
            assert_eq!(is_mutable_of(global), 1);
            // Ref-значение лежит слотом в storage.
            let reference = Tagged::<Object>::from_raw(0x2c07);
            set_ref_of(global, reference, WriteBarrierMode::UpdateWriteBarrier, &mut barrier);
            assert_eq!(get_ref_of(global), reference);
        }
    }
}
