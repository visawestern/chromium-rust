//! Порт `AccessCheckInfo` из `v8/src/objects/api-callbacks.h` эталона R0:
//! поля callback/named_interceptor/indexed_interceptor/data на
//! смещениях 8/16/24/32, размер 40 (база Struct — map-слово).

use super::tagged::{
    AccessCheckCallback, AccessCheckInfo, AccessCheckInterceptor, HeapObject, Object, Tagged, K_HEAP_OBJECT_TAG,
};
use super::tagged_field::{WriteBarrierHook, WriteBarrierMode};
use super::tagged_member::TaggedMember;

/// Смещение callback_ в AccessCheckInfo.
pub const K_ACCESS_CHECK_CALLBACK_OFFSET: usize = 8;
/// Смещение named_interceptor_ в AccessCheckInfo.
pub const K_ACCESS_CHECK_NAMED_INTERCEPTOR_OFFSET: usize = 16;
/// Смещение indexed_interceptor_ в AccessCheckInfo.
pub const K_ACCESS_CHECK_INDEXED_INTERCEPTOR_OFFSET: usize = 24;
/// Смещение data_ в AccessCheckInfo.
pub const K_ACCESS_CHECK_DATA_OFFSET: usize = 32;
/// Размер объекта AccessCheckInfo в байтах.
pub const K_ACCESS_CHECK_SIZE: usize = 40;
/// Адрес access-check объекта без тега.
///
/// Вход: `info`. Выход: адрес в куче. Зависимости: нет. Побочные эффекты: нет.
const fn check_address(info: Tagged<AccessCheckInfo>) -> usize {
    info.ptr().wrapping_sub(K_HEAP_OBJECT_TAG)
}

/// Ссылка на поле AccessCheckInfo по смещению.
///
/// Вход: `info`; `offset`. Выход: ссылка на член поля.
/// Зависимости: [`check_address`]. Побочные эффекты: нет.
///
/// # Safety
/// Смещение обязано указывать на валидное поле AccessCheckInfo; требование безопасности.
unsafe fn check_member_at<'a, T>(info: Tagged<AccessCheckInfo>, offset: usize) -> &'a TaggedMember<T> {
    // SAFETY: контракт помощника — валидное поле AccessCheckInfo по смещению.
    unsafe {
        &*((check_address(info) + offset) as *const TaggedMember<T>)
    }
}

/// Читает callback_ обычной загрузкой (callback() в эталоне).
///
/// Вход: `info`. Выход: значение поля.
/// Зависимости: [`check_member_at`]. Побочные эффекты: нет.
///
/// # Safety
/// Объект обязан быть валидным AccessCheckInfo; требование безопасности.
pub unsafe fn callback(info: Tagged<AccessCheckInfo>) -> Tagged<AccessCheckCallback> {
    // SAFETY: контракт функции — валидный access-check info.
    unsafe {
        check_member_at::<AccessCheckCallback>(info, K_ACCESS_CHECK_CALLBACK_OFFSET).load()
    }
}

/// Записывает callback_ с барьером.
///
/// Вход: `info`; `value`; `mode`; `barrier`. Выход: нет.
/// Зависимости: [`check_member_at`]. Побочные эффекты: записывает поле и вызывает барьер.
///
/// # Safety
/// Объект обязан быть валидным AccessCheckInfo; требование безопасности.
pub unsafe fn set_callback<B: WriteBarrierHook>(
    info: Tagged<AccessCheckInfo>,
    value: Tagged<AccessCheckCallback>,
    mode: WriteBarrierMode,
    barrier: &mut B,
) {
    // SAFETY: контракт функции — валидный access-check info.
    unsafe {
        check_member_at::<AccessCheckCallback>(info, K_ACCESS_CHECK_CALLBACK_OFFSET)
            .store_with_barrier(info.unchecked_cast::<HeapObject>(), value, mode, barrier);
    }
}

/// Читает named_interceptor_ обычной загрузкой.
///
/// Вход: `info`. Выход: значение поля.
/// Зависимости: [`check_member_at`]. Побочные эффекты: нет.
///
/// # Safety
/// Объект обязан быть валидным AccessCheckInfo; требование безопасности.
pub unsafe fn named_interceptor(info: Tagged<AccessCheckInfo>) -> Tagged<AccessCheckInterceptor> {
    // SAFETY: контракт функции — валидный access-check info.
    unsafe {
        check_member_at::<AccessCheckInterceptor>(info, K_ACCESS_CHECK_NAMED_INTERCEPTOR_OFFSET).load()
    }
}

/// Записывает named_interceptor_ с барьером.
///
/// Вход: `info`; `value`; `mode`; `barrier`. Выход: нет.
/// Зависимости: [`check_member_at`]. Побочные эффекты: записывает поле и вызывает барьер.
///
/// # Safety
/// Объект обязан быть валидным AccessCheckInfo; требование безопасности.
pub unsafe fn set_named_interceptor<B: WriteBarrierHook>(
    info: Tagged<AccessCheckInfo>,
    value: Tagged<AccessCheckInterceptor>,
    mode: WriteBarrierMode,
    barrier: &mut B,
) {
    // SAFETY: контракт функции — валидный access-check info.
    unsafe {
        check_member_at::<AccessCheckInterceptor>(info, K_ACCESS_CHECK_NAMED_INTERCEPTOR_OFFSET)
            .store_with_barrier(info.unchecked_cast::<HeapObject>(), value, mode, barrier);
    }
}

/// Читает indexed_interceptor_ обычной загрузкой.
///
/// Вход: `info`. Выход: значение поля.
/// Зависимости: [`check_member_at`]. Побочные эффекты: нет.
///
/// # Safety
/// Объект обязан быть валидным AccessCheckInfo; требование безопасности.
pub unsafe fn indexed_interceptor(info: Tagged<AccessCheckInfo>) -> Tagged<AccessCheckInterceptor> {
    // SAFETY: контракт функции — валидный access-check info.
    unsafe {
        check_member_at::<AccessCheckInterceptor>(info, K_ACCESS_CHECK_INDEXED_INTERCEPTOR_OFFSET).load()
    }
}

/// Записывает indexed_interceptor_ с барьером.
///
/// Вход: `info`; `value`; `mode`; `barrier`. Выход: нет.
/// Зависимости: [`check_member_at`]. Побочные эффекты: записывает поле и вызывает барьер.
///
/// # Safety
/// Объект обязан быть валидным AccessCheckInfo; требование безопасности.
pub unsafe fn set_indexed_interceptor<B: WriteBarrierHook>(
    info: Tagged<AccessCheckInfo>,
    value: Tagged<AccessCheckInterceptor>,
    mode: WriteBarrierMode,
    barrier: &mut B,
) {
    // SAFETY: контракт функции — валидный access-check info.
    unsafe {
        check_member_at::<AccessCheckInterceptor>(info, K_ACCESS_CHECK_INDEXED_INTERCEPTOR_OFFSET)
            .store_with_barrier(info.unchecked_cast::<HeapObject>(), value, mode, barrier);
    }
}

/// Читает data_ AccessCheckInfo обычной загрузкой.
///
/// Вход: `info`. Выход: значение поля.
/// Зависимости: [`check_member_at`]. Побочные эффекты: нет.
///
/// # Safety
/// Объект обязан быть валидным AccessCheckInfo; требование безопасности.
pub unsafe fn data(info: Tagged<AccessCheckInfo>) -> Tagged<Object> {
    // SAFETY: контракт функции — валидный access-check info.
    unsafe {
        check_member_at::<Object>(info, K_ACCESS_CHECK_DATA_OFFSET).load()
    }
}

/// Записывает data_ AccessCheckInfo с барьером.
///
/// Вход: `info`; `value`; `mode`; `barrier`. Выход: нет.
/// Зависимости: [`check_member_at`]. Побочные эффекты: записывает поле и вызывает барьер.
///
/// # Safety
/// Объект обязан быть валидным AccessCheckInfo; требование безопасности.
pub unsafe fn set_data<B: WriteBarrierHook>(
    info: Tagged<AccessCheckInfo>,
    value: Tagged<Object>,
    mode: WriteBarrierMode,
    barrier: &mut B,
) {
    // SAFETY: контракт функции — валидный access-check info.
    unsafe {
        check_member_at::<Object>(info, K_ACCESS_CHECK_DATA_OFFSET)
            .store_with_barrier(info.unchecked_cast::<HeapObject>(), value, mode, barrier);
    }
}

#[cfg(test)]
mod tests {
    use super::super::access_check_info::*;
    use super::super::tagged::{AccessCheckCallback, AccessCheckInfo, AccessCheckInterceptor, Object, Tagged};
    use super::super::tagged_field::{NoWriteBarrier, RecordingBarrier, WriteBarrierMode};

    /// Выровненный буфер access-check объекта на 40 байтов.
    #[repr(align(8))]
    struct CheckBuffer([u8; 40]);

    /// Проверяет поля AccessCheckInfo по смещениям раскладки.
    #[test]
    fn access_check_info_fields() {
        assert_eq!(K_ACCESS_CHECK_CALLBACK_OFFSET, 8);
        assert_eq!(K_ACCESS_CHECK_NAMED_INTERCEPTOR_OFFSET, 16);
        assert_eq!(K_ACCESS_CHECK_INDEXED_INTERCEPTOR_OFFSET, 24);
        assert_eq!(K_ACCESS_CHECK_DATA_OFFSET, 32);
        assert_eq!(K_ACCESS_CHECK_SIZE, 40);
        let mut buf = CheckBuffer([0u8; 40]);
        let base = std::ptr::addr_of_mut!(buf.0) as usize;
        let info = Tagged::<AccessCheckInfo>::from_heap_address(base);
        let mut barrier = RecordingBarrier::default();
        // SAFETY: объект внутри валидного выровненного буфера.
        unsafe {
            let callback_value = Tagged::<AccessCheckCallback>::from_raw(0x3001);
            set_callback(info, callback_value, WriteBarrierMode::UpdateWriteBarrier, &mut barrier);
            assert_eq!(barrier.calls, 1);
            assert_eq!(callback(info), callback_value);
            let named = Tagged::<AccessCheckInterceptor>::from_raw(0x3009);
            set_named_interceptor(info, named, WriteBarrierMode::SkipWriteBarrier, &mut NoWriteBarrier);
            assert_eq!(named_interceptor(info), named);
            let indexed = Tagged::<AccessCheckInterceptor>::from_raw(0x3011);
            set_indexed_interceptor(info, indexed, WriteBarrierMode::SkipWriteBarrier, &mut NoWriteBarrier);
            assert_eq!(indexed_interceptor(info), indexed);
            let data_value = Tagged::<Object>::from_raw(0x4001);
            set_data(info, data_value, WriteBarrierMode::SkipWriteBarrier, &mut NoWriteBarrier);
            assert_eq!(data(info), data_value);
            assert_eq!(std::ptr::read((base + 8) as *const usize), callback_value.ptr());
            assert_eq!(std::ptr::read((base + 32) as *const usize), data_value.ptr());
        }
    }

}
