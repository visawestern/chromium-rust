//! Битовые поля `flag_` и instance type у `FunctionTemplateInfo` из
//! `templates.h` и `templates-inl.h` эталона R0 (вынесено из
//! function_template_info.rs по пределу 600 строк).
//!
//! Раскладка flag_ (u32, relaxed): is_object_template_call_handler @0,
//! has_side_effects @1, undetectable @2, needs_access_check @3,
//! read_only_prototype @4, remove_prototype @5, accept_any_receiver @6,
//! published @7, allowed_receiver_instance_type_range_start @8 (12 бит),
//! allowed_receiver_instance_type_range_end @20 (12 бит). Значения
//! instance type переводятся из embedder-диапазона Internals
//! (v8-internal.h) сдвигом на K_FIRST_JS_API_OBJECT_TYPE; проверки
//! диапазона оригинала активны всегда. set_published в эталоне требует
//! true и отсутствия объекта в read-only пространстве — проверка
//! пространства относится к слою heap и здесь не выполняется.


use super::function_template_info::{flag_relaxed, instance_type_field, set_flag_relaxed, set_instance_type_field};
use super::tagged::{FunctionTemplateInfo, Tagged};
use crate::base::bit_field::BitField;

/// Первое значение JSApi-диапазона типов (`Internals::kFirstJSApiObjectType`).
pub const K_FIRST_JS_API_OBJECT_TYPE: i32 = 0x422;
/// Последнее значение JSApi-диапазона типов (`Internals::kLastJSApiObjectType`).
pub const K_LAST_JS_API_OBJECT_TYPE: i32 = 0x80A;
/// Первое значение embedder-диапазона (`Internals::kFirstEmbedderJSApiObjectType`).
pub const K_FIRST_EMBEDDER_JS_API_OBJECT_TYPE: i32 = 0;
/// Последнее значение embedder-диапазона (`Internals::kLastEmbedderJSApiObjectType`).
pub const K_LAST_EMBEDDER_JS_API_OBJECT_TYPE: i32 = K_LAST_JS_API_OBJECT_TYPE - K_FIRST_JS_API_OBJECT_TYPE;
/// Сентинел отсутствия JSApi-типа (`kNoJSApiObjectType` в эталоне).
pub const K_NO_JS_API_OBJECT_TYPE: i32 = 0;

/// Бит is_object_template_call_handler в flag_ (сдвиг 0 размер 1).
pub type IsObjectTemplateCallHandlerBit = BitField<bool, u32, 0, 1>;
/// Бит has_side_effects в flag_ (сдвиг 1 размер 1).
pub type HasSideEffectsBit = BitField<bool, u32, 1, 1>;
/// Бит undetectable в flag_ (сдвиг 2 размер 1).
pub type UndetectableBit = BitField<bool, u32, 2, 1>;
/// Бит needs_access_check в flag_ (сдвиг 3 размер 1).
pub type NeedsAccessCheckBit = BitField<bool, u32, 3, 1>;
/// Бит read_only_prototype в flag_ (сдвиг 4 размер 1).
pub type ReadOnlyPrototypeBit = BitField<bool, u32, 4, 1>;
/// Бит remove_prototype в flag_ (сдвиг 5 размер 1).
pub type RemovePrototypeBit = BitField<bool, u32, 5, 1>;
/// Бит accept_any_receiver в flag_ (сдвиг 6 размер 1).
pub type AcceptAnyReceiverBit = BitField<bool, u32, 6, 1>;
/// Бит published в flag_ (сдвиг 7 размер 1).
pub type PublishedBit = BitField<bool, u32, 7, 1>;
/// Поле начала диапазона допустимых типов приёмника (сдвиг 8 размер 12).
pub type AllowedReceiverInstanceTypeRangeStartBits = BitField<u32, u32, 8, 12>;
/// Поле конца диапазона допустимых типов приёмника (сдвиг 20 размер 12).
pub type AllowedReceiverInstanceTypeRangeEndBits = BitField<u32, u32, 20, 12>;

macro_rules! flag_bool {
    ($getter:ident, $setter:ident, $bit:ty) => {
        /// Читает булев бит flag_ FunctionTemplateInfo (relaxed).
        ///
        /// Вход: `info`. Выход: значение бита. Зависимости: [`flag_relaxed`]. Побочные эффекты: нет.
        ///
        /// # Safety
        /// Объект обязан быть валидным FunctionTemplateInfo; требование безопасности.
        pub unsafe fn $getter(info: Tagged<FunctionTemplateInfo>) -> bool {
            // SAFETY: контракт аксессора — валидный FTI.
            unsafe {
                <$bit>::decode(flag_relaxed(info))
            }
        }

        /// Записывает булев бит flag_ сохранением остальных битов.
        ///
        /// Вход: `info`; `value`. Выход: нет.
        /// Зависимости: [`flag_relaxed`], [`set_flag_relaxed`]. Побочные эффекты: записывает флаги.
        ///
        /// # Safety
        /// Объект обязан быть валидным изменяемым FunctionTemplateInfo; требование безопасности.
        pub unsafe fn $setter(info: Tagged<FunctionTemplateInfo>, value: bool) {
            // SAFETY: контракт аксессора — валидный изменяемый FTI.
            unsafe {
                set_flag_relaxed(info, <$bit>::update(flag_relaxed(info), value));
            }
        }
    };
}

flag_bool!(is_object_template_call_handler, set_is_object_template_call_handler, IsObjectTemplateCallHandlerBit);
flag_bool!(has_side_effects, set_has_side_effects, HasSideEffectsBit);
flag_bool!(undetectable, set_undetectable, UndetectableBit);
flag_bool!(needs_access_check, set_needs_access_check, NeedsAccessCheckBit);
flag_bool!(read_only_prototype, set_read_only_prototype, ReadOnlyPrototypeBit);
flag_bool!(remove_prototype, set_remove_prototype, RemovePrototypeBit);
flag_bool!(accept_any_receiver, set_accept_any_receiver, AcceptAnyReceiverBit);

/// Бит published в flag_ (публикация шаблона для TurboFan в эталоне).
///
/// Вход: `info`. Выход: значение бита. Зависимости: [`flag_relaxed`]. Побочные эффекты: нет.
///
/// # Safety
/// Объект обязан быть валидным FunctionTemplateInfo; требование безопасности.
pub unsafe fn published(info: Tagged<FunctionTemplateInfo>) -> bool {
    // SAFETY: контракт функции — валидный FTI.
    unsafe {
        PublishedBit::decode(flag_relaxed(info))
    }
}

/// Публикует шаблон установкой бита published; в эталоне DCHECK на true
/// и CHECK отсутствия в read-only пространстве (слой heap), проверка
/// true активна всегда, ранний выход при already published сохранён.
///
/// Вход: `info`; `value` обязан быть true. Выход: нет.
/// Зависимости: [`flag_relaxed`], [`set_flag_relaxed`], [`published`].
/// Побочные эффекты: записывает флаги; паника при false.
///
/// # Safety
/// Объект обязан быть валидным изменяемым FunctionTemplateInfo; требование безопасности.
pub unsafe fn set_published(info: Tagged<FunctionTemplateInfo>, value: bool) {
    assert!(value, "set_published: разрешена только установка бита");
    // SAFETY: контракт функции — валидный изменяемый FTI.
    unsafe {
        if published(info) {
            return;
        }
        set_flag_relaxed(info, PublishedBit::update(flag_relaxed(info), true));
    }
}

/// Сырые биты начала диапазона допустимых типов приёмника.
///
/// Вход: `info`. Выход: 12-битное значение поля.
/// Зависимости: [`flag_relaxed`]. Побочные эффекты: нет.
///
/// # Safety
/// Объект обязан быть валидным FunctionTemplateInfo; требование безопасности.
pub unsafe fn allowed_receiver_start_bits(info: Tagged<FunctionTemplateInfo>) -> u32 {
    // SAFETY: контракт функции — валидный FTI.
    unsafe {
        AllowedReceiverInstanceTypeRangeStartBits::decode(flag_relaxed(info))
    }
}

/// Записывает сырые биты начала диапазона допустимых типов приёмника.
///
/// Вход: `info`; `value`. Выход: нет.
/// Зависимости: [`flag_relaxed`], [`set_flag_relaxed`]. Побочные эффекты: записывает флаги.
///
/// # Safety
/// Объект обязан быть валидным изменяемым FunctionTemplateInfo; требование безопасности.
pub unsafe fn set_allowed_receiver_start_bits(info: Tagged<FunctionTemplateInfo>, value: u32) {
    // SAFETY: контракт функции — валидный изменяемый FTI.
    unsafe {
        set_flag_relaxed(
            info,
            AllowedReceiverInstanceTypeRangeStartBits::update(flag_relaxed(info), value),
        );
    }
}

/// Сырые биты конца диапазона допустимых типов приёмника.
///
/// Вход: `info`. Выход: 12-битное значение поля.
/// Зависимости: [`flag_relaxed`]. Побочные эффекты: нет.
///
/// # Safety
/// Объект обязан быть валидным FunctionTemplateInfo; требование безопасности.
pub unsafe fn allowed_receiver_end_bits(info: Tagged<FunctionTemplateInfo>) -> u32 {
    // SAFETY: контракт функции — валидный FTI.
    unsafe {
        AllowedReceiverInstanceTypeRangeEndBits::decode(flag_relaxed(info))
    }
}

/// Записывает сырые биты конца диапазона допустимых типов приёмника.
///
/// Вход: `info`; `value`. Выход: нет.
/// Зависимости: [`flag_relaxed`], [`set_flag_relaxed`]. Побочные эффекты: записывает флаги.
///
/// # Safety
/// Объект обязан быть валидным изменяемым FunctionTemplateInfo; требование безопасности.
pub unsafe fn set_allowed_receiver_end_bits(info: Tagged<FunctionTemplateInfo>, value: u32) {
    // SAFETY: контракт функции — валидный изменяемый FTI.
    unsafe {
        set_flag_relaxed(
            info,
            AllowedReceiverInstanceTypeRangeEndBits::update(flag_relaxed(info), value),
        );
    }
}

/// Устанавливает диапазон допустимых типов приёмника из embedder-значений
/// (SetAllowedReceiverInstanceTypeRange эталона: перевод сдвигом на
/// K_FIRST_JS_API_OBJECT_TYPE с проверками диапазона).
///
/// Вход: `info`; `start`; `end` в embedder-диапазоне, start не больше end.
/// Выход: нет. Зависимости: [`set_allowed_receiver_start_bits`],
/// [`set_allowed_receiver_end_bits`]. Побочные эффекты: записывает флаги; паника вне диапазона.
///
/// # Safety
/// Объект обязан быть валидным изменяемым FunctionTemplateInfo; требование безопасности.
pub unsafe fn set_allowed_receiver_range_api(info: Tagged<FunctionTemplateInfo>, start: i32, end: i32) {
    assert!(
        K_FIRST_EMBEDDER_JS_API_OBJECT_TYPE <= start && start <= end && end <= K_LAST_EMBEDDER_JS_API_OBJECT_TYPE,
        "allowed receiver range вне embedder-диапазона JSApi"
    );
    // SAFETY: контракт функции — валидный изменяемый FTI.
    unsafe {
        set_allowed_receiver_start_bits(info, (start + K_FIRST_JS_API_OBJECT_TYPE) as u32);
        set_allowed_receiver_end_bits(info, (end + K_FIRST_JS_API_OBJECT_TYPE) as u32);
    }
}

/// Возвращает хранимый instance type с проверкой JSApi-диапазона
/// (GetInstanceType эталона; enum InstanceType сгенерирован Torque —
/// здесь возвращаются сырые биты поля u16).
///
/// Вход: `info`. Выход: биты instance type. Зависимости: [`instance_type_field`].
/// Побочные эффекты: паника вне диапазона.
///
/// # Safety
/// Объект обязан быть валидным FunctionTemplateInfo; требование безопасности.
pub unsafe fn get_instance_type(info: Tagged<FunctionTemplateInfo>) -> u16 {
    // SAFETY: контракт функции — валидный FTI.
    unsafe {
        let bits = instance_type_field(info);
        assert!(
            (K_FIRST_JS_API_OBJECT_TYPE..=K_LAST_JS_API_OBJECT_TYPE).contains(&(i32::from(bits))),
            "instance type вне JSApi-диапазона"
        );
        bits
    }
}

/// Записывает instance type из embedder-значения api_instance_type
/// (SetInstanceType эталона: перевод сдвигом на K_FIRST_JS_API_OBJECT_TYPE).
///
/// Вход: `info`; `api_instance_type` в embedder-диапазоне. Выход: нет.
/// Зависимости: [`set_instance_type_field`]. Побочные эффекты: записывает поле; паника вне диапазона.
///
/// # Safety
/// Объект обязан быть валидным изменяемым FunctionTemplateInfo; требование безопасности.
pub unsafe fn set_instance_type_api(info: Tagged<FunctionTemplateInfo>, api_instance_type: i32) {
    assert!(
        (K_FIRST_EMBEDDER_JS_API_OBJECT_TYPE..=K_LAST_EMBEDDER_JS_API_OBJECT_TYPE).contains(&api_instance_type),
        "api_instance_type вне embedder-диапазона JSApi"
    );
    // SAFETY: контракт функции — валидный изменяемый FTI.
    unsafe {
        set_instance_type_field(info, (api_instance_type + K_FIRST_JS_API_OBJECT_TYPE) as u16);
    }
}

#[cfg(test)]
mod tests {
    use super::super::function_template_info_flags::*;
    use super::super::tagged::{FunctionTemplateInfo, Tagged};

    /// Буфер FunctionTemplateInfo на 120 байт.
    #[repr(align(8))]
    struct Buffer([u8; 120]);

    /// Проверяет битовые поля flag_, published и трансляцию instance type.
    #[test]
    fn function_template_info_flag_bits() {
        assert_eq!(K_FIRST_JS_API_OBJECT_TYPE, 0x422);
        assert_eq!(K_LAST_JS_API_OBJECT_TYPE, 0x80A);
        assert_eq!(K_FIRST_EMBEDDER_JS_API_OBJECT_TYPE, 0);
        assert_eq!(K_LAST_EMBEDDER_JS_API_OBJECT_TYPE, 0x3E8);
        assert_eq!(K_NO_JS_API_OBJECT_TYPE, 0);
        let mut buf = Buffer([0u8; 120]);
        let info = Tagged::<FunctionTemplateInfo>::from_heap_address(std::ptr::addr_of_mut!(buf.0) as usize);
        // SAFETY: объект внутри валидного выровненного буфера.
        unsafe {
            set_flag_relaxed(info, 0);
            assert!(!published(info));
            assert_eq!(allowed_receiver_start_bits(info), 0);
            set_is_object_template_call_handler(info, true);
            set_has_side_effects(info, true);
            set_undetectable(info, true);
            set_needs_access_check(info, true);
            set_read_only_prototype(info, true);
            set_remove_prototype(info, true);
            set_accept_any_receiver(info, true);
            set_published(info, true);
            assert!(is_object_template_call_handler(info));
            assert!(has_side_effects(info));
            assert!(undetectable(info));
            assert!(needs_access_check(info));
            assert!(read_only_prototype(info));
            assert!(remove_prototype(info));
            assert!(accept_any_receiver(info));
            assert!(published(info));
            assert_eq!(flag_relaxed(info) & 0xff, 0xff);
            set_allowed_receiver_start_bits(info, 0x123);
            set_allowed_receiver_end_bits(info, 0x456);
            assert_eq!(allowed_receiver_start_bits(info), 0x123);
            assert_eq!(allowed_receiver_end_bits(info), 0x456);
            set_allowed_receiver_range_api(info, 0, 1000);
            assert_eq!(allowed_receiver_start_bits(info), 0x422);
            assert_eq!(allowed_receiver_end_bits(info), 0x80A);
            set_instance_type_api(info, 5);
            assert_eq!(instance_type_field(info), 0x427);
            assert_eq!(get_instance_type(info), 0x427);
            set_is_object_template_call_handler(info, false);
            assert!(!is_object_template_call_handler(info));
            assert!(has_side_effects(info));
        }
    }

    /// Проверяет панику set_published при false (DCHECK оригинала).
    #[test]
    #[should_panic]
    fn set_published_false_panics() {
        let mut buf = Buffer([0u8; 120]);
        let info = Tagged::<FunctionTemplateInfo>::from_heap_address(std::ptr::addr_of_mut!(buf.0) as usize);
        // SAFETY: объект валиден; паника ожидаема по контракту published.
        unsafe {
            set_published(info, false);
        }
    }

    /// Проверяет панику SetInstanceType вне embedder-диапазона.
    #[test]
    #[should_panic]
    fn set_instance_type_api_out_of_range_panics() {
        let mut buf = Buffer([0u8; 120]);
        let info = Tagged::<FunctionTemplateInfo>::from_heap_address(std::ptr::addr_of_mut!(buf.0) as usize);
        // SAFETY: объект валиден; паника ожидаема по диапазону JSApi.
        unsafe {
            set_instance_type_api(info, 1001);
        }
    }
}
