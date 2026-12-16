//! Порт `PrototypeInfo` и `PrototypeSharedClosureInfo` из
//! `prototype-info.h`, `prototype-info-inl.h`, `prototype-info.tq`
//! и `literal-objects.h` эталона R0 для 64-битной цели.
//!
//! Раскладка PrototypeInfo (база Struct): module_namespace @8
//! (JSModuleNamespace|Undefined как Object-слот — слой модулей
//! здесь не вводится), prototype_users @16, prototype_chain_enum_cache
//! @24, registry_slot Smi @32, bit_field Smi @40 (should_be_fast бит
//! 0), derived_maps @48 (plain/acquire чтение, plain/release запись),
//! prototype_shared_closure_info @56, cached_handler[2] @64/@72;
//! размер 80. PrototypeSharedClosureInfo (база Struct):
//! boilerplate_description @8, closure_feedback_cell_array @16,
//! context @24; размер 32. Derived maps/ObjectCreateMap и
//! SetObjectCreateMap требуют WeakArrayList-элементов и фабрики —
//! слои WeakArrayList/фабрики.


use super::smi::from_int;
use super::tagged::{
    ClosureFeedbackCellArray, Context, FixedArrayOrZeroOrUndefined, HeapObject, Object,
    ObjectBoilerplateDescription, PrototypeInfo, PrototypeSharedClosureInfo,
    PrototypeSharedClosureInfoOrUndefined, Smi, Tagged, WeakArrayListOrUndefined, WeakArrayListOrZero,
    K_HEAP_OBJECT_TAG,
};
use super::tagged_field::{WriteBarrierHook, WriteBarrierMode};
use super::tagged_member::TaggedMember;
use crate::base::bit_field::BitField;

/// Смещение module_namespace_ в PrototypeInfo.
pub const K_PI_MODULE_NAMESPACE_OFFSET: usize = 8;
/// Смещение prototype_users_ в PrototypeInfo.
pub const K_PI_PROTOTYPE_USERS_OFFSET: usize = 16;
/// Смещение prototype_chain_enum_cache_ в PrototypeInfo.
pub const K_PI_PROTOTYPE_CHAIN_ENUM_CACHE_OFFSET: usize = 24;
/// Смещение registry_slot_ в PrototypeInfo.
pub const K_PI_REGISTRY_SLOT_OFFSET: usize = 32;
/// Смещение bit_field_ в PrototypeInfo.
pub const K_PI_BIT_FIELD_OFFSET: usize = 40;
/// Смещение derived_maps_ в PrototypeInfo.
pub const K_PI_DERIVED_MAPS_OFFSET: usize = 48;
/// Смещение prototype_shared_closure_info_ в PrototypeInfo.
pub const K_PI_SHARED_CLOSURE_INFO_OFFSET: usize = 56;
/// Смещение первого cached_handler в PrototypeInfo.
pub const K_PI_CACHED_HANDLER_OFFSET: usize = 64;
/// Размер объекта PrototypeInfo в байтах.
pub const K_PROTOTYPE_INFO_SIZE: usize = 80;
/// Число кешированных обработчиков (kCachedHandlerCount в эталоне).
pub const K_CACHED_HANDLER_COUNT: u32 = 2;
/// Индекс обработчика по умолчанию (kLoadNonExistentHandlerDefault).
pub const K_LOAD_NON_EXISTENT_HANDLER_DEFAULT: u32 = 0;
/// Индекс обработчика с lookup на приёмнике.
pub const K_LOAD_NON_EXISTENT_HANDLER_WITH_LOOKUP_ON_RECEIVER: u32 = 1;
/// Сентинел незарегистрированного слота (UNREGISTERED в эталоне).
pub const K_PI_UNREGISTERED: i32 = -1;
/// Смещение boilerplate_description_ в PrototypeSharedClosureInfo.
pub const K_PSCI_BOILERPLATE_OFFSET: usize = 8;
/// Смещение closure_feedback_cell_array_ в PrototypeSharedClosureInfo.
pub const K_PSCI_CLOSURE_FEEDBACK_CELL_ARRAY_OFFSET: usize = 16;
/// Смещение context_ в PrototypeSharedClosureInfo.
pub const K_PSCI_CONTEXT_OFFSET: usize = 24;
/// Размер объекта PrototypeSharedClosureInfo в байтах.
pub const K_PROTOTYPE_SHARED_CLOSURE_INFO_SIZE: usize = 32;

/// Бит should_be_fast в bit_field (сдвиг 0 размер 1).
pub type ShouldBeFastBit = BitField<bool, u32, 0, 1>;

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

macro_rules! pi_tagged_slot {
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

pi_tagged_slot!(module_namespace_of, set_module_namespace, PrototypeInfo, Object, K_PI_MODULE_NAMESPACE_OFFSET);
pi_tagged_slot!(prototype_users_of, set_prototype_users, PrototypeInfo, WeakArrayListOrZero, K_PI_PROTOTYPE_USERS_OFFSET);
pi_tagged_slot!(
    prototype_chain_enum_cache_of,
    set_prototype_chain_enum_cache,
    PrototypeInfo,
    FixedArrayOrZeroOrUndefined,
    K_PI_PROTOTYPE_CHAIN_ENUM_CACHE_OFFSET
);
pi_tagged_slot!(
    prototype_shared_closure_info_of,
    set_prototype_shared_closure_info,
    PrototypeInfo,
    PrototypeSharedClosureInfoOrUndefined,
    K_PI_SHARED_CLOSURE_INFO_OFFSET
);
pi_tagged_slot!(
    boilerplate_description_of,
    set_boilerplate_description,
    PrototypeSharedClosureInfo,
    ObjectBoilerplateDescription,
    K_PSCI_BOILERPLATE_OFFSET
);
pi_tagged_slot!(
    closure_feedback_cell_array_of,
    set_closure_feedback_cell_array,
    PrototypeSharedClosureInfo,
    ClosureFeedbackCellArray,
    K_PSCI_CLOSURE_FEEDBACK_CELL_ARRAY_OFFSET
);
pi_tagged_slot!(context_of, set_context, PrototypeSharedClosureInfo, Context, K_PSCI_CONTEXT_OFFSET);

/// Читает registry_slot_ как Smi int.
///
/// Вход: `info`. Выход: слот реестра прототипа.
/// Зависимости: [`member_at`]. Побочные эффекты: нет.
///
/// # Safety
/// Объект обязан быть валидным PrototypeInfo; требование безопасности.
pub unsafe fn registry_slot_of(info: Tagged<PrototypeInfo>) -> i32 {
    // SAFETY: контракт функции — валидный PrototypeInfo.
    unsafe {
        member_at::<Smi>(untagged(info.ptr()), K_PI_REGISTRY_SLOT_OFFSET).load().value()
    }
}

/// Записывает registry_slot_ Smi без барьера.
///
/// Вход: `info`; `value`. Выход: нет.
/// Зависимости: [`member_at`]. Побочные эффекты: записывает слот.
///
/// # Safety
/// Объект обязан быть валидным изменяемым PrototypeInfo; требование безопасности.
pub unsafe fn set_registry_slot(info: Tagged<PrototypeInfo>, value: i32) {
    // SAFETY: контракт функции — валидный изменяемый PrototypeInfo.
    unsafe {
        member_at::<Smi>(untagged(info.ptr()), K_PI_REGISTRY_SLOT_OFFSET).store_no_write_barrier(from_int(value));
    }
}

/// Читает bit_field_ как Smi int.
///
/// Вход: `info`. Выход: битовое поле флагов.
/// Зависимости: [`member_at`]. Побочные эффекты: нет.
///
/// # Safety
/// Объект обязан быть валидным PrototypeInfo; требование безопасности.
pub unsafe fn bit_field_of(info: Tagged<PrototypeInfo>) -> i32 {
    // SAFETY: контракт функции — валидный PrototypeInfo.
    unsafe {
        member_at::<Smi>(untagged(info.ptr()), K_PI_BIT_FIELD_OFFSET).load().value()
    }
}

/// Записывает bit_field_ Smi без барьера.
///
/// Вход: `info`; `value`. Выход: нет.
/// Зависимости: [`member_at`]. Побочные эффекты: записывает слот.
///
/// # Safety
/// Объект обязан быть валидным изменяемым PrototypeInfo; требование безопасности.
pub unsafe fn set_bit_field(info: Tagged<PrototypeInfo>, value: i32) {
    // SAFETY: контракт функции — валидный изменяемый PrototypeInfo.
    unsafe {
        member_at::<Smi>(untagged(info.ptr()), K_PI_BIT_FIELD_OFFSET).store_no_write_barrier(from_int(value));
    }
}

/// Бит should_be_fast_map из bit_field (should_be_fast_map эталона).
///
/// Вход: `info`. Выход: признак бита.
/// Зависимости: [`bit_field_of`]. Побочные эффекты: нет.
///
/// # Safety
/// Объект обязан быть валидным PrototypeInfo; требование безопасности.
pub unsafe fn should_be_fast_map_of(info: Tagged<PrototypeInfo>) -> bool {
    // SAFETY: контракт функции — валидный PrototypeInfo.
    unsafe {
        ShouldBeFastBit::decode(bit_field_of(info) as u32)
    }
}

/// Записывает бит should_be_fast_map сохранением остальных битов.
///
/// Вход: `info`; `value`. Выход: нет.
/// Зависимости: [`bit_field_of`], [`set_bit_field`]. Побочные эффекты: записывает слот.
///
/// # Safety
/// Объект обязан быть валидным изменяемым PrototypeInfo; требование безопасности.
pub unsafe fn set_should_be_fast_map(info: Tagged<PrototypeInfo>, value: bool) {
    // SAFETY: контракт функции — валидный изменяемый PrototypeInfo.
    unsafe {
        set_bit_field(info, ShouldBeFastBit::update(bit_field_of(info) as u32, value) as i32);
    }
}

/// Читает derived_maps_ обычной загрузкой.
///
/// Вход: `info`. Выход: кеш derived maps объединением.
/// Зависимости: [`member_at`]. Побочные эффекты: нет.
///
/// # Safety
/// Объект обязан быть валидным PrototypeInfo; требование безопасности.
pub unsafe fn derived_maps_of(info: Tagged<PrototypeInfo>) -> Tagged<WeakArrayListOrUndefined> {
    // SAFETY: контракт функции — валидный PrototypeInfo.
    unsafe {
        member_at::<WeakArrayListOrUndefined>(untagged(info.ptr()), K_PI_DERIVED_MAPS_OFFSET).load()
    }
}

/// Читает derived_maps_ с acquire (derived_maps(AcquireLoadTag) эталона).
///
/// Вход: `info`. Выход: кеш derived maps объединением.
/// Зависимости: [`member_at`]. Побочные эффекты: нет.
///
/// # Safety
/// Объект обязан быть валидным PrototypeInfo; требование безопасности.
pub unsafe fn derived_maps_acquire_of(info: Tagged<PrototypeInfo>) -> Tagged<WeakArrayListOrUndefined> {
    // SAFETY: контракт функции — валидный PrototypeInfo.
    unsafe {
        member_at::<WeakArrayListOrUndefined>(untagged(info.ptr()), K_PI_DERIVED_MAPS_OFFSET).acquire_load()
    }
}

/// Записывает derived_maps_ с барьером.
///
/// Вход: `info`; `value`; `mode`; `barrier`. Выход: нет.
/// Зависимости: [`member_at`]. Побочные эффекты: записывает слот и вызывает барьер.
///
/// # Safety
/// Объект обязан быть валидным PrototypeInfo; требование безопасности.
pub unsafe fn set_derived_maps<B: WriteBarrierHook>(
    info: Tagged<PrototypeInfo>,
    value: Tagged<WeakArrayListOrUndefined>,
    mode: WriteBarrierMode,
    barrier: &mut B,
) {
    // SAFETY: контракт функции — валидный PrototypeInfo.
    unsafe {
        member_at::<WeakArrayListOrUndefined>(untagged(info.ptr()), K_PI_DERIVED_MAPS_OFFSET)
            .store_with_barrier(info.unchecked_cast::<HeapObject>(), value, mode, barrier);
    }
}

/// Записывает derived_maps_ release-записью с барьером.
///
/// Вход: `info`; `value`; `mode`; `barrier`. Выход: нет.
/// Зависимости: [`member_at`]. Побочные эффекты: записывает слот и вызывает барьер.
///
/// # Safety
/// Объект обязан быть валидным PrototypeInfo; требование безопасности.
pub unsafe fn set_derived_maps_release<B: WriteBarrierHook>(
    info: Tagged<PrototypeInfo>,
    value: Tagged<WeakArrayListOrUndefined>,
    mode: WriteBarrierMode,
    barrier: &mut B,
) {
    // SAFETY: контракт функции — валидный PrototypeInfo.
    unsafe {
        member_at::<WeakArrayListOrUndefined>(untagged(info.ptr()), K_PI_DERIVED_MAPS_OFFSET)
            .release_store_with_barrier(info.unchecked_cast::<HeapObject>(), value, mode, barrier);
    }
}

/// Ссылка на cached_handler слот с проверкой индекса кеша
/// (DCHECK границ эталона как assert).
///
/// Вход: `info`; `index` меньше 2. Выход: ссылка на слот.
/// Зависимости: [`member_at`]. Побочные эффекты: паника вне кеша.
///
/// # Safety
/// Объект обязан быть валидным PrototypeInfo; требование безопасности.
unsafe fn handler_member<'a>(info: Tagged<PrototypeInfo>, index: u32) -> &'a TaggedMember<super::tagged::LoadHandlerOrZero> {
    // SAFETY: контракт помощника — валидный PrototypeInfo.
    unsafe {
        assert!(index < K_CACHED_HANDLER_COUNT, "cached handler индекс вне кеша");
        member_at(info.ptr().wrapping_sub(K_HEAP_OBJECT_TAG), K_PI_CACHED_HANDLER_OFFSET + index as usize * 8)
    }
}

/// Читает кешированный обработчик по индексу.
///
/// Вход: `info`; `index` меньше 2. Выход: обработчик объединением.
/// Зависимости: [`handler_member`]. Побочные эффекты: паника вне кеша.
///
/// # Safety
/// Объект обязан быть валидным PrototypeInfo; требование безопасности.
pub unsafe fn cached_handler_of(info: Tagged<PrototypeInfo>, index: u32) -> Tagged<super::tagged::LoadHandlerOrZero> {
    // SAFETY: контракт функции — валидный PrototypeInfo.
    unsafe {
        handler_member(info, index).load()
    }
}

/// Записывает кешированный обработчик с барьером.
///
/// Вход: `info`; `index` меньше 2; `value`; `mode`; `barrier`. Выход: нет.
/// Зависимости: [`handler_member`]. Побочные эффекты: записывает слот; паника вне кеша.
///
/// # Safety
/// Объект обязан быть валидным PrototypeInfo; требование безопасности.
pub unsafe fn set_cached_handler<B: WriteBarrierHook>(
    info: Tagged<PrototypeInfo>,
    index: u32,
    value: Tagged<super::tagged::LoadHandlerOrZero>,
    mode: WriteBarrierMode,
    barrier: &mut B,
) {
    // SAFETY: контракт функции — валидный PrototypeInfo.
    unsafe {
        handler_member(info, index)
            .store_with_barrier(info.unchecked_cast::<HeapObject>(), value, mode, barrier);
    }
}

#[cfg(test)]
mod tests {
    use super::super::prototype_info::*;
    use super::super::tagged::{
        ClosureFeedbackCellArray, Context, LoadHandlerOrZero, Object, ObjectBoilerplateDescription, PrototypeInfo,
        PrototypeSharedClosureInfo, PrototypeSharedClosureInfoOrUndefined, Tagged, WeakArrayListOrUndefined,
        WeakArrayListOrZero,
    };
    use super::super::tagged_field::{NoWriteBarrier, RecordingBarrier, WriteBarrierMode};

    /// Буферы PrototypeInfo (80) и PrototypeSharedClosureInfo (32).
    #[repr(align(8))]
    struct Buffer([u8; 80]);
    #[repr(align(8))]
    struct SharedBuffer([u8; 32]);

    /// Проверяет поля PrototypeInfo, битовое поле и кеш обработчиков.
    #[test]
    fn prototype_info_fields() {
        assert_eq!(K_PI_MODULE_NAMESPACE_OFFSET, 8);
        assert_eq!(K_PI_PROTOTYPE_USERS_OFFSET, 16);
        assert_eq!(K_PI_PROTOTYPE_CHAIN_ENUM_CACHE_OFFSET, 24);
        assert_eq!(K_PI_REGISTRY_SLOT_OFFSET, 32);
        assert_eq!(K_PI_BIT_FIELD_OFFSET, 40);
        assert_eq!(K_PI_DERIVED_MAPS_OFFSET, 48);
        assert_eq!(K_PI_SHARED_CLOSURE_INFO_OFFSET, 56);
        assert_eq!(K_PI_CACHED_HANDLER_OFFSET, 64);
        assert_eq!(K_PROTOTYPE_INFO_SIZE, 80);
        assert_eq!(K_CACHED_HANDLER_COUNT, 2);
        assert_eq!(K_LOAD_NON_EXISTENT_HANDLER_DEFAULT, 0);
        assert_eq!(K_LOAD_NON_EXISTENT_HANDLER_WITH_LOOKUP_ON_RECEIVER, 1);
        assert_eq!(K_PI_UNREGISTERED, -1);
        let mut buf = Buffer([0u8; 80]);
        let info = Tagged::<PrototypeInfo>::from_heap_address(std::ptr::addr_of_mut!(buf.0) as usize);
        let mut barrier = RecordingBarrier::default();
        // SAFETY: объект внутри валидного выровненного буфера.
        unsafe {
            assert_eq!(registry_slot_of(info), 0);
            assert!(!should_be_fast_map_of(info));
            let module_ns = Tagged::<Object>::from_raw(0x2401);
            set_module_namespace(info, module_ns, WriteBarrierMode::UpdateWriteBarrier, &mut barrier);
            assert_eq!(barrier.calls, 1);
            assert_eq!(module_namespace_of(info), module_ns);
            let users = Tagged::<WeakArrayListOrZero>::from_raw(0x2403);
            set_prototype_users(info, users, WriteBarrierMode::SkipWriteBarrier, &mut NoWriteBarrier);
            assert_eq!(prototype_users_of(info), users);
            let cache = Tagged::<WeakArrayListOrUndefined>::from_raw(0x2405);
            set_derived_maps(info, cache, WriteBarrierMode::SkipWriteBarrier, &mut NoWriteBarrier);
            assert_eq!(derived_maps_of(info), cache);
            let cache2 = Tagged::<WeakArrayListOrUndefined>::from_raw(0x2407);
            set_derived_maps_release(info, cache2, WriteBarrierMode::SkipWriteBarrier, &mut NoWriteBarrier);
            assert_eq!(derived_maps_acquire_of(info), cache2);
            let shared = Tagged::<PrototypeSharedClosureInfoOrUndefined>::from_raw(0x2409);
            set_prototype_shared_closure_info(info, shared, WriteBarrierMode::SkipWriteBarrier, &mut NoWriteBarrier);
            assert_eq!(prototype_shared_closure_info_of(info), shared);
            set_registry_slot(info, K_PI_UNREGISTERED);
            assert_eq!(registry_slot_of(info), -1);
            set_registry_slot(info, 9);
            assert_eq!(registry_slot_of(info), 9);
            set_bit_field(info, 0b11);
            assert_eq!(bit_field_of(info), 0b11);
            assert!(should_be_fast_map_of(info));
            set_should_be_fast_map(info, false);
            assert_eq!(bit_field_of(info), 0b10);
            assert!(!should_be_fast_map_of(info));
            let handler = Tagged::<LoadHandlerOrZero>::from_raw(0x240b);
            set_cached_handler(info, K_LOAD_NON_EXISTENT_HANDLER_DEFAULT, handler, WriteBarrierMode::SkipWriteBarrier, &mut NoWriteBarrier);
            assert_eq!(cached_handler_of(info, 0), handler);
            let handler2 = Tagged::<LoadHandlerOrZero>::from_raw(0x240d);
            set_cached_handler(info, K_LOAD_NON_EXISTENT_HANDLER_WITH_LOOKUP_ON_RECEIVER, handler2, WriteBarrierMode::SkipWriteBarrier, &mut NoWriteBarrier);
            assert_eq!(cached_handler_of(info, 1), handler2);
        }
    }

    /// Проверяет поля PrototypeSharedClosureInfo.
    #[test]
    fn prototype_shared_closure_info_fields() {
        assert_eq!(K_PSCI_BOILERPLATE_OFFSET, 8);
        assert_eq!(K_PSCI_CLOSURE_FEEDBACK_CELL_ARRAY_OFFSET, 16);
        assert_eq!(K_PSCI_CONTEXT_OFFSET, 24);
        assert_eq!(K_PROTOTYPE_SHARED_CLOSURE_INFO_SIZE, 32);
        let mut buf = SharedBuffer([0u8; 32]);
        let info = Tagged::<PrototypeSharedClosureInfo>::from_heap_address(std::ptr::addr_of_mut!(buf.0) as usize);
        let mut barrier = RecordingBarrier::default();
        // SAFETY: объект внутри валидного выровненного буфера.
        unsafe {
            let boilerplate = Tagged::<ObjectBoilerplateDescription>::from_raw(0x2501);
            set_boilerplate_description(info, boilerplate, WriteBarrierMode::UpdateWriteBarrier, &mut barrier);
            assert_eq!(barrier.calls, 1);
            assert_eq!(boilerplate_description_of(info), boilerplate);
            let cfca = Tagged::<ClosureFeedbackCellArray>::from_raw(0x2503);
            set_closure_feedback_cell_array(info, cfca, WriteBarrierMode::SkipWriteBarrier, &mut NoWriteBarrier);
            assert_eq!(closure_feedback_cell_array_of(info), cfca);
            let context = Tagged::<Context>::from_raw(0x2505);
            set_context(info, context, WriteBarrierMode::SkipWriteBarrier, &mut NoWriteBarrier);
            assert_eq!(context_of(info), context);
        }
    }

    /// Проверяет панику cached_handler вне диапазона кеша.
    #[test]
    #[should_panic]
    fn cached_handler_out_of_range_panics() {
        let mut buf = Buffer([0u8; 80]);
        let info = Tagged::<PrototypeInfo>::from_heap_address(std::ptr::addr_of_mut!(buf.0) as usize);
        // SAFETY: объект валиден; паника ожидаема по границам кеша.
        unsafe {
            let _ = cached_handler_of(info, 2);
        }
    }
}
