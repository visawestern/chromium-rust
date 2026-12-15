//! Порт `TemplateInfo` и `TemplateInfoWithProperties` из `templates.h` и
//! `templates-inl.h` эталона R0 для 64-битной цели.
//!
//! Раскладка: template_info_flags (Smi) @8, размер 16; далее
//! number_of_properties (Smi) @16, property_list @24,
//! property_accessors @32, размер с свойствами 40. Биты флагов:
//! is_cacheable @0, should_promote_to_read_only @1, serial_number @2
//! (29 бит); `template_info_hash` — SmiHash32 от серийного номера
//! (hash32 с маской kSmiHashMask). EnsureHasSerialNumber и кэш
//! инстанциаций шаблонов требуют Isolate/heap и относятся к слоям
//! templates.cc и heap.


use super::smi::from_int;
use super::tagged::{
    ArrayListOrUndefined, HeapObject, Smi, Tagged, TemplateInfo, TemplateInfoWithProperties, K_HEAP_OBJECT_TAG,
};
use super::tagged_field::{WriteBarrierHook, WriteBarrierMode};
use super::tagged_member::TaggedMember;
use crate::base::bit_field::BitField;
use crate::base::hashing::hash32;

/// Смещение template_info_flags_ в TemplateInfo.
pub const K_TEMPLATE_INFO_FLAGS_OFFSET: usize = 8;
/// Размер объекта TemplateInfo в байтах.
pub const K_TEMPLATE_INFO_SIZE: usize = 16;
/// Смещение number_of_properties_ в TemplateInfoWithProperties.
pub const K_TEMPLATE_INFO_WITH_PROPERTIES_NUMBER_OF_PROPERTIES_OFFSET: usize = 16;
/// Смещение property_list_ в TemplateInfoWithProperties.
pub const K_TEMPLATE_INFO_WITH_PROPERTIES_PROPERTY_LIST_OFFSET: usize = 24;
/// Смещение property_accessors_ в TemplateInfoWithProperties.
pub const K_TEMPLATE_INFO_WITH_PROPERTIES_PROPERTY_ACCESSORS_OFFSET: usize = 32;
/// Размер объекта TemplateInfoWithProperties в байтах.
pub const K_TEMPLATE_INFO_WITH_PROPERTIES_SIZE: usize = 40;
/// Размер быстрого кэша инстанциаций шаблонов (1 * KB в эталоне).
pub const K_FAST_TEMPLATE_INSTANTIATIONS_CACHE_SIZE: i32 = 1024;
/// Предельный размер кэша инстанциаций шаблонов (1 * MB в эталоне).
pub const K_MAX_TEMPLATE_INSTANTIATIONS_CACHE_SIZE: i32 = 1024 * 1024;
/// Начальное значение серийного номера шаблона.
pub const K_UNINITIALIZED_SERIAL_NUMBER: i32 = 0;
/// Первое неуникальное значение серийного номера.
pub const K_FIRST_NON_UNIQUE_SERIAL_NUMBER: i32 = K_FAST_TEMPLATE_INSTANTIATIONS_CACHE_SIZE;
/// Маска хеша под Smi (`kSmiHashMask` в globals.h: (1 << (kSmiValueSize - 1)) - 1).
pub const K_SMI_HASH_MASK: u32 = 0x7fff_ffff;

/// Бит is_cacheable в template_info_flags (сдвиг 0 размер 1).
pub type IsCacheableBit = BitField<bool, u32, 0, 1>;
/// Бит should_promote_to_read_only (сдвиг 1 размер 1).
pub type ShouldPromoteToReadOnlyBit = BitField<bool, u32, 1, 1>;
/// Поле серийного номера (сдвиг 2 размер 29).
pub type SerialNumberBits = BitField<u32, u32, 2, 29>;

/// Адрес объекта TemplateInfo без тега.
///
/// Вход: `info`. Выход: адрес в куче. Зависимости: нет. Побочные эффекты: нет.
const fn info_address(info: Tagged<TemplateInfo>) -> usize {
    info.ptr().wrapping_sub(K_HEAP_OBJECT_TAG)
}

/// Адрес объекта TemplateInfoWithProperties без тега.
///
/// Вход: `info`. Выход: адрес в куче. Зависимости: нет. Побочные эффекты: нет.
const fn props_address(info: Tagged<TemplateInfoWithProperties>) -> usize {
    info.ptr().wrapping_sub(K_HEAP_OBJECT_TAG)
}

/// Ссылка на TaggedMember-поле по адресу объекта и смещению.
///
/// Вход: `address`; `offset`. Выход: ссылка на член поля.
/// Зависимости: нет. Побочные эффекты: нет.
///
/// # Safety
/// Смещение обязано указывать на валидное TaggedMember-поле; требование безопасности.
unsafe fn member_at<'a, T>(address: usize, offset: usize) -> &'a TaggedMember<T> {
    // SAFETY: контракт помощника — валидное поле объекта по смещению.
    unsafe {
        &*((address + offset) as *const TaggedMember<T>)
    }
}

/// Читает template_info_flags_ как u32 (Smi::value в эталоне).
///
/// Вход: `info`. Выход: битовый паттерн флагов.
/// Зависимости: [`member_at`]. Побочные эффекты: нет.
///
/// # Safety
/// Объект обязан быть валидным TemplateInfo; требование безопасности.
pub unsafe fn template_info_flags(info: Tagged<TemplateInfo>) -> u32 {
    // SAFETY: контракт функции — валидный TemplateInfo.
    unsafe {
        member_at::<Smi>(info_address(info), K_TEMPLATE_INFO_FLAGS_OFFSET)
            .load()
            .value() as u32
    }
}

/// Записывает template_info_flags_ из 31-битного паттерна
/// (Smi::From31BitPattern в эталоне; проверка диапазона активна всегда).
///
/// Вход: `info`; `value` не больше 2^31 - 1. Выход: нет.
/// Зависимости: [`member_at`]. Побочные эффекты: записывает слот; паника вне диапазона.
///
/// # Safety
/// Объект обязан быть валидным изменяемым TemplateInfo; требование безопасности.
pub unsafe fn set_template_info_flags(info: Tagged<TemplateInfo>, value: u32) {
    assert!(value <= K_SMI_HASH_MASK, "From31BitPattern: значение вне диапазона Smi");
    // SAFETY: контракт функции — валидный изменяемый TemplateInfo.
    unsafe {
        member_at::<Smi>(info_address(info), K_TEMPLATE_INFO_FLAGS_OFFSET)
            .store_no_write_barrier(from_int(value as i32));
    }
}

/// Бит is_cacheable флагов шаблона.
///
/// Вход: `info`. Выход: значение бита. Зависимости: [`template_info_flags`]. Побочные эффекты: нет.
///
/// # Safety
/// Объект обязан быть валидным TemplateInfo; требование безопасности.
pub unsafe fn is_cacheable(info: Tagged<TemplateInfo>) -> bool {
    // SAFETY: контракт функции — валидный TemplateInfo.
    unsafe {
        IsCacheableBit::decode(template_info_flags(info))
    }
}

/// Записывает бит is_cacheable сохранением остальных битов.
///
/// Вход: `info`; `value`. Выход: нет.
/// Зависимости: [`template_info_flags`], [`set_template_info_flags`]. Побочные эффекты: записывает слот.
///
/// # Safety
/// Объект обязан быть валидным изменяемым TemplateInfo; требование безопасности.
pub unsafe fn set_is_cacheable(info: Tagged<TemplateInfo>, value: bool) {
    // SAFETY: контракт функции — валидный изменяемый TemplateInfo.
    unsafe {
        set_template_info_flags(info, IsCacheableBit::update(template_info_flags(info), value));
    }
}

/// Бит should_promote_to_read_only флагов шаблона.
///
/// Вход: `info`. Выход: значение бита. Зависимости: [`template_info_flags`]. Побочные эффекты: нет.
///
/// # Safety
/// Объект обязан быть валидным TemplateInfo; требование безопасности.
pub unsafe fn should_promote_to_read_only(info: Tagged<TemplateInfo>) -> bool {
    // SAFETY: контракт функции — валидный TemplateInfo.
    unsafe {
        ShouldPromoteToReadOnlyBit::decode(template_info_flags(info))
    }
}

/// Записывает бит should_promote_to_read_only (в эталоне DCHECK на true:
/// сброс бита после установки запрещён, проверка активна всегда).
///
/// Вход: `info`; `value` обязан быть true. Выход: нет.
/// Зависимости: [`template_info_flags`], [`set_template_info_flags`]. Побочные эффекты: записывает слот; паника при false.
///
/// # Safety
/// Объект обязан быть валидным изменяемым TemplateInfo; требование безопасности.
pub unsafe fn set_should_promote_to_read_only(info: Tagged<TemplateInfo>, value: bool) {
    assert!(value, "should_promote_to_read_only: разрешена только установка бита");
    // SAFETY: контракт функции — валидный изменяемый TemplateInfo.
    unsafe {
        set_template_info_flags(
            info,
            ShouldPromoteToReadOnlyBit::update(template_info_flags(info), value),
        );
    }
}

/// Серийный номер шаблона из поля SerialNumberBits.
///
/// Вход: `info`. Выход: серийный номер. Зависимости: [`template_info_flags`]. Побочные эффекты: нет.
///
/// # Safety
/// Объект обязан быть валидным TemplateInfo; требование безопасности.
pub unsafe fn serial_number(info: Tagged<TemplateInfo>) -> u32 {
    // SAFETY: контракт функции — валидный TemplateInfo.
    unsafe {
        SerialNumberBits::decode(template_info_flags(info))
    }
}

/// Записывает серийный номер в поле SerialNumberBits.
///
/// Вход: `info`; `value`. Выход: нет.
/// Зависимости: [`template_info_flags`], [`set_template_info_flags`]. Побочные эффекты: записывает слот.
///
/// # Safety
/// Объект обязан быть валидным изменяемым TemplateInfo; требование безопасности.
pub unsafe fn set_serial_number(info: Tagged<TemplateInfo>, value: u32) {
    // SAFETY: контракт функции — валидный изменяемый TemplateInfo.
    unsafe {
        set_template_info_flags(info, SerialNumberBits::update(template_info_flags(info), value));
    }
}

/// Хеш шаблона: SmiHash32 от серийного номера (GetHash в эталоне).
///
/// Вход: `info`. Выход: 31-битный хеш. Зависимости: [`serial_number`], hash32. Побочные эффекты: нет.
///
/// # Safety
/// Объект обязан быть валидным TemplateInfo; требование безопасности.
pub unsafe fn template_info_hash(info: Tagged<TemplateInfo>) -> u32 {
    // SAFETY: контракт функции — валидный TemplateInfo.
    unsafe {
        hash32(serial_number(info)) & K_SMI_HASH_MASK
    }
}

/// Читает number_of_properties_ как Smi int.
///
/// Вход: `info`. Выход: число свойств шаблона.
/// Зависимости: [`member_at`]. Побочные эффекты: нет.
///
/// # Safety
/// Объект обязан быть валидным TemplateInfoWithProperties; требование безопасности.
pub unsafe fn number_of_properties(info: Tagged<TemplateInfoWithProperties>) -> i32 {
    // SAFETY: контракт функции — валидный TemplateInfoWithProperties.
    unsafe {
        member_at::<Smi>(props_address(info), K_TEMPLATE_INFO_WITH_PROPERTIES_NUMBER_OF_PROPERTIES_OFFSET)
            .load()
            .value()
    }
}

/// Записывает number_of_properties_ как Smi int (без барьера для Smi).
///
/// Вход: `info`; `value`. Выход: нет.
/// Зависимости: [`member_at`]. Побочные эффекты: записывает слот.
///
/// # Safety
/// Объект обязан быть валидным изменяемым TemplateInfoWithProperties; требование безопасности.
pub unsafe fn set_number_of_properties(info: Tagged<TemplateInfoWithProperties>, value: i32) {
    // SAFETY: контракт функции — валидный изменяемый TemplateInfoWithProperties.
    unsafe {
        member_at::<Smi>(props_address(info), K_TEMPLATE_INFO_WITH_PROPERTIES_NUMBER_OF_PROPERTIES_OFFSET)
            .store_no_write_barrier(from_int(value));
    }
}

/// Читает property_list_ обычной загрузкой.
///
/// Вход: `info`. Выход: список свойств или undefined-объединение.
/// Зависимости: [`member_at`]. Побочные эффекты: нет.
///
/// # Safety
/// Объект обязан быть валидным TemplateInfoWithProperties; требование безопасности.
pub unsafe fn property_list(info: Tagged<TemplateInfoWithProperties>) -> Tagged<ArrayListOrUndefined> {
    // SAFETY: контракт функции — валидный TemplateInfoWithProperties.
    unsafe {
        member_at::<ArrayListOrUndefined>(props_address(info), K_TEMPLATE_INFO_WITH_PROPERTIES_PROPERTY_LIST_OFFSET).load()
    }
}

/// Записывает property_list_ с барьером.
///
/// Вход: `info`; `value`; `mode`; `barrier`. Выход: нет.
/// Зависимости: [`member_at`]. Побочные эффекты: записывает поле и вызывает барьер.
///
/// # Safety
/// Объект обязан быть валидным TemplateInfoWithProperties; требование безопасности.
pub unsafe fn set_property_list<B: WriteBarrierHook>(
    info: Tagged<TemplateInfoWithProperties>,
    value: Tagged<ArrayListOrUndefined>,
    mode: WriteBarrierMode,
    barrier: &mut B,
) {
    // SAFETY: контракт функции — валидный TemplateInfoWithProperties.
    unsafe {
        member_at::<ArrayListOrUndefined>(props_address(info), K_TEMPLATE_INFO_WITH_PROPERTIES_PROPERTY_LIST_OFFSET)
            .store_with_barrier(info.unchecked_cast::<HeapObject>(), value, mode, barrier);
    }
}

/// Читает property_accessors_ обычной загрузкой.
///
/// Вход: `info`. Выход: список аксессоров или undefined-объединение.
/// Зависимости: [`member_at`]. Побочные эффекты: нет.
///
/// # Safety
/// Объект обязан быть валидным TemplateInfoWithProperties; требование безопасности.
pub unsafe fn property_accessors(info: Tagged<TemplateInfoWithProperties>) -> Tagged<ArrayListOrUndefined> {
    // SAFETY: контракт функции — валидный TemplateInfoWithProperties.
    unsafe {
        member_at::<ArrayListOrUndefined>(props_address(info), K_TEMPLATE_INFO_WITH_PROPERTIES_PROPERTY_ACCESSORS_OFFSET).load()
    }
}

/// Записывает property_accessors_ с барьером.
///
/// Вход: `info`; `value`; `mode`; `barrier`. Выход: нет.
/// Зависимости: [`member_at`]. Побочные эффекты: записывает поле и вызывает барьер.
///
/// # Safety
/// Объект обязан быть валидным TemplateInfoWithProperties; требование безопасности.
pub unsafe fn set_property_accessors<B: WriteBarrierHook>(
    info: Tagged<TemplateInfoWithProperties>,
    value: Tagged<ArrayListOrUndefined>,
    mode: WriteBarrierMode,
    barrier: &mut B,
) {
    // SAFETY: контракт функции — валидный TemplateInfoWithProperties.
    unsafe {
        member_at::<ArrayListOrUndefined>(props_address(info), K_TEMPLATE_INFO_WITH_PROPERTIES_PROPERTY_ACCESSORS_OFFSET)
            .store_with_barrier(info.unchecked_cast::<HeapObject>(), value, mode, barrier);
    }
}

#[cfg(test)]
mod tests {
    use super::super::smi::from_int;
    use super::super::tagged::{ArrayListOrUndefined, Tagged, TemplateInfo, TemplateInfoWithProperties};
    use super::super::tagged_field::{NoWriteBarrier, RecordingBarrier, WriteBarrierMode};
    use super::super::template_info::*;
    use crate::base::hashing::hash32;

    /// Буфер TemplateInfoWithProperties на 40 байт (база TemplateInfo — первые 16).
    #[repr(align(8))]
    struct Buffer([u8; 40]);

    /// Проверяет флаги, серийный номер, хеш и поля со свойствами.
    #[test]
    fn template_info_flags_and_properties() {
        assert_eq!(K_TEMPLATE_INFO_FLAGS_OFFSET, 8);
        assert_eq!(K_TEMPLATE_INFO_SIZE, 16);
        assert_eq!(K_TEMPLATE_INFO_WITH_PROPERTIES_NUMBER_OF_PROPERTIES_OFFSET, 16);
        assert_eq!(K_TEMPLATE_INFO_WITH_PROPERTIES_PROPERTY_LIST_OFFSET, 24);
        assert_eq!(K_TEMPLATE_INFO_WITH_PROPERTIES_PROPERTY_ACCESSORS_OFFSET, 32);
        assert_eq!(K_TEMPLATE_INFO_WITH_PROPERTIES_SIZE, 40);
        assert_eq!(K_FAST_TEMPLATE_INSTANTIATIONS_CACHE_SIZE, 1024);
        assert_eq!(K_MAX_TEMPLATE_INSTANTIATIONS_CACHE_SIZE, 1024 * 1024);
        assert_eq!(K_UNINITIALIZED_SERIAL_NUMBER, 0);
        assert_eq!(K_FIRST_NON_UNIQUE_SERIAL_NUMBER, 1024);
        assert_eq!(K_SMI_HASH_MASK, 0x7fff_ffff);
        let mut buf = Buffer([0u8; 40]);
        let base = std::ptr::addr_of_mut!(buf.0) as usize;
        let info = Tagged::<TemplateInfo>::from_heap_address(base);
        let with_props = Tagged::<TemplateInfoWithProperties>::from_heap_address(base);
        let mut barrier = RecordingBarrier::default();
        // SAFETY: объект внутри валидного выровненного буфера.
        unsafe {
            assert_eq!(serial_number(info), 0);
            assert!(!is_cacheable(info));
            assert!(!should_promote_to_read_only(info));
            set_serial_number(info, 0x1234);
            set_is_cacheable(info, true);
            set_should_promote_to_read_only(info, true);
            assert_eq!(template_info_flags(info), (0x1234 << 2) | 0b11);
            assert_eq!(serial_number(info), 0x1234);
            assert!(is_cacheable(info));
            assert!(should_promote_to_read_only(info));
            assert_eq!(template_info_hash(info), hash32(0x1234) & K_SMI_HASH_MASK);
            assert_eq!(std::ptr::read((base + 8) as *const usize), from_int((0x1234 << 2) | 0b11).ptr());
            set_number_of_properties(with_props, 42);
            assert_eq!(number_of_properties(with_props), 42);
            assert_eq!(std::ptr::read((base + 16) as *const usize), from_int(42).ptr());
            let list = Tagged::<ArrayListOrUndefined>::from_raw(0x5101);
            set_property_list(with_props, list, WriteBarrierMode::UpdateWriteBarrier, &mut barrier);
            assert_eq!(barrier.calls, 1);
            assert_eq!(property_list(with_props), list);
            let accessors = Tagged::<ArrayListOrUndefined>::from_raw(0x5102);
            set_property_accessors(with_props, accessors, WriteBarrierMode::SkipWriteBarrier, &mut NoWriteBarrier);
            assert_eq!(property_accessors(with_props), accessors);
        }
    }

    /// Проверяет панику set_should_promote_to_read_only при false (DCHECK оригинала).
    #[test]
    #[should_panic]
    fn should_promote_to_read_only_false_panics() {
        let mut buf = Buffer([0u8; 40]);
        let info = Tagged::<TemplateInfo>::from_heap_address(std::ptr::addr_of_mut!(buf.0) as usize);
        // SAFETY: объект валиден; паника ожидаема по контракту setters глубины.
        unsafe {
            set_should_promote_to_read_only(info, false);
        }
    }
}
