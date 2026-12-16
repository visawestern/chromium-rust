//! Сортировка и поиск с деталями для `TransitionArray` из
//! `transitions.cc` и `transitions-inl.h` эталона R0.
//!
//! Порядок записей: сначала имя (указатель уникального имени,
//! иначе хеш), затем вид свойства и атрибуты последнего
//! дескриптора целевой Map. Special-переходы (symbol-ключи
//! integrity/elements из корней) сортируются с деталями по
//! умолчанию Data/NONE без чтения дескрипторов цели. Accessor-
//! поиск по веткам WeakRef/Full повторяет SearchTransition
//! эталона; concurrent-доступ без mutex-слоя (однопоточный спайк).


use super::descriptor_array::get_details;
use super::map::number_of_own_descriptors;
use super::map_fields::instance_descriptors;
use super::property_details::{PropertyDetails, PropertyKind, NONE};
use super::tagged::{Map, MaybeObject, Name, Tagged, TransitionArray};
use super::tagged_field::{WriteBarrierHook, WriteBarrierMode};
use super::transition_array::{
    get_key_of, get_raw_target_of, number_of_transitions_of, set_key_of, set_raw_target_of,
    K_MAX_ELEMENTS_FOR_LINEAR_SEARCH,
};
pub use super::transition_array_search_details::*;

use super::transition_array_search::compare_names_of;
use super::transitions_accessor::get_target_from_raw;

/// Символы специальных переходов корней (ReadOnlyRoots-носитель без адресов).
#[derive(Debug, Clone, Copy)]
pub struct SpecialTransitionSymbols {
    nonextensible_symbol_: Tagged<Name>,
    sealed_symbol_: Tagged<Name>,
    frozen_symbol_: Tagged<Name>,
    elements_transition_symbol_: Tagged<Name>,
    strict_function_transition_symbol_: Tagged<Name>,
    detached_symbol_: Tagged<Name>,
}

impl SpecialTransitionSymbols {
    /// Создаёт носитель special-символов из значений вызывающего корневого слоя.
    ///
    /// Вход: шесть символов корней. Выход: носитель.
    /// Зависимости: нет. Побочные эффекты: нет.
    pub const fn new(
        nonextensible: Tagged<Name>,
        sealed: Tagged<Name>,
        frozen: Tagged<Name>,
        elements_transition: Tagged<Name>,
        strict_function_transition: Tagged<Name>,
        detached: Tagged<Name>,
    ) -> Self {
        SpecialTransitionSymbols {
            nonextensible_symbol_: nonextensible,
            sealed_symbol_: sealed,
            frozen_symbol_: frozen,
            elements_transition_symbol_: elements_transition,
            strict_function_transition_symbol_: strict_function_transition,
            detached_symbol_: detached,
        }
    }

    /// Special ли имя по указательному равенству с любым символом корней
    /// (IsSpecialTransition эталона; проверка Symbol-типа — слой вызывающего).
    ///
    /// Вход: `name`. Выход: признак special.
    /// Зависимости: нет. Побочные эффекты: нет.
    pub const fn is_special(&self, name: Tagged<Name>) -> bool {
        name.ptr() == self.nonextensible_symbol_.ptr()
            || name.ptr() == self.sealed_symbol_.ptr()
            || name.ptr() == self.frozen_symbol_.ptr()
            || name.ptr() == self.elements_transition_symbol_.ptr()
            || name.ptr() == self.strict_function_transition_symbol_.ptr()
            || name.ptr() == self.detached_symbol_.ptr()
    }
}

/// Сравнивает детали свойств: сначала вид, затем атрибуты
/// (CompareDetails эталона).
///
/// Вход: пары (kind, attributes). Выход: -1, 0 или 1.
/// Зависимости: нет. Побочные эффекты: нет.
pub fn compare_details_of(kind1: PropertyKind, attributes1: u32, kind2: PropertyKind, attributes2: u32) -> i32 {
    let kind_cmp = (kind1.value() as i32).cmp(&(kind2.value() as i32));
    if kind_cmp != core::cmp::Ordering::Equal {
        return if kind_cmp == core::cmp::Ordering::Less { -1 } else { 1 };
    }
    match attributes1.cmp(&attributes2) {
        core::cmp::Ordering::Less => -1,
        core::cmp::Ordering::Greater => 1,
        core::cmp::Ordering::Equal => 0,
    }
}

/// Параметры сравнения одного ключа перехода: имя, хеш, вид и атрибуты.
#[derive(Debug, Clone, Copy)]
pub struct KeyComparison {
    /// Имя ключа перехода.
    pub key: Tagged<Name>,
    /// Хеш имени.
    pub hash: u32,
    /// Вид свойства из деталей цели.
    pub kind: PropertyKind,
    /// Атрибуты свойства из деталей цели.
    pub attributes: u32,
}

/// Сравнивает ключи переходов целиком: имя по указателю/хешу,
/// затем детали (CompareKeys эталона).
///
/// Вход: `left`; `right`. Выход: -1, 0 или 1.
/// Зависимости: [`compare_names_of`], [`compare_details_of`]. Побочные эффекты: нет.
pub fn compare_keys_of(left: &KeyComparison, right: &KeyComparison) -> i32 {
    let name_cmp = compare_names_of(left.key, left.hash, right.key, right.hash);
    if name_cmp != 0 {
        return name_cmp;
    }
    compare_details_of(left.kind, left.attributes, right.kind, right.attributes)
}

/// Детали последней записи целевой Map с проверкой ключа
/// (GetTargetDetails эталона; DCHECK равенства ключа как assert).
///
/// Вход: `key`; `target`. Выход: PropertyDetails.
/// Зависимости: [`number_of_own_descriptors`], [`instance_descriptors`], [`get_details`].
/// Побочные эффекты: паника при несовпадении ключа.
///
/// # Safety
/// Объект обязан быть валидной целевой Map; требование безопасности.
pub unsafe fn target_details_of(key: Tagged<Name>, target: Tagged<Map>) -> PropertyDetails {
    // SAFETY: контракт функции — валидная целевая Map.
    unsafe {
        let count = number_of_own_descriptors(target);
        assert!(count >= 1, "целевая Map без дескрипторов");
        let descriptor = count - 1;
        let descriptors = instance_descriptors(target);
        assert_eq!(
            super::descriptor_array::get_key(descriptors, descriptor),
            key,
            "последний дескриптор цели не совпадает с ключом перехода"
        );
        get_details(descriptors, descriptor)
    }
}

/// Совпадает ли целевая Map с именем и деталями
/// (IsMatchingMap эталона для WeakRef-ветки).
///
/// Вход: `target`; `name`; `kind`; `attributes`. Выход: признак совпадения.
/// Зависимости: [`target_details_of`]. Побочные эффекты: нет.
///
/// # Safety
/// Объект обязан быть валидной целевой Map; требование безопасности.
pub unsafe fn is_matching_map_of(target: Tagged<Map>, name: Tagged<Name>, kind: PropertyKind, attributes: u32) -> bool {
    // SAFETY: контракт функции — валидная целевая Map.
    unsafe {
        target_details_of(name, target).has_kind_and_attributes(kind, attributes)
    }
}

/// Детали перехода для сортировки: special-ключи дают Data/NONE,
/// прочие читаются из целевой Map (шаг Sort эталона).
///
/// Вход: `key`; `raw_target`; `special`. Выход: (вид, атрибуты).
/// Зависимости: [`target_details_of`], [`get_target_from_raw`]. Побочные эффекты: нет.
///
/// # Safety
/// Объект обязан быть валидным TransitionArray; требование безопасности.
unsafe fn transition_details_of(
    key: Tagged<Name>,
    raw_target: Tagged<MaybeObject>,
    special: &SpecialTransitionSymbols,
) -> (PropertyKind, u32) {
    // SAFETY: контракт помощника — валидный TransitionArray.
    unsafe {
        if special.is_special(key) {
            (PropertyKind::Data, NONE)
        } else {
            let details = target_details_of(key, get_target_from_raw(raw_target));
            (details.kind(), details.attributes())
        }
    }
}

/// Полная DEBUG-проверка отсортированности с деталями
/// (IsSortedNoDuplicates в diagnostics/objects-debug.cc эталона):
/// массивы до 32 записей всегда истинны, далее строгий рост
/// CompareKeys по соседним записям и запрет дублей special-ключей.
///
/// Вход: `array`; `special`. Выход: признак корректного порядка.
/// Зависимости: [`transition_details_of`], [`compare_keys_of`]. Побочные эффекты: нет.
///
/// # Safety
/// Объект обязан быть валидным TransitionArray; требование безопасности.
pub unsafe fn is_sorted_no_duplicates_with_details_of(
    array: Tagged<TransitionArray>,
    special: &SpecialTransitionSymbols,
) -> bool {
    // SAFETY: контракт функции — валидный TransitionArray.
    unsafe {
        let length = number_of_transitions_of(array);
        if length <= K_MAX_ELEMENTS_FOR_LINEAR_SEARCH as i32 {
            return true;
        }
        let mut prev_key = Tagged::<Name>::default();
        let mut prev_hash: u32 = 0;
        let mut prev_kind = PropertyKind::Data;
        let mut prev_attributes: u32 = NONE;
        for i in 0..length {
            let key = get_key_of(array, i as u32);
            let hash = super::name::hash_of(key);
            let (kind, attributes) = transition_details_of(key, get_raw_target_of(array, i as u32), special);
            if special.is_special(key) && prev_key == key {
                return false;
            }
            let cmp = compare_keys_of(
                &KeyComparison {
                    key: prev_key,
                    hash: prev_hash,
                    kind: prev_kind,
                    attributes: prev_attributes,
                },
                &KeyComparison {
                    key,
                    hash,
                    kind,
                    attributes,
                },
            );
            if cmp >= 0 {
                return false;
            }
            prev_key = key;
            prev_hash = hash;
            prev_kind = kind;
            prev_attributes = attributes;
        }
        true
    }
}

/// Сортирует записи переходов insertion-sort по CompareKeys
/// (Sort эталона; без force массивы до 32 записей не трогаются).
///
/// Вход: `array`; `force`; `special`; `barrier`. Выход: нет.
/// Зависимости: [`transition_details_of`], [`compare_keys_of`].
/// Побочные эффекты: переписывает пары ключ/цель; паника при нарушении порядка после сортировки.
///
/// # Safety
/// Объект обязан быть валидным TransitionArray с валидными целями; требование безопасности.
pub unsafe fn sort_of<B: WriteBarrierHook>(
    array: Tagged<TransitionArray>,
    force: bool,
    special: &SpecialTransitionSymbols,
    barrier: &mut B,
) {
    // SAFETY: контракт функции — валидный TransitionArray.
    unsafe {
        let length = number_of_transitions_of(array);
        if !force && length <= K_MAX_ELEMENTS_FOR_LINEAR_SEARCH as i32 {
            return;
        }
        for i in 1..length {
            let key = get_key_of(array, i as u32);
            let target = get_raw_target_of(array, i as u32);
            let (kind, attributes) = transition_details_of(key, target, special);
            let hash = super::name::hash_of(key);
            let mut j = i - 1;
            while j >= 0 {
                let temp_key = get_key_of(array, j as u32);
                let temp_target = get_raw_target_of(array, j as u32);
                let (temp_kind, temp_attributes) = transition_details_of(temp_key, temp_target, special);
                let temp_hash = super::name::hash_of(temp_key);
                let cmp = compare_keys_of(
                    &KeyComparison {
                        key: temp_key,
                        hash: temp_hash,
                        kind: temp_kind,
                        attributes: temp_attributes,
                    },
                    &KeyComparison {
                        key,
                        hash,
                        kind,
                        attributes,
                    },
                );
                if cmp > 0 {
                    set_key_of(array, (j + 1) as u32, temp_key, WriteBarrierMode::UpdateWriteBarrier, barrier);
                    set_raw_target_of(array, (j + 1) as u32, temp_target);
                    j -= 1;
                } else {
                    break;
                }
            }
            set_key_of(array, (j + 1) as u32, key, WriteBarrierMode::UpdateWriteBarrier, barrier);
            set_raw_target_of(array, (j + 1) as u32, target);
        }
        assert!(
            is_sorted_no_duplicates_with_details_of(array, special),
            "TransitionArray не отсортирован после Sort"
        );
    }
}

#[cfg(test)]
mod tests {
    use super::super::descriptor_array::set_details as descriptor_set_details;
    use super::super::descriptor_array::set_key as descriptor_set_key;
    use super::super::map::set_number_of_own_descriptors;
    use super::super::map_fields::set_instance_descriptors;
    use super::super::name::{create_hash_field_value, HashFieldType};
    use super::super::property_details::{PropertyConstness, PropertyDetails, PropertyKind};
    use super::super::tagged::{DescriptorArray, Map, MaybeObject, Name, Tagged, TransitionArray};
    use super::super::tagged_field::{NoWriteBarrier, RecordingBarrier, WriteBarrierMode};
    use super::super::transition_array::set_number_of_transitions_of;
    use super::super::transition_array_sort::*;
    use super::super::transitions_accessor::TransitionsAccessor;

    /// Буферы фаз: имя (16), карта (72), дескрипторы (48), массив переходов (72).
    #[repr(align(8))]
    struct NameBuffer([u8; 16]);
    #[repr(align(8))]
    struct MapBuffer([u8; 72]);
    #[repr(align(8))]
    struct DescriptorBuffer([u8; 48]);
    #[repr(align(8))]
    struct ArrayBuffer([u8; 72]);

    /// Создаёт имя с заданным хешем в буфере вызывающего.
    ///
    /// Вход: `buf`; `hash`. Выход: имя.
    /// Зависимости: нет. Побочные эффекты: нет.
    fn make_name(buf: &mut NameBuffer, hash: u32) -> Tagged<Name> {
        let field = create_hash_field_value(hash, HashFieldType::Hash);
        buf.0[8..12].copy_from_slice(&field.to_le_bytes());
        Tagged::<Name>::from_heap_address(std::ptr::addr_of!(buf.0) as usize)
    }

    /// Создаёт целевую карту с одним дескриптором в буферах вызывающего.
    ///
    /// Вход: `map_buf`; `desc_buf`; `key`; `kind`; `attrs`. Выход: карта.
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
            descriptor_set_key(
                descriptors,
                0,
                key,
                WriteBarrierMode::SkipWriteBarrier,
                &mut NoWriteBarrier,
            );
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

    /// Проверяет сортировку, детали поиска и accessor-поиск по веткам.
    #[test]
    fn sort_and_search_with_details() {
        let mut k0_buf = NameBuffer([0u8; 16]);
        let mut k1_buf = NameBuffer([0u8; 16]);
        let k0 = make_name(&mut k0_buf, 5);
        let k1 = make_name(&mut k1_buf, 10);
        let mut map_a = MapBuffer([0u8; 72]);
        let mut desc_a = DescriptorBuffer([0u8; 48]);
        let mut map_b = MapBuffer([0u8; 72]);
        let mut desc_b = DescriptorBuffer([0u8; 48]);
        let mut map_c = MapBuffer([0u8; 72]);
        let mut desc_c = DescriptorBuffer([0u8; 48]);
        let mut array_buf = ArrayBuffer([0u8; 72]);
        let array_base = std::ptr::addr_of_mut!(array_buf.0) as usize;
        let array = Tagged::<TransitionArray>::from_heap_address(array_base);
        let mut barrier = RecordingBarrier::default();
        // SAFETY: все объекты внутри валидных буферов теста.
        unsafe {
            let target_k1_a = make_target(&mut map_a, &mut desc_a, k1, PropertyKind::Data, 2);
            let target_k0 = make_target(&mut map_b, &mut desc_b, k0, PropertyKind::Accessor, 0);
            let target_k1_b = make_target(&mut map_c, &mut desc_c, k1, PropertyKind::Data, 1);
            std::ptr::write((array_base + 8) as *mut u32, 9);
            set_number_of_transitions_of(array, 3);
            let raw = |target_map: Tagged<Map>| Tagged::<MaybeObject>::from_raw(target_map.ptr() | 0b10);
            sort_test_set(array, 0, k1, raw(target_k1_a), &mut barrier);
            sort_test_set(array, 1, k0, raw(target_k0), &mut barrier);
            sort_test_set(array, 2, k1, raw(target_k1_b), &mut barrier);
            // Без force малый массив не сортируется.
            let no_special = SpecialTransitionSymbols::new(k0, k0, k0, k0, k0, k0);
            sort_of(array, false, &no_special, &mut barrier);
            assert_eq!(get_key_at(array, 0), k1);
            // Force-сортировка по (хеш, вид, атрибуты).
            sort_of(array, true, &no_special, &mut barrier);
            assert_eq!(get_key_at(array, 0), k0);
            assert_eq!(get_key_at(array, 1), k1);
            assert_eq!(get_key_at(array, 2), k1);
            assert_eq!(get_target_strong_at(array, 1), target_k1_b);
            assert_eq!(get_target_strong_at(array, 2), target_k1_a);
            // Поиск с деталями внутри группы одного ключа.
            assert_eq!(search_of(array, PropertyKind::Data, k1, 1), (1, 1));
            assert_eq!(search_of(array, PropertyKind::Data, k1, 2), (2, 2));
            assert_eq!(search_of(array, PropertyKind::Data, k1, 3), (-1, 3));
            assert_eq!(search_of(array, PropertyKind::Accessor, k0, 0), (0, 0));
            assert_eq!(search_and_get_target_of(array, PropertyKind::Data, k1, 2), Some(target_k1_a));
            assert_eq!(search_and_get_target_of(array, PropertyKind::Data, k1, 7), None);
            assert!(is_matching_map_of(target_k1_b, k1, PropertyKind::Data, 1));
            assert!(!is_matching_map_of(target_k1_b, k1, PropertyKind::Data, 2));
            assert_eq!(target_details_of(k1, target_k1_b).kind(), PropertyKind::Data);
            assert_eq!(target_details_of(k1, target_k1_b).attributes(), 1);
            // Accessor-уровневый поиск полной ветки.
            let accessor = TransitionsAccessor::from_transition_array(array, false);
            assert_eq!(accessor.search_transition_of(k1, PropertyKind::Data, 2), target_k1_a);
            assert_eq!(accessor.search_transition_of(k1, PropertyKind::Data, 9).ptr(), 0);
            // Special-ключи сортируются без деталей цели (Data/NONE).
            let all_k1 = SpecialTransitionSymbols::new(k1, k1, k1, k1, k1, k1);
            assert!(all_k1.is_special(k1));
            assert!(!all_k1.is_special(k0));
            sort_of(array, true, &all_k1, &mut barrier);
            assert_eq!(get_key_at(array, 0), k0);
            assert_eq!(get_target_strong_at(array, 1), target_k1_b);
            assert_eq!(get_target_strong_at(array, 2), target_k1_a);
        }
    }

    /// Записывает пару ключ+цель перехода в фикстуре.
    ///
    /// Вход: `array`; `n`; `key`; `raw_target`; `barrier`. Выход: нет.
    /// Зависимости: нет. Побочные эффекты: записывает слоты.
    ///
    /// # Safety
    /// Объект обязан быть валидным TransitionArray; требование безопасности.
    unsafe fn sort_test_set(
        array: Tagged<TransitionArray>,
        n: u32,
        key: Tagged<Name>,
        raw_target: Tagged<MaybeObject>,
        barrier: &mut RecordingBarrier,
    ) {
        // SAFETY: контракт помощника — валидный массив теста.
        unsafe {
            super::super::transition_array::set_key_of(array, n, key, WriteBarrierMode::SkipWriteBarrier, barrier);
            super::super::transition_array::set_raw_target_of(array, n, raw_target);
        }
    }

    /// Читает ключ перехода фикстуры.
    ///
    /// Вход: `array`; `n`. Выход: ключ.
    /// Зависимости: нет. Побочные эффекты: нет.
    ///
    /// # Safety
    /// Объект обязан быть валидным TransitionArray; требование безопасности.
    unsafe fn get_key_at(array: Tagged<TransitionArray>, n: u32) -> Tagged<Name> {
        // SAFETY: контракт помощника — валидный массив теста.
        unsafe {
            super::super::transition_array::get_key_of(array, n)
        }
    }

    /// Читает strong-цель перехода фикстуры через нормализацию тега.
    ///
    /// Вход: `array`; `n`. Выход: целевая карта.
    /// Зависимости: нет. Побочные эффекты: нет.
    ///
    /// # Safety
    /// Объект обязан быть валидным TransitionArray; требование безопасности.
    unsafe fn get_target_strong_at(array: Tagged<TransitionArray>, n: u32) -> Tagged<Map> {
        // SAFETY: контракт помощника — валидный массив теста.
        unsafe {
            super::super::transitions_accessor::get_target_from_raw(super::super::transition_array::get_raw_target_of(array, n))
        }
    }
}
