//! Порт `WasmInstanceObject` и `WasmTrustedInstanceData` из
//! `wasm/wasm-objects.h` и `wasm-objects-inl.h` эталона R0 для
//! 64-битной цели.
//!
//! WasmInstanceObject поверх JSObject (24): trusted_data
//! trusted-слот @24 сырым словом без разрешения таблицей,
//! module_object @32, exports_object @40; заголовок 48.
//! WasmTrustedInstanceData поверх ExposedTrustedObject (8 в
//! целевой схеме): protected dispatch/imports/globals-слоты,
//! primitive-указатели memory0_start/size, jump_table_start,
//! hook и tiering_budget сырыми usize-слотами, tagged/protected
//! поля по FIELD_LIST эталона без Drumbrake-полей целевой сборки
//! (v8_enable_drumbrake=false в реестре), break_on_entry u8 @208;
//! заголовок 216. memory_base/size читают пары адрес/размер из
//! TrustedFixedAddressArray с SBXCHECK-проверками оригинала как
//! assert; native_module()/module() deref — слои CppGC/Wasm.


use super::fixed_array::get as fixed_get;
use super::tagged::{
    ByteArray, FixedArray, HeapObject, JSObject, NativeContext, Object, Tagged, TrustedFixedArray,
    TrustedFixedArrayBase, WasmInstanceObject, WasmMemoryObject, WasmModuleObject, WasmTrustedInstanceData,
    K_HEAP_OBJECT_TAG,
};
use super::tagged_field::{WriteBarrierHook, WriteBarrierMode};
use super::tagged_member::TaggedMember;
use super::trusted_fixed_array::trusted_length;

/// Смещение trusted_data_ в WasmInstanceObject.
pub const K_WIO_TRUSTED_DATA_OFFSET: usize = 24;
/// Смещение module_object_ в WasmInstanceObject.
pub const K_WIO_MODULE_OBJECT_OFFSET: usize = 32;
/// Смещение exports_object_ в WasmInstanceObject.
pub const K_WIO_EXPORTS_OBJECT_OFFSET: usize = 40;
/// Размер заголовка WasmInstanceObject (sizeof в эталоне).
pub const K_WASM_INSTANCE_OBJECT_HEADER_SIZE: usize = 48;
/// Смещение dispatch_table0 в WasmTrustedInstanceData.
pub const K_WTID_DISPATCH_TABLE0_OFFSET: usize = 8;
/// Смещение dispatch_table_for_imports в WasmTrustedInstanceData.
pub const K_WTID_DISPATCH_TABLE_FOR_IMPORTS_OFFSET: usize = 16;
/// Смещение imported_mutable_globals_buffers в WasmTrustedInstanceData.
pub const K_WTID_IMPORTED_MUTABLE_GLOBALS_BUFFERS_OFFSET: usize = 24;
/// Смещение imported_mutable_globals_offsets в WasmTrustedInstanceData.
pub const K_WTID_IMPORTED_MUTABLE_GLOBALS_OFFSETS_OFFSET: usize = 32;
/// Смещение memory0_start в WasmTrustedInstanceData.
pub const K_WTID_MEMORY0_START_OFFSET: usize = 40;
/// Смещение memory0_size в WasmTrustedInstanceData.
pub const K_WTID_MEMORY0_SIZE_OFFSET: usize = 48;
/// Смещение jump_table_start в WasmTrustedInstanceData.
pub const K_WTID_JUMP_TABLE_START_OFFSET: usize = 56;
/// Смещение hook_on_function_call_address в WasmTrustedInstanceData.
pub const K_WTID_HOOK_ON_FUNCTION_CALL_ADDRESS_OFFSET: usize = 64;
/// Смещение tiering_budget_array в WasmTrustedInstanceData.
pub const K_WTID_TIERING_BUDGET_ARRAY_OFFSET: usize = 72;
/// Смещение memory_bases_and_sizes в WasmTrustedInstanceData.
pub const K_WTID_MEMORY_BASES_AND_SIZES_OFFSET: usize = 80;
/// Смещение data_segments в WasmTrustedInstanceData.
pub const K_WTID_DATA_SEGMENTS_OFFSET: usize = 88;
/// Смещение element_segments в WasmTrustedInstanceData.
pub const K_WTID_ELEMENT_SEGMENTS_OFFSET: usize = 96;
/// Смещение instance_object в WasmTrustedInstanceData.
pub const K_WTID_INSTANCE_OBJECT_OFFSET: usize = 104;
/// Смещение native_context в WasmTrustedInstanceData.
pub const K_WTID_NATIVE_CONTEXT_OFFSET: usize = 112;
/// Смещение memory_objects в WasmTrustedInstanceData.
pub const K_WTID_MEMORY_OBJECTS_OFFSET: usize = 120;
/// Смещение untagged_globals_buffer в WasmTrustedInstanceData.
pub const K_WTID_UNTAGGED_GLOBALS_BUFFER_OFFSET: usize = 128;
/// Смещение tagged_globals_buffer в WasmTrustedInstanceData.
pub const K_WTID_TAGGED_GLOBALS_BUFFER_OFFSET: usize = 136;
/// Смещение tables в WasmTrustedInstanceData.
pub const K_WTID_TABLES_OFFSET: usize = 144;
/// Смещение dispatch_tables в WasmTrustedInstanceData.
pub const K_WTID_DISPATCH_TABLES_OFFSET: usize = 152;
/// Смещение tags_table в WasmTrustedInstanceData.
pub const K_WTID_TAGS_TABLE_OFFSET: usize = 160;
/// Смещение func_refs в WasmTrustedInstanceData.
pub const K_WTID_FUNC_REFS_OFFSET: usize = 168;
/// Смещение managed_object_maps в WasmTrustedInstanceData.
pub const K_WTID_MANAGED_OBJECT_MAPS_OFFSET: usize = 176;
/// Смещение feedback_vectors в WasmTrustedInstanceData.
pub const K_WTID_FEEDBACK_VECTORS_OFFSET: usize = 184;
/// Смещение well_known_imports в WasmTrustedInstanceData.
pub const K_WTID_WELL_KNOWN_IMPORTS_OFFSET: usize = 192;
/// Смещение managed_native_module в WasmTrustedInstanceData.
pub const K_WTID_MANAGED_NATIVE_MODULE_OFFSET: usize = 200;
/// Смещение break_on_entry в WasmTrustedInstanceData.
pub const K_WTID_BREAK_ON_ENTRY_OFFSET: usize = 208;
/// Размер заголовка WasmTrustedInstanceData в целевой сборке без Drumbrake.
pub const K_WASM_TRUSTED_INSTANCE_DATA_HEADER_SIZE: usize = 216;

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

macro_rules! wt_tagged_slot {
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

wt_tagged_slot!(module_object_of, set_module_object, WasmInstanceObject, WasmModuleObject, K_WIO_MODULE_OBJECT_OFFSET);
wt_tagged_slot!(exports_object_of, set_exports_object, WasmInstanceObject, JSObject, K_WIO_EXPORTS_OBJECT_OFFSET);
wt_tagged_slot!(instance_object_of, set_instance_object, WasmTrustedInstanceData, WasmInstanceObject, K_WTID_INSTANCE_OBJECT_OFFSET);
wt_tagged_slot!(native_context_of, set_native_context, WasmTrustedInstanceData, NativeContext, K_WTID_NATIVE_CONTEXT_OFFSET);
wt_tagged_slot!(memory_objects_of, set_memory_objects, WasmTrustedInstanceData, FixedArray, K_WTID_MEMORY_OBJECTS_OFFSET);
wt_tagged_slot!(
    untagged_globals_buffer_of,
    set_untagged_globals_buffer,
    WasmTrustedInstanceData,
    ByteArray,
    K_WTID_UNTAGGED_GLOBALS_BUFFER_OFFSET
);
wt_tagged_slot!(
    tagged_globals_buffer_of,
    set_tagged_globals_buffer,
    WasmTrustedInstanceData,
    FixedArray,
    K_WTID_TAGGED_GLOBALS_BUFFER_OFFSET
);
wt_tagged_slot!(tables_of, set_tables, WasmTrustedInstanceData, FixedArray, K_WTID_TABLES_OFFSET);
wt_tagged_slot!(tags_table_of, set_tags_table, WasmTrustedInstanceData, TrustedFixedArray, K_WTID_TAGS_TABLE_OFFSET);
wt_tagged_slot!(func_refs_of, set_func_refs, WasmTrustedInstanceData, FixedArray, K_WTID_FUNC_REFS_OFFSET);
wt_tagged_slot!(managed_object_maps_of, set_managed_object_maps, WasmTrustedInstanceData, FixedArray, K_WTID_MANAGED_OBJECT_MAPS_OFFSET);
wt_tagged_slot!(feedback_vectors_of, set_feedback_vectors, WasmTrustedInstanceData, FixedArray, K_WTID_FEEDBACK_VECTORS_OFFSET);
wt_tagged_slot!(well_known_imports_of, set_well_known_imports, WasmTrustedInstanceData, FixedArray, K_WTID_WELL_KNOWN_IMPORTS_OFFSET);
wt_tagged_slot!(element_segments_of, set_element_segments, WasmTrustedInstanceData, FixedArray, K_WTID_ELEMENT_SEGMENTS_OFFSET);
wt_tagged_slot!(
    imported_mutable_globals_buffers_of,
    set_imported_mutable_globals_buffers,
    WasmTrustedInstanceData,
    FixedArray,
    K_WTID_IMPORTED_MUTABLE_GLOBALS_BUFFERS_OFFSET
);
wt_tagged_slot!(
    dispatch_table0_of,
    set_dispatch_table0,
    WasmTrustedInstanceData,
    Object,
    K_WTID_DISPATCH_TABLE0_OFFSET
);
wt_tagged_slot!(
    dispatch_table_for_imports_of,
    set_dispatch_table_for_imports,
    WasmTrustedInstanceData,
    Object,
    K_WTID_DISPATCH_TABLE_FOR_IMPORTS_OFFSET
);
wt_tagged_slot!(
    imported_mutable_globals_offsets_of,
    set_imported_mutable_globals_offsets,
    WasmTrustedInstanceData,
    Object,
    K_WTID_IMPORTED_MUTABLE_GLOBALS_OFFSETS_OFFSET
);
wt_tagged_slot!(
    memory_bases_and_sizes_of,
    set_memory_bases_and_sizes,
    WasmTrustedInstanceData,
    Object,
    K_WTID_MEMORY_BASES_AND_SIZES_OFFSET
);
wt_tagged_slot!(data_segments_of, set_data_segments, WasmTrustedInstanceData, Object, K_WTID_DATA_SEGMENTS_OFFSET);
wt_tagged_slot!(
    dispatch_tables_of,
    set_dispatch_tables,
    WasmTrustedInstanceData,
    Object,
    K_WTID_DISPATCH_TABLES_OFFSET
);

/// Читает сырое слово trusted_data_ в WasmInstanceObject
/// (без разрешения trusted-таблицей — слой песочницы).
///
/// Вход: `instance`. Выход: слово слота trusted-указателя.
/// Зависимости: [`untagged`]. Побочные эффекты: нет.
///
/// # Safety
/// Объект обязан быть валидным WasmInstanceObject; требование безопасности.
pub unsafe fn trusted_data_slot_word(instance: Tagged<WasmInstanceObject>) -> u64 {
    // SAFETY: контракт функции — валидный WasmInstanceObject, слот на 8 байтов внутри.
    unsafe {
        std::ptr::read((untagged(instance.ptr()) + K_WIO_TRUSTED_DATA_OFFSET) as *const u64)
    }
}

/// Записывает сырое слово trusted_data_.
///
/// Вход: `instance`; `word`. Выход: нет.
/// Зависимости: [`untagged`]. Побочные эффекты: записывает слот.
///
/// # Safety
/// Объект обязан быть валидным изменяемым WasmInstanceObject; требование безопасности.
pub unsafe fn set_trusted_data_slot_word(instance: Tagged<WasmInstanceObject>, word: u64) {
    // SAFETY: контракт функции — валидный изменяемый WasmInstanceObject.
    unsafe {
        std::ptr::write((untagged(instance.ptr()) + K_WIO_TRUSTED_DATA_OFFSET) as *mut u64, word);
    }
}

/// Читает сырое слово managed_native_module (protected trusted-указатель
/// без разрешения таблицей — слой песочницы).
///
/// Вход: `data`. Выход: слово слота.
/// Зависимости: [`untagged`]. Побочные эффекты: нет.
///
/// # Safety
/// Объект обязан быть валидным WasmTrustedInstanceData; требование безопасности.
pub unsafe fn managed_native_module_slot_word(data: Tagged<WasmTrustedInstanceData>) -> u64 {
    // SAFETY: контракт функции — валидный WasmTrustedInstanceData, слот на 8 байтов внутри.
    unsafe {
        std::ptr::read((untagged(data.ptr()) + K_WTID_MANAGED_NATIVE_MODULE_OFFSET) as *const u64)
    }
}

/// Записывает сырое слово managed_native_module.
///
/// Вход: `data`; `word`. Выход: нет.
/// Зависимости: [`untagged`]. Побочные эффекты: записывает слот.
///
/// # Safety
/// Объект обязан быть валидным изменяемым WasmTrustedInstanceData; требование безопасности.
pub unsafe fn set_managed_native_module_slot_word(data: Tagged<WasmTrustedInstanceData>, word: u64) {
    // SAFETY: контракт функции — валидный изменяемый WasmTrustedInstanceData.
    unsafe {
        std::ptr::write((untagged(data.ptr()) + K_WTID_MANAGED_NATIVE_MODULE_OFFSET) as *mut u64, word);
    }
}

macro_rules! wt_usize_slot {
    ($getter:ident, $setter:ident, $offset:ident) => {
        /// Читает сырой usize-слот TrustedInstanceData plain-загрузкой.
        ///
        /// Вход: `data`. Выход: значение слота. Зависимости: [`untagged`]. Побочные эффекты: нет.
        ///
        /// # Safety
        /// Объект обязан быть валидным WasmTrustedInstanceData; требование безопасности.
        pub unsafe fn $getter(data: Tagged<WasmTrustedInstanceData>) -> usize {
            // SAFETY: контракт аксессора — валидный WasmTrustedInstanceData.
            unsafe {
                std::ptr::read((untagged(data.ptr()) + $offset) as *const usize)
            }
        }

        /// Записывает сырой usize-слот plain-записью.
        ///
        /// Вход: `data`; `value`. Выход: нет. Зависимости: [`untagged`]. Побочные эффекты: записывает слот.
        ///
        /// # Safety
        /// Объект обязан быть валидным изменяемым WasmTrustedInstanceData; требование безопасности.
        pub unsafe fn $setter(data: Tagged<WasmTrustedInstanceData>, value: usize) {
            // SAFETY: контракт аксессора — валидный изменяемый WasmTrustedInstanceData.
            unsafe {
                std::ptr::write((untagged(data.ptr()) + $offset) as *mut usize, value);
            }
        }
    };
}

wt_usize_slot!(memory0_start_of, set_memory0_start, K_WTID_MEMORY0_START_OFFSET);
wt_usize_slot!(memory0_size_of, set_memory0_size, K_WTID_MEMORY0_SIZE_OFFSET);
wt_usize_slot!(jump_table_start_of, set_jump_table_start, K_WTID_JUMP_TABLE_START_OFFSET);
wt_usize_slot!(
    hook_on_function_call_address_of,
    set_hook_on_function_call_address,
    K_WTID_HOOK_ON_FUNCTION_CALL_ADDRESS_OFFSET
);
wt_usize_slot!(tiering_budget_array_of, set_tiering_budget_array, K_WTID_TIERING_BUDGET_ARRAY_OFFSET);

/// Читает break_on_entry_ plain-загрузкой u8.
///
/// Вход: `data`. Выход: значение флага.
/// Зависимости: [`untagged`]. Побочные эффекты: нет.
///
/// # Safety
/// Объект обязан быть валидным WasmTrustedInstanceData; требование безопасности.
pub unsafe fn break_on_entry_of(data: Tagged<WasmTrustedInstanceData>) -> u8 {
    // SAFETY: контракт функции — валидный WasmTrustedInstanceData.
    unsafe {
        std::ptr::read((untagged(data.ptr()) + K_WTID_BREAK_ON_ENTRY_OFFSET) as *const u8)
    }
}

/// Записывает break_on_entry_ plain-записью u8.
///
/// Вход: `data`; `value`. Выход: нет.
/// Зависимости: [`untagged`]. Побочные эффекты: записывает поле.
///
/// # Safety
/// Объект обязан быть валидным изменяемым WasmTrustedInstanceData; требование безопасности.
pub unsafe fn set_break_on_entry(data: Tagged<WasmTrustedInstanceData>, value: u8) {
    // SAFETY: контракт функции — валидный изменяемый WasmTrustedInstanceData.
    unsafe {
        std::ptr::write((untagged(data.ptr()) + K_WTID_BREAK_ON_ENTRY_OFFSET) as *mut u8, value);
    }
}

/// Объект памяти по индексу из memory_objects FixedArray
/// (memory_object эталона с приведением к WasmMemoryObject).
///
/// Вход: `data`; `memory_index`. Выход: объект памяти.
/// Зависимости: [`memory_objects_of`], [`fixed_get`]. Побочные эффекты: паника вне массива.
///
/// # Safety
/// Объект обязан быть валидным WasmTrustedInstanceData; требование безопасности.
pub unsafe fn memory_object_of(data: Tagged<WasmTrustedInstanceData>, memory_index: u32) -> Tagged<WasmMemoryObject> {
    // SAFETY: контракт функции — валидный WasmTrustedInstanceData.
    unsafe {
        fixed_get(memory_objects_of(data), memory_index).unchecked_cast::<WasmMemoryObject>()
    }
}

/// Пара адрес/размер из TrustedFixedAddressArray с SBXCHECK-проверками
/// оригинала как assert: длина чётна, индекс меньше половины.
///
/// Вход: `data`; `memory_index`; `size_slot` — false для адреса, true для размера.
/// Выход: сырое слово пары. Зависимости: [`memory_bases_and_sizes_of`], [`trusted_length`].
/// Побочные эффекты: паника при нечётной длине и выходе индекса.
///
/// # Safety
/// Объект обязан быть валидным WasmTrustedInstanceData; требование безопасности.
unsafe fn bases_word_of(data: Tagged<WasmTrustedInstanceData>, memory_index: u32, size_slot: bool) -> usize {
    // SAFETY: контракт помощника — валидный WasmTrustedInstanceData.
    unsafe {
        let bases = memory_bases_and_sizes_of(data);
        let length = trusted_length(bases.unchecked_cast::<TrustedFixedArrayBase>());
        assert!(length.is_multiple_of(2), "memory bases длина нечётна");
        assert!(memory_index < length / 2, "индекс памяти вне bases");
        let word_index = memory_index * 2 + u32::from(size_slot);
        std::ptr::read((untagged(bases.ptr()) + 16 + word_index as usize * 8) as *const usize)
    }
}

/// База памяти по индексу из TrustedFixedAddressArray (memory_base эталона).
///
/// Вход: `data`; `memory_index`. Выход: адрес базы.
/// Зависимости: [`bases_word_of`]. Побочные эффекты: паника вне пар.
///
/// # Safety
/// Объект обязан быть валидным WasmTrustedInstanceData; требование безопасности.
pub unsafe fn memory_base_of(data: Tagged<WasmTrustedInstanceData>, memory_index: u32) -> usize {
    // SAFETY: контракт функции — валидный WasmTrustedInstanceData.
    unsafe {
        bases_word_of(data, memory_index, false)
    }
}

/// Размер памяти по индексу из TrustedFixedAddressArray (memory_size эталона).
///
/// Вход: `data`; `memory_index`. Выход: размер в байтах.
/// Зависимости: [`bases_word_of`]. Побочные эффекты: паника вне пар.
///
/// # Safety
/// Объект обязан быть валидным WasmTrustedInstanceData; требование безопасности.
pub unsafe fn memory_size_of(data: Tagged<WasmTrustedInstanceData>, memory_index: u32) -> usize {
    // SAFETY: контракт функции — валидный WasmTrustedInstanceData.
    unsafe {
        bases_word_of(data, memory_index, true)
    }
}

#[cfg(test)]
mod tests {
    use super::super::tagged::{
        ByteArray, FixedArray, JSObject, NativeContext, Object, Tagged, WasmInstanceObject, WasmMemoryObject,
        WasmModuleObject, WasmTrustedInstanceData,
    };
    use super::super::tagged_field::{NoWriteBarrier, RecordingBarrier, WriteBarrierMode};
    use super::super::wasm_instance::*;

    /// Буферы WasmInstanceObject (48) и WasmTrustedInstanceData (216).
    #[repr(align(8))]
    struct InstanceBuffer([u8; 48]);
    #[repr(align(8))]
    struct TrustedBuffer([u8; 216]);

    /// Проверяет слоты WasmInstanceObject.
    #[test]
    fn wasm_instance_object_slots() {
        assert_eq!(K_WIO_TRUSTED_DATA_OFFSET, 24);
        assert_eq!(K_WIO_MODULE_OBJECT_OFFSET, 32);
        assert_eq!(K_WIO_EXPORTS_OBJECT_OFFSET, 40);
        assert_eq!(K_WASM_INSTANCE_OBJECT_HEADER_SIZE, 48);
        let mut buf = InstanceBuffer([0u8; 48]);
        let instance = Tagged::<WasmInstanceObject>::from_heap_address(std::ptr::addr_of_mut!(buf.0) as usize);
        let mut barrier = RecordingBarrier::default();
        // SAFETY: объект внутри валидного выровненного буфера.
        unsafe {
            set_trusted_data_slot_word(instance, 0xaaaa_0400);
            assert_eq!(trusted_data_slot_word(instance), 0xaaaa_0400);
            let module = Tagged::<WasmModuleObject>::from_raw(0x2d01);
            set_module_object(instance, module, WriteBarrierMode::UpdateWriteBarrier, &mut barrier);
            assert_eq!(barrier.calls, 1);
            assert_eq!(module_object_of(instance), module);
            let exports = Tagged::<JSObject>::from_raw(0x2d03);
            set_exports_object(instance, exports, WriteBarrierMode::SkipWriteBarrier, &mut NoWriteBarrier);
            assert_eq!(exports_object_of(instance), exports);
        }
    }

    /// Проверяет ключевые поля WasmTrustedInstanceData и memory-доступы.
    #[test]
    fn wasm_trusted_instance_data_fields() {
        assert_eq!(K_WTID_DISPATCH_TABLE0_OFFSET, 8);
        assert_eq!(K_WTID_DISPATCH_TABLE_FOR_IMPORTS_OFFSET, 16);
        assert_eq!(K_WTID_IMPORTED_MUTABLE_GLOBALS_BUFFERS_OFFSET, 24);
        assert_eq!(K_WTID_IMPORTED_MUTABLE_GLOBALS_OFFSETS_OFFSET, 32);
        assert_eq!(K_WTID_MEMORY0_START_OFFSET, 40);
        assert_eq!(K_WTID_MEMORY0_SIZE_OFFSET, 48);
        assert_eq!(K_WTID_JUMP_TABLE_START_OFFSET, 56);
        assert_eq!(K_WTID_HOOK_ON_FUNCTION_CALL_ADDRESS_OFFSET, 64);
        assert_eq!(K_WTID_TIERING_BUDGET_ARRAY_OFFSET, 72);
        assert_eq!(K_WTID_MEMORY_BASES_AND_SIZES_OFFSET, 80);
        assert_eq!(K_WTID_DATA_SEGMENTS_OFFSET, 88);
        assert_eq!(K_WTID_ELEMENT_SEGMENTS_OFFSET, 96);
        assert_eq!(K_WTID_INSTANCE_OBJECT_OFFSET, 104);
        assert_eq!(K_WTID_NATIVE_CONTEXT_OFFSET, 112);
        assert_eq!(K_WTID_MEMORY_OBJECTS_OFFSET, 120);
        assert_eq!(K_WTID_UNTAGGED_GLOBALS_BUFFER_OFFSET, 128);
        assert_eq!(K_WTID_TAGGED_GLOBALS_BUFFER_OFFSET, 136);
        assert_eq!(K_WTID_TABLES_OFFSET, 144);
        assert_eq!(K_WTID_DISPATCH_TABLES_OFFSET, 152);
        assert_eq!(K_WTID_TAGS_TABLE_OFFSET, 160);
        assert_eq!(K_WTID_FUNC_REFS_OFFSET, 168);
        assert_eq!(K_WTID_MANAGED_OBJECT_MAPS_OFFSET, 176);
        assert_eq!(K_WTID_FEEDBACK_VECTORS_OFFSET, 184);
        assert_eq!(K_WTID_WELL_KNOWN_IMPORTS_OFFSET, 192);
        assert_eq!(K_WTID_MANAGED_NATIVE_MODULE_OFFSET, 200);
        assert_eq!(K_WTID_BREAK_ON_ENTRY_OFFSET, 208);
        assert_eq!(K_WASM_TRUSTED_INSTANCE_DATA_HEADER_SIZE, 216);
        let mut buf = TrustedBuffer([0u8; 216]);
        let base = std::ptr::addr_of_mut!(buf.0) as usize;
        let data = Tagged::<WasmTrustedInstanceData>::from_heap_address(base);
        let mut barrier = RecordingBarrier::default();
        // SAFETY: объект внутри валидного выровненного буфера.
        unsafe {
            let dispatch0 = Tagged::<Object>::from_raw(0x2e01);
            set_dispatch_table0(data, dispatch0, WriteBarrierMode::UpdateWriteBarrier, &mut barrier);
            assert_eq!(barrier.calls, 1);
            assert_eq!(dispatch_table0_of(data), dispatch0);
            let globals = Tagged::<ByteArray>::from_raw(0x2e03);
            set_untagged_globals_buffer(data, globals, WriteBarrierMode::SkipWriteBarrier, &mut NoWriteBarrier);
            assert_eq!(untagged_globals_buffer_of(data), globals);
            let tagged_globals = Tagged::<FixedArray>::from_raw(0x2e05);
            set_tagged_globals_buffer(data, tagged_globals, WriteBarrierMode::SkipWriteBarrier, &mut NoWriteBarrier);
            assert_eq!(tagged_globals_buffer_of(data), tagged_globals);
            let instance_object = Tagged::<WasmInstanceObject>::from_raw(0x2e07);
            set_instance_object(data, instance_object, WriteBarrierMode::SkipWriteBarrier, &mut NoWriteBarrier);
            assert_eq!(instance_object_of(data), instance_object);
            let native_context = Tagged::<NativeContext>::from_raw(0x2e09);
            set_native_context(data, native_context, WriteBarrierMode::SkipWriteBarrier, &mut NoWriteBarrier);
            assert_eq!(native_context_of(data), native_context);
            set_memory0_start(data, 0x1000_0000);
            assert_eq!(memory0_start_of(data), 0x1000_0000);
            set_memory0_size(data, 65536);
            assert_eq!(memory0_size_of(data), 65536);
            set_jump_table_start(data, 0x2000_0000);
            assert_eq!(jump_table_start_of(data), 0x2000_0000);
            set_hook_on_function_call_address(data, 0x3000_0000);
            assert_eq!(hook_on_function_call_address_of(data), 0x3000_0000);
            set_tiering_budget_array(data, 0x4000_0000);
            assert_eq!(tiering_budget_array_of(data), 0x4000_0000);
            set_managed_native_module_slot_word(data, 0xbbbb_0500);
            assert_eq!(managed_native_module_slot_word(data), 0xbbbb_0500);
            set_break_on_entry(data, 1);
            assert_eq!(break_on_entry_of(data), 1);
            // memory_objects/memory_bases_and_sizes фикстуры ниже в том же тесте через слоты вызывающего.
            let _ = (Tagged::<WasmMemoryObject>::default(), Tagged::<FixedArray>::default());
        }
    }

    /// Буфер TrustedFixedAddressArray на 2 адреса/размера.
    #[repr(align(8))]
    struct BasesBuffer([u8; 32]);

    /// Проверяет memory_base/memory_size поверх массива баз.
    #[test]
    fn wasm_trusted_memory_accessors() {
        let mut buf = TrustedBuffer([0u8; 216]);
        let mut bases_buf = BasesBuffer([0u8; 32]);
        let base = std::ptr::addr_of_mut!(buf.0) as usize;
        let bases_base = std::ptr::addr_of_mut!(bases_buf.0) as usize;
        let data = Tagged::<WasmTrustedInstanceData>::from_heap_address(base);
        let bases = Tagged::<Object>::from_heap_address(bases_base);
        // SAFETY: объекты внутри валидных выровненных буферов.
        unsafe {
            std::ptr::write((bases_base + 8) as *mut u32, 2);
            std::ptr::write((bases_base + 16) as *mut u64, 0x5000_0000u64);
            std::ptr::write((bases_base + 24) as *mut u64, 4096u64);
            set_memory_bases_and_sizes(data, bases, WriteBarrierMode::SkipWriteBarrier, &mut NoWriteBarrier);
            assert_eq!(memory_base_of(data, 0), 0x5000_0000);
            assert_eq!(memory_size_of(data, 0), 4096);
        }
    }
}
