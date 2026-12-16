//! Порт `WasmModuleObject` и `WasmTableObject` из
//! `wasm/wasm-objects.h` и `wasm-objects-inl.h` эталона R0 для
//! 64-битной цели поверх базы JSObject (заголовок 24 байта).
//!
//! WasmModuleObject: managed_native_module @24 и script @32
//! Object-слотами (типы CppGCManaged<NativeModule> и Script —
//! слои CppGC/скриптов), deref native_module() — слой CppGC.
//! WasmTableObject: entries @24, current_length Smi @32,
//! maximum_length @40, raw_type Smi @48, trusted_dispatch_table
//! @56 и trusted_data @64 сырыми словами trusted-указателей без
//! разрешения таблицей (слой песочницы), address_type u8 @72 и
//! паддинги @73/@74/@76; заголовок 80. Grow/Set/Get/Fill таблиц с
//! dispatch-таблицей и maximum_length_u64 с BigInt — слои
//! Wasm-инстанса/больших чисел.


use super::smi::from_int;
use super::tagged::{FixedArray, HeapObject, Object, Smi, Tagged, WasmModuleObject, WasmTableObject, K_HEAP_OBJECT_TAG};
use super::tagged_field::{WriteBarrierHook, WriteBarrierMode};
use super::tagged_member::TaggedMember;

/// Смещение managed_native_module_ в WasmModuleObject.
pub const K_WMO_MANAGED_NATIVE_MODULE_OFFSET: usize = 24;
/// Смещение script_ в WasmModuleObject.
pub const K_WMO_SCRIPT_OFFSET: usize = 32;
/// Размер заголовка WasmModuleObject (sizeof в эталоне).
pub const K_WASM_MODULE_OBJECT_HEADER_SIZE: usize = 40;
/// Смещение entries_ в WasmTableObject.
pub const K_WTO_ENTRIES_OFFSET: usize = 24;
/// Смещение current_length_ в WasmTableObject.
pub const K_WTO_CURRENT_LENGTH_OFFSET: usize = 32;
/// Смещение maximum_length_ в WasmTableObject.
pub const K_WTO_MAXIMUM_LENGTH_OFFSET: usize = 40;
/// Смещение raw_type_ в WasmTableObject.
pub const K_WTO_RAW_TYPE_OFFSET: usize = 48;
/// Смещение trusted_dispatch_table_ в WasmTableObject.
pub const K_WTO_TRUSTED_DISPATCH_TABLE_OFFSET: usize = 56;
/// Смещение trusted_data_ в WasmTableObject.
pub const K_WTO_TRUSTED_DATA_OFFSET: usize = 64;
/// Смещение address_type_ в WasmTableObject.
pub const K_WTO_ADDRESS_TYPE_OFFSET: usize = 72;
/// Размер заголовка WasmTableObject (sizeof в эталоне).
pub const K_WASM_TABLE_OBJECT_HEADER_SIZE: usize = 80;

/// Тип адреса Wasm (AddressType в wasm-module.h эталона).
#[repr(u8)]
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum AddressType {
    /// 32-битный адрес.
    I32 = 0,
    /// 64-битный адрес.
    I64 = 1,
}

impl AddressType {
    /// Числовое значение типа адреса.
    pub const fn value(self) -> u8 {
        self as u8
    }

    /// Преобразует байт в тип адреса; недопустимые значения паникуют.
    ///
    /// Вход: `bits`. Выход: тип адреса. Зависимости: нет. Побочные эффекты: паника вне 0/1.
    pub const fn from_bits(bits: u8) -> Self {
        match bits {
            0 => AddressType::I32,
            1 => AddressType::I64,
            _ => panic!("недопустимый AddressType из поля объекта"),
        }
    }
}

/// Адрес объекта без тега по тегированному значению.
///
/// Вход: `ptr`. Выход: адрес в куче. Зависимости: нет. Побочные эффекты: нет.
const fn untagged(ptr: usize) -> usize {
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

macro_rules! wasm_object_slot {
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

wasm_object_slot!(
    managed_native_module_of,
    set_managed_native_module,
    WasmModuleObject,
    Object,
    K_WMO_MANAGED_NATIVE_MODULE_OFFSET
);
wasm_object_slot!(script_of, set_script, WasmModuleObject, Object, K_WMO_SCRIPT_OFFSET);
wasm_object_slot!(entries_of, set_entries, WasmTableObject, FixedArray, K_WTO_ENTRIES_OFFSET);
wasm_object_slot!(maximum_length_of, set_maximum_length, WasmTableObject, Object, K_WTO_MAXIMUM_LENGTH_OFFSET);

/// Читает current_length_ как Smi int.
///
/// Вход: `table`. Выход: текущая длина таблицы.
/// Зависимости: [`member_at`]. Побочные эффекты: нет.
///
/// # Safety
/// Объект обязан быть валидным WasmTableObject; требование безопасности.
pub unsafe fn current_length_of(table: Tagged<WasmTableObject>) -> i32 {
    // SAFETY: контракт функции — валидный WasmTableObject.
    unsafe {
        member_at::<Smi>(untagged(table.ptr()), K_WTO_CURRENT_LENGTH_OFFSET).load().value()
    }
}

/// Записывает current_length_ Smi без барьера.
///
/// Вход: `table`; `value`. Выход: нет.
/// Зависимости: [`member_at`]. Побочные эффекты: записывает слот.
///
/// # Safety
/// Объект обязан быть валидным изменяемым WasmTableObject; требование безопасности.
pub unsafe fn set_current_length(table: Tagged<WasmTableObject>, value: i32) {
    // SAFETY: контракт функции — валидный изменяемый WasmTableObject.
    unsafe {
        member_at::<Smi>(untagged(table.ptr()), K_WTO_CURRENT_LENGTH_OFFSET).store_no_write_barrier(from_int(value));
    }
}

/// Читает raw_type_ как Smi int.
///
/// Вход: `table`. Выход: сырой тип таблицы.
/// Зависимости: [`member_at`]. Побочные эффекты: нет.
///
/// # Safety
/// Объект обязан быть валидным WasmTableObject; требование безопасности.
pub unsafe fn raw_type_of(table: Tagged<WasmTableObject>) -> i32 {
    // SAFETY: контракт функции — валидный WasmTableObject.
    unsafe {
        member_at::<Smi>(untagged(table.ptr()), K_WTO_RAW_TYPE_OFFSET).load().value()
    }
}

/// Записывает raw_type_ Smi без барьера.
///
/// Вход: `table`; `value`. Выход: нет.
/// Зависимости: [`member_at`]. Побочные эффекты: записывает слот.
///
/// # Safety
/// Объект обязан быть валидным изменяемым WasmTableObject; требование безопасности.
pub unsafe fn set_raw_type(table: Tagged<WasmTableObject>, value: i32) {
    // SAFETY: контракт функции — валидный изменяемый WasmTableObject.
    unsafe {
        member_at::<Smi>(untagged(table.ptr()), K_WTO_RAW_TYPE_OFFSET).store_no_write_barrier(from_int(value));
    }
}

/// Читает сырое слово trusted_dispatch_table_ (без разрешения trusted-таблицей).
///
/// Вход: `table`. Выход: слово слота trusted-указателя.
/// Зависимости: [`untagged`]. Побочные эффекты: нет.
///
/// # Safety
/// Объект обязан быть валидным WasmTableObject; требование безопасности.
pub unsafe fn trusted_dispatch_table_slot_word(table: Tagged<WasmTableObject>) -> u64 {
    // SAFETY: контракт функции — валидный WasmTableObject, слот на 8 байтов внутри.
    unsafe {
        std::ptr::read((untagged(table.ptr()) + K_WTO_TRUSTED_DISPATCH_TABLE_OFFSET) as *const u64)
    }
}

/// Записывает сырое слово trusted_dispatch_table_.
///
/// Вход: `table`; `word`. Выход: нет.
/// Зависимости: [`untagged`]. Побочные эффекты: записывает слот.
///
/// # Safety
/// Объект обязан быть валидным изменяемым WasmTableObject; требование безопасности.
pub unsafe fn set_trusted_dispatch_table_slot_word(table: Tagged<WasmTableObject>, word: u64) {
    // SAFETY: контракт функции — валидный изменяемый WasmTableObject.
    unsafe {
        std::ptr::write((untagged(table.ptr()) + K_WTO_TRUSTED_DISPATCH_TABLE_OFFSET) as *mut u64, word);
    }
}

/// Читает сырое слово trusted_data_ (без разрешения trusted-таблицей).
///
/// Вход: `table`. Выход: слово слота trusted-указателя.
/// Зависимости: [`untagged`]. Побочные эффекты: нет.
///
/// # Safety
/// Объект обязан быть валидным WasmTableObject; требование безопасности.
pub unsafe fn trusted_data_slot_word(table: Tagged<WasmTableObject>) -> u64 {
    // SAFETY: контракт функции — валидный WasmTableObject, слот на 8 байтов внутри.
    unsafe {
        std::ptr::read((untagged(table.ptr()) + K_WTO_TRUSTED_DATA_OFFSET) as *const u64)
    }
}

/// Записывает сырое слово trusted_data_.
///
/// Вход: `table`; `word`. Выход: нет.
/// Зависимости: [`untagged`]. Побочные эффекты: записывает слот.
///
/// # Safety
/// Объект обязан быть валидным изменяемым WasmTableObject; требование безопасности.
pub unsafe fn set_trusted_data_slot_word(table: Tagged<WasmTableObject>, word: u64) {
    // SAFETY: контракт функции — валидный изменяемый WasmTableObject.
    unsafe {
        std::ptr::write((untagged(table.ptr()) + K_WTO_TRUSTED_DATA_OFFSET) as *mut u64, word);
    }
}

/// Читает address_type_ обычной загрузкой u8 с преобразованием в enum.
///
/// Вход: `table`. Выход: тип адреса. Зависимости: [`untagged`]. Побочные эффекты: паника при недопустимом байте.
///
/// # Safety
/// Объект обязан быть валидным WasmTableObject; требование безопасности.
pub unsafe fn address_type_of(table: Tagged<WasmTableObject>) -> AddressType {
    // SAFETY: контракт функции — валидный WasmTableObject.
    unsafe {
        AddressType::from_bits(std::ptr::read((untagged(table.ptr()) + K_WTO_ADDRESS_TYPE_OFFSET) as *const u8))
    }
}

/// Записывает address_type_ обычной записью u8.
///
/// Вход: `table`; `value`. Выход: нет.
/// Зависимости: [`untagged`]. Побочные эффекты: записывает поле.
///
/// # Safety
/// Объект обязан быть валидным изменяемым WasmTableObject; требование безопасности.
pub unsafe fn set_address_type(table: Tagged<WasmTableObject>, value: AddressType) {
    // SAFETY: контракт функции — валидный изменяемый WasmTableObject.
    unsafe {
        std::ptr::write((untagged(table.ptr()) + K_WTO_ADDRESS_TYPE_OFFSET) as *mut u8, value.value());
    }
}

/// Таблица 64-битного адресного типа (is_table64 эталона).
///
/// Вход: `table`. Выход: признак I64.
/// Зависимости: [`address_type_of`]. Побочные эффекты: нет.
///
/// # Safety
/// Объект обязан быть валидным WasmTableObject; требование безопасности.
pub unsafe fn is_table64_of(table: Tagged<WasmTableObject>) -> bool {
    // SAFETY: контракт функции — валидный WasmTableObject.
    unsafe {
        address_type_of(table) == AddressType::I64
    }
}

/// Индекс внутри текущей длины таблицы (is_in_bounds эталона).
///
/// Вход: `table`; `entry_index`. Выход: признак попадания.
/// Зависимости: [`current_length_of`]. Побочные эффекты: нет.
///
/// # Safety
/// Объект обязан быть валидным WasmTableObject; требование безопасности.
pub unsafe fn is_in_bounds_of(table: Tagged<WasmTableObject>, entry_index: u32) -> bool {
    // SAFETY: контракт функции — валидный WasmTableObject.
    unsafe {
        entry_index < current_length_of(table) as u32
    }
}

/// Читает padding_for_address_type_0_ (@73) plain-загрузкой u8.
///
/// Вход: `table`. Выход: байт паддинга. Зависимости: [`untagged`]. Побочные эффекты: нет.
///
/// # Safety
/// Объект обязан быть валидным WasmTableObject; требование безопасности.
pub unsafe fn padding_for_address_type_0_of(table: Tagged<WasmTableObject>) -> u8 {
    // SAFETY: контракт функции — валидный WasmTableObject.
    unsafe {
        std::ptr::read((untagged(table.ptr()) + K_WTO_ADDRESS_TYPE_OFFSET + 1) as *const u8)
    }
}

/// Записывает padding_for_address_type_0_ plain-записью u8.
///
/// Вход: `table`; `value`. Выход: нет. Зависимости: [`untagged`]. Побочные эффекты: записывает поле.
///
/// # Safety
/// Объект обязан быть валидным изменяемым WasmTableObject; требование безопасности.
pub unsafe fn set_padding_for_address_type_0(table: Tagged<WasmTableObject>, value: u8) {
    // SAFETY: контракт функции — валидный изменяемый WasmTableObject.
    unsafe {
        std::ptr::write((untagged(table.ptr()) + K_WTO_ADDRESS_TYPE_OFFSET + 1) as *mut u8, value);
    }
}

/// Читает padding_for_address_type_1_ (@74) plain-загрузкой u16.
///
/// Вход: `table`. Выход: полуслово паддинга. Зависимости: [`untagged`]. Побочные эффекты: нет.
///
/// # Safety
/// Объект обязан быть валидным WasmTableObject; требование безопасности.
pub unsafe fn padding_for_address_type_1_of(table: Tagged<WasmTableObject>) -> u16 {
    // SAFETY: контракт функции — валидный WasmTableObject.
    unsafe {
        std::ptr::read((untagged(table.ptr()) + K_WTO_ADDRESS_TYPE_OFFSET + 2) as *const u16)
    }
}

/// Записывает padding_for_address_type_1_ plain-записью u16.
///
/// Вход: `table`; `value`. Выход: нет. Зависимости: [`untagged`]. Побочные эффекты: записывает поле.
///
/// # Safety
/// Объект обязан быть валидным изменяемым WasmTableObject; требование безопасности.
pub unsafe fn set_padding_for_address_type_1(table: Tagged<WasmTableObject>, value: u16) {
    // SAFETY: контракт функции — валидный изменяемый WasmTableObject.
    unsafe {
        std::ptr::write((untagged(table.ptr()) + K_WTO_ADDRESS_TYPE_OFFSET + 2) as *mut u16, value);
    }
}

/// Читает padding_for_address_type_2_ (@76) plain-загрузкой u32.
///
/// Вход: `table`. Выход: слово паддинга. Зависимости: [`untagged`]. Побочные эффекты: нет.
///
/// # Safety
/// Объект обязан быть валидным WasmTableObject; требование безопасности.
pub unsafe fn padding_for_address_type_2_of(table: Tagged<WasmTableObject>) -> u32 {
    // SAFETY: контракт функции — валидный WasmTableObject.
    unsafe {
        std::ptr::read((untagged(table.ptr()) + K_WTO_ADDRESS_TYPE_OFFSET + 4) as *const u32)
    }
}

/// Записывает padding_for_address_type_2_ plain-записью u32.
///
/// Вход: `table`; `value`. Выход: нет. Зависимости: [`untagged`]. Побочные эффекты: записывает поле.
///
/// # Safety
/// Объект обязан быть валидным изменяемым WasmTableObject; требование безопасности.
pub unsafe fn set_padding_for_address_type_2(table: Tagged<WasmTableObject>, value: u32) {
    // SAFETY: контракт функции — валидный изменяемый WasmTableObject.
    unsafe {
        std::ptr::write((untagged(table.ptr()) + K_WTO_ADDRESS_TYPE_OFFSET + 4) as *mut u32, value);
    }
}

#[cfg(test)]
mod tests {
    use super::super::tagged::{FixedArray, Object, Tagged, WasmModuleObject, WasmTableObject};
    use super::super::tagged_field::{NoWriteBarrier, RecordingBarrier, WriteBarrierMode};
    use super::super::wasm_objects::*;

    /// Буферы WasmModuleObject (40) и WasmTableObject (80) поверх JSObject-заголовка.
    #[repr(align(8))]
    struct ModuleBuffer([u8; 40]);
    #[repr(align(8))]
    struct TableBuffer([u8; 80]);

    /// Проверяет слоты WasmModuleObject.
    #[test]
    fn wasm_module_object_slots() {
        assert_eq!(K_WMO_MANAGED_NATIVE_MODULE_OFFSET, 24);
        assert_eq!(K_WMO_SCRIPT_OFFSET, 32);
        assert_eq!(K_WASM_MODULE_OBJECT_HEADER_SIZE, 40);
        let mut buf = ModuleBuffer([0u8; 40]);
        let base = std::ptr::addr_of_mut!(buf.0) as usize;
        let module = Tagged::<WasmModuleObject>::from_heap_address(base);
        let mut barrier = RecordingBarrier::default();
        // SAFETY: объект внутри валидного выровненного буфера.
        unsafe {
            let native = Tagged::<Object>::from_raw(0x2a01);
            set_managed_native_module(module, native, WriteBarrierMode::UpdateWriteBarrier, &mut barrier);
            assert_eq!(barrier.calls, 1);
            assert_eq!(managed_native_module_of(module), native);
            let script = Tagged::<Object>::from_raw(0x2a03);
            set_script(module, script, WriteBarrierMode::SkipWriteBarrier, &mut NoWriteBarrier);
            assert_eq!(script_of(module), script);
            assert_eq!(std::ptr::read((base + 24) as *const usize), native.ptr());
            assert_eq!(std::ptr::read((base + 32) as *const usize), script.ptr());
        }
    }

    /// Проверяет поля WasmTableObject, address type и границы.
    #[test]
    fn wasm_table_object_fields() {
        assert_eq!(K_WTO_ENTRIES_OFFSET, 24);
        assert_eq!(K_WTO_CURRENT_LENGTH_OFFSET, 32);
        assert_eq!(K_WTO_MAXIMUM_LENGTH_OFFSET, 40);
        assert_eq!(K_WTO_RAW_TYPE_OFFSET, 48);
        assert_eq!(K_WTO_TRUSTED_DISPATCH_TABLE_OFFSET, 56);
        assert_eq!(K_WTO_TRUSTED_DATA_OFFSET, 64);
        assert_eq!(K_WTO_ADDRESS_TYPE_OFFSET, 72);
        assert_eq!(K_WASM_TABLE_OBJECT_HEADER_SIZE, 80);
        assert_eq!(AddressType::I32.value(), 0);
        assert_eq!(AddressType::I64.value(), 1);
        let mut buf = TableBuffer([0u8; 80]);
        let base = std::ptr::addr_of_mut!(buf.0) as usize;
        let table = Tagged::<WasmTableObject>::from_heap_address(base);
        let mut barrier = RecordingBarrier::default();
        // SAFETY: объект внутри валидного выровненного буфера.
        unsafe {
            let entries = Tagged::<FixedArray>::from_raw(0x2b01);
            set_entries(table, entries, WriteBarrierMode::UpdateWriteBarrier, &mut barrier);
            assert_eq!(barrier.calls, 1);
            assert_eq!(entries_of(table), entries);
            set_current_length(table, 5);
            assert_eq!(current_length_of(table), 5);
            assert!(is_in_bounds_of(table, 4));
            assert!(!is_in_bounds_of(table, 5));
            let maximum = Tagged::<Object>::from_raw(0x2b03);
            set_maximum_length(table, maximum, WriteBarrierMode::SkipWriteBarrier, &mut NoWriteBarrier);
            assert_eq!(maximum_length_of(table), maximum);
            set_raw_type(table, 77);
            assert_eq!(raw_type_of(table), 77);
            set_trusted_dispatch_table_slot_word(table, 0xaaaa_0100);
            assert_eq!(trusted_dispatch_table_slot_word(table), 0xaaaa_0100);
            set_trusted_data_slot_word(table, 0xbbbb_0200);
            assert_eq!(trusted_data_slot_word(table), 0xbbbb_0200);
            assert_eq!(address_type_of(table), AddressType::I32);
            assert!(!is_table64_of(table));
            set_address_type(table, AddressType::I64);
            assert_eq!(address_type_of(table), AddressType::I64);
            assert!(is_table64_of(table));
            set_padding_for_address_type_0(table, 0x11);
            set_padding_for_address_type_1(table, 0x2233);
            set_padding_for_address_type_2(table, 0x44556677);
            assert_eq!(padding_for_address_type_0_of(table), 0x11);
            assert_eq!(padding_for_address_type_1_of(table), 0x2233);
            assert_eq!(padding_for_address_type_2_of(table), 0x44556677);
        }
    }

    /// Проверяет панику address_type при недопустимом байте.
    #[test]
    #[should_panic]
    fn address_type_invalid_byte_panics() {
        let mut buf = TableBuffer([0u8; 80]);
        let base = std::ptr::addr_of_mut!(buf.0) as usize;
        let table = Tagged::<WasmTableObject>::from_heap_address(base);
        // SAFETY: объект валиден; паника ожидаема по недопустимому значению.
        unsafe {
            std::ptr::write((base + 72) as *mut u8, 7);
            let _ = address_type_of(table);
        }
    }
}
