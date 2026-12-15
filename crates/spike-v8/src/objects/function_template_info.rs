//! Порт полей `FunctionTemplateInfo` из `templates.h` и
//! `templates-inl.h` эталона R0 для 64-битной цели (база
//! TemplateInfoWithProperties с размером 40 байт).
//!
//! Раскладка: class_name @40, interface_name @48, signature @56,
//! rare_data @64 (acquire/release), shared_function_info @72,
//! cached_property_name @80, callback_data @88 (acquire/release),
//! flag u32 @96, length i16 @100, instance_type u16 @102,
//! exception_context u32 @104, optional_padding u32 @108,
//! callback — слот внешнего указателя @112; размер 120. Слот callback
//! читается сырым словом без разрешения таблицей песочницы, как колбэки
//! InterceptorInfo (слой sandbox). Битовые поля flag_ — в
//! [`super::function_template_info_flags`], rare-аксессоры — в
//! [`super::function_template_rare_data`]. GetOrCreateSharedFunctionInfo,
//! IsTemplateFor, SealAndPrepareForPromotionToReadOnly и BreakAtEntry
//! требуют Isolate/Map/heap и относятся к слоям templates.cc и heap.


use super::tagged::{
    FunctionTemplateInfo, FunctionTemplateRareDataOrUndefined, HeapObject, Object, SharedFunctionInfoOrUndefined,
    StringOrUndefined, Tagged, UndefinedOrFunctionTemplateInfo, K_HEAP_OBJECT_TAG,
};
use super::tagged_field::{WriteBarrierHook, WriteBarrierMode};
use super::tagged_member::TaggedMember;
use std::sync::atomic::{AtomicU32, Ordering};

/// Смещение class_name_ в FunctionTemplateInfo.
pub const K_FTI_CLASS_NAME_OFFSET: usize = 40;
/// Смещение interface_name_ в FunctionTemplateInfo.
pub const K_FTI_INTERFACE_NAME_OFFSET: usize = 48;
/// Смещение signature_ в FunctionTemplateInfo.
pub const K_FTI_SIGNATURE_OFFSET: usize = 56;
/// Смещение rare_data_ в FunctionTemplateInfo.
pub const K_FTI_RARE_DATA_OFFSET: usize = 64;
/// Смещение shared_function_info_ в FunctionTemplateInfo.
pub const K_FTI_SHARED_FUNCTION_INFO_OFFSET: usize = 72;
/// Смещение cached_property_name_ в FunctionTemplateInfo.
pub const K_FTI_CACHED_PROPERTY_NAME_OFFSET: usize = 80;
/// Смещение callback_data_ в FunctionTemplateInfo.
pub const K_FTI_CALLBACK_DATA_OFFSET: usize = 88;
/// Смещение flag_ в FunctionTemplateInfo.
pub const K_FTI_FLAG_OFFSET: usize = 96;
/// Смещение length_ в FunctionTemplateInfo.
pub const K_FTI_LENGTH_OFFSET: usize = 100;
/// Смещение instance_type_ в FunctionTemplateInfo.
pub const K_FTI_INSTANCE_TYPE_OFFSET: usize = 102;
/// Смещение exception_context_ в FunctionTemplateInfo.
pub const K_FTI_EXCEPTION_CONTEXT_OFFSET: usize = 104;
/// Смещение optional_padding_ в FunctionTemplateInfo.
pub const K_FTI_OPTIONAL_PADDING_OFFSET: usize = 108;
/// Смещение callback_ в FunctionTemplateInfo.
pub const K_FTI_CALLBACK_OFFSET: usize = 112;
/// Размер объекта FunctionTemplateInfo в байтах.
pub const K_FTI_SIZE: usize = 120;

/// Адрес объекта FunctionTemplateInfo без тега.
///
/// Вход: `info`. Выход: адрес в куче. Зависимости: нет. Побочные эффекты: нет.
const fn info_address(info: Tagged<FunctionTemplateInfo>) -> usize {
    info.ptr().wrapping_sub(K_HEAP_OBJECT_TAG)
}

/// Ссылка на TaggedMember-поле по смещению.
///
/// Вход: `info`; `offset`. Выход: ссылка на член поля.
/// Зависимости: [`info_address`]. Побочные эффекты: нет.
///
/// # Safety
/// Смещение обязано указывать на валидное TaggedMember-поле; требование безопасности.
unsafe fn member_at<'a, T>(info: Tagged<FunctionTemplateInfo>, offset: usize) -> &'a TaggedMember<T> {
    // SAFETY: контракт помощника — валидное поле FTI по смещению.
    unsafe {
        &*((info_address(info) + offset) as *const TaggedMember<T>)
    }
}

macro_rules! fti_tagged_field {
    ($getter:ident, $setter:ident, $ty:ty, $offset:ident) => {
        /// Читает поле FunctionTemplateInfo обычной загрузкой.
        ///
        /// Вход: `info`. Выход: значение поля. Зависимости: [`member_at`]. Побочные эффекты: нет.
        ///
        /// # Safety
        /// Объект обязан быть валидным FunctionTemplateInfo; требование безопасности.
        pub unsafe fn $getter(info: Tagged<FunctionTemplateInfo>) -> Tagged<$ty> {
            // SAFETY: контракт аксессора — валидный FTI.
            unsafe {
                member_at::<$ty>(info, $offset).load()
            }
        }

        /// Записывает поле FunctionTemplateInfo с барьером.
        ///
        /// Вход: `info`; `value`; `mode`; `barrier`. Выход: нет.
        /// Зависимости: [`member_at`]. Побочные эффекты: записывает поле и вызывает барьер.
        ///
        /// # Safety
        /// Объект обязан быть валидным FunctionTemplateInfo; требование безопасности.
        pub unsafe fn $setter<B: WriteBarrierHook>(
            info: Tagged<FunctionTemplateInfo>,
            value: Tagged<$ty>,
            mode: WriteBarrierMode,
            barrier: &mut B,
        ) {
            // SAFETY: контракт аксессора — валидный FTI.
            unsafe {
                member_at::<$ty>(info, $offset)
                    .store_with_barrier(info.unchecked_cast::<HeapObject>(), value, mode, barrier);
            }
        }
    };
}

fti_tagged_field!(class_name, set_class_name, StringOrUndefined, K_FTI_CLASS_NAME_OFFSET);
fti_tagged_field!(interface_name, set_interface_name, StringOrUndefined, K_FTI_INTERFACE_NAME_OFFSET);
fti_tagged_field!(signature, set_signature, UndefinedOrFunctionTemplateInfo, K_FTI_SIGNATURE_OFFSET);
fti_tagged_field!(shared_function_info, set_shared_function_info, SharedFunctionInfoOrUndefined, K_FTI_SHARED_FUNCTION_INFO_OFFSET);
fti_tagged_field!(cached_property_name, set_cached_property_name, Object, K_FTI_CACHED_PROPERTY_NAME_OFFSET);

/// Читает rare_data_ обычной загрузкой.
///
/// Вход: `info`. Выход: значение объединения редких данных.
/// Зависимости: [`member_at`]. Побочные эффекты: нет.
///
/// # Safety
/// Объект обязан быть валидным FunctionTemplateInfo; требование безопасности.
pub unsafe fn rare_data(info: Tagged<FunctionTemplateInfo>) -> Tagged<FunctionTemplateRareDataOrUndefined> {
    // SAFETY: контракт функции — валидный FTI.
    unsafe {
        member_at::<FunctionTemplateRareDataOrUndefined>(info, K_FTI_RARE_DATA_OFFSET).load()
    }
}

/// Читает rare_data_ с acquire (точка синхронизации эталона).
///
/// Вход: `info`. Выход: значение объединения редких данных.
/// Зависимости: [`member_at`]. Побочные эффекты: нет.
///
/// # Safety
/// Объект обязан быть валидным FunctionTemplateInfo; требование безопасности.
pub unsafe fn rare_data_acquire(info: Tagged<FunctionTemplateInfo>) -> Tagged<FunctionTemplateRareDataOrUndefined> {
    // SAFETY: контракт функции — валидный FTI.
    unsafe {
        member_at::<FunctionTemplateRareDataOrUndefined>(info, K_FTI_RARE_DATA_OFFSET).acquire_load()
    }
}

/// Записывает rare_data_ с барьером.
///
/// Вход: `info`; `value`; `mode`; `barrier`. Выход: нет.
/// Зависимости: [`member_at`]. Побочные эффекты: записывает поле и вызывает барьер.
///
/// # Safety
/// Объект обязан быть валидным FunctionTemplateInfo; требование безопасности.
pub unsafe fn set_rare_data<B: WriteBarrierHook>(
    info: Tagged<FunctionTemplateInfo>,
    value: Tagged<FunctionTemplateRareDataOrUndefined>,
    mode: WriteBarrierMode,
    barrier: &mut B,
) {
    // SAFETY: контракт функции — валидный FTI.
    unsafe {
        member_at::<FunctionTemplateRareDataOrUndefined>(info, K_FTI_RARE_DATA_OFFSET)
            .store_with_barrier(info.unchecked_cast::<HeapObject>(), value, mode, barrier);
    }
}

/// Записывает rare_data_ release-записью с барьером.
///
/// Вход: `info`; `value`; `mode`; `barrier`. Выход: нет.
/// Зависимости: [`member_at`]. Побочные эффекты: записывает поле и вызывает барьер.
///
/// # Safety
/// Объект обязан быть валидным FunctionTemplateInfo; требование безопасности.
pub unsafe fn set_rare_data_release<B: WriteBarrierHook>(
    info: Tagged<FunctionTemplateInfo>,
    value: Tagged<FunctionTemplateRareDataOrUndefined>,
    mode: WriteBarrierMode,
    barrier: &mut B,
) {
    // SAFETY: контракт функции — валидный FTI.
    unsafe {
        member_at::<FunctionTemplateRareDataOrUndefined>(info, K_FTI_RARE_DATA_OFFSET)
            .release_store_with_barrier(info.unchecked_cast::<HeapObject>(), value, mode, barrier);
    }
}

/// Читает callback_data_ обычной загрузкой.
///
/// Вход: `info`. Выход: данные колбэка.
/// Зависимости: [`member_at`]. Побочные эффекты: нет.
///
/// # Safety
/// Объект обязан быть валидным FunctionTemplateInfo; требование безопасности.
pub unsafe fn callback_data(info: Tagged<FunctionTemplateInfo>) -> Tagged<Object> {
    // SAFETY: контракт функции — валидный FTI.
    unsafe {
        member_at::<Object>(info, K_FTI_CALLBACK_DATA_OFFSET).load()
    }
}

/// Читает callback_data_ с acquire (точка синхронизации эталона).
///
/// Вход: `info`. Выход: данные колбэка.
/// Зависимости: [`member_at`]. Побочные эффекты: нет.
///
/// # Safety
/// Объект обязан быть валидным FunctionTemplateInfo; требование безопасности.
pub unsafe fn callback_data_acquire(info: Tagged<FunctionTemplateInfo>) -> Tagged<Object> {
    // SAFETY: контракт функции — валидный FTI.
    unsafe {
        member_at::<Object>(info, K_FTI_CALLBACK_DATA_OFFSET).acquire_load()
    }
}

/// Записывает callback_data_ с барьером.
///
/// Вход: `info`; `value`; `mode`; `barrier`. Выход: нет.
/// Зависимости: [`member_at`]. Побочные эффекты: записывает поле и вызывает барьер.
///
/// # Safety
/// Объект обязан быть валидным FunctionTemplateInfo; требование безопасности.
pub unsafe fn set_callback_data<B: WriteBarrierHook>(
    info: Tagged<FunctionTemplateInfo>,
    value: Tagged<Object>,
    mode: WriteBarrierMode,
    barrier: &mut B,
) {
    // SAFETY: контракт функции — валидный FTI.
    unsafe {
        member_at::<Object>(info, K_FTI_CALLBACK_DATA_OFFSET)
            .store_with_barrier(info.unchecked_cast::<HeapObject>(), value, mode, barrier);
    }
}

/// Записывает callback_data_ release-записью с барьером.
///
/// Вход: `info`; `value`; `mode`; `barrier`. Выход: нет.
/// Зависимости: [`member_at`]. Побочные эффекты: записывает поле и вызывает барьер.
///
/// # Safety
/// Объект обязан быть валидным FunctionTemplateInfo; требование безопасности.
pub unsafe fn set_callback_data_release<B: WriteBarrierHook>(
    info: Tagged<FunctionTemplateInfo>,
    value: Tagged<Object>,
    mode: WriteBarrierMode,
    barrier: &mut B,
) {
    // SAFETY: контракт функции — валидный FTI.
    unsafe {
        member_at::<Object>(info, K_FTI_CALLBACK_DATA_OFFSET)
            .release_store_with_barrier(info.unchecked_cast::<HeapObject>(), value, mode, barrier);
    }
}

/// Есть ли колбэк: callback_data с acquire не равен the_hole
/// (has_callback эталона; the_hole предоставляет слой корней).
///
/// Вход: `info`; `the_hole`. Выход: true при инициализированном колбэке.
/// Зависимости: [`callback_data_acquire`]. Побочные эффекты: нет.
///
/// # Safety
/// Объект обязан быть валидным FunctionTemplateInfo; требование безопасности.
pub unsafe fn has_callback(info: Tagged<FunctionTemplateInfo>, the_hole: Tagged<Object>) -> bool {
    // SAFETY: контракт функции — валидный FTI.
    unsafe {
        callback_data_acquire(info).ptr() != the_hole.ptr()
    }
}

/// Атомарное представление flag_.
///
/// Вход: `info`. Выход: ссылка на AtomicU32 флага.
/// Зависимости: [`info_address`]. Побочные эффекты: нет.
///
/// # Safety
/// Объект обязан быть валидным FunctionTemplateInfo; требование безопасности.
unsafe fn flag_atomic<'a>(info: Tagged<FunctionTemplateInfo>) -> &'a AtomicU32 {
    // SAFETY: контракт помощника — валидное выровненное поле флага.
    unsafe {
        &*((info_address(info) + K_FTI_FLAG_OFFSET) as *const AtomicU32)
    }
}

/// Читает flag_ обычной загрузкой u32 (DECL_PRIMITIVE_ACCESSORS эталона).
///
/// Вход: `info`. Выход: сырое слово флага. Зависимости: [`info_address`]. Побочные эффекты: нет.
///
/// # Safety
/// Объект обязан быть валидным FunctionTemplateInfo; требование безопасности.
pub unsafe fn flag_field(info: Tagged<FunctionTemplateInfo>) -> u32 {
    // SAFETY: контракт функции — валидный FTI.
    unsafe {
        std::ptr::read((info_address(info) + K_FTI_FLAG_OFFSET) as *const u32)
    }
}

/// Записывает flag_ обычной записью u32.
///
/// Вход: `info`; `value`. Выход: нет. Зависимости: [`info_address`]. Побочные эффекты: записывает поле.
///
/// # Safety
/// Объект обязан быть валидным изменяемым FunctionTemplateInfo; требование безопасности.
pub unsafe fn set_flag_field(info: Tagged<FunctionTemplateInfo>, value: u32) {
    // SAFETY: контракт функции — валидный изменяемый FTI.
    unsafe {
        std::ptr::write((info_address(info) + K_FTI_FLAG_OFFSET) as *mut u32, value);
    }
}

/// Relaxed-чтение flag_ (relaxed_flag эталона для битовых аксессоров).
///
/// Вход: `info`. Выход: сырое слово флага. Зависимости: [`flag_atomic`]. Побочные эффекты: нет.
///
/// # Safety
/// Объект обязан быть валидным FunctionTemplateInfo; требование безопасности.
pub unsafe fn flag_relaxed(info: Tagged<FunctionTemplateInfo>) -> u32 {
    // SAFETY: контракт функции — валидный FTI.
    unsafe {
        flag_atomic(info).load(Ordering::Relaxed)
    }
}

/// Relaxed-запись flag_.
///
/// Вход: `info`; `value`. Выход: нет. Зависимости: [`flag_atomic`]. Побочные эффекты: записывает поле.
///
/// # Safety
/// Объект обязан быть валидным изменяемым FunctionTemplateInfo; требование безопасности.
pub unsafe fn set_flag_relaxed(info: Tagged<FunctionTemplateInfo>, value: u32) {
    // SAFETY: контракт функции — валидный изменяемый FTI.
    unsafe {
        flag_atomic(info).store(value, Ordering::Relaxed);
    }
}

/// Читает length_ обычной загрузкой i16.
///
/// Вход: `info`. Выход: длина будущего JSFunction.
/// Зависимости: [`info_address`]. Побочные эффекты: нет.
///
/// # Safety
/// Объект обязан быть валидным FunctionTemplateInfo; требование безопасности.
pub unsafe fn length_field(info: Tagged<FunctionTemplateInfo>) -> i16 {
    // SAFETY: контракт функции — валидный FTI.
    unsafe {
        std::ptr::read((info_address(info) + K_FTI_LENGTH_OFFSET) as *const i16)
    }
}

/// Записывает length_ обычной записью i16.
///
/// Вход: `info`; `value`. Выход: нет.
/// Зависимости: [`info_address`]. Побочные эффекты: записывает поле.
///
/// # Safety
/// Объект обязан быть валидным изменяемым FunctionTemplateInfo; требование безопасности.
pub unsafe fn set_length_field(info: Tagged<FunctionTemplateInfo>, value: i16) {
    // SAFETY: контракт функции — валидный изменяемый FTI.
    unsafe {
        std::ptr::write((info_address(info) + K_FTI_LENGTH_OFFSET) as *mut i16, value);
    }
}

/// Читает сырые биты instance_type_ (InstanceType как u16 в эталоне).
///
/// Вход: `info`. Выход: хранимый тип экземпляра битами.
/// Зависимости: [`info_address`]. Побочные эффекты: нет.
///
/// # Safety
/// Объект обязан быть валидным FunctionTemplateInfo; требование безопасности.
pub unsafe fn instance_type_field(info: Tagged<FunctionTemplateInfo>) -> u16 {
    // SAFETY: контракт функции — валидный FTI.
    unsafe {
        std::ptr::read((info_address(info) + K_FTI_INSTANCE_TYPE_OFFSET) as *const u16)
    }
}

/// Записывает сырые биты instance_type_ (сырой сеттер эталона; перевод
/// embedder-диапазона — [`super::function_template_info_flags::set_instance_type_api`]).
///
/// Вход: `info`; `value`. Выход: нет.
/// Зависимости: [`info_address`]. Побочные эффекты: записывает поле.
///
/// # Safety
/// Объект обязан быть валидным изменяемым FunctionTemplateInfo; требование безопасности.
pub unsafe fn set_instance_type_field(info: Tagged<FunctionTemplateInfo>, value: u16) {
    // SAFETY: контракт функции — валидный изменяемый FTI.
    unsafe {
        std::ptr::write((info_address(info) + K_FTI_INSTANCE_TYPE_OFFSET) as *mut u16, value);
    }
}

/// Читает exception_context_ обычной загрузкой u32.
///
/// Вход: `info`. Выход: контекст исключения API.
/// Зависимости: [`info_address`]. Побочные эффекты: нет.
///
/// # Safety
/// Объект обязан быть валидным FunctionTemplateInfo; требование безопасности.
pub unsafe fn exception_context(info: Tagged<FunctionTemplateInfo>) -> u32 {
    // SAFETY: контракт функции — валидный FTI.
    unsafe {
        std::ptr::read((info_address(info) + K_FTI_EXCEPTION_CONTEXT_OFFSET) as *const u32)
    }
}

/// Записывает exception_context_ обычной записью u32.
///
/// Вход: `info`; `value`. Выход: нет.
/// Зависимости: [`info_address`]. Побочные эффекты: записывает поле.
///
/// # Safety
/// Объект обязан быть валидным изменяемым FunctionTemplateInfo; требование безопасности.
pub unsafe fn set_exception_context(info: Tagged<FunctionTemplateInfo>, value: u32) {
    // SAFETY: контракт функции — валидный изменяемый FTI.
    unsafe {
        std::ptr::write((info_address(info) + K_FTI_EXCEPTION_CONTEXT_OFFSET) as *mut u32, value);
    }
}

/// Читает сырое слово слота callback_ (без разрешения таблицей песочницы).
///
/// Вход: `info`. Выход: слово слота внешнего указателя.
/// Зависимости: [`info_address`]. Побочные эффекты: нет.
///
/// # Safety
/// Объект обязан быть валидным FunctionTemplateInfo; требование безопасности.
pub unsafe fn callback_slot_word(info: Tagged<FunctionTemplateInfo>) -> u64 {
    // SAFETY: контракт функции — валидный FTI, слот на 8 байтов внутри.
    unsafe {
        std::ptr::read((info_address(info) + K_FTI_CALLBACK_OFFSET) as *const u64)
    }
}

/// Записывает сырое слово слота callback_.
///
/// Вход: `info`; `word`. Выход: нет.
/// Зависимости: [`info_address`]. Побочные эффекты: записывает слот.
///
/// # Safety
/// Объект обязан быть валидным изменяемым FunctionTemplateInfo; требование безопасности.
pub unsafe fn set_callback_slot_word(info: Tagged<FunctionTemplateInfo>, word: u64) {
    // SAFETY: контракт функции — валидный изменяемый FTI.
    unsafe {
        std::ptr::write((info_address(info) + K_FTI_CALLBACK_OFFSET) as *mut u64, word);
    }
}

#[cfg(test)]
mod tests {
    use super::super::tagged::{
        FunctionTemplateInfo, FunctionTemplateRareDataOrUndefined, Object, SharedFunctionInfoOrUndefined,
        StringOrUndefined, Tagged, UndefinedOrFunctionTemplateInfo,
    };
    use super::super::tagged_field::{NoWriteBarrier, RecordingBarrier, WriteBarrierMode};
    use super::super::function_template_info::*;

    /// Буфер FunctionTemplateInfo на 120 байт.
    #[repr(align(8))]
    struct Buffer([u8; 120]);

    /// Проверяет раскладку полей FunctionTemplateInfo и примитивы.
    #[test]
    fn function_template_info_fields() {
        assert_eq!(K_FTI_CLASS_NAME_OFFSET, 40);
        assert_eq!(K_FTI_INTERFACE_NAME_OFFSET, 48);
        assert_eq!(K_FTI_SIGNATURE_OFFSET, 56);
        assert_eq!(K_FTI_RARE_DATA_OFFSET, 64);
        assert_eq!(K_FTI_SHARED_FUNCTION_INFO_OFFSET, 72);
        assert_eq!(K_FTI_CACHED_PROPERTY_NAME_OFFSET, 80);
        assert_eq!(K_FTI_CALLBACK_DATA_OFFSET, 88);
        assert_eq!(K_FTI_FLAG_OFFSET, 96);
        assert_eq!(K_FTI_LENGTH_OFFSET, 100);
        assert_eq!(K_FTI_INSTANCE_TYPE_OFFSET, 102);
        assert_eq!(K_FTI_EXCEPTION_CONTEXT_OFFSET, 104);
        assert_eq!(K_FTI_OPTIONAL_PADDING_OFFSET, 108);
        assert_eq!(K_FTI_CALLBACK_OFFSET, 112);
        assert_eq!(K_FTI_SIZE, 120);
        let mut buf = Buffer([0u8; 120]);
        let base = std::ptr::addr_of_mut!(buf.0) as usize;
        let info = Tagged::<FunctionTemplateInfo>::from_heap_address(base);
        let mut barrier = RecordingBarrier::default();
        // SAFETY: объект внутри валидного выровненного буфера.
        unsafe {
            let class_name_value = Tagged::<StringOrUndefined>::from_raw(0x6101);
            set_class_name(info, class_name_value, WriteBarrierMode::UpdateWriteBarrier, &mut barrier);
            assert_eq!(barrier.calls, 1);
            assert_eq!(class_name(info), class_name_value);
            let iface = Tagged::<StringOrUndefined>::from_raw(0x6102);
            set_interface_name(info, iface, WriteBarrierMode::SkipWriteBarrier, &mut NoWriteBarrier);
            assert_eq!(interface_name(info), iface);
            let signature_value = Tagged::<UndefinedOrFunctionTemplateInfo>::from_raw(0x6103);
            set_signature(info, signature_value, WriteBarrierMode::UpdateWriteBarrier, &mut barrier);
            assert_eq!(signature(info), signature_value);
            let rare = Tagged::<FunctionTemplateRareDataOrUndefined>::from_raw(0x6104);
            set_rare_data(info, rare, WriteBarrierMode::SkipWriteBarrier, &mut NoWriteBarrier);
            assert_eq!(rare_data(info), rare);
            let rare2 = Tagged::<FunctionTemplateRareDataOrUndefined>::from_raw(0x6105);
            set_rare_data_release(info, rare2, WriteBarrierMode::UpdateWriteBarrier, &mut barrier);
            assert_eq!(rare_data_acquire(info), rare2);
            let sfi = Tagged::<SharedFunctionInfoOrUndefined>::from_raw(0x6106);
            set_shared_function_info(info, sfi, WriteBarrierMode::SkipWriteBarrier, &mut NoWriteBarrier);
            assert_eq!(shared_function_info(info), sfi);
            let cached = Tagged::<Object>::from_raw(0x6107);
            set_cached_property_name(info, cached, WriteBarrierMode::SkipWriteBarrier, &mut NoWriteBarrier);
            assert_eq!(cached_property_name(info), cached);
            let hole = Tagged::<Object>::from_raw(0x6108);
            set_callback_data(info, hole, WriteBarrierMode::SkipWriteBarrier, &mut NoWriteBarrier);
            assert!(!has_callback(info, hole));
            let data = Tagged::<Object>::from_raw(0x6109);
            set_callback_data(info, data, WriteBarrierMode::SkipWriteBarrier, &mut NoWriteBarrier);
            assert!(has_callback(info, hole));
            let data2 = Tagged::<Object>::from_raw(0x610a);
            set_callback_data_release(info, data2, WriteBarrierMode::SkipWriteBarrier, &mut NoWriteBarrier);
            assert_eq!(callback_data_acquire(info), data2);
            set_flag_field(info, 0xdead_beef);
            assert_eq!(flag_field(info), 0xdead_beef);
            set_flag_relaxed(info, 0x0102_0304);
            assert_eq!(flag_relaxed(info), 0x0102_0304);
            assert_eq!(std::ptr::read((base + 96) as *const u32), 0x0102_0304);
            set_length_field(info, -3);
            assert_eq!(length_field(info), -3);
            set_instance_type_field(info, 0x4321);
            assert_eq!(instance_type_field(info), 0x4321);
            set_exception_context(info, 777);
            assert_eq!(exception_context(info), 777);
            set_callback_slot_word(info, 0xaaaa_0002);
            assert_eq!(callback_slot_word(info), 0xaaaa_0002);
            assert_eq!(std::ptr::read((base + 112) as *const u64), 0xaaaa_0002);
        }
    }
}
