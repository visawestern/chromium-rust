//! Порт `ObjectTemplateInfo` и `DictionaryTemplateInfo` из
//! `templates.h` и `templates-inl.h` эталона R0 для 64-битной цели
//! (база TemplateInfoWithProperties с размером 40 байт у первого,
//! TemplateInfo с размером 16 байт у второго).
//!
//! Раскладка ObjectTemplateInfo: constructor @40, data (Smi) @48,
//! размер 56. Биты data: is_immutable_prototype @0, is_code_kind @1,
//! embedder_field_count @2 (28 бит); проверка DCHECK эталона против
//! JSObject::kMaxEmbedderFields относится к слою JSObject, здесь
//! активно ограничение поля в 28 бит и неотрицательность. Раскладка
//! DictionaryTemplateInfo: property_names @16, размер 24.
//! GetParent обходит цепочку конструкторов по редким данным FTI;
//! SealAndPrepareForPromotionToReadOnly требует Isolate/heap.


use super::function_template_rare_data::{get_instance_template, get_parent};
use super::smi::from_int;
use super::tagged::{
    DictionaryTemplateInfo, FixedArray, FunctionTemplateInfo, HeapObject, ObjectTemplateInfo, Smi, Tagged,
    Undefined, UndefinedOrFunctionTemplateInfo, K_HEAP_OBJECT_TAG,
};
use super::tagged_field::{WriteBarrierHook, WriteBarrierMode};
use super::tagged_member::TaggedMember;
use crate::base::bit_field::BitField;

/// Смещение constructor_ в ObjectTemplateInfo.
pub const K_OTI_CONSTRUCTOR_OFFSET: usize = 40;
/// Смещение data_ в ObjectTemplateInfo.
pub const K_OTI_DATA_OFFSET: usize = 48;
/// Размер объекта ObjectTemplateInfo в байтах.
pub const K_OBJECT_TEMPLATE_INFO_SIZE: usize = 56;
/// Смещение property_names_ в DictionaryTemplateInfo.
pub const K_DICTIONARY_TEMPLATE_INFO_PROPERTY_NAMES_OFFSET: usize = 16;
/// Размер объекта DictionaryTemplateInfo в байтах.
pub const K_DICTIONARY_TEMPLATE_INFO_SIZE: usize = 24;

/// Бит is_immutable_prototype в data (сдвиг 0 размер 1).
pub type IsImmutablePrototypeBit = BitField<bool, u32, 0, 1>;
/// Бит is_code_kind в data (сдвиг 1 размер 1).
pub type IsCodeKindBit = BitField<bool, u32, 1, 1>;
/// Поле embedder_field_count в data (сдвиг 2 размер 28).
pub type EmbedderFieldCountBits = BitField<u32, u32, 2, 28>;

/// Адрес объекта ObjectTemplateInfo без тега.
///
/// Вход: `info`. Выход: адрес в куче. Зависимости: нет. Побочные эффекты: нет.
const fn oti_address(info: Tagged<ObjectTemplateInfo>) -> usize {
    info.ptr().wrapping_sub(K_HEAP_OBJECT_TAG)
}

/// Адрес объекта DictionaryTemplateInfo без тега.
///
/// Вход: `info`. Выход: адрес в куче. Зависимости: нет. Побочные эффекты: нет.
const fn dict_address(info: Tagged<DictionaryTemplateInfo>) -> usize {
    info.ptr().wrapping_sub(K_HEAP_OBJECT_TAG)
}

/// Читает constructor_ обычной загрузкой.
///
/// Вход: `info`. Выход: конструктор или undefined-объединение.
/// Зависимости: [`oti_address`]. Побочные эффекты: нет.
///
/// # Safety
/// Объект обязан быть валидным ObjectTemplateInfo; требование безопасности.
pub unsafe fn constructor(info: Tagged<ObjectTemplateInfo>) -> Tagged<UndefinedOrFunctionTemplateInfo> {
    // SAFETY: контракт функции — валидный ObjectTemplateInfo.
    unsafe {
        let member = &*((oti_address(info) + K_OTI_CONSTRUCTOR_OFFSET) as *const TaggedMember<UndefinedOrFunctionTemplateInfo>);
        member.load()
    }
}

/// Записывает constructor_ с барьером.
///
/// Вход: `info`; `value`; `mode`; `barrier`. Выход: нет.
/// Зависимости: нет. Побочные эффекты: записывает поле и вызывает барьер.
///
/// # Safety
/// Объект обязан быть валидным ObjectTemplateInfo; требование безопасности.
pub unsafe fn set_constructor<B: WriteBarrierHook>(
    info: Tagged<ObjectTemplateInfo>,
    value: Tagged<UndefinedOrFunctionTemplateInfo>,
    mode: WriteBarrierMode,
    barrier: &mut B,
) {
    // SAFETY: контракт функции — валидный ObjectTemplateInfo.
    unsafe {
        let member = &*((oti_address(info) + K_OTI_CONSTRUCTOR_OFFSET) as *mut TaggedMember<UndefinedOrFunctionTemplateInfo>);
        member.store_with_barrier(info.unchecked_cast::<HeapObject>(), value, mode, barrier);
    }
}

/// Читает data_ как Smi int.
///
/// Вход: `info`. Выход: битовое слово data.
/// Зависимости: [`oti_address`]. Побочные эффекты: нет.
///
/// # Safety
/// Объект обязан быть валидным ObjectTemplateInfo; требование безопасности.
pub unsafe fn data_field(info: Tagged<ObjectTemplateInfo>) -> i32 {
    // SAFETY: контракт функции — валидный ObjectTemplateInfo.
    unsafe {
        let member = &*((oti_address(info) + K_OTI_DATA_OFFSET) as *const TaggedMember<Smi>);
        member.load().value()
    }
}

/// Записывает data_ как Smi int (без барьера для Smi).
///
/// Вход: `info`; `value`. Выход: нет.
/// Зависимости: [`oti_address`]. Побочные эффекты: записывает слот.
///
/// # Safety
/// Объект обязан быть валидным изменяемым ObjectTemplateInfo; требование безопасности.
pub unsafe fn set_data_field(info: Tagged<ObjectTemplateInfo>, value: i32) {
    // SAFETY: контракт функции — валидный изменяемый ObjectTemplateInfo.
    unsafe {
        let member = &*((oti_address(info) + K_OTI_DATA_OFFSET) as *mut TaggedMember<Smi>);
        member.store_no_write_barrier(from_int(value));
    }
}

/// Читает биты data как u32.
///
/// Вход: `info`. Выход: слово data битами. Зависимости: [`data_field`]. Побочные эффекты: нет.
///
/// # Safety
/// Объект обязан быть валидным ObjectTemplateInfo; требование безопасности.
unsafe fn data_bits(info: Tagged<ObjectTemplateInfo>) -> u32 {
    // SAFETY: контракт помощника — валидный ObjectTemplateInfo.
    unsafe {
        data_field(info) as u32
    }
}

/// Записывает биты data как u32.
///
/// Вход: `info`; `bits`. Выход: нет. Зависимости: [`set_data_field`]. Побочные эффекты: записывает слот.
///
/// # Safety
/// Объект обязан быть валидным изменяемым ObjectTemplateInfo; требование безопасности.
unsafe fn set_data_bits(info: Tagged<ObjectTemplateInfo>, bits: u32) {
    // SAFETY: контракт помощника — валидный изменяемый ObjectTemplateInfo.
    unsafe {
        set_data_field(info, bits as i32);
    }
}

/// Бит is_immutable_prototype в data.
///
/// Вход: `info`. Выход: значение бита. Зависимости: [`data_bits`]. Побочные эффекты: нет.
///
/// # Safety
/// Объект обязан быть валидным ObjectTemplateInfo; требование безопасности.
pub unsafe fn immutable_proto(info: Tagged<ObjectTemplateInfo>) -> bool {
    // SAFETY: контракт функции — валидный ObjectTemplateInfo.
    unsafe {
        IsImmutablePrototypeBit::decode(data_bits(info))
    }
}

/// Записывает бит is_immutable_prototype сохранением остальных битов.
///
/// Вход: `info`; `value`. Выход: нет.
/// Зависимости: [`data_bits`], [`set_data_bits`]. Побочные эффекты: записывает слот.
///
/// # Safety
/// Объект обязан быть валидным изменяемым ObjectTemplateInfo; требование безопасности.
pub unsafe fn set_immutable_proto(info: Tagged<ObjectTemplateInfo>, value: bool) {
    // SAFETY: контракт функции — валидный изменяемый ObjectTemplateInfo.
    unsafe {
        set_data_bits(info, IsImmutablePrototypeBit::update(data_bits(info), value));
    }
}

/// Бит is_code_kind в data.
///
/// Вход: `info`. Выход: значение бита. Зависимости: [`data_bits`]. Побочные эффекты: нет.
///
/// # Safety
/// Объект обязан быть валидным ObjectTemplateInfo; требование безопасности.
pub unsafe fn code_like(info: Tagged<ObjectTemplateInfo>) -> bool {
    // SAFETY: контракт функции — валидный ObjectTemplateInfo.
    unsafe {
        IsCodeKindBit::decode(data_bits(info))
    }
}

/// Записывает бит is_code_kind сохранением остальных битов.
///
/// Вход: `info`; `value`. Выход: нет.
/// Зависимости: [`data_bits`], [`set_data_bits`]. Побочные эффекты: записывает слот.
///
/// # Safety
/// Объект обязан быть валидным изменяемым ObjectTemplateInfo; требование безопасности.
pub unsafe fn set_code_like(info: Tagged<ObjectTemplateInfo>, value: bool) {
    // SAFETY: контракт функции — валидный изменяемый ObjectTemplateInfo.
    unsafe {
        set_data_bits(info, IsCodeKindBit::update(data_bits(info), value));
    }
}

/// Число embedder-полей из поля EmbedderFieldCountBits.
///
/// Вход: `info`. Выход: счёт embedder-полей. Зависимости: [`data_bits`]. Побочные эффекты: нет.
///
/// # Safety
/// Объект обязан быть валидным ObjectTemplateInfo; требование безопасности.
pub unsafe fn embedder_field_count(info: Tagged<ObjectTemplateInfo>) -> i32 {
    // SAFETY: контракт функции — валидный ObjectTemplateInfo.
    unsafe {
        EmbedderFieldCountBits::decode(data_bits(info)) as i32
    }
}

/// Записывает число embedder-полей (в эталоне DCHECK против
/// JSObject::kMaxEmbedderFields — слой JSObject; здесь активны
/// неотрицательность и умещение в 28-битное поле).
///
/// Вход: `info`; `count` неотрицательное. Выход: нет.
/// Зависимости: [`data_bits`], [`set_data_bits`]. Побочные эффекты: записывает слот; паника вне поля.
///
/// # Safety
/// Объект обязан быть валидным изменяемым ObjectTemplateInfo; требование безопасности.
pub unsafe fn set_embedder_field_count(info: Tagged<ObjectTemplateInfo>, count: i32) {
    assert!(count >= 0, "embedder_field_count: отрицательное значение");
    // SAFETY: контракт функции — валидный изменяемый ObjectTemplateInfo.
    unsafe {
        set_data_bits(info, EmbedderFieldCountBits::update(data_bits(info), count as u32));
    }
}

/// Родительский ObjectTemplateInfo по цепочке конструкторов
/// (GetParent объекта эталона: подъём по родителям FTI до первого
/// с instance_template; default при отсутствии).
///
/// Вход: `info`; `undefined`. Выход: предок или default.
/// Зависимости: [`constructor`], [`get_parent`], [`get_instance_template`].
/// Побочные эффекты: нет; цепочка обязана быть конечной, как в эталоне.
///
/// # Safety
/// Объект обязан быть валидным ObjectTemplateInfo; требование безопасности.
pub unsafe fn get_parent_object_template(
    info: Tagged<ObjectTemplateInfo>,
    undefined: Tagged<Undefined>,
) -> Tagged<ObjectTemplateInfo> {
    // SAFETY: контракт функции — валидный ObjectTemplateInfo, цепочка конечна.
    unsafe {
        let maybe_ctor = constructor(info);
        if maybe_ctor.ptr() == undefined.ptr() {
            return Tagged::default();
        }
        let mut ctor: Tagged<FunctionTemplateInfo> = maybe_ctor.unchecked_cast();
        loop {
            ctor = get_parent(ctor, undefined);
            if ctor.ptr() == Tagged::<FunctionTemplateInfo>::default().ptr() {
                return Tagged::default();
            }
            let maybe_obj = get_instance_template(ctor, undefined);
            if maybe_obj.ptr() != undefined.ptr() {
                return maybe_obj.unchecked_cast::<ObjectTemplateInfo>();
            }
        }
    }
}

/// Читает property_names_ обычной загрузкой.
///
/// Вход: `info`. Выход: массив имён свойств.
/// Зависимости: [`dict_address`]. Побочные эффекты: нет.
///
/// # Safety
/// Объект обязан быть валидным DictionaryTemplateInfo; требование безопасности.
pub unsafe fn property_names(info: Tagged<DictionaryTemplateInfo>) -> Tagged<FixedArray> {
    // SAFETY: контракт функции — валидный DictionaryTemplateInfo.
    unsafe {
        let member = &*((dict_address(info) + K_DICTIONARY_TEMPLATE_INFO_PROPERTY_NAMES_OFFSET) as *const TaggedMember<FixedArray>);
        member.load()
    }
}

/// Записывает property_names_ с барьером.
///
/// Вход: `info`; `value`; `mode`; `barrier`. Выход: нет.
/// Зависимости: нет. Побочные эффекты: записывает поле и вызывает барьер.
///
/// # Safety
/// Объект обязан быть валидным DictionaryTemplateInfo; требование безопасности.
pub unsafe fn set_property_names<B: WriteBarrierHook>(
    info: Tagged<DictionaryTemplateInfo>,
    value: Tagged<FixedArray>,
    mode: WriteBarrierMode,
    barrier: &mut B,
) {
    // SAFETY: контракт функции — валидный DictionaryTemplateInfo.
    unsafe {
        let member = &*((dict_address(info) + K_DICTIONARY_TEMPLATE_INFO_PROPERTY_NAMES_OFFSET) as *mut TaggedMember<FixedArray>);
        member.store_with_barrier(info.unchecked_cast::<HeapObject>(), value, mode, barrier);
    }
}

#[cfg(test)]
mod tests {
    use super::super::function_template_info::*;
    use super::super::function_template_rare_data::*;
    use super::super::object_template_info::*;
    use super::super::smi::from_int;
    use super::super::tagged::{
        DictionaryTemplateInfo, FixedArray, FunctionTemplateInfo, FunctionTemplateRareData,
        FunctionTemplateRareDataOrUndefined, ObjectTemplateInfo, Tagged, Undefined,
        UndefinedOrFunctionTemplateInfo, UndefinedOrObjectTemplateInfo,
    };
    use super::super::tagged_field::{NoWriteBarrier, RecordingBarrier, WriteBarrierMode};

    /// Буферы ObjectTemplateInfo (56), DictionaryTemplateInfo (24), FTI (120), RareData (80).
    #[repr(align(8))]
    struct OtiBuffer([u8; 56]);
    #[repr(align(8))]
    struct DictBuffer([u8; 24]);
    #[repr(align(8))]
    struct FtiBuffer([u8; 120]);
    #[repr(align(8))]
    struct RareBuffer([u8; 80]);

    /// Проверяет поля ObjectTemplateInfo, биты data и DictionaryTemplateInfo.
    #[test]
    fn object_and_dictionary_template_info_fields() {
        assert_eq!(K_OTI_CONSTRUCTOR_OFFSET, 40);
        assert_eq!(K_OTI_DATA_OFFSET, 48);
        assert_eq!(K_OBJECT_TEMPLATE_INFO_SIZE, 56);
        assert_eq!(K_DICTIONARY_TEMPLATE_INFO_PROPERTY_NAMES_OFFSET, 16);
        assert_eq!(K_DICTIONARY_TEMPLATE_INFO_SIZE, 24);
        let mut oti_buf = OtiBuffer([0u8; 56]);
        let mut dict_buf = DictBuffer([0u8; 24]);
        let oti = Tagged::<ObjectTemplateInfo>::from_heap_address(std::ptr::addr_of_mut!(oti_buf.0) as usize);
        let dict = Tagged::<DictionaryTemplateInfo>::from_heap_address(std::ptr::addr_of_mut!(dict_buf.0) as usize);
        let oti_base = std::ptr::addr_of_mut!(oti_buf.0) as usize;
        let mut barrier = RecordingBarrier::default();
        // SAFETY: объекты внутри валидных выровненных буферов.
        unsafe {
            let ctor = Tagged::<UndefinedOrFunctionTemplateInfo>::from_raw(0x8101);
            set_constructor(oti, ctor, WriteBarrierMode::UpdateWriteBarrier, &mut barrier);
            assert_eq!(barrier.calls, 1);
            assert_eq!(constructor(oti), ctor);
            assert_eq!(data_field(oti), 0);
            set_embedder_field_count(oti, 300);
            set_immutable_proto(oti, true);
            set_code_like(oti, true);
            assert_eq!(embedder_field_count(oti), 300);
            assert!(immutable_proto(oti));
            assert!(code_like(oti));
            assert_eq!(data_field(oti), (300 << 2) | 0b11);
            assert_eq!(std::ptr::read((oti_base + 48) as *const usize), from_int((300 << 2) | 0b11).ptr());
            set_data_field(oti, 0);
            assert_eq!(embedder_field_count(oti), 0);
            assert!(!immutable_proto(oti));
            assert!(!code_like(oti));
            let names = Tagged::<FixedArray>::from_raw(0x8102);
            set_property_names(dict, names, WriteBarrierMode::UpdateWriteBarrier, &mut barrier);
            assert_eq!(property_names(dict), names);
        }
    }

    /// Проверяет обход GetParent у ObjectTemplateInfo по цепочке шаблонов.
    #[test]
    fn object_template_get_parent_walk() {
        let mut child_buf = OtiBuffer([0u8; 56]);
        let mut target_buf = OtiBuffer([0u8; 56]);
        let mut fti_a_buf = FtiBuffer([0u8; 120]);
        let mut fti_b_buf = FtiBuffer([0u8; 120]);
        let mut rare_a_buf = RareBuffer([0u8; 80]);
        let mut rare_b_buf = RareBuffer([0u8; 80]);
        let child = Tagged::<ObjectTemplateInfo>::from_heap_address(std::ptr::addr_of_mut!(child_buf.0) as usize);
        let target = Tagged::<ObjectTemplateInfo>::from_heap_address(std::ptr::addr_of_mut!(target_buf.0) as usize);
        let fti_a = Tagged::<FunctionTemplateInfo>::from_heap_address(std::ptr::addr_of_mut!(fti_a_buf.0) as usize);
        let fti_b = Tagged::<FunctionTemplateInfo>::from_heap_address(std::ptr::addr_of_mut!(fti_b_buf.0) as usize);
        let rare_a = Tagged::<FunctionTemplateRareData>::from_heap_address(std::ptr::addr_of_mut!(rare_a_buf.0) as usize);
        let rare_b = Tagged::<FunctionTemplateRareData>::from_heap_address(std::ptr::addr_of_mut!(rare_b_buf.0) as usize);
        let undefined = Tagged::<Undefined>::from_raw(0x8201);
        // SAFETY: объекты внутри валидных выровненных буферов, цепочка конечна.
        unsafe {
            set_constructor(child, fti_a.unchecked_cast(), WriteBarrierMode::SkipWriteBarrier, &mut NoWriteBarrier);
            set_rare_data(fti_a, rare_a.unchecked_cast::<FunctionTemplateRareDataOrUndefined>(), WriteBarrierMode::SkipWriteBarrier, &mut NoWriteBarrier);
            set_parent_template(rare_a, fti_b.unchecked_cast(), WriteBarrierMode::SkipWriteBarrier, &mut NoWriteBarrier);
            set_rare_data(fti_b, rare_b.unchecked_cast::<FunctionTemplateRareDataOrUndefined>(), WriteBarrierMode::SkipWriteBarrier, &mut NoWriteBarrier);
            set_instance_template(rare_b, target.unchecked_cast::<UndefinedOrObjectTemplateInfo>(), WriteBarrierMode::SkipWriteBarrier, &mut NoWriteBarrier);
            assert_eq!(get_parent_object_template(child, undefined), target);
            let mut lone_buf = OtiBuffer([0u8; 56]);
            let lone = Tagged::<ObjectTemplateInfo>::from_heap_address(std::ptr::addr_of_mut!(lone_buf.0) as usize);
            set_constructor(lone, undefined.unchecked_cast(), WriteBarrierMode::SkipWriteBarrier, &mut NoWriteBarrier);
            assert_eq!(get_parent_object_template(lone, undefined).ptr(), 0);
        }
    }
}
