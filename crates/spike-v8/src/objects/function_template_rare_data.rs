//! Порт `FunctionTemplateRareData` из `templates.h` и `templates-inl.h`
//! эталона R0 для 64-битной цели, плюс делегирующие геттеры
//! FunctionTemplateInfo (RARE_ACCESSORS оригинала).
//!
//! Раскладка RareData (база Struct — map-слово): prototype_template @8,
//! prototype_provider_template @16, parent_template @24,
//! named_property_handler @32, indexed_property_handler @40,
//! instance_template @48, instance_call_handler @56,
//! access_check_info @64, c_function_overloads @72; размер 80.
//! Делегирующие Get* геттеры FTI читают rare_data_ с acquire: при
//! undefined возвращается значение по умолчанию оригинала (undefined
//! объединений либо пустой FixedArray корней — оба значения передаёт
//! вызывающий слой корней, адресов здесь не выдумывается).
//! Сеттеры Set* оригинала аллоцируют RareData через Isolate — слой
//! templates.cc/heap.


use super::function_template_info::rare_data_acquire;
use super::tagged::{
    FixedArray, FunctionTemplateInfo, FunctionTemplateRareData, HeapObject, Tagged, Undefined,
    UndefinedOrAccessCheckInfo, UndefinedOrFunctionTemplateInfo, UndefinedOrInterceptorInfo,
    UndefinedOrObjectTemplateInfo, K_HEAP_OBJECT_TAG,
};
use super::tagged_field::{WriteBarrierHook, WriteBarrierMode};
use super::tagged_member::TaggedMember;

/// Смещение prototype_template_ в FunctionTemplateRareData.
pub const K_RARE_DATA_PROTOTYPE_TEMPLATE_OFFSET: usize = 8;
/// Смещение prototype_provider_template_ в FunctionTemplateRareData.
pub const K_RARE_DATA_PROTOTYPE_PROVIDER_TEMPLATE_OFFSET: usize = 16;
/// Смещение parent_template_ в FunctionTemplateRareData.
pub const K_RARE_DATA_PARENT_TEMPLATE_OFFSET: usize = 24;
/// Смещение named_property_handler_ в FunctionTemplateRareData.
pub const K_RARE_DATA_NAMED_PROPERTY_HANDLER_OFFSET: usize = 32;
/// Смещение indexed_property_handler_ в FunctionTemplateRareData.
pub const K_RARE_DATA_INDEXED_PROPERTY_HANDLER_OFFSET: usize = 40;
/// Смещение instance_template_ в FunctionTemplateRareData.
pub const K_RARE_DATA_INSTANCE_TEMPLATE_OFFSET: usize = 48;
/// Смещение instance_call_handler_ в FunctionTemplateRareData.
pub const K_RARE_DATA_INSTANCE_CALL_HANDLER_OFFSET: usize = 56;
/// Смещение access_check_info_ в FunctionTemplateRareData.
pub const K_RARE_DATA_ACCESS_CHECK_INFO_OFFSET: usize = 64;
/// Смещение c_function_overloads_ в FunctionTemplateRareData.
pub const K_RARE_DATA_C_FUNCTION_OVERLOADS_OFFSET: usize = 72;
/// Размер объекта FunctionTemplateRareData в байтах.
pub const K_FUNCTION_TEMPLATE_RARE_DATA_SIZE: usize = 80;

/// Адрес объекта FunctionTemplateRareData без тега.
///
/// Вход: `rare`. Выход: адрес в куче. Зависимости: нет. Побочные эффекты: нет.
const fn rare_address(rare: Tagged<FunctionTemplateRareData>) -> usize {
    rare.ptr().wrapping_sub(K_HEAP_OBJECT_TAG)
}

/// Ссылка на TaggedMember-поле RareData по смещению.
///
/// Вход: `rare`; `offset`. Выход: ссылка на член поля.
/// Зависимости: [`rare_address`]. Побочные эффекты: нет.
///
/// # Safety
/// Смещение обязано указывать на валидное TaggedMember-поле; требование безопасности.
unsafe fn member_at<'a, T>(rare: Tagged<FunctionTemplateRareData>, offset: usize) -> &'a TaggedMember<T> {
    // SAFETY: контракт помощника — валидное поле RareData по смещению.
    unsafe {
        &*((rare_address(rare) + offset) as *const TaggedMember<T>)
    }
}

macro_rules! rare_tagged_field {
    ($getter:ident, $setter:ident, $ty:ty, $offset:ident) => {
        /// Читает поле FunctionTemplateRareData обычной загрузкой.
        ///
        /// Вход: `rare`. Выход: значение поля. Зависимости: [`member_at`]. Побочные эффекты: нет.
        ///
        /// # Safety
        /// Объект обязан быть валидным FunctionTemplateRareData; требование безопасности.
        pub unsafe fn $getter(rare: Tagged<FunctionTemplateRareData>) -> Tagged<$ty> {
            // SAFETY: контракт аксессора — валидный RareData.
            unsafe {
                member_at::<$ty>(rare, $offset).load()
            }
        }

        /// Записывает поле FunctionTemplateRareData с барьером.
        ///
        /// Вход: `rare`; `value`; `mode`; `barrier`. Выход: нет.
        /// Зависимости: [`member_at`]. Побочные эффекты: записывает поле и вызывает барьер.
        ///
        /// # Safety
        /// Объект обязан быть валидным FunctionTemplateRareData; требование безопасности.
        pub unsafe fn $setter<B: WriteBarrierHook>(
            rare: Tagged<FunctionTemplateRareData>,
            value: Tagged<$ty>,
            mode: WriteBarrierMode,
            barrier: &mut B,
        ) {
            // SAFETY: контракт аксессора — валидный RareData.
            unsafe {
                member_at::<$ty>(rare, $offset)
                    .store_with_barrier(rare.unchecked_cast::<HeapObject>(), value, mode, barrier);
            }
        }
    };
}

rare_tagged_field!(prototype_template, set_prototype_template, UndefinedOrObjectTemplateInfo, K_RARE_DATA_PROTOTYPE_TEMPLATE_OFFSET);
rare_tagged_field!(prototype_provider_template, set_prototype_provider_template, UndefinedOrFunctionTemplateInfo, K_RARE_DATA_PROTOTYPE_PROVIDER_TEMPLATE_OFFSET);
rare_tagged_field!(parent_template, set_parent_template, UndefinedOrFunctionTemplateInfo, K_RARE_DATA_PARENT_TEMPLATE_OFFSET);
rare_tagged_field!(named_property_handler, set_named_property_handler, UndefinedOrInterceptorInfo, K_RARE_DATA_NAMED_PROPERTY_HANDLER_OFFSET);
rare_tagged_field!(indexed_property_handler, set_indexed_property_handler, UndefinedOrInterceptorInfo, K_RARE_DATA_INDEXED_PROPERTY_HANDLER_OFFSET);
rare_tagged_field!(instance_template, set_instance_template, UndefinedOrObjectTemplateInfo, K_RARE_DATA_INSTANCE_TEMPLATE_OFFSET);
rare_tagged_field!(instance_call_handler, set_instance_call_handler, UndefinedOrFunctionTemplateInfo, K_RARE_DATA_INSTANCE_CALL_HANDLER_OFFSET);
rare_tagged_field!(access_check_info, set_access_check_info, UndefinedOrAccessCheckInfo, K_RARE_DATA_ACCESS_CHECK_INFO_OFFSET);
rare_tagged_field!(c_function_overloads, set_c_function_overloads, FixedArray, K_RARE_DATA_C_FUNCTION_OVERLOADS_OFFSET);

/// Присутствующий RareData из FTI или None при undefined (сравнение по
/// переданному слою корней значению undefined).
///
/// Вход: `info`; `undefined`. Выход: RareData или None.
/// Зависимости: [`rare_data_acquire`]. Побочные эффекты: нет.
///
/// # Safety
/// Объект обязан быть валидным FunctionTemplateInfo; требование безопасности.
unsafe fn present_rare(
    info: Tagged<FunctionTemplateInfo>,
    undefined: Tagged<Undefined>,
) -> Option<Tagged<FunctionTemplateRareData>> {
    // SAFETY: контракт помощника — валидный FTI.
    unsafe {
        let rare = rare_data_acquire(info);
        if rare.ptr() == undefined.ptr() {
            None
        } else {
            Some(rare.unchecked_cast::<FunctionTemplateRareData>())
        }
    }
}

/// Делегирующий геттер prototype_template: undefined без RareData,
/// иначе поле RareData (GetPrototypeTemplate эталона).
///
/// Вход: `info`; `undefined`. Выход: значение объединения.
/// Зависимости: [`present_rare`], [`prototype_template`]. Побочные эффекты: нет.
///
/// # Safety
/// Объект обязан быть валидным FunctionTemplateInfo; требование безопасности.
pub unsafe fn get_prototype_template(
    info: Tagged<FunctionTemplateInfo>,
    undefined: Tagged<Undefined>,
) -> Tagged<UndefinedOrObjectTemplateInfo> {
    // SAFETY: контракт функции — валидный FTI.
    unsafe {
        match present_rare(info, undefined) {
            None => undefined.unchecked_cast(),
            Some(rare) => prototype_template(rare),
        }
    }
}

/// Делегирующий геттер prototype_provider_template (аналогично эталону).
///
/// Вход: `info`; `undefined`. Выход: значение объединения.
/// Зависимости: [`present_rare`], [`prototype_provider_template`]. Побочные эффекты: нет.
///
/// # Safety
/// Объект обязан быть валидным FunctionTemplateInfo; требование безопасности.
pub unsafe fn get_prototype_provider_template(
    info: Tagged<FunctionTemplateInfo>,
    undefined: Tagged<Undefined>,
) -> Tagged<UndefinedOrFunctionTemplateInfo> {
    // SAFETY: контракт функции — валидный FTI.
    unsafe {
        match present_rare(info, undefined) {
            None => undefined.unchecked_cast(),
            Some(rare) => prototype_provider_template(rare),
        }
    }
}

/// Делегирующий геттер parent_template объединением (GetParentTemplate эталона).
///
/// Вход: `info`; `undefined`. Выход: значение объединения.
/// Зависимости: [`present_rare`], [`parent_template`]. Побочные эффекты: нет.
///
/// # Safety
/// Объект обязан быть валидным FunctionTemplateInfo; требование безопасности.
pub unsafe fn get_parent_template(
    info: Tagged<FunctionTemplateInfo>,
    undefined: Tagged<Undefined>,
) -> Tagged<UndefinedOrFunctionTemplateInfo> {
    // SAFETY: контракт функции — валидный FTI.
    unsafe {
        match present_rare(info, undefined) {
            None => undefined.unchecked_cast(),
            Some(rare) => parent_template(rare),
        }
    }
}

/// Делегирующий геттер named_property_handler (аналогично эталону).
///
/// Вход: `info`; `undefined`. Выход: значение объединения.
/// Зависимости: [`present_rare`], [`named_property_handler`]. Побочные эффекты: нет.
///
/// # Safety
/// Объект обязан быть валидным FunctionTemplateInfo; требование безопасности.
pub unsafe fn get_named_property_handler(
    info: Tagged<FunctionTemplateInfo>,
    undefined: Tagged<Undefined>,
) -> Tagged<UndefinedOrInterceptorInfo> {
    // SAFETY: контракт функции — валидный FTI.
    unsafe {
        match present_rare(info, undefined) {
            None => undefined.unchecked_cast(),
            Some(rare) => named_property_handler(rare),
        }
    }
}

/// Делегирующий геттер indexed_property_handler (аналогично эталону).
///
/// Вход: `info`; `undefined`. Выход: значение объединения.
/// Зависимости: [`present_rare`], [`indexed_property_handler`]. Побочные эффекты: нет.
///
/// # Safety
/// Объект обязан быть валидным FunctionTemplateInfo; требование безопасности.
pub unsafe fn get_indexed_property_handler(
    info: Tagged<FunctionTemplateInfo>,
    undefined: Tagged<Undefined>,
) -> Tagged<UndefinedOrInterceptorInfo> {
    // SAFETY: контракт функции — валидный FTI.
    unsafe {
        match present_rare(info, undefined) {
            None => undefined.unchecked_cast(),
            Some(rare) => indexed_property_handler(rare),
        }
    }
}

/// Делегирующий геттер instance_template (аналогично эталону).
///
/// Вход: `info`; `undefined`. Выход: значение объединения.
/// Зависимости: [`present_rare`], [`instance_template`]. Побочные эффекты: нет.
///
/// # Safety
/// Объект обязан быть валидным FunctionTemplateInfo; требование безопасности.
pub unsafe fn get_instance_template(
    info: Tagged<FunctionTemplateInfo>,
    undefined: Tagged<Undefined>,
) -> Tagged<UndefinedOrObjectTemplateInfo> {
    // SAFETY: контракт функции — валидный FTI.
    unsafe {
        match present_rare(info, undefined) {
            None => undefined.unchecked_cast(),
            Some(rare) => instance_template(rare),
        }
    }
}

/// Делегирующий геттер instance_call_handler (аналогично эталону).
///
/// Вход: `info`; `undefined`. Выход: значение объединения.
/// Зависимости: [`present_rare`], [`instance_call_handler`]. Побочные эффекты: нет.
///
/// # Safety
/// Объект обязан быть валидным FunctionTemplateInfo; требование безопасности.
pub unsafe fn get_instance_call_handler(
    info: Tagged<FunctionTemplateInfo>,
    undefined: Tagged<Undefined>,
) -> Tagged<UndefinedOrFunctionTemplateInfo> {
    // SAFETY: контракт функции — валидный FTI.
    unsafe {
        match present_rare(info, undefined) {
            None => undefined.unchecked_cast(),
            Some(rare) => instance_call_handler(rare),
        }
    }
}

/// Делегирующий геттер access_check_info (аналогично эталону).
///
/// Вход: `info`; `undefined`. Выход: значение объединения.
/// Зависимости: [`present_rare`], [`access_check_info`]. Побочные эффекты: нет.
///
/// # Safety
/// Объект обязан быть валидным FunctionTemplateInfo; требование безопасности.
pub unsafe fn get_access_check_info(
    info: Tagged<FunctionTemplateInfo>,
    undefined: Tagged<Undefined>,
) -> Tagged<UndefinedOrAccessCheckInfo> {
    // SAFETY: контракт функции — валидный FTI.
    unsafe {
        match present_rare(info, undefined) {
            None => undefined.unchecked_cast(),
            Some(rare) => access_check_info(rare),
        }
    }
}

/// Делегирующий геттер c_function_overloads: переданный пустой FixedArray
/// корней без RareData, иначе поле RareData (GetCFunctionOverloads эталона).
///
/// Вход: `info`; `undefined`; `empty_fixed_array`. Выход: массив перегрузок.
/// Зависимости: [`present_rare`], [`c_function_overloads`]. Побочные эффекты: нет.
///
/// # Safety
/// Объект обязан быть валидным FunctionTemplateInfo; требование безопасности.
pub unsafe fn get_c_function_overloads(
    info: Tagged<FunctionTemplateInfo>,
    undefined: Tagged<Undefined>,
    empty_fixed_array: Tagged<FixedArray>,
) -> Tagged<FixedArray> {
    // SAFETY: контракт функции — валидный FTI.
    unsafe {
        match present_rare(info, undefined) {
            None => empty_fixed_array,
            Some(rare) => c_function_overloads(rare),
        }
    }
}

/// Родительский шаблон функции или null-значение Tagged (GetParent эталона:
/// undefined объединения превращается в пустой Tagged).
///
/// Вход: `info`; `undefined`. Выход: родительский FTI или default.
/// Зависимости: [`get_parent_template`]. Побочные эффекты: нет.
///
/// # Safety
/// Объект обязан быть валидным FunctionTemplateInfo; требование безопасности.
pub unsafe fn get_parent(
    info: Tagged<FunctionTemplateInfo>,
    undefined: Tagged<Undefined>,
) -> Tagged<FunctionTemplateInfo> {
    // SAFETY: контракт функции — валидный FTI.
    unsafe {
        let parent = get_parent_template(info, undefined);
        if parent.ptr() == undefined.ptr() {
            Tagged::default()
        } else {
            parent.unchecked_cast::<FunctionTemplateInfo>()
        }
    }
}

#[cfg(test)]
mod tests {
    use super::super::function_template_info::*;
    use super::super::function_template_rare_data::*;
    use super::super::tagged::{
        FixedArray, FunctionTemplateInfo, FunctionTemplateRareData, FunctionTemplateRareDataOrUndefined, Tagged,
        Undefined, UndefinedOrAccessCheckInfo, UndefinedOrFunctionTemplateInfo, UndefinedOrInterceptorInfo,
        UndefinedOrObjectTemplateInfo,
    };
    use super::super::tagged_field::{NoWriteBarrier, RecordingBarrier, WriteBarrierMode};

    /// Буферы FunctionTemplateRareData (80) и FunctionTemplateInfo (120).
    #[repr(align(8))]
    struct RareBuffer([u8; 80]);
    #[repr(align(8))]
    struct FtiBuffer([u8; 120]);

    /// Проверяет поля FunctionTemplateRareData и делегирующие геттеры FTI.
    #[test]
    fn function_template_rare_data_fields() {
        assert_eq!(K_RARE_DATA_PROTOTYPE_TEMPLATE_OFFSET, 8);
        assert_eq!(K_RARE_DATA_PROTOTYPE_PROVIDER_TEMPLATE_OFFSET, 16);
        assert_eq!(K_RARE_DATA_PARENT_TEMPLATE_OFFSET, 24);
        assert_eq!(K_RARE_DATA_NAMED_PROPERTY_HANDLER_OFFSET, 32);
        assert_eq!(K_RARE_DATA_INDEXED_PROPERTY_HANDLER_OFFSET, 40);
        assert_eq!(K_RARE_DATA_INSTANCE_TEMPLATE_OFFSET, 48);
        assert_eq!(K_RARE_DATA_INSTANCE_CALL_HANDLER_OFFSET, 56);
        assert_eq!(K_RARE_DATA_ACCESS_CHECK_INFO_OFFSET, 64);
        assert_eq!(K_RARE_DATA_C_FUNCTION_OVERLOADS_OFFSET, 72);
        assert_eq!(K_FUNCTION_TEMPLATE_RARE_DATA_SIZE, 80);
        let mut rare_buf = RareBuffer([0u8; 80]);
        let mut fti_buf = FtiBuffer([0u8; 120]);
        let rare = Tagged::<FunctionTemplateRareData>::from_heap_address(std::ptr::addr_of_mut!(rare_buf.0) as usize);
        let info = Tagged::<FunctionTemplateInfo>::from_heap_address(std::ptr::addr_of_mut!(fti_buf.0) as usize);
        let undefined = Tagged::<Undefined>::from_raw(0x7101);
        let empty = Tagged::<FixedArray>::from_raw(0x7102);
        let mut barrier = RecordingBarrier::default();
        // SAFETY: объекты внутри валидных выровненных буферов.
        unsafe {
            let proto = Tagged::<UndefinedOrObjectTemplateInfo>::from_raw(0x7201);
            set_prototype_template(rare, proto, WriteBarrierMode::UpdateWriteBarrier, &mut barrier);
            assert_eq!(barrier.calls, 1);
            assert_eq!(prototype_template(rare), proto);
            let provider = Tagged::<UndefinedOrFunctionTemplateInfo>::from_raw(0x7202);
            set_prototype_provider_template(rare, provider, WriteBarrierMode::SkipWriteBarrier, &mut NoWriteBarrier);
            assert_eq!(prototype_provider_template(rare), provider);
            let parent = Tagged::<UndefinedOrFunctionTemplateInfo>::from_raw(0x7203);
            set_parent_template(rare, parent, WriteBarrierMode::SkipWriteBarrier, &mut NoWriteBarrier);
            assert_eq!(parent_template(rare), parent);
            let named = Tagged::<UndefinedOrInterceptorInfo>::from_raw(0x7204);
            set_named_property_handler(rare, named, WriteBarrierMode::SkipWriteBarrier, &mut NoWriteBarrier);
            assert_eq!(named_property_handler(rare), named);
            let indexed = Tagged::<UndefinedOrInterceptorInfo>::from_raw(0x7205);
            set_indexed_property_handler(rare, indexed, WriteBarrierMode::SkipWriteBarrier, &mut NoWriteBarrier);
            assert_eq!(indexed_property_handler(rare), indexed);
            let inst = Tagged::<UndefinedOrObjectTemplateInfo>::from_raw(0x7206);
            set_instance_template(rare, inst, WriteBarrierMode::SkipWriteBarrier, &mut NoWriteBarrier);
            assert_eq!(instance_template(rare), inst);
            let call = Tagged::<UndefinedOrFunctionTemplateInfo>::from_raw(0x7207);
            set_instance_call_handler(rare, call, WriteBarrierMode::SkipWriteBarrier, &mut NoWriteBarrier);
            assert_eq!(instance_call_handler(rare), call);
            let access = Tagged::<UndefinedOrAccessCheckInfo>::from_raw(0x7208);
            set_access_check_info(rare, access, WriteBarrierMode::SkipWriteBarrier, &mut NoWriteBarrier);
            assert_eq!(access_check_info(rare), access);
            let overloads = Tagged::<FixedArray>::from_raw(0x7209);
            set_c_function_overloads(rare, overloads, WriteBarrierMode::SkipWriteBarrier, &mut NoWriteBarrier);
            assert_eq!(c_function_overloads(rare), overloads);
            // Делегирование без rare_data даёт undefined по умолчанию.
            set_rare_data(info, undefined.unchecked_cast(), WriteBarrierMode::SkipWriteBarrier, &mut NoWriteBarrier);
            assert_eq!(get_prototype_template(info, undefined).ptr(), undefined.ptr());
            assert_eq!(get_parent_template(info, undefined).ptr(), undefined.ptr());
            assert_eq!(get_c_function_overloads(info, undefined, empty), empty);
            assert_eq!(get_parent(info, undefined).ptr(), 0);
            // С rare_data геттеры читают поля RareData.
            set_rare_data(info, rare.unchecked_cast::<FunctionTemplateRareDataOrUndefined>(), WriteBarrierMode::SkipWriteBarrier, &mut NoWriteBarrier);
            assert_eq!(get_prototype_template(info, undefined), proto);
            assert_eq!(get_prototype_provider_template(info, undefined), provider);
            assert_eq!(get_parent_template(info, undefined), parent);
            assert_eq!(get_named_property_handler(info, undefined), named);
            assert_eq!(get_indexed_property_handler(info, undefined), indexed);
            assert_eq!(get_instance_template(info, undefined), inst);
            assert_eq!(get_instance_call_handler(info, undefined), call);
            assert_eq!(get_access_check_info(info, undefined), access);
            assert_eq!(get_c_function_overloads(info, undefined, empty), overloads);
            assert_eq!(get_parent(info, undefined).ptr(), parent.ptr());
        }
    }
}
