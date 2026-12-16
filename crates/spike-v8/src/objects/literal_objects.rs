//! Порт `ObjectBoilerplateDescription`, `ArrayBoilerplateDescription`,
//! `RegExpBoilerplateDescription` и `ClassBoilerplate` из
//! `objects/literal-objects.h` и `literal-objects-inl.h` эталона R0.
//!
//! ObjectBoilerplateDescription поверх FixedArrayBase (length u32
//! @8, заголовок базы 16): backing_store_size Smi @16, flags Smi
//! @24, пары ключ/значение Object с @32 шагом 2 (name индекс 2i,
//! value индекс 2i+1); boilerplate_properties_count = capacity/2.
//! ArrayBoilerplateDescription поверх Struct: flags Smi @8
//! (elements_kind закодирован значением Smi), constant_elements
//! FixedArrayBase @16; размер 24. RegExpBoilerplateDescription:
//! data trusted-слот @8 сырым словом, flags Smi @16; размер 24.
//! ClassBoilerplate поверх Struct: arguments_count Smi @8,
//! static/instance property и elements шаблоны Object @16/@24/@40/
//! @48, computed properties FixedArray @32/@56; размер 64.
//! ComputedEntryFlags: ValueKind 2 бита @0, KeyIndex 29 бит @2.


use super::elements_kind::ElementsKind;
use super::fixed_array_base::length as fixed_base_length;
pub use super::class_boilerplate::*;

use super::smi::from_int;
use super::tagged::{
    ArrayBoilerplateDescription, FixedArrayBase, HeapObject, Object, ObjectBoilerplateDescription,
    RegExpBoilerplateDescription,
    Smi, Tagged, K_HEAP_OBJECT_TAG,
};
use super::tagged_field::{WriteBarrierHook, WriteBarrierMode};
use super::tagged_member::TaggedMember;

/// Смещение length_ в ObjectBoilerplateDescription (база FixedArrayBase).
pub const K_OBD_LENGTH_OFFSET: usize = 8;
/// Смещение backing_store_size_ в ObjectBoilerplateDescription.
pub const K_OBD_BACKING_STORE_SIZE_OFFSET: usize = 16;
/// Смещение flags_ в ObjectBoilerplateDescription.
pub const K_OBD_FLAGS_OFFSET: usize = 24;
/// Размер заголовка ObjectBoilerplateDescription (kHeaderSize в эталоне).
pub const K_OBD_HEADER_SIZE: usize = 32;
/// Элементов на запись свойства (kElementsPerEntry в эталоне).
pub const K_OBD_ELEMENTS_PER_ENTRY: u32 = 2;
/// Смещение flags_ в ArrayBoilerplateDescription.
pub const K_ABD_FLAGS_OFFSET: usize = 8;
/// Смещение constant_elements_ в ArrayBoilerplateDescription.
pub const K_ABD_CONSTANT_ELEMENTS_OFFSET: usize = 16;
/// Размер объекта ArrayBoilerplateDescription.
pub const K_ARRAY_BOILERPLATE_DESCRIPTION_SIZE: usize = 24;
/// Смещение data_ в RegExpBoilerplateDescription.
pub const K_RBD_DATA_OFFSET: usize = 8;
/// Смещение flags_ в RegExpBoilerplateDescription.
pub const K_RBD_FLAGS_OFFSET: usize = 16;
/// Размер объекта RegExpBoilerplateDescription.
pub const K_REGEXP_BOILERPLATE_DESCRIPTION_SIZE: usize = 24;
/// Смещение arguments_count_ в ClassBoilerplate.
pub const K_CB_ARGUMENTS_COUNT_OFFSET: usize = 8;
/// Смещение static_properties_template_ в ClassBoilerplate.
pub const K_CB_STATIC_PROPERTIES_TEMPLATE_OFFSET: usize = 16;
/// Смещение static_elements_template_ в ClassBoilerplate.
pub const K_CB_STATIC_ELEMENTS_TEMPLATE_OFFSET: usize = 24;
/// Смещение static_computed_properties_ в ClassBoilerplate.
pub const K_CB_STATIC_COMPUTED_PROPERTIES_OFFSET: usize = 32;
/// Смещение instance_properties_template_ в ClassBoilerplate.
pub const K_CB_INSTANCE_PROPERTIES_TEMPLATE_OFFSET: usize = 40;
/// Смещение instance_elements_template_ в ClassBoilerplate.
pub const K_CB_INSTANCE_ELEMENTS_TEMPLATE_OFFSET: usize = 48;
/// Смещение instance_computed_properties_ в ClassBoilerplate.
pub const K_CB_INSTANCE_COMPUTED_PROPERTIES_OFFSET: usize = 56;
/// Размер объекта ClassBoilerplate.
pub const K_CLASS_BOILERPLATE_SIZE: usize = 64;
/// Минимум свойств класса (kMinimumClassPropertiesCount в эталоне).
pub const K_MINIMUM_CLASS_PROPERTIES_COUNT: i32 = 6;
/// Минимум свойств прототипа (kMinimumPrototypePropertiesCount в эталоне).
pub const K_MINIMUM_PROTOTYPE_PROPERTIES_COUNT: i32 = 1;
/// Индекс аргумента конструктора (kConstructorArgumentIndex в эталоне).
pub const K_CONSTRUCTOR_ARGUMENT_INDEX: u32 = 1;
/// Индекс аргумента прототипа (kPrototypeArgumentIndex в эталоне).
pub const K_PROTOTYPE_ARGUMENT_INDEX: u32 = 2;
/// Индекс первого динамического аргумента (kFirstDynamicArgumentIndex в эталоне).
pub const K_FIRST_DYNAMIC_ARGUMENT_INDEX: u32 = 3;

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
/// Записывает Smi-поле без барьера.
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
macro_rules! lit_slot {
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
lit_slot!(constant_elements_of, set_constant_elements, ArrayBoilerplateDescription, FixedArrayBase, K_ABD_CONSTANT_ELEMENTS_OFFSET);

/// Длина базы (capacity) ObjectBoilerplate plain-загрузкой u32 @8.
///
/// Вход: `description`. Выход: ёмкость базы в элементах.
/// Зависимости: [`untagged`]. Побочные эффекты: нет.
///
/// # Safety
/// Объект обязан быть валидным ObjectBoilerplateDescription; требование безопасности.
pub unsafe fn boilerplate_capacity(description: Tagged<ObjectBoilerplateDescription>) -> u32 {
    // SAFETY: контракт функции — валидный ObjectBoilerplateDescription.
    unsafe {
        std::ptr::read((untagged(description.ptr()) + K_OBD_LENGTH_OFFSET) as *const u32)
    }
}
/// Число boilerplate-свойств: capacity / 2 с проверкой чётности эталона.
///
/// Вход: `description`. Выход: число пар ключ/значение.
/// Зависимости: [`boilerplate_capacity`]. Побочные эффекты: паника при нечётной ёмкости.
///
/// # Safety
/// Объект обязан быть валидным ObjectBoilerplateDescription; требование безопасности.
pub unsafe fn boilerplate_properties_count_of(description: Tagged<ObjectBoilerplateDescription>) -> i32 {
    // SAFETY: контракт функции — валидный ObjectBoilerplateDescription.
    unsafe {
        let capacity = boilerplate_capacity(description);
        assert!(capacity.is_multiple_of(K_OBD_ELEMENTS_PER_ENTRY), "ёмкость boilerplate нечётна");
        (capacity / K_OBD_ELEMENTS_PER_ENTRY) as i32
    }
}
/// Читает backing_store_size_ как Smi int.
///
/// Вход: `description`. Выход: проектируемый размер backing store.
/// Зависимости: [`smi_at`]. Побочные эффекты: нет.
///
/// # Safety
/// Объект обязан быть валидным ObjectBoilerplateDescription; требование безопасности.
pub unsafe fn backing_store_size_of(description: Tagged<ObjectBoilerplateDescription>) -> i32 {
    // SAFETY: контракт функции — валидный ObjectBoilerplateDescription.
    unsafe {
        smi_at(untagged(description.ptr()), K_OBD_BACKING_STORE_SIZE_OFFSET)
    }
}
/// Записывает backing_store_size_ без барьера.
///
/// Вход: `description`; `value`. Выход: нет.
/// Зависимости: [`set_smi_at`]. Побочные эффекты: записывает слот.
///
/// # Safety
/// Объект обязан быть валидным изменяемым ObjectBoilerplateDescription; требование безопасности.
pub unsafe fn set_backing_store_size(description: Tagged<ObjectBoilerplateDescription>, value: i32) {
    // SAFETY: контракт функции — валидный изменяемый ObjectBoilerplateDescription.
    unsafe {
        set_smi_at(untagged(description.ptr()), K_OBD_BACKING_STORE_SIZE_OFFSET, value);
    }
}
/// Читает flags_ как Smi int.
///
/// Вход: `description`. Выход: флаги ObjectLiteral.
/// Зависимости: [`smi_at`]. Побочные эффекты: нет.
///
/// # Safety
/// Объект обязан быть валидным ObjectBoilerplateDescription; требование безопасности.
pub unsafe fn flags_of(description: Tagged<ObjectBoilerplateDescription>) -> i32 {
    // SAFETY: контракт функции — валидный ObjectBoilerplateDescription.
    unsafe {
        smi_at(untagged(description.ptr()), K_OBD_FLAGS_OFFSET)
    }
}
/// Записывает flags_ без барьера.
///
/// Вход: `description`; `value`. Выход: нет.
/// Зависимости: [`set_smi_at`]. Побочные эффекты: записывает слот.
///
/// # Safety
/// Объект обязан быть валидным изменяемым ObjectBoilerplateDescription; требование безопасности.
pub unsafe fn set_flags(description: Tagged<ObjectBoilerplateDescription>, value: i32) {
    // SAFETY: контракт функции — валидный изменяемый ObjectBoilerplateDescription.
    unsafe {
        set_smi_at(untagged(description.ptr()), K_OBD_FLAGS_OFFSET, value);
    }
}
/// Ссылка на элемент boilerplate с проверкой индекса пары.
///
/// Вход: `description`; `index` меньше числа пар. Выход: ссылка на слот.
/// Зависимости: [`member_at`], [`boilerplate_properties_count_of`]. Побочные эффекты: паника вне счётчика.
///
/// # Safety
/// Объект обязан быть валидным ObjectBoilerplateDescription; требование безопасности.
unsafe fn entry_member<'a>(description: Tagged<ObjectBoilerplateDescription>, element_index: u32) -> &'a TaggedMember<Object> {
    // SAFETY: контракт помощника — валидный ObjectBoilerplateDescription.
    unsafe {
        assert!(
            element_index < boilerplate_properties_count_of(description) as u32 * K_OBD_ELEMENTS_PER_ENTRY,
            "индекс элемента boilerplate вне длины"
        );
        member_at(untagged(description.ptr()), K_OBD_HEADER_SIZE + element_index as usize * 8)
    }
}
/// Ключ пары boilerplate как Object (KeyT InternalizedString|Number эталона).
///
/// Вход: `description`; `index` меньше числа пар. Выход: ключ.
/// Зависимости: [`entry_member`]. Побочные эффекты: паника вне счётчика.
///
/// # Safety
/// Объект обязан быть валидным ObjectBoilerplateDescription; требование безопасности.
pub unsafe fn name_of(description: Tagged<ObjectBoilerplateDescription>, index: u32) -> Tagged<Object> {
    // SAFETY: контракт функции — валидный ObjectBoilerplateDescription.
    unsafe {
        entry_member(description, index * K_OBD_ELEMENTS_PER_ENTRY).load()
    }
}
/// Значение пары boilerplate.
///
/// Вход: `description`; `index` меньше числа пары. Выход: значение.
/// Зависимости: [`entry_member`]. Побочные эффекты: паника вне счётчика.
///
/// # Safety
/// Объект обязан быть валидным ObjectBoilerplateDescription; требование безопасности.
pub unsafe fn value_of(description: Tagged<ObjectBoilerplateDescription>, index: u32) -> Tagged<Object> {
    // SAFETY: контракт функции — валидный ObjectBoilerplateDescription.
    unsafe {
        entry_member(description, index * K_OBD_ELEMENTS_PER_ENTRY + 1).load()
    }
}
/// Записывает ключ и значение пары boilerplate с барьером
/// (set_key_value эталона; DCHECK индекса как assert).
///
/// Вход: `description`; `index`; `key`; `value`; `mode`; `barrier`. Выход: нет.
/// Зависимости: [`entry_member`]. Побочные эффекты: записывает два слота; паника вне счётчика.
///
/// # Safety
/// Объект обязан быть валидным ObjectBoilerplateDescription; требование безопасности.
pub unsafe fn set_key_value<B: WriteBarrierHook>(
    description: Tagged<ObjectBoilerplateDescription>,
    index: u32,
    key: Tagged<Object>,
    value: Tagged<Object>,
    mode: WriteBarrierMode,
    barrier: &mut B,
) {
    // SAFETY: контракт функции — валидный ObjectBoilerplateDescription.
    unsafe {
        entry_member(description, index * K_OBD_ELEMENTS_PER_ENTRY)
            .store_with_barrier(description.unchecked_cast::<HeapObject>(), key, mode, barrier);
        entry_member(description, index * K_OBD_ELEMENTS_PER_ENTRY + 1)
            .store_with_barrier(description.unchecked_cast::<HeapObject>(), value, mode, barrier);
    }
}
/// Записывает только значение пары boilerplate с барьером
/// (set_value эталона по умолчанию с режимом вызывающего).
///
/// Вход: `description`; `index`; `value`; `mode`; `barrier`. Выход: нет.
/// Зависимости: [`entry_member`]. Побочные эффекты: записывает слот; паника вне счётчика.
///
/// # Safety
/// Объект обязан быть валидным ObjectBoilerplateDescription; требование безопасности.
pub unsafe fn set_value<B: WriteBarrierHook>(
    description: Tagged<ObjectBoilerplateDescription>,
    index: u32,
    value: Tagged<Object>,
    mode: WriteBarrierMode,
    barrier: &mut B,
) {
    // SAFETY: контракт функции — валидный ObjectBoilerplateDescription.
    unsafe {
        entry_member(description, index * K_OBD_ELEMENTS_PER_ENTRY + 1)
            .store_with_barrier(description.unchecked_cast::<HeapObject>(), value, mode, barrier);
    }
}
/// Читает flags_ ArrayBoilerplate как Smi.
///
/// Вход: `array_desc`. Выход: Smi флагов.
/// Зависимости: [`member_at`]. Побочные эффекты: нет.
///
/// # Safety
/// Объект обязан быть валидным ArrayBoilerplateDescription; требование безопасности.
pub unsafe fn flags_of_array(array_desc: Tagged<ArrayBoilerplateDescription>) -> Tagged<Smi> {
    // SAFETY: контракт функции — валидный ArrayBoilerplateDescription.
    unsafe {
        member_at::<Smi>(untagged(array_desc.ptr()), K_ABD_FLAGS_OFFSET).load()
    }
}
/// Записывает flags_ Smi с барьером (set_flags эталона с Tagged<Smi>).
///
/// Вход: `array_desc`; `value`; `mode`; `barrier`. Выход: нет.
/// Зависимости: [`member_at`]. Побочные эффекты: записывает слот и вызывает барьер.
///
/// # Safety
/// Объект обязан быть валидным изменяемым ArrayBoilerplateDescription; требование безопасности.
pub unsafe fn set_flags_of_array<B: WriteBarrierHook>(
    array_desc: Tagged<ArrayBoilerplateDescription>,
    value: Tagged<Smi>,
    mode: WriteBarrierMode,
    barrier: &mut B,
) {
    // SAFETY: контракт функции — валидный изменяемый ArrayBoilerplateDescription.
    unsafe {
        member_at::<Smi>(untagged(array_desc.ptr()), K_ABD_FLAGS_OFFSET)
            .store_with_barrier(
                array_desc.unchecked_cast::<HeapObject>(),
                value,
                mode,
                barrier,
            );
    }
}
/// ElementsKind из значения flags Smi (elements_kind эталона).
///
/// Вход: `array_desc`. Выход: вид элементов.
/// Зависимости: [`flags_of_array`]. Побочные эффекты: паника при недопустимом значении вида.
///
/// # Safety
/// Объект обязан быть валидным ArrayBoilerplateDescription; требование безопасности.
pub unsafe fn elements_kind_of(array_desc: Tagged<ArrayBoilerplateDescription>) -> ElementsKind {
    // SAFETY: контракт функции — валидный ArrayBoilerplateDescription.
    unsafe {
        ElementsKind::from_bits(flags_of_array(array_desc).value() as u8).expect("flags ArrayBoilerplate вне ElementsKind")
    }
}
/// Записывает elements_kind значением Smi без барьера
/// (set_elements_kind эталона через set_flags).
///
/// Вход: `array_desc`; `kind`. Выход: нет.
/// Зависимости: [`set_smi_at`]. Побочные эффекты: записывает слот.
///
/// # Safety
/// Объект обязан быть валидным изменяемым ArrayBoilerplateDescription; требование безопасности.
pub unsafe fn set_elements_kind(array_desc: Tagged<ArrayBoilerplateDescription>, kind: ElementsKind) {
    // SAFETY: контракт функции — валидный изменяемый ArrayBoilerplateDescription.
    unsafe {
        set_smi_at(untagged(array_desc.ptr()), K_ABD_FLAGS_OFFSET, i32::from(kind.value()));
    }
}
/// Пуст ли constant_elements по длине базы (is_empty эталона).
///
/// Вход: `array_desc`. Выход: признак пустоты.
/// Зависимости: [`constant_elements_of`], [`fixed_base_length`]. Побочные эффекты: нет.
///
/// # Safety
/// Объект обязан быть валидным ArrayBoilerplateDescription; требование безопасности.
pub unsafe fn is_empty_of(array_desc: Tagged<ArrayBoilerplateDescription>) -> bool {
    // SAFETY: контракт функции — валидный ArrayBoilerplateDescription.
    unsafe {
        fixed_base_length(constant_elements_of(array_desc)).into_value() == 0
    }
}
/// Читает сырое слово data_ RegExpBoilerplate (trusted-указатель без
/// разрешения таблицей песочницы).
///
/// Вход: `regexp_desc`. Выход: слово слота.
/// Зависимости: [`untagged`]. Побочные эффекты: нет.
///
/// # Safety
/// Объект обязан быть валидным RegExpBoilerplateDescription; требование безопасности.
pub unsafe fn data_slot_word(regexp_desc: Tagged<RegExpBoilerplateDescription>) -> u64 {
    // SAFETY: контракт функции — валидный RegExpBoilerplateDescription, слот на 8 байтов внутри.
    unsafe {
        std::ptr::read((untagged(regexp_desc.ptr()) + K_RBD_DATA_OFFSET) as *const u64)
    }
}
/// Записывает сырое слово data_.
///
/// Вход: `regexp_desc`; `word`. Выход: нет.
/// Зависимости: [`untagged`]. Побочные эффекты: записывает слот.
///
/// # Safety
/// Объект обязан быть валидным изменяемым RegExpBoilerplateDescription; требование безопасности.
pub unsafe fn set_data_slot_word(regexp_desc: Tagged<RegExpBoilerplateDescription>, word: u64) {
    // SAFETY: контракт функции — валидный изменяемый RegExpBoilerplateDescription.
    unsafe {
        std::ptr::write((untagged(regexp_desc.ptr()) + K_RBD_DATA_OFFSET) as *mut u64, word);
    }
}
/// Читает flags_ RegExpBoilerplate как Smi int.
///
/// Вход: `regexp_desc`. Выход: флаги регулярки.
/// Зависимости: [`smi_at`]. Побочные эффекты: нет.
///
/// # Safety
/// Объект обязан быть валидным RegExpBoilerplateDescription; требование безопасности.
pub unsafe fn regexp_flags_of(regexp_desc: Tagged<RegExpBoilerplateDescription>) -> i32 {
    // SAFETY: контракт функции — валидный RegExpBoilerplateDescription.
    unsafe {
        smi_at(untagged(regexp_desc.ptr()), K_RBD_FLAGS_OFFSET)
    }
}
/// Записывает flags_ без барьера.
///
/// Вход: `regexp_desc`; `value`. Выход: нет.
/// Зависимости: [`set_smi_at`]. Побочные эффекты: записывает слот.
///
/// # Safety
/// Объект обязан быть валидным изменяемым RegExpBoilerplateDescription; требование безопасности.
pub unsafe fn set_regexp_flags(regexp_desc: Tagged<RegExpBoilerplateDescription>, value: i32) {
    // SAFETY: контракт функции — валидный изменяемый RegExpBoilerplateDescription.
    unsafe {
        set_smi_at(untagged(regexp_desc.ptr()), K_RBD_FLAGS_OFFSET, value);
    }
}
#[cfg(test)]
mod tests {
    use super::super::elements_kind::ElementsKind;
    use super::super::literal_objects::*;
    use super::super::smi::from_int;
    use super::super::tagged::{
        ArrayBoilerplateDescription, ClassBoilerplate, FixedArray, FixedArrayBase, Object, ObjectBoilerplateDescription,
        RegExpBoilerplateDescription, Smi, Tagged,
    };
    use super::super::tagged_field::{NoWriteBarrier, RecordingBarrier, WriteBarrierMode};

    /// Буфер ObjectBoilerplateDescription: заголовок 32 + 2 пары ключ/значение.
    #[repr(align(8))]
    struct ObjectBuffer([u8; 64]);
    /// Буферы Array/RegExp boilerplate (24) и ClassBoilerplate (64).
    #[repr(align(8))]
    struct SmallBuffer([u8; 24]);
    #[repr(align(8))]
    struct ClassBuffer([u8; 64]);

    /// Проверяет поля и пары ObjectBoilerplateDescription.
    #[test]
    fn object_boilerplate_fields() {
        assert_eq!(K_OBD_LENGTH_OFFSET, 8);
        assert_eq!(K_OBD_BACKING_STORE_SIZE_OFFSET, 16);
        assert_eq!(K_OBD_FLAGS_OFFSET, 24);
        assert_eq!(K_OBD_HEADER_SIZE, 32);
        assert_eq!(K_OBD_ELEMENTS_PER_ENTRY, 2);
        let mut buf = ObjectBuffer([0u8; 64]);
        let base = std::ptr::addr_of_mut!(buf.0) as usize;
        let description = Tagged::<ObjectBoilerplateDescription>::from_heap_address(base);
        let mut barrier = RecordingBarrier::default();
        // SAFETY: объект внутри валидного выровненного буфера.
        unsafe {
            std::ptr::write((base + 8) as *mut u32, 4);
            set_backing_store_size(description, 10);
            assert_eq!(backing_store_size_of(description), 10);
            set_flags(description, 0b101);
            assert_eq!(flags_of(description), 0b101);
            assert_eq!(boilerplate_properties_count_of(description), 2);
            let key = Tagged::<Object>::from_raw(0x3501);
            let value = Tagged::<Object>::from_raw(0x3503);
            set_key_value(description, 1, key, value, WriteBarrierMode::UpdateWriteBarrier, &mut barrier);
            assert!(barrier.calls >= 1);
            assert_eq!(name_of(description, 1), key);
            assert_eq!(value_of(description, 1), value);
            let value2 = Tagged::<Object>::from_raw(0x3505);
            set_value(description, 1, value2, WriteBarrierMode::SkipWriteBarrier, &mut NoWriteBarrier);
            assert_eq!(value_of(description, 1), value2);
        }
    }
    /// Проверяет ArrayBoilerplateDescription и RegExpBoilerplateDescription.
    #[test]
    fn array_and_regexp_boilerplate_fields() {
        assert_eq!(K_ABD_FLAGS_OFFSET, 8);
        assert_eq!(K_ABD_CONSTANT_ELEMENTS_OFFSET, 16);
        assert_eq!(K_ARRAY_BOILERPLATE_DESCRIPTION_SIZE, 24);
        assert_eq!(K_RBD_DATA_OFFSET, 8);
        assert_eq!(K_RBD_FLAGS_OFFSET, 16);
        assert_eq!(K_REGEXP_BOILERPLATE_DESCRIPTION_SIZE, 24);
        let mut array_buf = SmallBuffer([0u8; 24]);
        let mut regexp_buf = SmallBuffer([0u8; 24]);
        let mut elements_buf = SmallBuffer([0u8; 24]);
        let array_desc = Tagged::<ArrayBoilerplateDescription>::from_heap_address(std::ptr::addr_of_mut!(array_buf.0) as usize);
        let regexp_desc = Tagged::<RegExpBoilerplateDescription>::from_heap_address(std::ptr::addr_of_mut!(regexp_buf.0) as usize);
        let elements_base = std::ptr::addr_of_mut!(elements_buf.0) as usize;
        let elements = Tagged::<FixedArrayBase>::from_heap_address(elements_base);
        let mut barrier = RecordingBarrier::default();
        // SAFETY: объекты внутри валидных выровненных буферов.
        unsafe {
            set_elements_kind(array_desc, ElementsKind::PackedElements);
            assert_eq!(elements_kind_of(array_desc), ElementsKind::PackedElements);
            assert_eq!(flags_of_array(array_desc), Tagged::<Smi>::from_raw(from_int(ElementsKind::PackedElements.value() as i32).ptr()));
            std::ptr::write((elements_base + 8) as *mut u32, 0);
            set_constant_elements(array_desc, elements, WriteBarrierMode::SkipWriteBarrier, &mut NoWriteBarrier);
            assert_eq!(constant_elements_of(array_desc), elements);
            assert!(is_empty_of(array_desc));
            std::ptr::write((elements_base + 8) as *mut u32, 2);
            assert!(!is_empty_of(array_desc));
            set_data_slot_word(regexp_desc, 0xaaaa_0e00);
            assert_eq!(data_slot_word(regexp_desc), 0xaaaa_0e00);
            set_regexp_flags(regexp_desc, 0b1101);
            assert_eq!(regexp_flags_of(regexp_desc), 0b1101);
            let _ = &mut barrier;
        }
    }
    /// Проверяет поля ClassBoilerplate и computed-entry биты.
    #[test]
    fn class_boilerplate_fields() {
        assert_eq!(K_CB_ARGUMENTS_COUNT_OFFSET, 8);
        assert_eq!(K_CB_STATIC_PROPERTIES_TEMPLATE_OFFSET, 16);
        assert_eq!(K_CB_STATIC_ELEMENTS_TEMPLATE_OFFSET, 24);
        assert_eq!(K_CB_STATIC_COMPUTED_PROPERTIES_OFFSET, 32);
        assert_eq!(K_CB_INSTANCE_PROPERTIES_TEMPLATE_OFFSET, 40);
        assert_eq!(K_CB_INSTANCE_ELEMENTS_TEMPLATE_OFFSET, 48);
        assert_eq!(K_CB_INSTANCE_COMPUTED_PROPERTIES_OFFSET, 56);
        assert_eq!(K_CLASS_BOILERPLATE_SIZE, 64);
        assert_eq!(K_MINIMUM_CLASS_PROPERTIES_COUNT, 6);
        assert_eq!(K_MINIMUM_PROTOTYPE_PROPERTIES_COUNT, 1);
        assert_eq!(K_CONSTRUCTOR_ARGUMENT_INDEX, 1);
        assert_eq!(K_PROTOTYPE_ARGUMENT_INDEX, 2);
        assert_eq!(K_FIRST_DYNAMIC_ARGUMENT_INDEX, 3);
        assert_eq!(encode_computed_entry(ClassValueKind::Getter, 300), 300 * 4 + 1);
        assert_eq!(computed_entry_value_kind(300 * 4 + 1), ClassValueKind::Getter);
        assert_eq!(computed_entry_key_index(300 * 4 + 1), 300);
        let mut buf = ClassBuffer([0u8; 64]);
        let boilerplate = Tagged::<ClassBoilerplate>::from_heap_address(std::ptr::addr_of_mut!(buf.0) as usize);
        let mut barrier = RecordingBarrier::default();
        // SAFETY: объект внутри валидного выровненного буфера.
        unsafe {
            set_arguments_count(boilerplate, 9);
            assert_eq!(arguments_count_of(boilerplate), 9);
            let static_props = Tagged::<Object>::from_raw(0x3601);
            set_static_properties_template(boilerplate, static_props, WriteBarrierMode::UpdateWriteBarrier, &mut barrier);
            assert_eq!(barrier.calls, 1);
            assert_eq!(static_properties_template_of(boilerplate), static_props);
            let static_elems = Tagged::<Object>::from_raw(0x3603);
            set_static_elements_template(boilerplate, static_elems, WriteBarrierMode::SkipWriteBarrier, &mut NoWriteBarrier);
            assert_eq!(static_elements_template_of(boilerplate), static_elems);
            let static_computed = Tagged::<FixedArray>::from_raw(0x3605);
            set_static_computed_properties(boilerplate, static_computed, WriteBarrierMode::SkipWriteBarrier, &mut NoWriteBarrier);
            assert_eq!(static_computed_properties_of(boilerplate), static_computed);
            let inst_props = Tagged::<Object>::from_raw(0x3607);
            set_instance_properties_template(boilerplate, inst_props, WriteBarrierMode::SkipWriteBarrier, &mut NoWriteBarrier);
            assert_eq!(instance_properties_template_of(boilerplate), inst_props);
            let inst_elems = Tagged::<Object>::from_raw(0x3609);
            set_instance_elements_template(boilerplate, inst_elems, WriteBarrierMode::SkipWriteBarrier, &mut NoWriteBarrier);
            assert_eq!(instance_elements_template_of(boilerplate), inst_elems);
            let inst_computed = Tagged::<FixedArray>::from_raw(0x360b);
            set_instance_computed_properties(boilerplate, inst_computed, WriteBarrierMode::SkipWriteBarrier, &mut NoWriteBarrier);
            assert_eq!(instance_computed_properties_of(boilerplate), inst_computed);
        }
    }
}
