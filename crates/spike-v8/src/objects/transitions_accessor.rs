//! Порт `TransitionsAccessor` (encoding-диспетчеризация) из
//! `transitions.h`, `transitions-inl.h` и `transitions.cc` эталона R0.
//!
//! Сырое значение transitions у Map (слот
//! transitions_or_prototype_info) кодирует пять форм: Smi или
//! очищенное значение — Uninitialized, слабая ссылка на Map —
//! WeakRef (simple transition), сильная ссылка — по типу объекта:
//! TransitionArray (Full), PrototypeInfo, PrototypeSharedClosureInfo
//! или Map (MigrationTarget). Сгенерированные instance type
//! принадлежности сильных объектов относятся к слою генератора
//! Torque/metagen, поэтому вид сильного объекта передаётся
//! вызывающим слоем явным дискриминантом RawStrongKind — ровно та
//! ветвь, которую оригинал выбирает проверками Is* по map.
//! Поиск SearchTransition с деталями дескрипторов, вставки,
//! сортировка и замена переходов — isolate/GC-слои.


use super::descriptor_array::{get_details, get_key};
use super::map::number_of_own_descriptors;
use super::map_fields::{instance_descriptors, transitions_or_prototype_info};
use super::property_details::PropertyDetails;
use super::tagged::{Map, MaybeObject, Name, Tagged, TransitionArray};
use super::transition_array::{capacity_of, get_key_of, get_target_of, has_prototype_transitions, has_side_step_transitions, number_of_transitions_of};

/// Encoding сырого transitions Map (порядок enum в transitions.h).
#[repr(u8)]
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Encoding {
    /// PrototypeInfo объект.
    PrototypeInfo = 0,
    /// Пустые transitions (Smi или очищенная ссылка).
    Uninitialized = 1,
    /// Сильная ссылка на Map миграции.
    MigrationTarget = 2,
    /// Слабая ссылка на единственную целевую Map.
    WeakRef = 3,
    /// Полный TransitionArray.
    FullTransitionArray = 4,
    /// PrototypeSharedClosureInfo объект.
    PrototypeSharedClosureInfo = 5,
}

impl Encoding {
    /// Числовое значение encoding эталона.
    pub const fn value(self) -> u32 {
        self as u32
    }
}

/// Вид сильного объекта transitions, определяемый вызывающим
/// map-слоем вместо сгенерированных instance type эталона.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum RawStrongKind {
    /// TransitionArray.
    TransitionArray,
    /// PrototypeInfo.
    PrototypeInfo,
    /// PrototypeSharedClosureInfo.
    PrototypeSharedClosureInfo,
    /// Map (миграция).
    Map,
}

/// Определяет encoding сырого transitions значения
/// (GetEncoding эталона по форме MaybeObject).
///
/// Вход: `raw`; `strong_kind` обязателен только для сильной ссылки.
/// Выход: encoding. Зависимости: нет. Побочные эффекты: паника на сильной
/// ссылке без дискриминанта и на недопустимых младших битах.
pub fn encoding_of_raw(raw: Tagged<MaybeObject>, strong_kind: Option<RawStrongKind>) -> Encoding {
    if raw.ptr() == 0 || raw.ptr() & 1 == 0 {
        return Encoding::Uninitialized;
    }
    if raw.ptr() & 0b11 == 0b11 {
        return Encoding::WeakRef;
    }
    if raw.ptr() & 0b11 == 0b01 {
        return match strong_kind.expect("сильный transitions требует дискриминант вида объекта") {
            RawStrongKind::TransitionArray => Encoding::FullTransitionArray,
            RawStrongKind::PrototypeInfo => Encoding::PrototypeInfo,
            RawStrongKind::PrototypeSharedClosureInfo => Encoding::PrototypeSharedClosureInfo,
            RawStrongKind::Map => Encoding::MigrationTarget,
        };
    }
    panic!("недопустимая форма MaybeObject transitions")
}

/// Достаёт целевую Map из сырого weak-значения (GetTargetFromRaw эталона):
/// weak-тег младших бит заменяется strong-тегом heap object.
///
/// Вход: `raw`. Выход: Map с normalised strong-тегом. Зависимости: нет. Побочные эффекты: нет.
pub const fn get_target_from_raw(raw: Tagged<MaybeObject>) -> Tagged<Map> {
    Tagged::<Map>::from_raw((raw.ptr() & !0b11usize) | 0b01usize)
}

/// Индекс последнего добавленного дескриптора с проверкой счётчика.
///
/// Вход: `map`. Выход: count − 1 как i32. Зависимости: [`number_of_own_descriptors`].
/// Побочные эффекты: паника при нулевых дескрипторах.
///
/// # Safety
/// Объект обязан быть валидным Map; требование безопасности.
unsafe fn last_added_index(map: Tagged<Map>) -> i32 {
    // SAFETY: контракт помощника — валидный Map.
    unsafe {
        let count = number_of_own_descriptors(map);
        assert!(count >= 1, "simple transition требует хотя бы один дескриптор");
        count - 1
    }
}

/// Ключ последнего добавленного дескриптора целевой Map
/// (GetSimpleTransitionKey эталона).
///
/// Вход: `transition`. Выход: имя ключа.
/// Зависимости: [`last_added_index`], [`instance_descriptors`], [`get_key`]. Побочные эффекты: нет.
///
/// # Safety
/// Объект обязан быть валидной целевой Map; требование безопасности.
pub unsafe fn simple_transition_key_of(transition: Tagged<Map>) -> Tagged<Name> {
    // SAFETY: контракт функции — валидная целевая Map.
    unsafe {
        let index = last_added_index(transition);
        get_key(instance_descriptors(transition), index)
    }
}

/// Детали последнего добавленного дескриптора целевой Map
/// (GetSimpleTargetDetails эталона).
///
/// Вход: `transition`. Выход: PropertyDetails дескриптора.
/// Зависимости: [`last_added_index`], [`instance_descriptors`], [`get_details`]. Побочные эффекты: нет.
///
/// # Safety
/// Объект обязан быть валидной целевой Map; требование безопасности.
pub unsafe fn simple_target_details_of(transition: Tagged<Map>) -> PropertyDetails {
    // SAFETY: контракт функции — валидная целевая Map.
    unsafe {
        let index = last_added_index(transition);
        get_details(instance_descriptors(transition), index)
    }
}

/// Акцессор переходов Map без isolate/handle полей оригинала:
/// сырое значение, вычисленный encoding и concurrent-флаг.
#[derive(Debug, Clone, Copy)]
pub struct TransitionsAccessor {
    raw_transitions_: Tagged<MaybeObject>,
    encoding_: Encoding,
    concurrent_access_: bool,
}

impl TransitionsAccessor {
    /// Строит accessor из сырого значения и дискриминанта сильного вида.
    ///
    /// Вход: `raw`; `strong_kind`; `concurrent`. Выход: accessor.
    /// Зависимости: [`encoding_of_raw`]. Побочные эффекты: паника на сильной ссылке без вида.
    pub fn new_from_raw(raw: Tagged<MaybeObject>, strong_kind: Option<RawStrongKind>, concurrent: bool) -> Self {
        TransitionsAccessor {
            raw_transitions_: raw,
            encoding_: encoding_of_raw(raw, strong_kind),
            concurrent_access_: concurrent,
        }
    }

    /// Строит accessor из карты (GetEncoding по карте эталона;
    /// загрузка слота plain — acquire-вариант map-поля относится к Map-слою).
    ///
    /// Вход: `map`; `strong_kind`; `concurrent`. Выход: accessor.
    /// Зависимости: [`new_from_raw`], [`transitions_or_prototype_info`]. Побочные эффекты: нет.
    ///
    /// # Safety
    /// Объект обязан быть валидным Map; требование безопасности.
    pub unsafe fn from_map(map: Tagged<Map>, strong_kind: Option<RawStrongKind>, concurrent: bool) -> Self {
        // SAFETY: контракт функции — валидный Map.
        unsafe {
            let raw = transitions_or_prototype_info(map).unchecked_cast::<MaybeObject>();
            TransitionsAccessor::new_from_raw(raw, strong_kind, concurrent)
        }
    }

    /// Строит accessor напрямую из TransitionArray (Full-encoding эталона).
    ///
    /// Вход: `array`; `concurrent`. Выход: accessor.
    /// Зависимости: нет. Побочные эффекты: нет.
    pub const fn from_transition_array(array: Tagged<TransitionArray>, concurrent: bool) -> Self {
        TransitionsAccessor {
            raw_transitions_: array.unchecked_cast(),
            encoding_: Encoding::FullTransitionArray,
            concurrent_access_: concurrent,
        }
    }

    /// Encoding этого accessor-а.
    ///
    /// Вход: нет. Выход: текущий encoding. Зависимости: нет. Побочные эффекты: нет.
    pub const fn encoding(&self) -> Encoding {
        self.encoding_
    }

    /// Concurrent ли доступ запрошен при создании.
    ///
    /// Вход: нет. Выход: флаг. Зависимости: нет. Побочные эффекты: нет.
    pub const fn concurrent_access(&self) -> bool {
        self.concurrent_access_
    }

    /// Сырое transitions-значение accessor-а.
    ///
    /// Вход: нет. Выход: raw_transitions. Зависимости: нет. Побочные эффекты: нет.
    pub const fn raw_transitions(&self) -> Tagged<MaybeObject> {
        self.raw_transitions_
    }

    /// Полный TransitionArray при Full-encoding (transitions() эталона).
    ///
    /// Вход: нет. Выход: массив переходов. Зависимости: нет. Побочные эффекты: паника вне Full.
    ///
    /// # Safety
    /// Encoding обязан быть FullTransitionArray; требование безопасности.
    pub unsafe fn transitions(&self) -> Tagged<TransitionArray> {
        assert_eq!(self.encoding_, Encoding::FullTransitionArray, "transitions() только при Full encoding");
        self.raw_transitions_.unchecked_cast()
    }

    /// Ёмкость при Full-encoding (Capacity эталона).
    ///
    /// Вход: нет. Выход: ёмкость в переходах. Зависимости: [`transitions`], [`capacity_of`].
    /// Побочные эффекты: паника вне Full.
    ///
    /// # Safety
    /// Encoding обязан быть FullTransitionArray; требование безопасности.
    pub unsafe fn capacity(&self) -> i32 {
        // SAFETY: контракт функции — Full encoding проверен в transitions().
        unsafe {
            capacity_of(self.transitions()) as i32
        }
    }

    /// Число переходов по encoding (NumberOfTransitions в transitions.cc):
    /// 0 для PrototypeInfo/SharedClosure/Uninitialized/Migration, 1 для WeakRef.
    ///
    /// Вход: нет. Выход: число переходов. Зависимости: нет. Побочные эффекты: нет.
    ///
    /// # Safety
    /// Full-ветка требует валидный TransitionArray; требование безопасности.
    pub unsafe fn number_of_transitions(&self) -> i32 {
        match self.encoding_ {
            Encoding::PrototypeInfo
            | Encoding::PrototypeSharedClosureInfo
            | Encoding::Uninitialized
            | Encoding::MigrationTarget => 0,
            Encoding::WeakRef => 1,
            Encoding::FullTransitionArray => {
                // SAFETY: контракт ветки — transitions() проверяет Full encoding.
                unsafe {
                    number_of_transitions_of(self.transitions())
                }
            }
        }
    }

    /// Есть ли prototype transitions (HasPrototypeTransitions accessor-ветки эталона).
    ///
    /// Вход: нет. Выход: признак только для Full. Зависимости: нет. Побочные эффекты: нет.
    ///
    /// # Safety
    /// Full-ветка требует валидный TransitionArray; требование безопасности.
    pub unsafe fn has_prototype_transitions(&self) -> bool {
        match self.encoding_ {
            Encoding::FullTransitionArray => {
                // SAFETY: контракт ветки — transitions() проверяет Full encoding.
                unsafe {
                    has_prototype_transitions(self.transitions())
                }
            }
            _ => false,
        }
    }

    /// Есть ли side-step transitions (HasSideStepTransitions accessor-ветки эталона).
    ///
    /// Вход: нет. Выход: признак только для Full. Зависимости: нет. Побочные эффекты: нет.
    ///
    /// # Safety
    /// Full-ветка требует валидный TransitionArray; требование безопасности.
    pub unsafe fn has_side_step_transitions(&self) -> bool {
        match self.encoding_ {
            Encoding::FullTransitionArray => {
                // SAFETY: контракт ветки — transitions() проверяет Full encoding.
                unsafe {
                    has_side_step_transitions(self.transitions())
                }
            }
            _ => false,
        }
    }

    /// Ключ перехода по encoding (GetKey эталона; недостижимые ветки паникуют,
    /// как UNREACHABLE оригинала).
    ///
    /// Вход: `n` меньше числа переходов. Выход: имя ключа.
    /// Зависимости: [`get_key_of`], [`simple_transition_key_of`].
    /// Побочные эффекты: паника вне применимых encoding и вне счётчика.
    ///
    /// # Safety
    /// Объект обязан быть валидным хранимым TransitionArray/Map; требование безопасности.
    pub unsafe fn get_key(&self, n: u32) -> Tagged<Name> {
        // SAFETY: контракт функции — валидное хранимое значение accessor-а.
        unsafe {
            match self.encoding_ {
                Encoding::WeakRef => {
                    assert_eq!(n, 0, "WeakRef хранит единственный переход");
                    simple_transition_key_of(get_target_from_raw(self.raw_transitions_))
                }
                Encoding::FullTransitionArray => get_key_of(self.transitions(), n),
                _ => panic!("TransitionsAccessor::GetKey недостижим для этого encoding"),
            }
        }
    }

    /// Цель перехода по encoding (GetTarget эталона).
    ///
    /// Вход: `n` меньше числа переходов. Выход: целевая Map.
    /// Зависимости: [`get_target_of`], [`get_target_from_raw`].
    /// Побочные эффекты: паника вне применимых encoding и вне счётчика.
    ///
    /// # Safety
    /// Объект обязан быть валидным хранимым TransitionArray/Map; требование безопасности.
    pub unsafe fn get_target(&self, n: u32) -> Tagged<Map> {
        // SAFETY: контракт функции — валидное хранимое значение accessor-а.
        unsafe {
            match self.encoding_ {
                Encoding::WeakRef => {
                    assert_eq!(n, 0, "WeakRef хранит единственный переход");
                    get_target_from_raw(self.raw_transitions_)
                }
                Encoding::FullTransitionArray => get_target_of(self.transitions(), n),
                _ => panic!("TransitionsAccessor::GetTarget недостижим для этого encoding"),
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::super::descriptor_array::get_key as descriptor_get_key;
    use super::super::map::set_number_of_own_descriptors;
    use super::super::map_fields::{set_instance_descriptors, set_transitions_or_prototype_info};
    use super::super::smi::from_int;
    use super::super::tagged::{
        DescriptorArray, Map, MaybeObject, Name, Tagged, TransitionArray, TransitionsOrPrototypeInfo,
    };
    use super::super::transition_array::set_number_of_transitions_of;
    use super::super::transitions_accessor::*;

    /// Буферы Map (72), TransitionArray (72), DescriptorArray (48).
    #[repr(align(8))]
    struct MapBuffer([u8; 72]);
    #[repr(align(8))]
    struct Buffer([u8; 72]);
    #[repr(align(8))]
    struct DescriptorBuffer([u8; 48]);

    /// Проверяет encoding для Smi, weak и strong представлений.
    #[test]
    fn encoding_dispatch() {
        assert_eq!(Encoding::PrototypeInfo.value(), 0);
        assert_eq!(Encoding::Uninitialized.value(), 1);
        assert_eq!(Encoding::MigrationTarget.value(), 2);
        assert_eq!(Encoding::WeakRef.value(), 3);
        assert_eq!(Encoding::FullTransitionArray.value(), 4);
        assert_eq!(Encoding::PrototypeSharedClosureInfo.value(), 5);
        let smi_zero = Tagged::<MaybeObject>::from_raw(from_int(0).ptr());
        assert_eq!(encoding_of_raw(smi_zero, None), Encoding::Uninitialized);
        let cleared = Tagged::<MaybeObject>::from_raw(0);
        assert_eq!(encoding_of_raw(cleared, None), Encoding::Uninitialized);
        let weak = Tagged::<MaybeObject>::from_raw(0x2103);
        assert_eq!(encoding_of_raw(weak, None), Encoding::WeakRef);
        let strong = Tagged::<MaybeObject>::from_raw(0x2101);
        assert_eq!(encoding_of_raw(strong, Some(RawStrongKind::TransitionArray)), Encoding::FullTransitionArray);
        assert_eq!(encoding_of_raw(strong, Some(RawStrongKind::PrototypeInfo)), Encoding::PrototypeInfo);
        assert_eq!(encoding_of_raw(strong, Some(RawStrongKind::PrototypeSharedClosureInfo)), Encoding::PrototypeSharedClosureInfo);
        assert_eq!(encoding_of_raw(strong, Some(RawStrongKind::Map)), Encoding::MigrationTarget);
    }

    /// Проверяет панику strong-значения без дискриминанта вида.
    #[test]
    #[should_panic]
    fn encoding_strong_without_kind_panics() {
        let strong = Tagged::<MaybeObject>::from_raw(0x2201);
        let _ = encoding_of_raw(strong, None);
    }

    /// Проверяет accessor над Map в WeakRef и Full ветках.
    #[test]
    fn accessor_weak_and_full_branches() {
        let mut map_buf = MapBuffer([0u8; 72]);
        let mut desc_buf = DescriptorBuffer([0u8; 48]);
        let mut array_buf = Buffer([0u8; 72]);
        let map_base = std::ptr::addr_of_mut!(map_buf.0) as usize;
        let desc_base = std::ptr::addr_of_mut!(desc_buf.0) as usize;
        let array_base = std::ptr::addr_of_mut!(array_buf.0) as usize;
        let map = Tagged::<Map>::from_heap_address(map_base);
        let descriptors = Tagged::<DescriptorArray>::from_heap_address(desc_base);
        let array = Tagged::<TransitionArray>::from_heap_address(array_base);
        let key = Tagged::<Name>::from_raw(0x2301);
        let weak_target = Tagged::<Map>::from_raw(map_base | 0b11);
        // SAFETY: объекты внутри валидных выровненных буферов.
        unsafe {
            std::ptr::write((desc_base + 24) as *mut usize, key.ptr());
            std::ptr::write((desc_base + 10) as *mut u16, 1);
            assert_eq!(descriptor_get_key(descriptors, 0), key);
            set_instance_descriptors(map, descriptors);
            set_number_of_own_descriptors(map, 1);
            assert_eq!(simple_transition_key_of(weak_target_map(map)), key);
            // WeakRef accessor поверх карты с одной simple-транзицией.
            set_transitions_or_prototype_info(
                map,
                weak_target.unchecked_cast::<TransitionsOrPrototypeInfo>(),
            );
            let accessor = TransitionsAccessor::from_map(map, None, false);
            assert_eq!(accessor.encoding(), Encoding::WeakRef);
            assert_eq!(accessor.number_of_transitions(), 1);
            assert_eq!(accessor.get_key(0), key);
            assert_eq!(accessor.get_target(0), map);
            // Full accessor поверх TransitionArray.
            std::ptr::write((array_base + 8) as *mut u32, 7);
            set_number_of_transitions_of(array, 2);
            let full_key = Tagged::<Name>::from_raw(0x2305);
            let full_target = Tagged::<MaybeObject>::from_raw(0x2307);
            std::ptr::write((array_base + 16 + 3 * 8) as *mut usize, full_key.ptr());
            std::ptr::write((array_base + 16 + 4 * 8) as *mut usize, full_target.ptr());
            let full_accessor = TransitionsAccessor::from_transition_array(array, false);
            assert_eq!(full_accessor.encoding(), Encoding::FullTransitionArray);
            assert_eq!(full_accessor.capacity(), 2);
            assert_eq!(full_accessor.number_of_transitions(), 2);
            assert_eq!(full_accessor.get_key(0), full_key);
            assert_eq!(full_accessor.get_target(0), Tagged::<Map>::from_raw(full_target.ptr()));
            assert_eq!(
                get_target_from_raw(full_target),
                Tagged::<Map>::from_raw((full_target.ptr() & !0b11usize) | 0b01usize)
            );
        }
    }

    /// Вспомогательная карта-цель WeakRef-ветки (тот же буфер Map).
    ///
    /// Вход: `map`. Выход: та же карта.
    /// Зависимости: нет. Побочные эффекты: нет.
    fn weak_target_map(map: Tagged<Map>) -> Tagged<Map> {
        map
    }
}
