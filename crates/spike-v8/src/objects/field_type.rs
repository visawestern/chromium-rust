//! Слой `FieldType` из `objects/field-type.h/.cc` эталона R0:
//! None/Any как Smi-слова 2/1, Class как слово карты, предикаты
//! NowIs/Equals/NowStable/NowContains, GeneralizeFieldType из
//! map-updater.cc, IsMostGeneralFieldType и шаг
//! GeneralizeIfCanHaveTransitionableFastElementsKind из map-inl.h,
//! Wrap/UnwrapFieldType из map.cc и OptimalType/GetOrComputeFieldType.
//!
//! Слово хранится как Tagged<MaybeObject> (Class — слабой кодировкой,
//! младшие биты 0b11). IsMap/стабильность/JSReceiver/карта heap-объекта —
//! предикаты map-слоя вызывающего параметрами; handle-форм нет.


use super::descriptor_array::{get_details, get_strong_value, get_value};
use super::property_details::PropertyLocation;
use super::representation::Representation;
use super::smi::from_int;
use super::tagged::{DescriptorArray, Map, MaybeObject, Object, Tagged};

/// Слово field type в хранении слотов DescriptorArray
/// (Tagged<FieldType> эталона поверх MaybeObject-слота).
pub type FieldTypeWord = Tagged<MaybeObject>;

/// None field type (Smi 2, FieldType::None эталона).
pub fn field_type_none() -> FieldTypeWord {
    Tagged::<MaybeObject>::from_raw(from_int(2).ptr())
}

/// Any field type (Smi 1, FieldType::Any эталона).
pub fn field_type_any() -> FieldTypeWord {
    Tagged::<MaybeObject>::from_raw(from_int(1).ptr())
}

/// Class field type поверх карты (Cast<FieldType>(map) эталона).
pub fn field_type_class_of(map: Tagged<Map>) -> FieldTypeWord {
    map.unchecked_cast::<MaybeObject>()
}

/// None ли слово (IsNone эталона: сравнение с Smi 2).
pub fn is_none_of(word: FieldTypeWord) -> bool {
    word.ptr() == from_int(2).ptr()
}

/// Any ли слово (IsAny эталона: сравнение с Smi 1).
pub fn is_any_of(word: FieldTypeWord) -> bool {
    word.ptr() == from_int(1).ptr()
}

/// Class ли слово (IsClass = IsMap эталона предикатом вызывающего).
pub fn is_class_of<M: Fn(Tagged<Object>) -> bool>(word: FieldTypeWord, is_map: &M) -> bool {
    is_map(word.unchecked_cast::<Object>())
}

/// Карта Class слова (AsClass эталона; DCHECK IsClass как assert).
pub fn as_class_of<M: Fn(Tagged<Object>) -> bool>(word: FieldTypeWord, is_map: &M) -> Tagged<Map> {
    assert!(is_class_of(word, is_map), "FieldType::AsClass требует Class слово");
    word.unchecked_cast::<Map>()
}

/// NowIs эталона: Any other поглощает, None type поглощается,
/// None other и Any type отбиваются, иначе оба Class и равны
/// (DCHECK IsClass ветки как assert).
///
/// Вход: `type_word`; `other`; `is_map`. Выход: признак.
/// Зависимости: [`is_class_of`]. Побочные эффекты: паника при не-Class слове финальной ветки.
pub fn now_is_of<M: Fn(Tagged<Object>) -> bool>(type_word: FieldTypeWord, other: FieldTypeWord, is_map: &M) -> bool {
    if is_any_of(other) {
        return true;
    }
    if is_none_of(type_word) {
        return true;
    }
    if is_none_of(other) {
        return false;
    }
    if is_any_of(type_word) {
        return false;
    }
    assert!(is_class_of(type_word, is_map), "NowIs: type обязан быть Class");
    assert!(is_class_of(other, is_map), "NowIs: other обязан быть Class");
    type_word.ptr() == other.ptr()
}

/// Equals эталона: Any/Any, None/None, Class/Class с равенством слов.
///
/// Вход: `type_word`; `other`; `is_map`. Выход: признак.
/// Зависимости: [`is_class_of`]. Побочные эффекты: нет.
pub fn equals_of<M: Fn(Tagged<Object>) -> bool>(type_word: FieldTypeWord, other: FieldTypeWord, is_map: &M) -> bool {
    if is_any_of(type_word) && is_any_of(other) {
        return true;
    }
    if is_none_of(type_word) && is_none_of(other) {
        return true;
    }
    if is_class_of(type_word, is_map) && is_class_of(other, is_map) {
        return type_word.ptr() == other.ptr();
    }
    false
}

/// NowStable эталона: не-Class или карта Class стабильна
/// (предикат стабильности — map-слой вызывающего).
///
/// Вход: `type_word`; `is_map`; `map_is_stable`. Выход: признак.
/// Зависимости: [`is_class_of`]. Побочные эффекты: нет.
pub fn now_stable_of<M: Fn(Tagged<Object>) -> bool, S: Fn(Tagged<Map>) -> bool>(
    type_word: FieldTypeWord,
    is_map: &M,
    map_is_stable: &S,
) -> bool {
    !is_class_of(type_word, is_map) || map_is_stable(as_class_of(type_word, is_map))
}

/// NowContains эталона: Any содержит всё, None — ничего, Class —
/// heap-объекты с картой Class (карту значения даёт вызывающий слой).
///
/// Вход: `type_word`; `value`; `is_map`; `value_map`. Выход: признак.
/// Зависимости: [`is_class_of`]. Побочные эффекты: нет.
pub fn now_contains_of<M: Fn(Tagged<Object>) -> bool, V: Fn(Tagged<Object>) -> Option<Tagged<Map>>>(
    type_word: FieldTypeWord,
    value: Tagged<Object>,
    is_map: &M,
    value_map: &V,
) -> bool {
    if is_any_of(type_word) {
        return true;
    }
    if is_none_of(type_word) {
        return false;
    }
    if value.is_smi() {
        return false;
    }
    value_map(value) == Some(as_class_of(type_word, is_map))
}

/// GeneralizeFieldType из map-updater.cc эталона: представления
/// оригинал принимает, но не использует (ветки только по NowIs);
/// первый применимый тип выигрывает, иначе Any.
///
/// Вход: `type1`; `type2`; `is_map`. Выход: обобщённый тип.
/// Зависимости: [`now_is_of`]. Побочные эффекты: нет.
pub fn generalize_field_type_of<M: Fn(Tagged<Object>) -> bool>(
    _representation1: Representation,
    type1: FieldTypeWord,
    _representation2: Representation,
    type2: FieldTypeWord,
    is_map: &M,
) -> FieldTypeWord {
    if now_is_of(type1, type2, is_map) {
        return type2;
    }
    if now_is_of(type2, type1, is_map) {
        return type1;
    }
    field_type_any()
}

/// Самый общий ли тип для представления (IsMostGeneralFieldType
/// map-inl.h эталона): не-heap представление или слово Any.
///
/// Вход: `representation`; `field_type`. Выход: признак.
/// Зависимости: нет. Побочные эффекты: нет.
pub fn is_most_general_field_type_of(representation: Representation, field_type: FieldTypeWord) -> bool {
    !representation.is_heap_object() || is_any_of(field_type)
}

/// WrapFieldType map.cc эталона: Class хранится слабой кодировкой
/// (младшие биты 0b11) поверх слова карты, остальные слова как есть.
///
/// Вход: `type_word`; `is_map`. Выход: сохранённое слово.
/// Зависимости: [`is_class_of`]. Побочные эффекты: нет.
pub fn wrap_field_type_of<M: Fn(Tagged<Object>) -> bool>(type_word: FieldTypeWord, is_map: &M) -> FieldTypeWord {
    if is_class_of(type_word, is_map) {
        Tagged::<MaybeObject>::from_raw((type_word.ptr() & !0b11usize) | 0b11usize)
    } else {
        type_word
    }
}

/// UnwrapFieldType map.cc эталона: слабая кодировка нормализуется
/// в strong-слово, остальные слова возвращаются как есть.
///
/// Вход: `wrapped`. Выход: слово типа.
/// Зависимости: нет. Побочные эффекты: нет.
pub fn unwrap_field_type_of(wrapped: FieldTypeWord) -> FieldTypeWord {
    if wrapped.ptr() & 0b11 == 0b11 {
        Tagged::<MaybeObject>::from_raw((wrapped.ptr() & !0b11usize) | 0b01usize)
    } else {
        wrapped
    }
}

/// OptimalType для значения эталона (objects.cc): представление
/// None даёт None; при трекинге heap-объектов с несмэпленными
/// стабильными JSReceiver-картами — Class карты значения;
/// иначе Any. Карта значения и предикаты карты — слои вызывающего.
///
/// Вход: `representation`; `value`; `track_field_types`;
/// `heap_object_map`; `map_is_stable`; `map_is_js_receiver_map`.
/// Выход: слово типа. Зависимости: нет. Побочные эффекты: нет.
pub fn optimal_type_of<V: Fn(Tagged<Object>) -> Option<Tagged<Map>>, S: Fn(Tagged<Map>) -> bool, J: Fn(Tagged<Map>) -> bool>(
    representation: Representation,
    value: Tagged<Object>,
    track_field_types: bool,
    heap_object_map: &V,
    map_is_stable: &S,
    map_is_js_receiver_map: &J,
) -> FieldTypeWord {
    if representation.is_none() {
        return field_type_none();
    }
    if track_field_types && representation.is_heap_object() {
        if let Some(map) = heap_object_map(value) {
            if map_is_stable(map) && map_is_js_receiver_map(map) {
                return field_type_class_of(map);
            }
        }
    }
    field_type_any()
}

/// Шаг GeneralizeIfCanHaveTransitionableFastElementsKind эталона
/// (map-inl.h): при переходе через быстрые элементы представление
/// и тип форсятся в самые общие (Tagged, Any); признак перехода
/// по instance type даёт вызывающий map-слой.
///
/// Вход: `can_have_transitionable`; `representation`; `field_type`.
/// Выход: пара (представление, тип). Зависимости: нет. Побочные эффекты: нет.
pub fn generalize_if_can_have_transitionable_of(
    can_have_transitionable: bool,
    representation: Representation,
    field_type: FieldTypeWord,
) -> (Representation, FieldTypeWord) {
    if can_have_transitionable {
        (Representation::tagged(), field_type_any())
    } else {
        (representation, field_type)
    }
}

/// Сохранённый field type записи (DescriptorArray::GetFieldType
/// эталона): локация обязана быть Field (DCHECK как assert),
/// слово слота разворачивается UnwrapFieldType.
///
/// Вход: `descriptors`; `descriptor_number`. Выход: слово типа.
/// Зависимости: [`unwrap_field_type_of`]. Побочные эффекты: паника вне Field.
///
/// # Safety
/// Дескрипторы обязаны быть валидным DescriptorArray; требование безопасности.
pub unsafe fn get_field_type_of(descriptors: Tagged<DescriptorArray>, descriptor_number: i32) -> FieldTypeWord {
    // SAFETY: контракт функции — валидный массив вызывающего.
    unsafe {
        assert_eq!(
            get_details(descriptors, descriptor_number).location(),
            PropertyLocation::Field,
            "GetFieldType: локация обязана быть Field"
        );
        unwrap_field_type_of(get_value(descriptors, descriptor_number))
    }
}

/// GetOrComputeFieldType эталона (MapUpdater): Field локация читает
/// сохранённый тип записи, иначе OptimalType сильного значения
/// записи при её представлении.
///
/// Вход: `descriptors`; `descriptor_number`; `track_field_types`;
/// предикаты карты значения и стабильности/JSReceiver вызывающего.
/// Выход: слово типа. Зависимости: [`get_field_type_of`], [`optimal_type_of`].
/// Побочные эффекты: нет.
///
/// # Safety
/// Дескрипторы обязаны быть валидным DescriptorArray; требование безопасности.
pub unsafe fn get_or_compute_field_type_of<
    V: Fn(Tagged<Object>) -> Option<Tagged<Map>>,
    S: Fn(Tagged<Map>) -> bool,
    J: Fn(Tagged<Map>) -> bool,
>(
    descriptors: Tagged<DescriptorArray>,
    descriptor_number: i32,
    track_field_types: bool,
    heap_object_map: &V,
    map_is_stable: &S,
    map_is_js_receiver_map: &J,
) -> FieldTypeWord {
    // SAFETY: контракт функции — валидный массив вызывающего.
    unsafe {
        let details = get_details(descriptors, descriptor_number);
        if details.location() == PropertyLocation::Field {
            get_field_type_of(descriptors, descriptor_number)
        } else {
            optimal_type_of(
                details.representation(),
                get_strong_value(descriptors, descriptor_number),
                track_field_types,
                heap_object_map,
                map_is_stable,
                map_is_js_receiver_map,
            )
        }
    }
}

#[cfg(test)]
mod tests {
    use super::super::descriptor_array::{set_details as descriptor_set_details, set_key as descriptor_set_key};
    use super::super::field_type::*;
    use super::super::map_bits::set_number_of_own_descriptors;
    use super::super::map_fields::set_instance_descriptors;
    use super::super::property_details::{PropertyConstness, PropertyDetails, PropertyKind, PropertyLocation, NONE};
    use super::super::representation::Representation;
    use super::super::smi::from_int;
    use super::super::tagged::{DescriptorArray, Map, MaybeObject, Name, Object, Tagged};
    use super::super::tagged_field::{NoWriteBarrier, WriteBarrierMode};

    /// Буферы фаз: имя (16), карта (72), дескрипторы (128), значение (16).
    #[repr(align(8))]
    struct NameBuffer([u8; 16]);
    #[repr(align(8))]
    struct MapBuffer([u8; 72]);
    #[repr(align(8))]
    struct DescriptorBuffer([u8; 128]);
    #[repr(align(8))]
    struct ValueBuffer([u8; 16]);

    /// Создаёт имя с заданным хешем.
    fn make_name(buf: &mut NameBuffer, hash: u32) -> Tagged<Name> {
        let field = super::super::name::create_hash_field_value(hash, super::super::name::HashFieldType::Hash);
        buf.0[8..12].copy_from_slice(&field.to_le_bytes());
        Tagged::<Name>::from_heap_address(std::ptr::addr_of!(buf.0) as usize)
    }

    /// Создаёт карту с одной записью заданной локации и сохранённым словом слота.
    /// Вход: буферы, имя, локация, представление, слово. Выход: карта.
    /// Зависимости: нет. Побочные эффекты: нет.
    ///
    /// # Safety
    /// Буферы обязаны быть валидными выровненными объектами; требование безопасности.
    unsafe fn make_single_map(
        map_buf: &mut MapBuffer,
        desc_buf: &mut DescriptorBuffer,
        name: Tagged<Name>,
        location: PropertyLocation,
        slot_word: Tagged<Object>,
    ) -> Tagged<Map> {
        make_single_map_rep(map_buf, desc_buf, name, location, Representation::tagged(), slot_word)
    }

    /// Создаёт карту с одной записью заданного представления.
    ///
    /// # Safety
    /// Буферы обязаны быть валидными выровненными объектами; требование безопасности.
    #[allow(clippy::too_many_arguments)]
    unsafe fn make_single_map_rep(
        map_buf: &mut MapBuffer,
        desc_buf: &mut DescriptorBuffer,
        name: Tagged<Name>,
        location: PropertyLocation,
        representation: Representation,
        slot_word: Tagged<Object>,
    ) -> Tagged<Map> {
        // SAFETY: контракт помощника — валидные буферы вызывающего.
        unsafe {
            let map = Tagged::<Map>::from_heap_address(std::ptr::addr_of_mut!(map_buf.0) as usize);
            let descriptors = Tagged::<DescriptorArray>::from_heap_address(std::ptr::addr_of_mut!(desc_buf.0) as usize);
            std::ptr::write((std::ptr::addr_of_mut!(desc_buf.0) as usize + 10) as *mut u16, 1u16);
            let details = PropertyDetails::for_fast_without_index(
                PropertyKind::Data,
                NONE,
                location,
                PropertyConstness::Mutable,
                representation,
            );
            descriptor_set_key(descriptors, 0, name, WriteBarrierMode::SkipWriteBarrier, &mut NoWriteBarrier);
            descriptor_set_details(descriptors, 0, details, WriteBarrierMode::SkipWriteBarrier, &mut NoWriteBarrier);
            super::super::descriptor_array::set_value(
                descriptors,
                0,
                slot_word.unchecked_cast::<MaybeObject>(),
                WriteBarrierMode::SkipWriteBarrier,
                &mut NoWriteBarrier,
            );
            set_instance_descriptors(map, descriptors);
            set_number_of_own_descriptors(map, 1);
            map
        }
    }

    /// Проверяет конструкторы None/Any/Class и предикаты.
    #[test]
    fn constructors_and_predicates() {
        let mut map_a_buf = MapBuffer([0u8; 72]);
        let map_a = Tagged::<Map>::from_heap_address(std::ptr::addr_of_mut!(map_a_buf.0) as usize);
        let none = field_type_none();
        let any = field_type_any();
        assert_eq!(none.ptr(), from_int(2).ptr());
        assert_eq!(any.ptr(), from_int(1).ptr());
        assert!(is_none_of(none));
        assert!(is_any_of(any));
        assert!(!is_none_of(any));
        assert!(!is_any_of(none));
        let class_a = field_type_class_of(map_a);
        let is_map = |word: Tagged<Object>| word.ptr() == map_a.ptr();
        assert!(is_class_of(class_a, &is_map));
        assert!(!is_class_of(any, &is_map));
        assert!(!is_class_of(none, &is_map));
        assert_eq!(as_class_of(class_a, &is_map), map_a);
    }

    /// Проверяет матрицу NowIs и Equals эталона.
    #[test]
    fn now_is_and_equals_matrix() {
        let mut map_a_buf = MapBuffer([0u8; 72]);
        let mut map_b_buf = MapBuffer([0u8; 72]);
        let map_a = Tagged::<Map>::from_heap_address(std::ptr::addr_of_mut!(map_a_buf.0) as usize);
        let map_b = Tagged::<Map>::from_heap_address(std::ptr::addr_of_mut!(map_b_buf.0) as usize);
        let none = field_type_none();
        let any = field_type_any();
        let class_a = field_type_class_of(map_a);
        let class_b = field_type_class_of(map_b);
        let is_map = |word: Tagged<Object>| word.ptr() == map_a.ptr() || word.ptr() == map_b.ptr();
        assert!(now_is_of(none, any, &is_map));
        assert!(now_is_of(none, none, &is_map));
        assert!(!now_is_of(any, none, &is_map));
        assert!(now_is_of(class_a, any, &is_map));
        assert!(!now_is_of(any, class_a, &is_map));
        assert!(now_is_of(class_a, class_a, &is_map));
        assert!(!now_is_of(class_a, class_b, &is_map));
        assert!(now_is_of(none, class_a, &is_map));
        assert!(equals_of(any, any, &is_map));
        assert!(equals_of(none, none, &is_map));
        assert!(equals_of(class_a, class_a, &is_map));
        assert!(!equals_of(class_a, class_b, &is_map));
        assert!(!equals_of(none, any, &is_map));
        assert!(!equals_of(any, none, &is_map));
    }

    /// Проверяет NowStable и NowContains.
    #[test]
    fn now_stable_and_contains() {
        let mut map_a_buf = MapBuffer([0u8; 72]);
        let mut map_b_buf = MapBuffer([0u8; 72]);
        let mut value_buf = ValueBuffer([0u8; 16]);
        let map_a = Tagged::<Map>::from_heap_address(std::ptr::addr_of_mut!(map_a_buf.0) as usize);
        let map_b = Tagged::<Map>::from_heap_address(std::ptr::addr_of_mut!(map_b_buf.0) as usize);
        let value = Tagged::<Object>::from_heap_address(std::ptr::addr_of_mut!(value_buf.0) as usize);
        let none = field_type_none();
        let any = field_type_any();
        let class_a = field_type_class_of(map_a);
        let is_map = |word: Tagged<Object>| word.ptr() == map_a.ptr() || word.ptr() == map_b.ptr();
        let map_is_stable = |map: Tagged<Map>| map.ptr() == map_a.ptr();
        assert!(now_stable_of(none, &is_map, &map_is_stable));
        assert!(now_stable_of(any, &is_map, &map_is_stable));
        assert!(now_stable_of(class_a, &is_map, &map_is_stable));
        assert!(!now_stable_of(field_type_class_of(map_b), &is_map, &map_is_stable));
        let smi_value = Tagged::<Object>::from_raw(from_int(7).ptr());
        let value_map = |candidate: Tagged<Object>| {
            if candidate.ptr() == value.ptr() {
                Some(map_a)
            } else {
                None
            }
        };
        assert!(now_contains_of(any, smi_value, &is_map, &value_map));
        assert!(!now_contains_of(none, value, &is_map, &value_map));
        assert!(!now_contains_of(class_a, smi_value, &is_map, &value_map));
        assert!(now_contains_of(class_a, value, &is_map, &value_map));
    }

    /// Проверяет GeneralizeFieldType, IsMostGeneralFieldType и wrap/unwrap.
    #[test]
    fn generalize_and_wrap() {
        let mut map_a_buf = MapBuffer([0u8; 72]);
        let mut map_b_buf = MapBuffer([0u8; 72]);
        let map_a = Tagged::<Map>::from_heap_address(std::ptr::addr_of_mut!(map_a_buf.0) as usize);
        let map_b = Tagged::<Map>::from_heap_address(std::ptr::addr_of_mut!(map_b_buf.0) as usize);
        let none = field_type_none();
        let any = field_type_any();
        let class_a = field_type_class_of(map_a);
        let class_b = field_type_class_of(map_b);
        let is_map = |word: Tagged<Object>| word.ptr() == map_a.ptr() || word.ptr() == map_b.ptr();
        assert_eq!(generalize_field_type_of(Representation::tagged(), class_a, Representation::tagged(), class_a, &is_map), class_a);
        assert_eq!(generalize_field_type_of(Representation::tagged(), none, Representation::tagged(), class_a, &is_map), class_a);
        assert_eq!(generalize_field_type_of(Representation::tagged(), any, Representation::tagged(), class_a, &is_map), any);
        assert_eq!(generalize_field_type_of(Representation::tagged(), class_a, Representation::tagged(), class_b, &is_map), any);
        assert!(is_most_general_field_type_of(Representation::tagged(), any));
        assert!(is_most_general_field_type_of(Representation::tagged(), class_a));
        assert!(is_most_general_field_type_of(Representation::heap_object(), any));
        assert!(!is_most_general_field_type_of(Representation::heap_object(), class_a));
        assert!(is_most_general_field_type_of(Representation::smi(), class_a));
        assert!(is_most_general_field_type_of(Representation::double(), none));
        let wrapped = wrap_field_type_of(class_a, &is_map);
        assert_eq!(wrapped.ptr() & 0b11, 0b11);
        assert_eq!(unwrap_field_type_of(wrapped), class_a);
        assert_eq!(wrap_field_type_of(any, &is_map), any);
        assert_eq!(unwrap_field_type_of(any), any);
        assert_eq!(unwrap_field_type_of(none), none);
    }

    /// Проверяет OptimalType ветки и GeneralizeIfCanHaveTransitionable шаг.
    #[test]
    fn optimal_type_and_generalize_if_can_have() {
        let mut map_a_buf = MapBuffer([0u8; 72]);
        let mut value_buf = ValueBuffer([0u8; 16]);
        let map_a = Tagged::<Map>::from_heap_address(std::ptr::addr_of_mut!(map_a_buf.0) as usize);
        let value = Tagged::<Object>::from_heap_address(std::ptr::addr_of_mut!(value_buf.0) as usize);
        let smi_value = Tagged::<Object>::from_raw(from_int(3).ptr());
        let class_a = field_type_class_of(map_a);
        let heap_object_map = |candidate: Tagged<Object>| {
            if candidate.ptr() == value.ptr() {
                Some(map_a)
            } else {
                None
            }
        };
        let map_is_stable = |_map: Tagged<Map>| true;
        let map_is_js_receiver = |_map: Tagged<Map>| true;
        assert_eq!(
            optimal_type_of(Representation::none(), value, true, &heap_object_map, &map_is_stable, &map_is_js_receiver),
            field_type_none()
        );
        assert_eq!(
            optimal_type_of(Representation::heap_object(), value, true, &heap_object_map, &map_is_stable, &map_is_js_receiver),
            class_a
        );
        assert_eq!(
            optimal_type_of(Representation::tagged(), value, false, &heap_object_map, &map_is_stable, &map_is_js_receiver),
            field_type_any()
        );
        assert_eq!(
            optimal_type_of(Representation::smi(), value, true, &heap_object_map, &map_is_stable, &map_is_js_receiver),
            field_type_any()
        );
        assert_eq!(
            optimal_type_of(Representation::tagged(), smi_value, true, &heap_object_map, &map_is_stable, &map_is_js_receiver),
            field_type_any()
        );
        let map_unstable = |_map: Tagged<Map>| false;
        assert_eq!(
            optimal_type_of(Representation::heap_object(), value, true, &heap_object_map, &map_unstable, &map_is_js_receiver),
            field_type_any()
        );
        let (representation, field_type) = generalize_if_can_have_transitionable_of(true, Representation::smi(), class_a);
        assert_eq!(representation, Representation::tagged());
        assert_eq!(field_type, field_type_any());
        let (representation, field_type) = generalize_if_can_have_transitionable_of(false, Representation::smi(), class_a);
        assert_eq!(representation, Representation::smi());
        assert_eq!(field_type, class_a);
    }

    /// Проверяет GetOrComputeFieldType для Field и Descriptor локаций.
    #[test]
    fn get_or_compute_field_type_locations() {
        let mut k_buf = NameBuffer([0u8; 16]);
        let mut field_map_buf = MapBuffer([0u8; 72]);
        let mut field_desc_buf = DescriptorBuffer([0u8; 128]);
        let mut desc_map_buf = MapBuffer([0u8; 72]);
        let mut desc_desc_buf = DescriptorBuffer([0u8; 128]);
        let mut class_map_buf = MapBuffer([0u8; 72]);
        let mut value_buf = ValueBuffer([0u8; 16]);
        let key = make_name(&mut k_buf, 42);
        let class_map = Tagged::<Map>::from_heap_address(std::ptr::addr_of_mut!(class_map_buf.0) as usize);
        let value = Tagged::<Object>::from_heap_address(std::ptr::addr_of_mut!(value_buf.0) as usize);
        let class_word = field_type_class_of(class_map);
        let is_map = |word: Tagged<Object>| word.ptr() == class_map.ptr();
        // SAFETY: все объекты внутри валидных буферов теста.
        unsafe {
            let field_map = make_single_map(
                &mut field_map_buf,
                &mut field_desc_buf,
                key,
                PropertyLocation::Field,
                Tagged::<Object>::from_raw(wrap_field_type_of(class_word, &is_map).ptr()),
            );
            let field_descriptors = super::super::map_fields::instance_descriptors(field_map);
            assert_eq!(get_field_type_of(field_descriptors, 0), class_word);
            let heap_object_map = |candidate: Tagged<Object>| {
                if candidate.ptr() == value.ptr() {
                    Some(class_map)
                } else {
                    None
                }
            };
            let stable = |_map: Tagged<Map>| true;
            let js_receiver = |_map: Tagged<Map>| true;
            assert_eq!(
                get_or_compute_field_type_of(field_descriptors, 0, true, &heap_object_map, &stable, &js_receiver),
                class_word
            );
            let desc_map = make_single_map_rep(&mut desc_map_buf, &mut desc_desc_buf, key, PropertyLocation::Descriptor, Representation::heap_object(), value);
            let desc_descriptors = super::super::map_fields::instance_descriptors(desc_map);
            assert_eq!(
                get_or_compute_field_type_of(desc_descriptors, 0, true, &heap_object_map, &stable, &js_receiver),
                class_word
            );
        }
    }
}
