//! Рост `TransitionArray` без фабричных аллокаций из
//! `transitions.cc` и `map-inl.h` эталона R0: политика slack,
//! копирование прототипа/side-step слотов и записей в
//! предоставленный вызывающим выросший массив, upgrade
//! WeakRef-ветки InsertHelper и запись первой simple-записи.
//! Аллокации NewTransitionArray/EnsureSpace и GC-гарантии
//! отсутствия уплотнения во время копирования — фабричный слой.


use super::property_details::PropertyKind;
use super::tagged::{MaybeObject, Name, Tagged, TransitionArray, K_HEAP_OBJECT_TAG};
use super::tagged_field::{WriteBarrierHook, WriteBarrierMode};
use super::transition_array::{
    capacity_of, get_key_of, get_raw_target_of, number_of_transitions_of, set_key_of, set_number_of_transitions_of,
    set_raw_target_of, set_transition_of, K_MAX_ELEMENTS_FOR_LINEAR_SEARCH, K_TA_NOT_FOUND,
    K_TA_PROTOTYPE_TRANSITIONS_INDEX, K_TA_SIDE_STEP_TRANSITIONS_INDEX,
};
use super::transition_array_search::search_name_of;
use super::transition_array_sort::{search_of, sort_of, SpecialTransitionSymbols};
use super::transition_array_insert::K_MAX_NUMBER_OF_TRANSITIONS;

/// Slack для размера массива по формуле Map::SlackForArraySize эталона:
/// меньше 4 — одна единица обвинения (с проверкой max_slack ≥ 1),
/// иначе минимум от max_slack и old_size/4.
///
/// Вход: `old_size`; `size_limit`. Выход: slack в элементах.
/// Зависимости: нет. Побочные эффекты: паника при old_size сверх лимита.
pub const fn slack_for_array_size(old_size: i32, size_limit: i32) -> i32 {
    let max_slack = size_limit - old_size;
    assert!(max_slack >= 0, "SlackForArraySize: размер сверх лимита");
    if old_size < 4 {
        assert!(max_slack >= 1, "SlackForArraySize: нет места хотя бы на единицу");
        return 1;
    }
    let quarter = old_size / 4;
    if max_slack < quarter {
        max_slack
    } else {
        quarter
    }
}

/// Адрес объекта без тега по тегированному значению.
///
/// Вход: `ptr`. Выход: адрес в куче. Зависимости: нет. Побочные эффекты: нет.
const fn untagged(ptr: usize) -> usize {
    ptr.wrapping_sub(K_HEAP_OBJECT_TAG)
}

/// Читает слот TransitionArray прямым чтением слова по индексу элемента.
///
/// Вход: `array`; `index`. Выход: биты слота.
/// Зависимости: [`untagged`]. Побочные эффекты: нет.
///
/// # Safety
/// Индекс обязан быть внутри выделенной длины; требование безопасности.
unsafe fn slot_word_of(array: Tagged<TransitionArray>, index: u32) -> usize {
    // SAFETY: контракт помощника — индекс внутри длины валидного массива.
    unsafe {
        std::ptr::read((untagged(array.ptr()) + 16 + index as usize * 8) as *const usize)
    }
}

/// Записывает слот TransitionArray прямым словом по индексу элемента.
///
/// Вход: `array`; `index`; `word`. Выход: нет.
/// Зависимости: [`untagged`]. Побочные эффекты: записывает слот.
///
/// # Safety
/// Индекс обязан быть внутри выделенной длины; требование безопасности.
unsafe fn set_slot_word_of(array: Tagged<TransitionArray>, index: u32, word: usize) {
    // SAFETY: контракт помощника — индекс внутри длины валидного массива.
    unsafe {
        std::ptr::write((untagged(array.ptr()) + 16 + index as usize * 8) as *mut usize, word);
    }
}

/// Копирует proto/side-step слоты старого массива в новый при наличии
/// (шаг большой ветки InsertHelper эталона).
///
/// Вход: `old_array`; `new_array`. Выход: нет.
/// Зависимости: [`slot_word_of`], [`set_slot_word_of`]. Побочные эффекты: записывает два слота.
///
/// # Safety
/// Оба объекта обязаны быть валидными TransitionArray; требование безопасности.
unsafe fn copy_header_slots(old_array: Tagged<TransitionArray>, new_array: Tagged<TransitionArray>) {
    // SAFETY: контракт помощника — валидные массивы.
    unsafe {
        let proto = slot_word_of(old_array, K_TA_PROTOTYPE_TRANSITIONS_INDEX);
        if proto != 0 {
            set_slot_word_of(new_array, K_TA_PROTOTYPE_TRANSITIONS_INDEX, proto);
        }
        let side = slot_word_of(old_array, K_TA_SIDE_STEP_TRANSITIONS_INDEX);
        if side != 0 {
            set_slot_word_of(new_array, K_TA_SIDE_STEP_TRANSITIONS_INDEX, side);
        }
    }
}

/// Вставляет переход в предоставленный выросший массив копированием
/// записей старого (большая ветка InsertHelper эталона без аллокации
/// и GC-перепроверок: вызывающий гарантирует ёмкость нового массива
/// не меньше new_nof и стабильность старого во время копирования).
///
/// Вход: `old_array`; `new_array`; `key`; `raw_target` слабая ссылка;
/// `kind`; `attributes`; `special`; `barrier`.
/// Выход: индекс вставки. Зависимости: [`search_of`], [`sort_of`].
/// Побочные эффекты: записывает новый массив; паника при нехватке ёмкости и сверх kMaxNumberOfTransitions.
///
/// # Safety
/// Оба объекта обязаны быть валидными TransitionArray; требование безопасности.
pub struct GrowInsertParams<'a, B: WriteBarrierHook> {
    /// Старый массив переходов.
    pub old_array: Tagged<TransitionArray>,
    /// Новый выросший массив вызывающего фабричного слоя.
    pub new_array: Tagged<TransitionArray>,
    /// Ключ вставляемого перехода.
    pub key: Tagged<Name>,
    /// Сырая слабая цель перехода.
    pub raw_target: Tagged<MaybeObject>,
    /// Вид свойства цели.
    pub kind: PropertyKind,
    /// Атрибуты свойства цели.
    pub attributes: u32,
    /// Special-символы корней вызывающего слоя.
    pub special: &'a SpecialTransitionSymbols,
    /// Хук барьеров записи.
    pub barrier: &'a mut B,
}

/// Вставляет переход в предоставленный новый массив (см. параметры роста выше).
///
/// # Safety
/// Оба массива обязаны быть валидными TransitionArray; требование безопасности.
pub unsafe fn grow_insert_into_new_array<B: WriteBarrierHook>(params: GrowInsertParams<'_, B>) -> i32 {
    let GrowInsertParams {
        old_array,
        new_array,
        key,
        raw_target,
        kind,
        attributes,
        special,
        barrier,
    } = params;
    // SAFETY: контракт функции — валидные массивы вызывающего.
    unsafe {
        let number_of_transitions = number_of_transitions_of(old_array);
        let (found, insertion) = if special.is_special(key) {
            search_name_of(old_array, key, false)
        } else {
            search_of(old_array, kind, key, attributes)
        };
        assert_eq!(found, K_TA_NOT_FOUND, "grow_insert требует отсутствующего перехода");
        let new_nof = number_of_transitions + 1;
        assert!(new_nof <= K_MAX_NUMBER_OF_TRANSITIONS, "число переходов сверх kMaxNumberOfTransitions");
        assert!(
            new_nof as u32 <= capacity_of(new_array),
            "новый массив не имеет ёмкости для выросшего числа переходов"
        );
        assert!(
            insertion >= 0 && insertion <= number_of_transitions,
            "индекс вставки вне счётчика переходов"
        );
        copy_header_slots(old_array, new_array);
        set_number_of_transitions_of(new_array, new_nof);
        for i in 0..insertion {
            set_transition_of(new_array, i as u32, get_key_of(old_array, i as u32), get_raw_target_of(old_array, i as u32));
        }
        set_key_of(new_array, insertion as u32, key, WriteBarrierMode::UpdateWriteBarrier, &mut *barrier);
        set_raw_target_of(new_array, insertion as u32, raw_target);
        for i in insertion..number_of_transitions {
            set_transition_of(
                new_array,
                (i + 1) as u32,
                get_key_of(old_array, i as u32),
                get_raw_target_of(old_array, i as u32),
            );
        }
        if new_nof == K_MAX_ELEMENTS_FOR_LINEAR_SEARCH as i32 + 1 {
            sort_of(new_array, false, special, &mut *barrier);
        }
        insertion
    }
}

/// Записывает первую (единственную) simple-запись в новый массив
/// (Set(0,...) веток InsertHelper/EnsureHasFull эталона с count = 1).
///
/// Вход: `array`; `key`; `raw_target` слабая ссылка. Выход: нет.
/// Зависимости: [`set_transition_of`], [`set_number_of_transitions_of`].
/// Побочные эффекты: записывает первую запись и счётчик.
///
/// # Safety
/// Объект обязан быть валидным TransitionArray с ёмкостью не меньше 1; требование безопасности.
pub unsafe fn set_first_transition_of(array: Tagged<TransitionArray>, key: Tagged<Name>, raw_target: Tagged<MaybeObject>) {
    // SAFETY: контракт функции — валидный TransitionArray.
    unsafe {
        assert!(capacity_of(array) >= 1, "ёмкость нового массива меньше одной записи");
        set_number_of_transitions_of(array, 1);
        set_transition_of(array, 0, key, raw_target);
    }
}

/// Upgrade WeakRef-ветки в предоставленный новый массив
/// (InsertHelper ветка kWeakRef эталона без аллокации): при живом
/// simple-переходе он занимает индекс 0 или сдвигается в 1 по
/// вставке нового, при отсутствующем — единственная новая запись.
///
/// Вход: `new_array`; `simple` — (ключ, сырая цель) прежнего simple-перехода
/// или None при очищенной ссылке; `key`; `raw_target`; `kind`; `attributes`;
/// `special`; `barrier`.
/// Выход: индекс вставки. Зависимости: [`search_of`], [`set_transition_of`].
/// Побочные эффекты: записывает новый массив; паника при нехватке ёмкости и дубле.
///
/// # Safety
/// Объект обязан быть валидным TransitionArray с ёмкостью не меньше 2 при simple; требование безопасности.
pub struct UpgradeWeakRefParams<'a, B: WriteBarrierHook> {
    /// Новый массив вызывающего фабричного слоя.
    pub new_array: Tagged<TransitionArray>,
    /// Прежний simple-переход (ключ, сырая цель) или None при очищенной ссылке.
    pub simple: Option<(Tagged<Name>, Tagged<MaybeObject>)>,
    /// Ключ нового перехода.
    pub key: Tagged<Name>,
    /// Сырая слабая цель нового перехода.
    pub raw_target: Tagged<MaybeObject>,
    /// Вид свойства цели.
    pub kind: PropertyKind,
    /// Атрибуты свойства цели.
    pub attributes: u32,
    /// Special-символы корней вызывающего слоя.
    pub special: &'a SpecialTransitionSymbols,
    /// Хук барьеров записи.
    pub barrier: &'a mut B,
}

/// Upgrade WeakRef-ветки в предоставленный новый массив (см. параметры выше).
///
/// # Safety
/// Массив обязан быть валидным TransitionArray; требование безопасности.
pub unsafe fn upgrade_weak_ref_into_new_array<B: WriteBarrierHook>(params: UpgradeWeakRefParams<'_, B>) -> i32 {
    let UpgradeWeakRefParams {
        new_array,
        simple,
        key,
        raw_target,
        kind,
        attributes,
        special,
        barrier,
    } = params;
    // SAFETY: контракт функции — валидный TransitionArray вызывающего.
    unsafe {
        match simple {
            None => {
                set_first_transition_of(new_array, key, raw_target);
                0
            }
            Some((simple_key, simple_target)) => {
                assert!(capacity_of(new_array) >= 2, "ёмкость нового массива меньше двух записей");
                set_number_of_transitions_of(new_array, 1);
                set_transition_of(new_array, 0, simple_key, simple_target);
                let (found, insertion) = if special.is_special(key) {
                    search_name_of(new_array, key, false)
                } else {
                    search_of(new_array, kind, key, attributes)
                };
                assert_eq!(found, K_TA_NOT_FOUND, "новый переход уже есть в upgrade-массиве");
                set_number_of_transitions_of(new_array, 2);
                if insertion == 0 {
                    set_transition_of(new_array, 1, simple_key, simple_target);
                }
                set_key_of(new_array, insertion as u32, key, WriteBarrierMode::UpdateWriteBarrier, &mut *barrier);
                set_raw_target_of(new_array, insertion as u32, raw_target);
                insertion
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::super::descriptor_array::{set_details as descriptor_set_details, set_key as descriptor_set_key};
    use super::super::map::set_number_of_own_descriptors;
    use super::super::map_fields::set_instance_descriptors;
    use super::super::name::{create_hash_field_value, HashFieldType};
    use super::super::property_details::{PropertyConstness, PropertyDetails, PropertyKind};
    use super::super::tagged::{
        DescriptorArray, Map, MaybeObject, Name, Object, Tagged, TransitionArray, WeakFixedArray,
    };
    use super::super::tagged_field::{NoWriteBarrier, RecordingBarrier, WriteBarrierMode};
    use super::super::transition_array::{
        get_key_of, get_raw_target_of, number_of_transitions_of, set_number_of_transitions_of,
        set_transition_of,
    };
    use super::super::transition_array_grow::*;
    use super::super::transition_array_sort::SpecialTransitionSymbols;
    use super::super::transition_array_insert::{ensure_full_plan_of, replace_transitions_of, transitions_of, EnsureFullPlan};
    use super::super::transitions_accessor::{get_target_from_raw, Encoding, TransitionsAccessor};

    /// Буферы фаз: имя (16), карта (72), дескрипторы (48), массивы переходов.
    #[repr(align(8))]
    struct NameBuffer([u8; 16]);
    #[repr(align(8))]
    struct MapBuffer([u8; 72]);
    #[repr(align(8))]
    struct DescriptorBuffer([u8; 48]);
    #[repr(align(8))]
    struct ArrayBuffer([u8; 104]);

    /// Создаёт имя с заданным хешем.
    ///
    /// Вход: `buf`; `hash`. Выход: имя.
    /// Зависимости: нет. Побочные эффекты: нет.
    fn make_name(buf: &mut NameBuffer, hash: u32) -> Tagged<Name> {
        let field = create_hash_field_value(hash, HashFieldType::Hash);
        buf.0[8..12].copy_from_slice(&field.to_le_bytes());
        Tagged::<Name>::from_heap_address(std::ptr::addr_of!(buf.0) as usize)
    }

    /// Создаёт целевую карту с одним дескриптором Data.
    ///
    /// Вход: буферы карты/дескрипторов, ключ, атрибуты. Выход: карта.
    /// Зависимости: нет. Побочные эффекты: нет.
    ///
    /// # Safety
    /// Буферы обязаны быть валидными выровненными объектами; требование безопасности.
    unsafe fn make_target(
        map_buf: &mut MapBuffer,
        desc_buf: &mut DescriptorBuffer,
        key: Tagged<Name>,
        attrs: u32,
    ) -> Tagged<Map> {
        // SAFETY: контракт помощника — валидные буферы вызывающего.
        unsafe {
            let map = Tagged::<Map>::from_heap_address(std::ptr::addr_of_mut!(map_buf.0) as usize);
            let descriptors = Tagged::<DescriptorArray>::from_heap_address(std::ptr::addr_of_mut!(desc_buf.0) as usize);
            std::ptr::write((std::ptr::addr_of_mut!(desc_buf.0) as usize + 10) as *mut u16, 1);
            descriptor_set_key(descriptors, 0, key, WriteBarrierMode::SkipWriteBarrier, &mut NoWriteBarrier);
            descriptor_set_details(
                descriptors,
                0,
                PropertyDetails::for_dictionary(PropertyKind::Data, attrs, PropertyConstness::Mutable, 0),
                WriteBarrierMode::SkipWriteBarrier,
                &mut NoWriteBarrier,
            );
            set_instance_descriptors(map, descriptors);
            set_number_of_own_descriptors(map, 1);
            map
        }
    }

    /// Проверяет SlackForArraySize и план ensure.
    #[test]
    fn slack_and_ensure_plan() {
        assert_eq!(slack_for_array_size(0, 1536), 1);
        assert_eq!(slack_for_array_size(3, 1536), 1);
        assert_eq!(slack_for_array_size(4, 1536), 1);
        assert_eq!(slack_for_array_size(8, 1536), 2);
        assert_eq!(slack_for_array_size(100, 1536), 25);
        assert_eq!(slack_for_array_size(1536, 1536), 0);
        assert_eq!(slack_for_array_size(1530, 1536), 6);
        assert_eq!(ensure_full_plan_of(Encoding::FullTransitionArray), EnsureFullPlan::AlreadyFull);
        assert_eq!(ensure_full_plan_of(Encoding::Uninitialized), EnsureFullPlan::CreateEmpty);
        assert_eq!(ensure_full_plan_of(Encoding::WeakRef), EnsureFullPlan::CreateWithSimple);
    }

    /// Проверяет рост с копированием proto/side-step слотов и вставкой оригинала.
    #[test]
    fn grow_copies_and_appends() {
        let mut ka_buf = NameBuffer([0u8; 16]);
        let mut kb_buf = NameBuffer([0u8; 16]);
        let mut kc_buf = NameBuffer([0u8; 16]);
        let ka = make_name(&mut ka_buf, 10);
        let kb = make_name(&mut kb_buf, 20);
        let kc = make_name(&mut kc_buf, 15);
        let mut map_a = MapBuffer([0u8; 72]);
        let mut desc_a = DescriptorBuffer([0u8; 48]);
        let mut map_b = MapBuffer([0u8; 72]);
        let mut desc_b = DescriptorBuffer([0u8; 48]);
        let mut map_c = MapBuffer([0u8; 72]);
        let mut desc_c = DescriptorBuffer([0u8; 48]);
        let mut old_buf = ArrayBuffer([0u8; 104]);
        let mut new_buf = ArrayBuffer([0u8; 104]);
        let old_base = std::ptr::addr_of_mut!(old_buf.0) as usize;
        let new_base = std::ptr::addr_of_mut!(new_buf.0) as usize;
        let old_array = Tagged::<TransitionArray>::from_heap_address(old_base);
        let new_array = Tagged::<TransitionArray>::from_heap_address(new_base);
        let proto = Tagged::<WeakFixedArray>::from_raw(0x3701);
        let side = Tagged::<WeakFixedArray>::from_raw(0x3703);
        let mut barrier = RecordingBarrier::default();
        let no_special = SpecialTransitionSymbols::new(ka, ka, ka, ka, ka, ka);
        // SAFETY: все объекты внутри валидных буферов теста.
        unsafe {
            let target_a = make_target(&mut map_a, &mut desc_a, ka, 1);
            let target_b = make_target(&mut map_b, &mut desc_b, kb, 1);
            let target_c = make_target(&mut map_c, &mut desc_c, kc, 1);
            std::ptr::write((old_base + 8) as *mut u32, 7);
            set_number_of_transitions_of(old_array, 2);
            set_transition_of(old_array, 0, ka, Tagged::<MaybeObject>::from_raw(target_a.ptr() | 2));
            set_transition_of(old_array, 1, kb, Tagged::<MaybeObject>::from_raw(target_b.ptr() | 2));
            std::ptr::write((old_base + 16) as *mut usize, proto.ptr());
            std::ptr::write((old_base + 24) as *mut usize, side.ptr());
            std::ptr::write((new_base + 8) as *mut u32, 11);
            let raw_c = Tagged::<MaybeObject>::from_raw(target_c.ptr() | 2);
            let insertion = grow_insert_into_new_array(GrowInsertParams {
                old_array,
                new_array,
                key: kc,
                raw_target: raw_c,
                kind: PropertyKind::Data,
                attributes: 1,
                special: &no_special,
                barrier: &mut barrier,
            });
            assert_eq!(insertion, 2);
            assert_eq!(number_of_transitions_of(new_array), 3);
            assert_eq!(get_key_of(new_array, 0), ka);
            assert_eq!(get_key_of(new_array, 1), kb);
            assert_eq!(get_key_of(new_array, 2), kc);
            assert_eq!(get_target_from_raw(get_raw_target_of(new_array, 2)), target_c);
            assert_eq!(std::ptr::read((new_base + 16) as *const usize), proto.ptr());
            assert_eq!(std::ptr::read((new_base + 24) as *const usize), side.ptr());
        }
    }

    /// Проверяет upgrade WeakRef-ветки и первую запись простого пути.
    #[test]
    fn upgrade_weak_ref_paths() {
        let mut ka_buf = NameBuffer([0u8; 16]);
        let mut kb_buf = NameBuffer([0u8; 16]);
        let ka = make_name(&mut ka_buf, 10);
        let kb = make_name(&mut kb_buf, 20);
        let mut map_a = MapBuffer([0u8; 72]);
        let mut desc_a = DescriptorBuffer([0u8; 48]);
        let mut map_b = MapBuffer([0u8; 72]);
        let mut desc_b = DescriptorBuffer([0u8; 48]);
        let mut new_buf = ArrayBuffer([0u8; 104]);
        let new_base = std::ptr::addr_of_mut!(new_buf.0) as usize;
        let new_array = Tagged::<TransitionArray>::from_heap_address(new_base);
        let mut barrier = RecordingBarrier::default();
        let no_special = SpecialTransitionSymbols::new(ka, ka, ka, ka, ka, ka);
        // SAFETY: все объекты внутри валидных буферов теста.
        unsafe {
            let target_a = make_target(&mut map_a, &mut desc_a, ka, 1);
            let target_b = make_target(&mut map_b, &mut desc_b, kb, 1);
            std::ptr::write((new_base + 8) as *mut u32, 11);
            set_number_of_transitions_of(new_array, 0);
            let raw_a = Tagged::<MaybeObject>::from_raw(target_a.ptr() | 2);
            let raw_b = Tagged::<MaybeObject>::from_raw(target_b.ptr() | 2);
            let insertion = upgrade_weak_ref_into_new_array(UpgradeWeakRefParams {
                new_array,
                simple: Some((ka, raw_a)),
                key: kb,
                raw_target: raw_b,
                kind: PropertyKind::Data,
                attributes: 1,
                special: &no_special,
                barrier: &mut barrier,
            });
            assert_eq!(insertion, 1);
            assert_eq!(number_of_transitions_of(new_array), 2);
            assert_eq!(get_key_of(new_array, 0), ka);
            assert_eq!(get_key_of(new_array, 1), kb);
            // Пустой simple-путь: единственная новая запись.
            let mut solo_buf = ArrayBuffer([0u8; 104]);
            let solo_base = std::ptr::addr_of_mut!(solo_buf.0) as usize;
            let solo = Tagged::<TransitionArray>::from_heap_address(solo_base);
            std::ptr::write((solo_base + 8) as *mut u32, 11);
            set_number_of_transitions_of(solo, 0);
            assert_eq!(
                upgrade_weak_ref_into_new_array(UpgradeWeakRefParams {
                    new_array: solo,
                    simple: None,
                    key: kb,
                    raw_target: raw_b,
                    kind: PropertyKind::Data,
                    attributes: 1,
                    special: &no_special,
                    barrier: &mut barrier,
                }),
                0
            );
            assert_eq!(number_of_transitions_of(solo), 1);
            // Прямая запись первой simple-записи для CreateWithSimple плана.
            set_first_transition_of(solo, ka, raw_a);
            assert_eq!(number_of_transitions_of(solo), 1);
            assert_eq!(get_key_of(solo, 0), ka);
            let _ = Tagged::<Object>::default();
        }
    }

    /// Проверяет установку выросшего массива в Map и accessor-чтение.
    #[test]
    fn replace_with_grown_array_round_trip() {
        let mut map_buf = MapBuffer([0u8; 72]);
        let mut array_buf = ArrayBuffer([0u8; 104]);
        let map = Tagged::<Map>::from_heap_address(std::ptr::addr_of_mut!(map_buf.0) as usize);
        let array_base = std::ptr::addr_of_mut!(array_buf.0) as usize;
        let array = Tagged::<TransitionArray>::from_heap_address(array_base);
        // SAFETY: объекты внутри валидных выровненных буферов.
        unsafe {
            std::ptr::write((array_base + 8) as *mut u32, 7);
            set_number_of_transitions_of(array, 2);
            replace_transitions_of(map, array.unchecked_cast::<MaybeObject>());
            assert_eq!(transitions_of(map), array.unchecked_cast::<MaybeObject>());
            let accessor = TransitionsAccessor::from_map(map, Some(super::super::transitions_accessor::RawStrongKind::TransitionArray), false);
            assert_eq!(accessor.number_of_transitions(), 2);
        }
    }
}
