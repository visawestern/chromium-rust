//! Вставка в существующий `TransitionArray`, компакция
//! prototype-кеша и замена transitions карты из
//! `transitions.cc` эталона R0 — чистые части InsertHelper без
//! фабричных аллокаций роста.
//!
//! InsertHelper оригинала при нехватке ёмкости или WeakRef/
//! Uninitialized encoding выделяет новый массив фабрикой;
//! здесь та же логика поиска/сдвига применяется только к
//! существующему полному массиву с результатом NeedsGrow для
//! фабричного слоя. CompactPrototypeTransitionArray уплотняет
//! WeakFixedArray кеша прямым сдвигом живых слабых ссылок.


use super::map_fields::{set_transitions_or_prototype_info, transitions_or_prototype_info};
use super::property_details::PropertyKind;
use super::tagged::{Map, MaybeObject, Name, Object, Tagged, TransitionArray, TransitionsOrPrototypeInfo, WeakFixedArray, K_HEAP_OBJECT_TAG};
use super::tagged_field::{WriteBarrierHook, WriteBarrierMode};
use super::transition_array::{
    capacity_of, get_key_of, get_raw_target_of, number_of_prototype_transitions_of, number_of_transitions_of,
    set_key_of, set_number_of_prototype_transitions_of, set_number_of_transitions_of, set_raw_target_of,
    K_TA_NOT_FOUND,
};
use super::transition_array_search::search_name_of;
use super::transition_array_sort::{search_of, sort_of, SpecialTransitionSymbols};
use super::transitions_accessor::Encoding;

/// Потолок числа переходов (`kMaxNumberOfTransitions` в transitions.h).
pub const K_MAX_NUMBER_OF_TRANSITIONS: i32 = 1536;

/// Итог вставки перехода в существующий массив.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum InsertOutcome {
    /// Новая запись вставлена по индексу.
    Inserted { index: i32 },
    /// Существующая запись заменена по индексу.
    Replaced { index: i32 },
    /// Ёмкости не хватает — нужен рост фабричного слоя.
    NeedsGrow { insertion_index: i32 },
}

/// План EnsureHasFullTransitionArray без аллокации фабрики.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum EnsureFullPlan {
    /// Массив уже полный.
    AlreadyFull,
    /// Создать пустой массив (0 переходов).
    CreateEmpty,
    /// Создать массив с единственным simple-переходом.
    CreateWithSimple,
}

/// План перевода accessor в полный массив по encoding
/// (числовая ветка EnsureHasFullTransitionArray эталона).
///
/// Вход: `encoding`. Выход: план фабричного слоя.
/// Зависимости: нет. Побочные эффекты: нет.
pub const fn ensure_full_plan_of(encoding: Encoding) -> EnsureFullPlan {
    match encoding {
        Encoding::FullTransitionArray => EnsureFullPlan::AlreadyFull,
        Encoding::Uninitialized | Encoding::MigrationTarget => EnsureFullPlan::CreateEmpty,
        Encoding::WeakRef
        | Encoding::PrototypeInfo
        | Encoding::PrototypeSharedClosureInfo => EnsureFullPlan::CreateWithSimple,
    }
}

/// Вставляет переход в существующий полный массив либо заменяет цель
/// найденной записи (чистая часть InsertHelper эталона).
///
/// Вход: `array`; `key`; `raw_target` слабая ссылка; `kind`; `attributes`;
/// `special`; `barrier`. Выход: InsertOutcome.
/// Зависимости: [`search_of`], [`sort_of`].
/// Побочные эффекты: записывает слоты; паника сверх kMaxNumberOfTransitions.
///
/// # Safety
/// Объект обязан быть валидным TransitionArray; требование безопасности.
pub unsafe fn insert_transition_into_existing<B: WriteBarrierHook>(
    array: Tagged<TransitionArray>,
    key: Tagged<Name>,
    raw_target: Tagged<MaybeObject>,
    kind: PropertyKind,
    attributes: u32,
    special: &SpecialTransitionSymbols,
    barrier: &mut B,
) -> InsertOutcome {
    // SAFETY: контракт функции — валидный TransitionArray.
    unsafe {
        let (found, insertion) = if special.is_special(key) {
            search_name_of(array, key, false)
        } else {
            search_of(array, kind, key, attributes)
        };
        if found != K_TA_NOT_FOUND {
            set_raw_target_of(array, found as u32, raw_target);
            return InsertOutcome::Replaced { index: found };
        }
        let number_of_transitions = number_of_transitions_of(array);
        let new_nof = number_of_transitions + 1;
        assert!(new_nof <= K_MAX_NUMBER_OF_TRANSITIONS, "число переходов сверх kMaxNumberOfTransitions");
        assert!(
            insertion >= 0 && insertion <= number_of_transitions,
            "индекс вставки вне счётчика переходов"
        );
        if new_nof as u32 > capacity_of(array) {
            return InsertOutcome::NeedsGrow { insertion_index: insertion };
        }
        set_number_of_transitions_of(array, new_nof);
        let mut i = number_of_transitions;
        while i > insertion {
            set_key_of(array, i as u32, get_key_of(array, (i - 1) as u32), WriteBarrierMode::UpdateWriteBarrier, barrier);
            set_raw_target_of(array, i as u32, get_raw_target_of(array, (i - 1) as u32));
            i -= 1;
        }
        set_key_of(array, insertion as u32, key, WriteBarrierMode::UpdateWriteBarrier, barrier);
        set_raw_target_of(array, insertion as u32, raw_target);
        if new_nof == 33 {
            sort_of(array, false, special, barrier);
        }
        InsertOutcome::Inserted { index: insertion }
    }
}

/// Адрес объекта без тега по тегированному значению.
///
/// Вход: `ptr`. Выход: адрес в куче. Зависимости: нет. Побочные эффекты: нет.
const fn untagged(ptr: usize) -> usize {
    ptr.wrapping_sub(K_HEAP_OBJECT_TAG)
}

/// Уплотняет prototype-кеш прямым сдвигом живых слабых ссылок
/// (CompactPrototypeTransitionArray эталона; undefined предоставляет
/// слой корней для заполнения хвоста, cleared — адрес 0).
///
/// Вход: `proto`; `undefined`. Выход: признак изменения.
/// Зависимости: [`number_of_prototype_transitions_of`], [`set_number_of_prototype_transitions_of`].
/// Побочные эффекты: переписывает слоты кеша.
///
/// # Safety
/// Объект обязан быть валидным WeakFixedArray prototype-кеша; требование безопасности.
pub unsafe fn compact_prototype_transition_array(proto: Tagged<WeakFixedArray>, undefined: Tagged<Object>) -> bool {
    // SAFETY: контракт функции — валидный WeakFixedArray кеша.
    unsafe {
        let number_of_transitions = number_of_prototype_transitions_of(proto);
        if number_of_transitions == 0 {
            return false;
        }
        let base = untagged(proto.ptr());
        let slot_ptr = |index: u32| (base + 16 + (1 + index) as usize * 8) as *mut usize;
        let mut new_number: u32 = 0;
        for i in 0..number_of_transitions {
            let target = std::ptr::read(slot_ptr(i));
            if target != 0 {
                if new_number != i {
                    std::ptr::write(slot_ptr(new_number), target);
                }
                new_number += 1;
            }
        }
        for i in new_number..number_of_transitions {
            std::ptr::write(slot_ptr(i), undefined.ptr());
        }
        if number_of_transitions != new_number {
            set_number_of_prototype_transitions_of(proto, new_number);
        }
        new_number < number_of_transitions
    }
}

/// Читает transitions карты как MaybeObject
/// (raw_transitions эталона; acquire-вариант map-поля относится к Map-слою).
///
/// Вход: `map`. Выход: сырое значение transitions.
/// Зависимости: [`transitions_or_prototype_info`]. Побочные эффекты: нет.
///
/// # Safety
/// Объект обязан быть валидным Map; требование безопасности.
pub unsafe fn transitions_of(map: Tagged<Map>) -> Tagged<MaybeObject> {
    // SAFETY: контракт функции — валидный Map.
    unsafe {
        transitions_or_prototype_info(map).unchecked_cast::<MaybeObject>()
    }
}

/// Заменяет transitions карты (ReplaceTransitions эталона;
/// plain-запись map-поля, release-семантика — слой Map-полей).
///
/// Вход: `map`; `raw`. Выход: нет.
/// Зависимости: [`set_transitions_or_prototype_info`]. Побочные эффекты: записывает слот карты.
///
/// # Safety
/// Объект обязан быть валидным изменяемым Map; требование безопасности.
pub unsafe fn replace_transitions_of(map: Tagged<Map>, raw: Tagged<MaybeObject>) {
    // SAFETY: контракт функции — валидный изменяемый Map.
    unsafe {
        set_transitions_or_prototype_info(map, raw.unchecked_cast::<TransitionsOrPrototypeInfo>());
    }
}

#[cfg(test)]
mod tests {
    use super::super::descriptor_array::{set_details as descriptor_set_details, set_key as descriptor_set_key};
    use super::super::map::set_number_of_own_descriptors;
    use super::super::map_fields::set_instance_descriptors;
    use super::super::name::{create_hash_field_value, HashFieldType};
    use super::super::property_details::{PropertyConstness, PropertyDetails, PropertyKind};
    use super::super::tagged::{DescriptorArray, Map, MaybeObject, Name, Object, Tagged, TransitionArray, WeakFixedArray};
    use super::super::tagged_field::{NoWriteBarrier, RecordingBarrier, WriteBarrierMode};
    use super::super::transition_array::{
        get_raw_target_of, number_of_transitions_of, set_key_of, set_number_of_transitions_of,
        set_raw_target_of,
    };
    use super::super::transition_array_insert::*;
    use super::super::transitions_accessor::Encoding;

    /// Буферы фаз: имя (16), карта (72), дескрипторы (48), массив переходов (72), слабый массив (48).
    #[repr(align(8))]
    struct NameBuffer([u8; 16]);
    #[repr(align(8))]
    struct MapBuffer([u8; 72]);
    #[repr(align(8))]
    struct DescriptorBuffer([u8; 48]);
    #[repr(align(8))]
    struct ArrayBuffer([u8; 72]);
    #[repr(align(8))]
    struct WeakBuffer([u8; 48]);

    /// Создаёт имя с заданным хешем.
    ///
    /// Вход: `buf`; `hash`. Выход: имя.
    /// Зависимости: нет. Побочные эффекты: нет.
    fn make_name(buf: &mut NameBuffer, hash: u32) -> Tagged<Name> {
        let field = create_hash_field_value(hash, HashFieldType::Hash);
        buf.0[8..12].copy_from_slice(&field.to_le_bytes());
        Tagged::<Name>::from_heap_address(std::ptr::addr_of!(buf.0) as usize)
    }

    /// Создаёт целевую карту с одним дескриптором.
    ///
    /// Вход: буферы и параметры дескриптора. Выход: карта.
    /// Зависимости: нет. Побочные эффекты: нет.
    ///
    /// # Safety
    /// Буферы обязаны быть валидными выровненными объектами; требование безопасности.
    unsafe fn make_target(
        map_buf: &mut MapBuffer,
        desc_buf: &mut DescriptorBuffer,
        key: Tagged<Name>,
        kind: PropertyKind,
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
                PropertyDetails::for_dictionary(kind, attrs, PropertyConstness::Mutable, 0),
                WriteBarrierMode::SkipWriteBarrier,
                &mut NoWriteBarrier,
            );
            set_instance_descriptors(map, descriptors);
            set_number_of_own_descriptors(map, 1);
            map
        }
    }

    /// Проверяет вставку в существующий массив, замену и NeedsGrow.
    #[test]
    fn insert_into_existing_array_paths() {
        assert_eq!(K_MAX_NUMBER_OF_TRANSITIONS, 1536);
        let mut ka_buf = NameBuffer([0u8; 16]);
        let mut kb_buf = NameBuffer([0u8; 16]);
        let ka = make_name(&mut ka_buf, 10);
        let kb = make_name(&mut kb_buf, 20);
        let mut map_a = MapBuffer([0u8; 72]);
        let mut desc_a = DescriptorBuffer([0u8; 48]);
        let mut map_a2 = MapBuffer([0u8; 72]);
        let mut desc_a2 = DescriptorBuffer([0u8; 48]);
        let mut map_b = MapBuffer([0u8; 72]);
        let mut desc_b = DescriptorBuffer([0u8; 48]);
        let mut array_buf = ArrayBuffer([0u8; 72]);
        let array_base = std::ptr::addr_of_mut!(array_buf.0) as usize;
        let array = Tagged::<TransitionArray>::from_heap_address(array_base);
        let mut barrier = RecordingBarrier::default();
        let no_special = super::super::transition_array_sort::SpecialTransitionSymbols::new(ka, ka, ka, ka, ka, ka);
        // SAFETY: все объекты внутри валидных буферов теста.
        unsafe {
            let target_a = make_target(&mut map_a, &mut desc_a, ka, PropertyKind::Data, 1);
            let target_a2 = make_target(&mut map_a2, &mut desc_a2, ka, PropertyKind::Data, 1);
            let target_b = make_target(&mut map_b, &mut desc_b, kb, PropertyKind::Data, 2);
            std::ptr::write((array_base + 8) as *mut u32, 7);
            set_number_of_transitions_of(array, 1);
            let raw_a = Tagged::<MaybeObject>::from_raw(target_a.ptr() | 0b10);
            set_key_of(array, 0, ka, WriteBarrierMode::SkipWriteBarrier, &mut NoWriteBarrier);
            set_raw_target_of(array, 0, raw_a);
            // Вставка второго перехода в существующую ёмкость.
            let raw_b = Tagged::<MaybeObject>::from_raw(target_b.ptr() | 0b10);
            assert_eq!(
                insert_transition_into_existing(array, kb, raw_b, PropertyKind::Data, 2, &no_special, &mut barrier),
                InsertOutcome::Inserted { index: 1 }
            );
            assert_eq!(number_of_transitions_of(array), 2);
            assert_eq!(
                super::super::transitions_accessor::get_target_from_raw(get_raw_target_of(array, 1)),
                target_b
            );
            // Повторная вставка того же ключа/деталей заменяет цель.
            let raw_a2 = Tagged::<MaybeObject>::from_raw(target_a2.ptr() | 0b10);
            assert_eq!(
                insert_transition_into_existing(array, ka, raw_a2, PropertyKind::Data, 1, &no_special, &mut barrier),
                InsertOutcome::Replaced { index: 0 }
            );
            assert_eq!(
                super::super::transitions_accessor::get_target_from_raw(get_raw_target_of(array, 0)),
                target_a2
            );
            assert_eq!(number_of_transitions_of(array), 2);
            // Ёмкость исчерпана: нужен рост фабричного слоя.
            let mut kc_buf = NameBuffer([0u8; 16]);
            let kc = make_name(&mut kc_buf, 30);
            assert_eq!(
                insert_transition_into_existing(array, kc, raw_a2, PropertyKind::Data, 0, &no_special, &mut barrier),
                InsertOutcome::NeedsGrow { insertion_index: 2 }
            );
            assert_eq!(number_of_transitions_of(array), 2);
            let _ = get_raw_target_of(array, 0);
        }
    }

    /// Проверяет компакцию prototype-кэша и план EnsureFull.
    #[test]
    fn compact_prototype_cache_and_ensure_plan() {
        let mut weak_buf = WeakBuffer([0u8; 48]);
        let weak_base = std::ptr::addr_of_mut!(weak_buf.0) as usize;
        let proto = Tagged::<WeakFixedArray>::from_heap_address(weak_base);
        let undefined = Tagged::<Object>::from_raw(0x2701);
        // SAFETY: объект внутри валидного выровненного буфера.
        unsafe {
            std::ptr::write((weak_base + 8) as *mut u32, 5);
            super::super::transition_array::set_number_of_prototype_transitions_of(proto, 4);
            let slot = |i: u32| (weak_base + 16 + (1 + i) as usize * 8) as *mut usize;
            std::ptr::write(slot(0), 0x2703usize);
            std::ptr::write(slot(1), 0usize);
            std::ptr::write(slot(2), 0x2705usize);
            std::ptr::write(slot(3), 0usize);
            assert!(compact_prototype_transition_array(proto, undefined));
            assert_eq!(super::super::transition_array::number_of_prototype_transitions_of(proto), 2);
            assert_eq!(std::ptr::read(slot(0) as *const usize), 0x2703);
            assert_eq!(std::ptr::read(slot(1) as *const usize), 0x2705);
            assert_eq!(std::ptr::read(slot(2) as *const usize), undefined.ptr());
            assert_eq!(std::ptr::read(slot(3) as *const usize), undefined.ptr());
            assert!(!compact_prototype_transition_array(proto, undefined));
            // Пустой кеш не компактится.
            let mut empty_buf = WeakBuffer([0u8; 48]);
            let empty_base = std::ptr::addr_of_mut!(empty_buf.0) as usize;
            let empty = Tagged::<WeakFixedArray>::from_heap_address(empty_base);
            std::ptr::write((empty_base + 8) as *mut u32, 1);
            assert!(!compact_prototype_transition_array(empty, undefined));
        }
        assert_eq!(ensure_full_plan_of(Encoding::FullTransitionArray), EnsureFullPlan::AlreadyFull);
        assert_eq!(ensure_full_plan_of(Encoding::Uninitialized), EnsureFullPlan::CreateEmpty);
        assert_eq!(ensure_full_plan_of(Encoding::MigrationTarget), EnsureFullPlan::CreateEmpty);
        assert_eq!(ensure_full_plan_of(Encoding::WeakRef), EnsureFullPlan::CreateWithSimple);
        assert_eq!(ensure_full_plan_of(Encoding::PrototypeInfo), EnsureFullPlan::CreateWithSimple);
    }

    /// Проверяет запись transitions в Map и чтение обратно.
    #[test]
    fn replace_transitions_round_trip() {
        let mut map_buf = MapBuffer([0u8; 72]);
        let map = Tagged::<Map>::from_heap_address(std::ptr::addr_of_mut!(map_buf.0) as usize);
        let raw = Tagged::<MaybeObject>::from_raw(0x2803);
        // SAFETY: карта внутри валидного выровненного буфера.
        unsafe {
            replace_transitions_of(map, raw);
            assert_eq!(transitions_of(map), raw);
        }
    }
}
