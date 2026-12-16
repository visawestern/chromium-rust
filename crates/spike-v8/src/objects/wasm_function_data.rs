//! Порт `WasmFunctionData`, `WasmExportedFunctionData` и
//! `WasmImportData` из `wasm/wasm-objects.h` и `wasm-objects-inl.h`
//! эталона R0 для 64-битной цели.
//!
//! WasmFunctionData поверх ExposedTrustedObject (8): func_ref @8,
//! js_promise_flags Smi @16 (Suspend бит 0, Promise бит 1;
//! kSuspend = 0, kNoSuspend = 1, kPromise = 0 из module-instantiate.h),
//! protected_internal @24; размер 32. WasmExportedFunctionData
//! продолжает базу: protected_instance_data @32, function_index Smi
//! @40, wrapper_budget Cell @48, packed_args_size Smi @56,
//! c_wrapper_code code-pointer слот @64 сырым u32 словом без
//! разрешения кодовой таблицей; размер 72. WasmImportData поверх
//! TrustedObject (8): protected_importing_instance_data @8,
//! native_context @16, callable @24, wrapper_budget @32, sig
//! UnalignedValueMember @40, bit_field u32 @48 (Suspend бит 0),
//! padding @52; размер 56. Protected-доступы — plain Object-слоты
//! с has/clear семантикой эталона; sig — адресное слово без
//! разыменования CanonicalSig.


pub use super::wasm_import_data::*;

use super::smi::from_int;
use super::tagged::{
    Cell, HeapObject, NativeContext, Object, Smi, Tagged, WasmExportedFunctionData, WasmFuncRef, WasmFunctionData,
    WasmImportData, WasmInternalFunction, WasmTrustedInstanceData, K_HEAP_OBJECT_TAG,
};
use super::tagged_field::{WriteBarrierHook, WriteBarrierMode};
use super::tagged_member::TaggedMember;
use crate::base::bit_field::{BitField, BitFieldValue};

/// Смещение func_ref_ в WasmFunctionData.
pub const K_WFD_FUNC_REF_OFFSET: usize = 8;
/// Смещение js_promise_flags_ в WasmFunctionData.
pub const K_WFD_JS_PROMISE_FLAGS_OFFSET: usize = 16;
/// Смещение protected_internal_ в WasmFunctionData.
pub const K_WFD_PROTECTED_INTERNAL_OFFSET: usize = 24;
/// Размер объекта WasmFunctionData (kSize в эталоне).
pub const K_WASM_FUNCTION_DATA_SIZE: usize = 32;
/// Смещение protected_instance_data_ в WasmExportedFunctionData.
pub const K_WEFD_INSTANCE_DATA_OFFSET: usize = 32;
/// Смещение function_index_ в WasmExportedFunctionData.
pub const K_WEFD_FUNCTION_INDEX_OFFSET: usize = 40;
/// Смещение wrapper_budget_ в WasmExportedFunctionData.
pub const K_WEFD_WRAPPER_BUDGET_OFFSET: usize = 48;
/// Смещение packed_args_size_ в WasmExportedFunctionData.
pub const K_WEFD_PACKED_ARGS_SIZE_OFFSET: usize = 56;
/// Смещение c_wrapper_code_ в WasmExportedFunctionData.
pub const K_WEFD_C_WRAPPER_CODE_OFFSET: usize = 64;
/// Размер объекта WasmExportedFunctionData (kSize в эталоне).
pub const K_WASM_EXPORTED_FUNCTION_DATA_SIZE: usize = 72;
/// Смещение protected_importing_instance_data_ в WasmImportData.
pub const K_WID_IMPORTING_INSTANCE_DATA_OFFSET: usize = 8;
/// Смещение native_context_ в WasmImportData.
pub const K_WID_NATIVE_CONTEXT_OFFSET: usize = 16;
/// Смещение callable_ в WasmImportData.
pub const K_WID_CALLABLE_OFFSET: usize = 24;
/// Смещение wrapper_budget_ в WasmImportData.
pub const K_WID_WRAPPER_BUDGET_OFFSET: usize = 32;
/// Смещение sig_ в WasmImportData.
pub const K_WID_SIG_OFFSET: usize = 40;
/// Смещение bit_field_ в WasmImportData.
pub const K_WID_BIT_FIELD_OFFSET: usize = 48;
/// Смещение optional_padding_ в WasmImportData.
pub const K_WID_PADDING_OFFSET: usize = 52;
/// Размер объекта WasmImportData (kSize в эталоне).
pub const K_WASM_IMPORT_DATA_SIZE: usize = 56;

/// Suspend-режим Wasm (enum Suspend в module-instantiate.h эталона).
#[repr(u32)]
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum WasmSuspend {
    /// Подвеска разрешена (значение бита 0).
    Suspend = 0,
    /// Подвеска запрещена (значение бита 1).
    NoSuspend = 1,
}
impl WasmSuspend {
    /// Числовое значение бита.
    pub const fn value(self) -> u32 {
        self as u32
    }
}
impl BitFieldValue<u32> for WasmSuspend {
    /// Преобразует значение в базовое слово.
    fn to_base(self) -> u32 {
        self.value()
    }
    /// Преобразует слово обратно; недопустимые паникуют.
    fn from_base(value: u32) -> Self {
        match value {
            0 => WasmSuspend::Suspend,
            1 => WasmSuspend::NoSuspend,
            _ => panic!("недопустимый WasmSuspend из битового поля: {value}"),
        }
    }
}
/// Promise-режим Wasm (enum Promise в module-instantiate.h эталона).
#[repr(u32)]
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum WasmPromise {
    /// Промис-возврат (значение бита 0).
    Promise = 0,
    /// Без промис-возврата (значение бита 1).
    NoPromise = 1,
}
impl WasmPromise {
    /// Числовое значение бита.
    pub const fn value(self) -> u32 {
        self as u32
    }
}
impl BitFieldValue<u32> for WasmPromise {
    /// Преобразует значение в базовое слово.
    fn to_base(self) -> u32 {
        self.value()
    }
    /// Преобразует слово обратно; недопустимые паникуют.
    fn from_base(value: u32) -> Self {
        match value {
            0 => WasmPromise::Promise,
            1 => WasmPromise::NoPromise,
            _ => panic!("недопустимый WasmPromise из битового поля: {value}"),
        }
    }
}
/// Поле Suspend в js_promise_flags/bit_field (сдвиг 0 размер 1).
pub type SuspendField = BitField<WasmSuspend, u32, 0, 1>;
/// Поле Promise следом за Suspend (сдвиг 1 размер 1).
pub type PromiseField = BitField<WasmPromise, u32, 1, 1>;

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
/// Читает Smi-поле по смещению.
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
/// Записывает Smi-поле без барьера (store_no_write_barrier эталона).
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
macro_rules! wfd_slot {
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
wfd_slot!(func_ref_of, set_func_ref, WasmFunctionData, WasmFuncRef, K_WFD_FUNC_REF_OFFSET);
wfd_slot!(wrapper_budget_of_exported, set_wrapper_budget_exported, WasmExportedFunctionData, Cell, K_WEFD_WRAPPER_BUDGET_OFFSET);
wfd_slot!(wrapper_budget_of_import, set_wrapper_budget_import, WasmImportData, Cell, K_WID_WRAPPER_BUDGET_OFFSET);
wfd_slot!(native_context_of, set_native_context, WasmImportData, NativeContext, K_WID_NATIVE_CONTEXT_OFFSET);
wfd_slot!(callable_of, set_callable, WasmImportData, Object, K_WID_CALLABLE_OFFSET);

/// Задан ли internal: protected-слот не null (has_internal эталона).
///
/// Вход: `data`. Выход: признак наличия.
/// Зависимости: [`member_at`]. Побочные эффекты: нет.
///
/// # Safety
/// Объект обязан быть валидным WasmFunctionData; требование безопасности.
pub unsafe fn has_internal_of(data: Tagged<WasmFunctionData>) -> bool {
    // SAFETY: контракт функции — валидный WasmFunctionData.
    unsafe {
        member_at::<Object>(untagged(data.ptr()), K_WFD_PROTECTED_INTERNAL_OFFSET).load().ptr() != 0
    }
}
/// Читает internal с проверкой наличия (DCHECK has_internal эталона как assert).
///
/// Вход: `data`. Выход: внутренняя функция.
/// Зависимости: [`member_at`], [`has_internal_of`]. Побочные эффекты: паника при пустом слоте.
///
/// # Safety
/// Объект обязан быть валидным WasmFunctionData; требование безопасности.
pub unsafe fn internal_of(data: Tagged<WasmFunctionData>) -> Tagged<WasmInternalFunction> {
    // SAFETY: контракт функции — валидный WasmFunctionData.
    unsafe {
        assert!(has_internal_of(data), "internal отсутствует");
        member_at::<WasmInternalFunction>(untagged(data.ptr()), K_WFD_PROTECTED_INTERNAL_OFFSET).load()
    }
}
/// Записывает internal с барьером.
///
/// Вход: `data`; `value`; `mode`; `barrier`. Выход: нет.
/// Зависимости: [`member_at`]. Побочные эффекты: записывает слот и вызывает барьер.
///
/// # Safety
/// Объект обязан быть валидным WasmFunctionData; требование безопасности.
pub unsafe fn set_internal<B: WriteBarrierHook>(
    data: Tagged<WasmFunctionData>,
    value: Tagged<WasmInternalFunction>,
    mode: WriteBarrierMode,
    barrier: &mut B,
) {
    // SAFETY: контракт функции — валидный WasmFunctionData.
    unsafe {
        member_at::<WasmInternalFunction>(untagged(data.ptr()), K_WFD_PROTECTED_INTERNAL_OFFSET)
            .store_with_barrier(data.unchecked_cast::<HeapObject>(), value, mode, barrier);
    }
}
/// Очищает internal в null без барьера (clear_internal эталона).
///
/// Вход: `data`. Выход: нет.
/// Зависимости: [`member_at`]. Побочные эффекты: записывает слот.
///
/// # Safety
/// Объект обязан быть валидным изменяемым WasmFunctionData; требование безопасности.
pub unsafe fn clear_internal(data: Tagged<WasmFunctionData>) {
    // SAFETY: контракт функции — валидный изменяемый WasmFunctionData.
    unsafe {
        member_at::<Object>(untagged(data.ptr()), K_WFD_PROTECTED_INTERNAL_OFFSET)
            .store_no_write_barrier(Tagged::default());
    }
}
/// Читает js_promise_flags_ как Smi int.
///
/// Вход: `data`. Выход: упакованные флаги suspend/promise.
/// Зависимости: [`smi_at`]. Побочные эффекты: нет.
///
/// # Safety
/// Объект обязан быть валидным WasmFunctionData; требование безопасности.
pub unsafe fn js_promise_flags_of(data: Tagged<WasmFunctionData>) -> i32 {
    // SAFETY: контракт функции — валидный WasmFunctionData.
    unsafe {
        smi_at(untagged(data.ptr()), K_WFD_JS_PROMISE_FLAGS_OFFSET)
    }
}
/// Записывает js_promise_flags_ без барьера
/// (store_no_write_barrier эталона).
///
/// Вход: `data`; `value`. Выход: нет.
/// Зависимости: [`set_smi_at`]. Побочные эффекты: записывает слот.
///
/// # Safety
/// Объект обязан быть валидным изменяемым WasmFunctionData; требование безопасности.
pub unsafe fn set_js_promise_flags(data: Tagged<WasmFunctionData>, value: i32) {
    // SAFETY: контракт функции — валидный изменяемый WasmFunctionData.
    unsafe {
        set_smi_at(untagged(data.ptr()), K_WFD_JS_PROMISE_FLAGS_OFFSET, value);
    }
}
/// Promise ли функция: PromiseField равен kPromise (is_promising эталона,
/// бит 1 равен нулю).
///
/// Вход: `exported`. Выход: признак.
/// Зависимости: [`js_promise_flags_of`]. Побочные эффекты: нет.
///
/// # Safety
/// Объект обязан быть валидным WasmExportedFunctionData; требование безопасности.
pub unsafe fn is_promising_of(exported: Tagged<WasmExportedFunctionData>) -> bool {
    // SAFETY: контракт функции — валидный WasmExportedFunctionData.
    unsafe {
        PromiseField::decode(js_promise_flags_of(exported.unchecked_cast::<WasmFunctionData>()) as u32)
            == WasmPromise::Promise
    }
}
/// Задан ли instance_data: protected-слот не null (has_instance_data эталона).
///
/// Вход: `exported`. Выход: признак наличия.
/// Зависимости: [`member_at`]. Побочные эффекты: нет.
///
/// # Safety
/// Объект обязан быть валидным WasmExportedFunctionData; требование безопасности.
pub unsafe fn has_instance_data_of(exported: Tagged<WasmExportedFunctionData>) -> bool {
    // SAFETY: контракт функции — валидный WasmExportedFunctionData.
    unsafe {
        member_at::<Object>(untagged(exported.ptr()), K_WEFD_INSTANCE_DATA_OFFSET).load().ptr() != 0
    }
}
/// Читает instance_data с проверкой наличия (DCHECK has_instance_data эталона).
///
/// Вход: `exported`. Выход: доверенные данные экземпляра.
/// Зависимости: [`member_at`], [`has_instance_data_of`]. Побочные эффекты: паника при пустом слоте.
///
/// # Safety
/// Объект обязан быть валидным WasmExportedFunctionData; требование безопасности.
pub unsafe fn instance_data_of(exported: Tagged<WasmExportedFunctionData>) -> Tagged<WasmTrustedInstanceData> {
    // SAFETY: контракт функции — валидный WasmExportedFunctionData.
    unsafe {
        assert!(has_instance_data_of(exported), "instance_data отсутствует");
        member_at::<WasmTrustedInstanceData>(untagged(exported.ptr()), K_WEFD_INSTANCE_DATA_OFFSET).load()
    }
}

/// Записывает instance_data с барьером.
///
/// Вход: `exported`; `value`; `mode`; `barrier`. Выход: нет.
/// Зависимости: [`member_at`]. Побочные эффекты: записывает слот и вызывает барьер.
///
/// # Safety
/// Объект обязан быть валидным WasmExportedFunctionData; требование безопасности.
pub unsafe fn set_instance_data<B: WriteBarrierHook>(
    exported: Tagged<WasmExportedFunctionData>,
    value: Tagged<WasmTrustedInstanceData>,
    mode: WriteBarrierMode,
    barrier: &mut B,
) {
    // SAFETY: контракт функции — валидный WasmExportedFunctionData.
    unsafe {
        member_at::<WasmTrustedInstanceData>(untagged(exported.ptr()), K_WEFD_INSTANCE_DATA_OFFSET)
            .store_with_barrier(exported.unchecked_cast::<HeapObject>(), value, mode, barrier);
    }
}

/// Очищает instance_data в null без барьера (clear_instance_data эталона).
///
/// Вход: `exported`. Выход: нет.
/// Зависимости: [`member_at`]. Побочные эффекты: записывает слот.
///
/// # Safety
/// Объект обязан быть валидным изменяемым WasmExportedFunctionData; требование безопасности.
pub unsafe fn clear_instance_data(exported: Tagged<WasmExportedFunctionData>) {
    // SAFETY: контракт функции — валидный изменяемый WasmExportedFunctionData.
    unsafe {
        member_at::<Object>(untagged(exported.ptr()), K_WEFD_INSTANCE_DATA_OFFSET)
            .store_no_write_barrier(Tagged::default());
    }
}

/// Читает function_index_ как Smi int.
///
/// Вход: `exported`. Выход: индекс функции.
/// Зависимости: [`smi_at`]. Побочные эффекты: нет.
///
/// # Safety
/// Объект обязан быть валидным WasmExportedFunctionData; требование безопасности.
pub unsafe fn function_index_of(exported: Tagged<WasmExportedFunctionData>) -> i32 {
    // SAFETY: контракт функции — валидный WasmExportedFunctionData.
    unsafe {
        smi_at(untagged(exported.ptr()), K_WEFD_FUNCTION_INDEX_OFFSET)
    }
}

/// Записывает function_index_ без барьера.
///
/// Вход: `exported`; `value`. Выход: нет.
/// Зависимости: [`set_smi_at`]. Побочные эффекты: записывает слот.
///
/// # Safety
/// Объект обязан быть валидным изменяемым WasmExportedFunctionData; требование безопасности.
pub unsafe fn set_function_index(exported: Tagged<WasmExportedFunctionData>, value: i32) {
    // SAFETY: контракт функции — валидный изменяемый WasmExportedFunctionData.
    unsafe {
        set_smi_at(untagged(exported.ptr()), K_WEFD_FUNCTION_INDEX_OFFSET, value);
    }
}

/// Читает packed_args_size_ как Smi int.
///
/// Вход: `exported`. Выход: упакованный размер аргументов.
/// Зависимости: [`smi_at`]. Побочные эффекты: нет.
///
/// # Safety
/// Объект обязан быть валидным WasmExportedFunctionData; требование безопасности.
pub unsafe fn packed_args_size_of(exported: Tagged<WasmExportedFunctionData>) -> i32 {
    // SAFETY: контракт функции — валидный WasmExportedFunctionData.
    unsafe {
        smi_at(untagged(exported.ptr()), K_WEFD_PACKED_ARGS_SIZE_OFFSET)
    }
}

/// Записывает packed_args_size_ без барьера.
///
/// Вход: `exported`; `value`. Выход: нет.
/// Зависимости: [`set_smi_at`]. Побочные эффекты: записывает слот.
///
/// # Safety
/// Объект обязан быть валидным изменяемым WasmExportedFunctionData; требование безопасности.
pub unsafe fn set_packed_args_size(exported: Tagged<WasmExportedFunctionData>, value: i32) {
    // SAFETY: контракт функции — валидный изменяемый WasmExportedFunctionData.
    unsafe {
        set_smi_at(untagged(exported.ptr()), K_WEFD_PACKED_ARGS_SIZE_OFFSET, value);
    }
}

/// Читает сырое слово c_wrapper_code_ (CodePointerMember без разрешения
/// кодовой таблицей указателей — слой песочницы).
///
/// Вход: `exported`. Выход: слово code pointer слота.
/// Зависимости: [`untagged`]. Побочные эффекты: нет.
///
/// # Safety
/// Объект обязан быть валидным WasmExportedFunctionData; требование безопасности.
pub unsafe fn c_wrapper_code_slot_word(exported: Tagged<WasmExportedFunctionData>) -> u64 {
    // SAFETY: контракт функции — валидный WasmExportedFunctionData, слот на 8 байтов внутри.
    unsafe {
        std::ptr::read((untagged(exported.ptr()) + K_WEFD_C_WRAPPER_CODE_OFFSET) as *const u64)
    }
}

/// Записывает сырое слово c_wrapper_code_.
///
/// Вход: `exported`; `word`. Выход: нет.
/// Зависимости: [`untagged`]. Побочные эффекты: записывает слот.
///
/// # Safety
/// Объект обязан быть валидным изменяемым WasmExportedFunctionData; требование безопасности.
pub unsafe fn set_c_wrapper_code_slot_word(exported: Tagged<WasmExportedFunctionData>, word: u64) {
    // SAFETY: контракт функции — валидный изменяемый WasmExportedFunctionData.
    unsafe {
        std::ptr::write((untagged(exported.ptr()) + K_WEFD_C_WRAPPER_CODE_OFFSET) as *mut u64, word);
    }
}

#[cfg(test)]
mod tests {
    use super::super::tagged::{Cell, NativeContext, Object, Tagged, WasmExportedFunctionData, WasmFuncRef, WasmFunctionData, WasmImportData, WasmInternalFunction, WasmTrustedInstanceData};
    use super::super::tagged_field::{NoWriteBarrier, RecordingBarrier, WriteBarrierMode};
    use super::super::wasm_function_data::*;

    /// Буферы FunctionData (32), ExportedFunctionData (72), ImportData (56).
    #[repr(align(8))]
    struct FunctionBuffer([u8; 32]);
    #[repr(align(8))]
    struct ExportedBuffer([u8; 72]);
    #[repr(align(8))]
    struct ImportBuffer([u8; 56]);

    /// Проверяет поля WasmFunctionData.
    #[test]
    fn wasm_function_data_fields() {
        assert_eq!(K_WFD_FUNC_REF_OFFSET, 8);
        assert_eq!(K_WFD_JS_PROMISE_FLAGS_OFFSET, 16);
        assert_eq!(K_WFD_PROTECTED_INTERNAL_OFFSET, 24);
        assert_eq!(K_WASM_FUNCTION_DATA_SIZE, 32);
        let mut buf = FunctionBuffer([0u8; 32]);
        let data = Tagged::<WasmFunctionData>::from_heap_address(std::ptr::addr_of_mut!(buf.0) as usize);
        let mut barrier = RecordingBarrier::default();
        // SAFETY: объект внутри валидного выровненного буфера.
        unsafe {
            assert!(!has_internal_of(data));
            let func_ref = Tagged::<WasmFuncRef>::from_raw(0x3001);
            set_func_ref(data, func_ref, WriteBarrierMode::UpdateWriteBarrier, &mut barrier);
            assert_eq!(barrier.calls, 1);
            assert_eq!(func_ref_of(data), func_ref);
            let internal = Tagged::<WasmInternalFunction>::from_raw(0x3003);
            set_internal(data, internal, WriteBarrierMode::SkipWriteBarrier, &mut NoWriteBarrier);
            assert!(has_internal_of(data));
            assert_eq!(internal_of(data), internal);
            clear_internal(data);
            assert!(!has_internal_of(data));
            set_js_promise_flags(data, 0b10);
            assert_eq!(js_promise_flags_of(data), 0b10);
        }
    }

    /// Проверяет поля WasmExportedFunctionData и is_promising.
    #[test]
    fn wasm_exported_function_data_fields() {
        assert_eq!(K_WEFD_INSTANCE_DATA_OFFSET, 32);
        assert_eq!(K_WEFD_FUNCTION_INDEX_OFFSET, 40);
        assert_eq!(K_WEFD_WRAPPER_BUDGET_OFFSET, 48);
        assert_eq!(K_WEFD_PACKED_ARGS_SIZE_OFFSET, 56);
        assert_eq!(K_WEFD_C_WRAPPER_CODE_OFFSET, 64);
        assert_eq!(K_WASM_EXPORTED_FUNCTION_DATA_SIZE, 72);
        assert_eq!(WasmPromise::Promise.value(), 0);
        assert_eq!(WasmSuspend::Suspend.value(), 0);
        let mut buf = ExportedBuffer([0u8; 72]);
        let exported = Tagged::<WasmExportedFunctionData>::from_heap_address(std::ptr::addr_of_mut!(buf.0) as usize);
        let mut barrier = RecordingBarrier::default();
        // SAFETY: объект внутри валидного выровненного буфера.
        unsafe {
            assert!(!has_instance_data_of(exported));
            let instance = Tagged::<WasmTrustedInstanceData>::from_raw(0x3101);
            set_instance_data(exported, instance, WriteBarrierMode::UpdateWriteBarrier, &mut barrier);
            assert_eq!(barrier.calls, 1);
            assert!(has_instance_data_of(exported));
            assert_eq!(instance_data_of(exported), instance);
            set_function_index(exported, 42);
            assert_eq!(function_index_of(exported), 42);
            let budget = Tagged::<Cell>::from_raw(0x3103);
            set_wrapper_budget_exported(exported, budget, WriteBarrierMode::SkipWriteBarrier, &mut NoWriteBarrier);
            assert_eq!(wrapper_budget_of_exported(exported), budget);
            set_packed_args_size(exported, 24);
            assert_eq!(packed_args_size_of(exported), 24);
            set_c_wrapper_code_slot_word(exported, 0xcafebabe);
            assert_eq!(c_wrapper_code_slot_word(exported), 0xcafebabe);
            // Promise-бит 1 в js_promise_flags базы: выставлен — не promising.
            set_js_promise_flags(exported.unchecked_cast::<WasmFunctionData>(), 0b10);
            assert!(!is_promising_of(exported));
            set_js_promise_flags(exported.unchecked_cast::<WasmFunctionData>(), 0b01);
            assert!(is_promising_of(exported));
            clear_instance_data(exported);
            assert!(!has_instance_data_of(exported));
        }
    }

    /// Проверяет поля WasmImportData и suspend-бит.
    #[test]
    fn wasm_import_data_fields() {
        assert_eq!(K_WID_IMPORTING_INSTANCE_DATA_OFFSET, 8);
        assert_eq!(K_WID_NATIVE_CONTEXT_OFFSET, 16);
        assert_eq!(K_WID_CALLABLE_OFFSET, 24);
        assert_eq!(K_WID_WRAPPER_BUDGET_OFFSET, 32);
        assert_eq!(K_WID_SIG_OFFSET, 40);
        assert_eq!(K_WID_BIT_FIELD_OFFSET, 48);
        assert_eq!(K_WID_PADDING_OFFSET, 52);
        assert_eq!(K_WASM_IMPORT_DATA_SIZE, 56);
        let mut buf = ImportBuffer([0u8; 56]);
        let import_data = Tagged::<WasmImportData>::from_heap_address(std::ptr::addr_of_mut!(buf.0) as usize);
        let mut barrier = RecordingBarrier::default();
        // SAFETY: объект внутри валидного выровненного буфера.
        unsafe {
            assert!(!has_importing_instance_data_of(import_data));
            let instance = Tagged::<WasmTrustedInstanceData>::from_raw(0x3201);
            set_importing_instance_data(import_data, instance, WriteBarrierMode::UpdateWriteBarrier, &mut barrier);
            assert_eq!(barrier.calls, 1);
            assert!(has_importing_instance_data_of(import_data));
            assert_eq!(importing_instance_data_of(import_data), instance);
            let context = Tagged::<NativeContext>::from_raw(0x3203);
            set_native_context(import_data, context, WriteBarrierMode::SkipWriteBarrier, &mut NoWriteBarrier);
            assert_eq!(native_context_of(import_data), context);
            let callable = Tagged::<Object>::from_raw(0x3205);
            set_callable(import_data, callable, WriteBarrierMode::SkipWriteBarrier, &mut NoWriteBarrier);
            assert_eq!(callable_of(import_data), callable);
            let budget = Tagged::<Cell>::from_raw(0x3207);
            set_wrapper_budget_import(import_data, budget, WriteBarrierMode::SkipWriteBarrier, &mut NoWriteBarrier);
            assert_eq!(wrapper_budget_of_import(import_data), budget);
            set_sig(import_data, 0x6000_0000);
            assert_eq!(sig_of(import_data), 0x6000_0000);
            assert_eq!(suspend_of(import_data), WasmSuspend::Suspend);
            set_suspend(import_data, WasmSuspend::NoSuspend);
            assert_eq!(suspend_of(import_data), WasmSuspend::NoSuspend);
            assert_eq!(bit_field_of(import_data), 1);
            set_bit_field(import_data, 0x10);
            assert_eq!(bit_field_of(import_data), 0x10);
            set_padding_of_import(import_data, 0x7777);
            assert_eq!(padding_of_import(import_data), 0x7777);
            clear_importing_instance_data(import_data);
            assert!(!has_importing_instance_data_of(import_data));
        }
    }
}
