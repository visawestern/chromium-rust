//! Порт `WasmDispatchTable`, `WasmInternalFunction` и `WasmFuncRef`
//! из `wasm/wasm-objects.h` и `wasm-objects-inl.h` эталона R0 для
//! 64-битной цели.
//!
//! WasmDispatchTable поверх ExposedTrustedObject (8): length u32
//! @8 plain/acquire, capacity u32 @12, protected_offheap_data и
//! protected_uses trusted-слоты @16/@24 сырыми словами, table_type
//! u32 @32, padding @36, записи с @40 шагом 16 (target u32 code
//! pointer @+0, sig u32 @+4, implicit_arg tagged @+8).
//! SetForWrapper/SetForNonWrapper/Clear с рефкаунтами offheap-данных
//! — слой кодовой таблицы указателей. WasmInternalFunction поверх
//! ExposedTrustedObject: protected_implicit_arg @8, external @16,
//! function_index Smi @24, raw_call_target u32 @32, padding @36,
//! sig адресное слово @40 (UnalignedValueMember); размер 48.
//! WasmFuncRef поверх HeapObject: trusted_internal trusted-слот
//! @8 сырым словом; размер 16. TryGetExternal возвращает None при
//! undefined-значении внешнего слота (слой корней вызывающего).


pub use super::wasm_internal_function::*;

use super::tagged::{Object, Tagged, WasmDispatchTable, K_HEAP_OBJECT_TAG};
use super::tagged_member::TaggedMember;
use std::sync::atomic::{AtomicI32, Ordering};

/// Смещение length в WasmDispatchTable.
pub const K_WDT_LENGTH_OFFSET: usize = 8;
/// Смещение capacity в WasmDispatchTable.
pub const K_WDT_CAPACITY_OFFSET: usize = 12;
/// Смещение protected_offheap_data в WasmDispatchTable.
pub const K_WDT_PROTECTED_OFFHEAP_DATA_OFFSET: usize = 16;
/// Смещение protected_uses в WasmDispatchTable.
pub const K_WDT_PROTECTED_USES_OFFSET: usize = 24;
/// Смещение table_type в WasmDispatchTable.
pub const K_WDT_TABLE_TYPE_OFFSET: usize = 32;
/// Смещение padding_ в WasmDispatchTable.
pub const K_WDT_PADDING_OFFSET: usize = 36;
/// Смещение записей WasmDispatchTable (kEntriesOffset в эталоне).
pub const K_WDT_ENTRIES_OFFSET: usize = 40;
/// Размер заголовка WasmDispatchTable (kHeaderSize в эталоне).
pub const K_WASM_DISPATCH_TABLE_HEADER_SIZE: usize = 40;
/// Смещение target внутри записи dispatch-таблицы.
pub const K_WDT_TARGET_BIAS: usize = 0;
/// Смещение sig внутри записи dispatch-таблицы.
pub const K_WDT_SIG_BIAS: usize = 4;
/// Смещение implicit_arg внутри записи dispatch-таблицы.
pub const K_WDT_IMPLICIT_ARG_BIAS: usize = 8;
/// Размер записи dispatch-таблицы в байтах.
pub const K_WDT_ENTRY_SIZE: usize = 16;
/// Максимальная длина dispatch-таблицы ((kMaxInt − header)/entry).
pub const K_WDT_MAX_LENGTH: i32 = (i32::MAX - K_WASM_DISPATCH_TABLE_HEADER_SIZE as i32) / K_WDT_ENTRY_SIZE as i32;
/// Смещение protected_implicit_arg_ в WasmInternalFunction.
pub const K_WIF_IMPLICIT_ARG_OFFSET: usize = 8;
/// Смещение external_ в WasmInternalFunction.
pub const K_WIF_EXTERNAL_OFFSET: usize = 16;
/// Смещение function_index_ в WasmInternalFunction.
pub const K_WIF_FUNCTION_INDEX_OFFSET: usize = 24;
/// Смещение raw_call_target_ в WasmInternalFunction.
pub const K_WIF_RAW_CALL_TARGET_OFFSET: usize = 32;
/// Смещение optional_padding_ в WasmInternalFunction.
pub const K_WIF_PADDING_OFFSET: usize = 36;
/// Смещение sig_ в WasmInternalFunction.
pub const K_WIF_SIG_OFFSET: usize = 40;
/// Размер объекта WasmInternalFunction (kSize в эталоне).
pub const K_WASM_INTERNAL_FUNCTION_SIZE: usize = 48;
/// Смещение trusted_internal_ в WasmFuncRef.
pub const K_WFR_TRUSTED_INTERNAL_OFFSET: usize = 8;
/// Размер объекта WasmFuncRef (kSize в эталоне).
pub const K_WASM_FUNC_REF_SIZE: usize = 16;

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

/// Размер таблицы для заданной длины записей (SizeFor эталона).
///
/// Вход: `length` в [0, kMaxLength]. Выход: размер в байтах.
/// Зависимости: нет. Побочные эффекты: паника вне диапазона.
pub const fn size_for_entries(length: i32) -> i32 {
    assert!(length >= 0 && length <= K_WDT_MAX_LENGTH, "длина dispatch-таблицы вне диапазона");
    K_WASM_DISPATCH_TABLE_HEADER_SIZE as i32 + length * K_WDT_ENTRY_SIZE as i32
}

/// Смещение записи по индексу от начала объекта (OffsetOf эталона).
///
/// Вход: `index` меньше kMaxLength. Выход: смещение в байтах.
/// Зависимости: [`size_for_entries`]. Побочные эффекты: паника вне диапазона.
pub const fn offset_of_entry(index: i32) -> i32 {
    assert!(index >= 0 && index < K_WDT_MAX_LENGTH, "индекс dispatch-таблицы вне диапазона");
    size_for_entries(index)
}

/// Читает length plain-загрузкой i32.
///
/// Вход: `table`. Выход: текущая длина.
/// Зависимости: [`untagged`]. Побочные эффекты: нет.
///
/// # Safety
/// Объект обязан быть валидным WasmDispatchTable; требование безопасности.
pub unsafe fn length_of(table: Tagged<WasmDispatchTable>) -> i32 {
    // SAFETY: контракт функции — валидный WasmDispatchTable.
    unsafe {
        std::ptr::read((untagged(table.ptr()) + K_WDT_LENGTH_OFFSET) as *const i32)
    }
}

/// Acquire-чтение length (length(AcquireLoadTag) эталона).
///
/// Вход: `table`. Выход: текущая длина.
/// Зависимости: [`untagged`]. Побочные эффекты: нет.
///
/// # Safety
/// Объект обязан быть валидным WasmDispatchTable; требование безопасности.
pub unsafe fn length_acquire_of(table: Tagged<WasmDispatchTable>) -> i32 {
    // SAFETY: контракт функции — валидный WasmDispatchTable.
    unsafe {
        let atomic = &*((untagged(table.ptr()) + K_WDT_LENGTH_OFFSET) as *const AtomicI32);
        atomic.load(Ordering::Acquire)
    }
}

/// Записывает length plain-записью (аллокационная запись эталона).
///
/// Вход: `table`; `value`. Выход: нет.
/// Зависимости: [`untagged`]. Побочные эффекты: записывает поле.
///
/// # Safety
/// Объект обязан быть валидным изменяемым WasmDispatchTable; требование безопасности.
pub unsafe fn set_length_of(table: Tagged<WasmDispatchTable>, value: i32) {
    // SAFETY: контракт функции — валидный изменяемый WasmDispatchTable.
    unsafe {
        std::ptr::write((untagged(table.ptr()) + K_WDT_LENGTH_OFFSET) as *mut i32, value);
    }
}

/// Читает capacity plain-загрузкой i32.
///
/// Вход: `table`. Выход: ёмкость таблицы.
/// Зависимости: [`untagged`]. Побочные эффекты: нет.
///
/// # Safety
/// Объект обязан быть валидным WasmDispatchTable; требование безопасности.
pub unsafe fn capacity_of(table: Tagged<WasmDispatchTable>) -> i32 {
    // SAFETY: контракт функции — валидный WasmDispatchTable.
    unsafe {
        std::ptr::read((untagged(table.ptr()) + K_WDT_CAPACITY_OFFSET) as *const i32)
    }
}

/// Записывает capacity plain-записью (аллокационная запись).
///
/// Вход: `table`; `value`. Выход: нет.
/// Зависимости: [`untagged`]. Побочные эффекты: записывает поле.
///
/// # Safety
/// Объект обязан быть валидным изменяемым WasmDispatchTable; требование безопасности.
pub unsafe fn set_capacity_of(table: Tagged<WasmDispatchTable>, value: i32) {
    // SAFETY: контракт функции — валидный изменяемый WasmDispatchTable.
    unsafe {
        std::ptr::write((untagged(table.ptr()) + K_WDT_CAPACITY_OFFSET) as *mut i32, value);
    }
}

/// Читает сырое слово protected_offheap_data (без разрешения таблицей).
///
/// Вход: `table`. Выход: слово protected-слота.
/// Зависимости: [`untagged`]. Побочные эффекты: нет.
///
/// # Safety
/// Объект обязан быть валидным WasmDispatchTable; требование безопасности.
pub unsafe fn protected_offheap_data_slot_word(table: Tagged<WasmDispatchTable>) -> u64 {
    // SAFETY: контракт функции — валидный WasmDispatchTable, слот на 8 байтов внутри.
    unsafe {
        std::ptr::read((untagged(table.ptr()) + K_WDT_PROTECTED_OFFHEAP_DATA_OFFSET) as *const u64)
    }
}

/// Записывает сырое слово protected_offheap_data.
///
/// Вход: `table`; `word`. Выход: нет.
/// Зависимости: [`untagged`]. Побочные эффекты: записывает слот.
///
/// # Safety
/// Объект обязан быть валидным изменяемым WasmDispatchTable; требование безопасности.
pub unsafe fn set_protected_offheap_data_slot_word(table: Tagged<WasmDispatchTable>, word: u64) {
    // SAFETY: контракт функции — валидный изменяемый WasmDispatchTable.
    unsafe {
        std::ptr::write((untagged(table.ptr()) + K_WDT_PROTECTED_OFFHEAP_DATA_OFFSET) as *mut u64, word);
    }
}

/// Читает сырое слово protected_uses (без разрешения таблицей).
///
/// Вход: `table`. Выход: слово protected-слота.
/// Зависимости: [`untagged`]. Побочные эффекты: нет.
///
/// # Safety
/// Объект обязан быть валидным WasmDispatchTable; требование безопасности.
pub unsafe fn protected_uses_slot_word(table: Tagged<WasmDispatchTable>) -> u64 {
    // SAFETY: контракт функции — валидный WasmDispatchTable, слот на 8 байтов внутри.
    unsafe {
        std::ptr::read((untagged(table.ptr()) + K_WDT_PROTECTED_USES_OFFSET) as *const u64)
    }
}

/// Записывает сырое слово protected_uses.
///
/// Вход: `table`; `word`. Выход: нет.
/// Зависимости: [`untagged`]. Побочные эффекты: записывает слот.
///
/// # Safety
/// Объект обязан быть валидным изменяемым WasmDispatchTable; требование безопасности.
pub unsafe fn set_protected_uses_slot_word(table: Tagged<WasmDispatchTable>, word: u64) {
    // SAFETY: контракт функции — валидный изменяемый WasmDispatchTable.
    unsafe {
        std::ptr::write((untagged(table.ptr()) + K_WDT_PROTECTED_USES_OFFSET) as *mut u64, word);
    }
}

/// Читает table_type plain-загрузкой u32 (сырой CanonicalValueType).
///
/// Вход: `table`. Выход: сырой тип таблицы.
/// Зависимости: [`untagged`]. Побочные эффекты: нет.
///
/// # Safety
/// Объект обязан быть валидным WasmDispatchTable; требование безопасности.
pub unsafe fn table_type_of(table: Tagged<WasmDispatchTable>) -> u32 {
    // SAFETY: контракт функции — валидный WasmDispatchTable.
    unsafe {
        std::ptr::read((untagged(table.ptr()) + K_WDT_TABLE_TYPE_OFFSET) as *const u32)
    }
}

/// Записывает table_type plain-записью u32.
///
/// Вход: `table`; `value`. Выход: нет.
/// Зависимости: [`untagged`]. Побочные эффекты: записывает поле.
///
/// # Safety
/// Объект обязан быть валидным изменяемым WasmDispatchTable; требование безопасности.
pub unsafe fn set_table_type_of(table: Tagged<WasmDispatchTable>, value: u32) {
    // SAFETY: контракт функции — валидный изменяемый WasmDispatchTable.
    unsafe {
        std::ptr::write((untagged(table.ptr()) + K_WDT_TABLE_TYPE_OFFSET) as *mut u32, value);
    }
}

/// Читает padding_ plain-загрузкой u32.
///
/// Вход: `table`. Выход: слово паддинга.
/// Зависимости: [`untagged`]. Побочные эффекты: нет.
///
/// # Safety
/// Объект обязан быть валидным WasmDispatchTable; требование безопасности.
pub unsafe fn padding_of(table: Tagged<WasmDispatchTable>) -> u32 {
    // SAFETY: контракт функции — валидный WasmDispatchTable.
    unsafe {
        std::ptr::read((untagged(table.ptr()) + K_WDT_PADDING_OFFSET) as *const u32)
    }
}

/// Записывает padding_ plain-записью u32.
///
/// Вход: `table`; `value`. Выход: нет.
/// Зависимости: [`untagged`]. Побочные эффекты: записывает поле.
///
/// # Safety
/// Объект обязан быть валидным изменяемым WasmDispatchTable; требование безопасности.
pub unsafe fn set_padding_of(table: Tagged<WasmDispatchTable>, value: u32) {
    // SAFETY: контракт функции — валидный изменяемый WasmDispatchTable.
    unsafe {
        std::ptr::write((untagged(table.ptr()) + K_WDT_PADDING_OFFSET) as *mut u32, value);
    }
}

/// Проверяет индекс записи против длины (DCHECK_lt эталона как assert).
///
/// Вход: `table`; `index` меньше длины. Выход: нет.
/// Зависимости: [`length_of`]. Побочные эффекты: паника вне длины.
///
/// # Safety
/// Объект обязан быть валидным WasmDispatchTable; требование безопасности.
unsafe fn assert_entry_in_bounds(table: Tagged<WasmDispatchTable>, index: u32) {
    // SAFETY: контракт помощника — валидный WasmDispatchTable.
    unsafe {
        assert!(index < length_of(table) as u32, "индекс dispatch-таблицы вне длины");
    }
}

/// Читает target записи plain-загрузкой u32 (target эталона;
/// jitless-ветка флага wasm_jitless — слой конфигурации).
///
/// Вход: `table`; `index` меньше длины. Выход: сырой code pointer.
/// Зависимости: [`assert_entry_in_bounds`], [`offset_of_entry`]. Побочные эффекты: паника вне длины.
///
/// # Safety
/// Объект обязан быть валидным WasmDispatchTable; требование безопасности.
pub unsafe fn target_of(table: Tagged<WasmDispatchTable>, index: u32) -> u32 {
    // SAFETY: контракт функции — валидный WasmDispatchTable.
    unsafe {
        assert_entry_in_bounds(table, index);
        std::ptr::read((untagged(table.ptr()) + offset_of_entry(index as i32) as usize + K_WDT_TARGET_BIAS) as *const u32)
    }
}

/// Читает sig записи plain-загрузкой u32 (сырой CanonicalTypeIndex).
///
/// Вход: `table`; `index` меньше длины. Выход: индекс сигнатуры.
/// Зависимости: [`assert_entry_in_bounds`], [`offset_of_entry`]. Побочные эффекты: паника вне длины.
///
/// # Safety
/// Объект обязан быть валидным WasmDispatchTable; требование безопасности.
pub unsafe fn sig_of(table: Tagged<WasmDispatchTable>, index: u32) -> u32 {
    // SAFETY: контракт функции — валидный WasmDispatchTable.
    unsafe {
        assert_entry_in_bounds(table, index);
        std::ptr::read((untagged(table.ptr()) + offset_of_entry(index as i32) as usize + K_WDT_SIG_BIAS) as *const u32)
    }
}

/// Читает implicit_arg записи protected-слотом как Object
/// (implicit_arg эталона; protected-чтение без isolate — те же биты).
///
/// Вход: `table`; `index` меньше длины. Выход: implicit argument.
/// Зависимости: [`assert_entry_in_bounds`], [`member_at`]. Побочные эффекты: паника вне длины.
///
/// # Safety
/// Объект обязан быть валидным WasmDispatchTable; требование безопасности.
pub unsafe fn implicit_arg_of(table: Tagged<WasmDispatchTable>, index: u32) -> Tagged<Object> {
    // SAFETY: контракт функции — валидный WasmDispatchTable.
    unsafe {
        assert_entry_in_bounds(table, index);
        member_at::<Object>(
            untagged(table.ptr()) + offset_of_entry(index as i32) as usize,
            K_WDT_IMPLICIT_ARG_BIAS,
        )
        .load()
    }
}

#[cfg(test)]
mod tests {
    use super::super::tagged::{JSFunction, Object, Tagged, WasmDispatchTable, WasmFuncRef, WasmInternalFunction};
    use super::super::tagged_field::{NoWriteBarrier, RecordingBarrier, WriteBarrierMode};
    use super::super::wasm_dispatch_table::*;

    /// Буферы dispatch-таблицы (72), внутренней функции (48), funcref (16).
    #[repr(align(8))]
    struct TableBuffer([u8; 72]);
    #[repr(align(8))]
    struct InternalBuffer([u8; 48]);
    #[repr(align(8))]
    struct FuncRefBuffer([u8; 16]);

    /// Проверяет заголовок и записи dispatch-таблицы.
    #[test]
    fn wasm_dispatch_table_entries() {
        assert_eq!(K_WDT_LENGTH_OFFSET, 8);
        assert_eq!(K_WDT_CAPACITY_OFFSET, 12);
        assert_eq!(K_WDT_PROTECTED_OFFHEAP_DATA_OFFSET, 16);
        assert_eq!(K_WDT_PROTECTED_USES_OFFSET, 24);
        assert_eq!(K_WDT_TABLE_TYPE_OFFSET, 32);
        assert_eq!(K_WDT_PADDING_OFFSET, 36);
        assert_eq!(K_WDT_ENTRIES_OFFSET, 40);
        assert_eq!(K_WASM_DISPATCH_TABLE_HEADER_SIZE, 40);
        assert_eq!(K_WDT_TARGET_BIAS, 0);
        assert_eq!(K_WDT_SIG_BIAS, 4);
        assert_eq!(K_WDT_IMPLICIT_ARG_BIAS, 8);
        assert_eq!(K_WDT_ENTRY_SIZE, 16);
        assert_eq!(K_WDT_MAX_LENGTH, (i32::MAX - 40) / 16);
        assert_eq!(size_for_entries(2), 72);
        assert_eq!(offset_of_entry(1), 56);
        let mut buf = TableBuffer([0u8; 72]);
        let base = std::ptr::addr_of_mut!(buf.0) as usize;
        let table = Tagged::<WasmDispatchTable>::from_heap_address(base);
        // SAFETY: объект внутри валидного выровненного буфера.
        unsafe {
            set_length_of(table, 2);
            set_capacity_of(table, 4);
            assert_eq!(length_of(table), 2);
            assert_eq!(length_acquire_of(table), 2);
            assert_eq!(capacity_of(table), 4);
            set_protected_offheap_data_slot_word(table, 0xaaaa_0800);
            assert_eq!(protected_offheap_data_slot_word(table), 0xaaaa_0800);
            set_protected_uses_slot_word(table, 0xbbbb_0900);
            assert_eq!(protected_uses_slot_word(table), 0xbbbb_0900);
            set_table_type_of(table, 0x1122_3344);
            assert_eq!(table_type_of(table), 0x1122_3344);
            set_padding_of(table, 0x5566_7788);
            assert_eq!(padding_of(table), 0x5566_7788);
            std::ptr::write((base + 40) as *mut u32, 0xcafebabe);
            std::ptr::write((base + 44) as *mut u32, 77);
            let implicit = Tagged::<Object>::from_raw(0x2f01);
            std::ptr::write((base + 48) as *mut usize, implicit.ptr());
            assert_eq!(target_of(table, 0), 0xcafebabe);
            assert_eq!(sig_of(table, 0), 77);
            assert_eq!(implicit_arg_of(table, 0), implicit);
        }
    }

    /// Проверяет поля WasmInternalFunction и WasmFuncRef.
    #[test]
    fn wasm_internal_function_and_func_ref() {
        assert_eq!(K_WIF_IMPLICIT_ARG_OFFSET, 8);
        assert_eq!(K_WIF_EXTERNAL_OFFSET, 16);
        assert_eq!(K_WIF_FUNCTION_INDEX_OFFSET, 24);
        assert_eq!(K_WIF_RAW_CALL_TARGET_OFFSET, 32);
        assert_eq!(K_WIF_PADDING_OFFSET, 36);
        assert_eq!(K_WIF_SIG_OFFSET, 40);
        assert_eq!(K_WASM_INTERNAL_FUNCTION_SIZE, 48);
        assert_eq!(K_WFR_TRUSTED_INTERNAL_OFFSET, 8);
        assert_eq!(K_WASM_FUNC_REF_SIZE, 16);
        let mut buf = InternalBuffer([0u8; 48]);
        let mut ref_buf = FuncRefBuffer([0u8; 16]);
        let base = std::ptr::addr_of_mut!(buf.0) as usize;
        let internal = Tagged::<WasmInternalFunction>::from_heap_address(base);
        let func_ref = Tagged::<WasmFuncRef>::from_heap_address(std::ptr::addr_of_mut!(ref_buf.0) as usize);
        let undefined = Tagged::<Object>::from_raw(0x2f03);
        let mut barrier = RecordingBarrier::default();
        // SAFETY: объекты внутри валидных выровненных буферов.
        unsafe {
            assert!(!has_implicit_arg_of(internal));
            let implicit = Tagged::<Object>::from_raw(0x2f05);
            set_implicit_arg(internal, implicit, WriteBarrierMode::UpdateWriteBarrier, &mut barrier);
            assert_eq!(barrier.calls, 1);
            assert!(has_implicit_arg_of(internal));
            assert_eq!(internal_implicit_arg_of(internal), implicit);
            let external = Tagged::<Object>::from_raw(0x2f07);
            set_external(internal, external, WriteBarrierMode::SkipWriteBarrier, &mut NoWriteBarrier);
            assert_eq!(external_of(internal), external);
            assert_eq!(try_get_external_of(internal, undefined), Some(Tagged::<JSFunction>::from_raw(external.ptr())));
            clear_implicit_arg(internal);
            assert!(!has_implicit_arg_of(internal));
            set_function_index(internal, 42);
            assert_eq!(function_index_of(internal), 42);
            set_raw_call_target(internal, 0xdead_beef);
            assert_eq!(raw_call_target_of(internal), 0xdead_beef);
            set_padding_of_internal(internal, 0x1234_5678);
            assert_eq!(padding_of_internal(internal), 0x1234_5678);
            set_sig(internal, 0x5000_0000);
            assert_eq!(sig_address_of(internal), 0x5000_0000);
            assert!(!has_internal_of(func_ref));
            set_trusted_internal_slot_word(func_ref, 0xcccc_0a00);
            assert!(has_internal_of(func_ref));
            assert_eq!(trusted_internal_slot_word(func_ref), 0xcccc_0a00);
            assert_eq!(trusted_internal_acquire_word(func_ref), 0xcccc_0a00);
            clear_internal(func_ref);
            assert!(!has_internal_of(func_ref));
        }
    }

    /// Проверяет панику записи dispatch-таблицы вне длины.
    #[test]
    #[should_panic]
    fn dispatch_target_out_of_bounds_panics() {
        let mut buf = TableBuffer([0u8; 72]);
        let table = Tagged::<WasmDispatchTable>::from_heap_address(std::ptr::addr_of_mut!(buf.0) as usize);
        // SAFETY: объект валиден; паника ожидаема по границе длины.
        unsafe {
            set_length_of(table, 1);
            let _ = target_of(table, 1);
        }
    }
}
