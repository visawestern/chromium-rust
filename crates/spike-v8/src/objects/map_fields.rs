//! TaggedMember-поля карты из `v8/src/objects/map.h` эталона R0:
//! prototype, constructor_or_back_pointer_or_native_context,
//! instance_descriptors, dependent_code, prototype_validity_cell и
//! transitions_or_prototype_info на смещениях 24..72 раскладки Map.
//!
//! Соответствие имён: поля → аксессоры [`prototype`]/[`set_prototype`] и
//! аналоги, типы объединений оригинала (UnionOf) → маркёры
//! [`PrototypeValidityCell`]/[`TransitionsOrPrototypeInfo`]. Доступы —
//! relaxed без барьера (store_no_write_barrier формы эталона): испуск
//! write barrier для полей карты принадлежит слою кучи с реализацией
//! WriteBarrier, здесь не выдумывается. Wasm-вариант полей
//! (UnionOf<DescriptorArray, WasmStruct>) — целевой конфигурации без
//! wasm не требуется; при включении wasm типы уточнит слой wasm.

use super::map::{map_address, K_MAP_PROTOTYPE_OFFSET};
use super::tagged::{
    DependentCode, DescriptorArray, JSPrototype, Map, Object, PrototypeValidityCell, Tagged,
    TransitionsOrPrototypeInfo,
};
use super::tagged_member::TaggedMember;

/// Смещение constructor_or_back_pointer_or_native_context в карте.
pub const K_MAP_CONSTRUCTOR_OFFSET: usize = 32;
/// Смещение instance_descriptors в карте.
pub const K_MAP_INSTANCE_DESCRIPTORS_OFFSET: usize = 40;
/// Смещение dependent_code в карте.
pub const K_MAP_DEPENDENT_CODE_OFFSET: usize = 48;
/// Смещение prototype_validity_cell в карте.
pub const K_MAP_PROTOTYPE_VALIDITY_CELL_OFFSET: usize = 56;
/// Смещение transitions_or_prototype_info в карте.
pub const K_MAP_TRANSITIONS_OR_PROTOTYPE_INFO_OFFSET: usize = 64;

/// Ссылка на TaggedMember-поле карты по смещению.
///
/// Вход: `map`; `offset`. Выход: ссылка на член поля.
/// Зависимости: [`map_address`]. Побочные эффекты: нет.
///
/// # Safety
/// Смещение обязано указывать на валидное TaggedMember-поле карты; требование безопасности.
unsafe fn member_at<'a, T>(map: Tagged<Map>, offset: usize) -> &'a TaggedMember<T> {
    // SAFETY: контракт помощника — валидное поле карты по смещению.
    unsafe {
        &*((map_address(map) + offset) as *const TaggedMember<T>)
    }
}

macro_rules! map_tagged_field {
    ($getter:ident, $setter:ident, $ty:ty, $offset:expr) => {
        /// Читает TaggedMember-поле карты relaxed-загрузкой.
        ///
        /// Вход: `map`. Выход: значение поля. Зависимости: [`member_at`]. Побочные эффекты: нет.
        ///
        /// # Safety
        /// Карта обязана быть валидным объектом Map на 72 байта; требование безопасности.
        pub unsafe fn $getter(map: Tagged<Map>) -> Tagged<$ty> {
            // SAFETY: контракт аксессора — валидная карта.
            unsafe {
                member_at::<$ty>(map, $offset).relaxed_load()
            }
        }

        /// Записывает TaggedMember-поле карты relaxed-записью без барьера.
        ///
        /// Вход: `map`; `value`. Выход: нет. Зависимости: [`member_at`]. Побочные эффекты: записывает поле.
        ///
        /// # Safety
        /// Карта обязана быть валидным объектом Map на 72 байта; требование безопасности.
        pub unsafe fn $setter(map: Tagged<Map>, value: Tagged<$ty>) {
            // SAFETY: контракт аксессора — валидная карта.
            unsafe {
                member_at::<$ty>(map, $offset).relaxed_store_no_write_barrier(value);
            }
        }
    };
}

map_tagged_field!(prototype, set_prototype, JSPrototype, K_MAP_PROTOTYPE_OFFSET);
map_tagged_field!(
    constructor_or_back_pointer_or_native_context,
    set_constructor_or_back_pointer_or_native_context,
    Object,
    K_MAP_CONSTRUCTOR_OFFSET
);
map_tagged_field!(instance_descriptors, set_instance_descriptors, DescriptorArray, K_MAP_INSTANCE_DESCRIPTORS_OFFSET);
map_tagged_field!(dependent_code, set_dependent_code, DependentCode, K_MAP_DEPENDENT_CODE_OFFSET);
map_tagged_field!(
    prototype_validity_cell,
    set_prototype_validity_cell,
    PrototypeValidityCell,
    K_MAP_PROTOTYPE_VALIDITY_CELL_OFFSET
);
map_tagged_field!(
    transitions_or_prototype_info,
    set_transitions_or_prototype_info,
    TransitionsOrPrototypeInfo,
    K_MAP_TRANSITIONS_OR_PROTOTYPE_INFO_OFFSET
);

#[cfg(test)]
mod tests {
    use super::super::instance_type::SEQ_ONE_BYTE_STRING_TYPE;
    use super::super::map::{instance_type, set_instance_type};
    use super::super::map_fields::*;
    use super::super::smi::from_int;
    use super::super::tagged::{
        DependentCode, DescriptorArray, JSPrototype, Map, Object, PrototypeValidityCell, Tagged,
        TransitionsOrPrototypeInfo,
    };

    /// Выровненный буфер карты на 72 байта.
    #[repr(align(8))]
    struct MapBuffer([u8; 72]);

    /// Проверяет TaggedMember-поля карты по смещениям раскладки заголовка.
    #[test]
    fn map_tagged_member_fields() {
        let mut buf = MapBuffer([0u8; 72]);
        let base = std::ptr::addr_of_mut!(buf.0) as usize;
        let map = Tagged::<Map>::from_heap_address(base);
        let proto_value = Tagged::<JSPrototype>::from_heap_address(0x3000);
        let descriptors = Tagged::<DescriptorArray>::from_heap_address(0x4000);
        let dependent = Tagged::<DependentCode>::from_heap_address(0x5000);
        // SAFETY: карта внутри валидного выровненного буфера на 72 байта.
        unsafe {
            set_instance_type(map, SEQ_ONE_BYTE_STRING_TYPE);
            set_prototype(map, proto_value);
            assert_eq!(prototype(map), proto_value);
            assert_eq!(std::ptr::read((base + 24) as *const usize), proto_value.ptr());
            set_constructor_or_back_pointer_or_native_context(map, Tagged::<Object>::from_raw(from_int(7).ptr()));
            assert_eq!(constructor_or_back_pointer_or_native_context(map).ptr(), from_int(7).ptr());
            assert_eq!(std::ptr::read((base + 32) as *const usize), from_int(7).ptr());
            set_instance_descriptors(map, descriptors);
            assert_eq!(instance_descriptors(map), descriptors);
            set_dependent_code(map, dependent);
            assert_eq!(dependent_code(map), dependent);
            let validity = Tagged::<PrototypeValidityCell>::from_raw(0x1001);
            set_prototype_validity_cell(map, validity);
            assert_eq!(prototype_validity_cell(map), validity);
            let transitions = Tagged::<TransitionsOrPrototypeInfo>::from_raw(from_int(3).ptr());
            set_transitions_or_prototype_info(map, transitions);
            assert_eq!(transitions_or_prototype_info(map), transitions);
            assert_eq!(std::ptr::read((base + 56) as *const usize), validity.ptr());
            assert_eq!(std::ptr::read((base + 64) as *const usize), transitions.ptr());
            assert_eq!(instance_type(map), SEQ_ONE_BYTE_STRING_TYPE);
        }
    }
}
