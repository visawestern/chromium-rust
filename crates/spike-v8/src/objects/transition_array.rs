//! Порт `TransitionArray` из `transitions.h` и `transitions-inl.h`
//! эталона R0 для 64-битной цели, поверх базы WeakFixedArray
//! (FixedArrayBase-раскладка: length u32 @8, padding @12, заголовок
//! 16 байт, элементы с @16).
//!
//! Формат полного массива: [0] prototype transitions (Smi 0 или
//! WeakFixedArray), [1] side-step transitions, [2] число переходов
//! (Smi), далее парами ключ (strong, Name) и цель (weak, Map) со
//! сдвигом первой записи 3 и шагом 2. Prototype-кэш: [0] finger-
//! счётчик числа записей WeakFixedArray, далее целевые Maps.
//! Поиск по именам, сортировка и TransitionsAccessor-транзишены
//! Map требуют хешей/дескрипторов и относятся к следующим слоям.


pub use super::transition_array_search::*;
pub use super::transition_array_sort::*;

use super::smi::from_int;
use super::tagged::{HeapObject, Map, MaybeObject, Name, Object, Smi, Tagged, TransitionArray, WeakFixedArray, K_HEAP_OBJECT_TAG};
use super::tagged_field::{WriteBarrierHook, WriteBarrierMode};
use super::tagged_member::TaggedMember;

/// Индекс prototype transitions в TransitionArray.
pub const K_TA_PROTOTYPE_TRANSITIONS_INDEX: u32 = 0;
/// Индекс side-step transitions в TransitionArray.
pub const K_TA_SIDE_STEP_TRANSITIONS_INDEX: u32 = 1;
/// Индекс счётчика переходов в TransitionArray.
pub const K_TA_TRANSITION_LENGTH_INDEX: u32 = 2;
/// Индекс первого элемента записей переходов.
pub const K_TA_FIRST_INDEX: u32 = 3;
/// Смещение ключа внутри записи перехода.
pub const K_TA_ENTRY_KEY_INDEX: u32 = 0;
/// Смещение цели внутри записи перехода.
pub const K_TA_ENTRY_TARGET_INDEX: u32 = 1;
/// Размер записи перехода в элементах.
pub const K_TA_ENTRY_SIZE: u32 = 2;
/// Сентинел «не найдено» для поиска (kNotFound в эталоне).
pub const K_TA_NOT_FOUND: i32 = -1;
/// Порог линейного поиска для малых массивов (kMaxElementsForLinearSearch).
pub const K_MAX_ELEMENTS_FOR_LINEAR_SEARCH: u32 = 32;
/// Размер заголовка prototype-кэша (finger-счётчик в слоте 0).
pub const K_PROTO_TRANSITION_HEADER_SIZE: u32 = 1;
/// Максимум кешируемых prototype-переходов (kMaxCachedPrototypeTransitions).
pub const K_MAX_CACHED_PROTOTYPE_TRANSITIONS: u32 = 256;
/// Смещение счётчика записей внутри prototype-кэша
/// (kProtoTransitionNumberOfEntriesOffset в эталоне).
pub const K_PROTO_TRANSITION_NUMBER_OF_ENTRIES_OFFSET: u32 = 0;

/// Индекс ключа перехода по его номеру (ToKeyIndex эталона).
///
/// Вход: `transition_number`. Выход: индекс элемента. Зависимости: нет. Побочные эффекты: нет.
pub const fn to_key_index(transition_number: u32) -> u32 {
    K_TA_FIRST_INDEX + transition_number * K_TA_ENTRY_SIZE + K_TA_ENTRY_KEY_INDEX
}

/// Индекс цели перехода по его номеру (ToTargetIndex эталона).
///
/// Вход: `transition_number`. Выход: индекс элемента. Зависимости: нет. Побочные эффекты: нет.
pub const fn to_target_index(transition_number: u32) -> u32 {
    K_TA_FIRST_INDEX + transition_number * K_TA_ENTRY_SIZE + K_TA_ENTRY_TARGET_INDEX
}

/// Длина массива для заданного числа переходов (LengthFor эталона).
///
/// Вход: `number_of_transitions`. Выход: длина в элементах. Зависимости: нет. Побочные эффекты: нет.
pub const fn length_for_transitions(number_of_transitions: u32) -> u32 {
    to_key_index(number_of_transitions)
}

/// Адрес объекта без тега по тегированному значению.
///
/// Вход: `ptr`. Выход: адрес в куче. Зависимости: нет. Побочные эффекты: нет.
const fn untagged(ptr: usize) -> usize {
    ptr.wrapping_sub(K_HEAP_OBJECT_TAG)
}

/// Длина WeakFixedArray-базы (ulength: u32 @8).
///
/// Вход: `array`. Выход: число элементов.
/// Зависимости: [`untagged`]. Побочные эффекты: нет.
///
/// # Safety
/// Объект обязан быть валидным TransitionArray; требование безопасности.
pub unsafe fn array_length_of(array: Tagged<TransitionArray>) -> u32 {
    // SAFETY: контракт функции — валидный TransitionArray.
    unsafe {
        std::ptr::read((untagged(array.ptr()) + 8) as *const u32)
    }
}

/// Ссылка на элементный слот с проверкой индекса против длины массива.
///
/// Вход: `array`; `index` меньше длины. Выход: ссылка на слот.
/// Зависимости: [`array_length_of`]. Побочные эффекты: паника вне длины.
///
/// # Safety
/// Объект обязан быть валидным TransitionArray; требование безопасности.
unsafe fn element_member<'a>(array: Tagged<TransitionArray>, index: u32) -> &'a TaggedMember<Object> {
    // SAFETY: контракт помощника — валидный TransitionArray.
    unsafe {
        assert!(index < array_length_of(array), "индекс элемента TransitionArray вне длины");
        &*((untagged(array.ptr()) + 16 + index as usize * 8) as *const TaggedMember<Object>)
    }
}

/// Число переходов: Smi в индексе 2 при длине не меньше 3, иначе ноль
/// (number_of_transitions эталона).
///
/// Вход: `array`. Выход: число переходов.
/// Зависимости: [`array_length_of`], [`element_member`]. Побочные эффекты: нет.
///
/// # Safety
/// Объект обязан быть валидным TransitionArray; требование безопасности.
pub unsafe fn number_of_transitions_of(array: Tagged<TransitionArray>) -> i32 {
    // SAFETY: контракт функции — валидный TransitionArray.
    unsafe {
        if array_length_of(array) < K_TA_FIRST_INDEX {
            return 0;
        }
        let transitions = element_member(array, K_TA_TRANSITION_LENGTH_INDEX).load().unchecked_cast::<Smi>().value();
        assert!(transitions >= 0, "число переходов отрицательно");
        transitions
    }
}

/// Ёмкость массива в переходах: (length − 3) / 2 при длине больше 3
/// (Capacity эталона).
///
/// Вход: `array`. Выход: ёмкость. Зависимости: [`array_length_of`]. Побочные эффекты: нет.
///
/// # Safety
/// Объект обязан быть валидным TransitionArray; требование безопасности.
pub unsafe fn capacity_of(array: Tagged<TransitionArray>) -> u32 {
    // SAFETY: контракт функции — валидный TransitionArray.
    unsafe {
        let len = array_length_of(array);
        if len <= K_TA_FIRST_INDEX {
            0
        } else {
            (len - K_TA_FIRST_INDEX) / K_TA_ENTRY_SIZE
        }
    }
}

/// Записывает число переходов (SetNumberOfTransitions эталона с
/// проверкой ёмкости; Smi-запись без барьера).
///
/// Вход: `array`; `value` не больше ёмкости. Выход: нет.
/// Зависимости: [`capacity_of`], [`element_member`]. Побочные эффекты: записывает слот; паника сверх ёмкости.
///
/// # Safety
/// Объект обязан быть валидным изменяемым TransitionArray; требование безопасности.
pub unsafe fn set_number_of_transitions_of(array: Tagged<TransitionArray>, value: i32) {
    // SAFETY: контракт функции — валидный изменяемый TransitionArray.
    unsafe {
        assert!(value >= 0, "число переходов отрицательно");
        assert!(value as u32 <= capacity_of(array), "число переходов сверх ёмкости");
        element_member(array, K_TA_TRANSITION_LENGTH_INDEX)
            .store_no_write_barrier(from_int(value).unchecked_cast::<Object>());
    }
}

/// Проверяет номер перехода против счётчика (DCHECK оригинала как assert).
///
/// Вход: `array`; `n`. Выход: нет.
/// Зависимости: [`number_of_transitions_of`]. Побочные эффекты: паника вне счётчика.
///
/// # Safety
/// Объект обязан быть валидным TransitionArray; требование безопасности.
unsafe fn assert_transition_in_bounds(array: Tagged<TransitionArray>, n: u32) {
    // SAFETY: контракт помощника — валидный TransitionArray.
    unsafe {
        assert!(n < number_of_transitions_of(array) as u32, "номер перехода вне счётчика");
    }
}

/// Ключ перехода strong-загрузкой с приведением к Name (GetKey эталона).
///
/// Вход: `array`; `n` меньше числа переходов. Выход: имя ключа.
/// Зависимости: [`assert_transition_in_bounds`], [`element_member`]. Побочные эффекты: паника вне счётчика.
///
/// # Safety
/// Объект обязан быть валидным TransitionArray; требование безопасности.
pub unsafe fn get_key_of(array: Tagged<TransitionArray>, n: u32) -> Tagged<Name> {
    // SAFETY: контракт функции — валидный TransitionArray.
    unsafe {
        assert_transition_in_bounds(array, n);
        element_member(array, to_key_index(n)).load().unchecked_cast::<Name>()
    }
}

/// Записывает ключ перехода с барьером (SetKey эталона).
///
/// Вход: `array`; `n` меньше числа переходов; `value`; `mode`; `barrier`. Выход: нет.
/// Зависимости: [`assert_transition_in_bounds`], [`element_member`].
/// Побочные эффекты: записывает слот и вызывает барьер; паника вне счётчика.
///
/// # Safety
/// Объект обязан быть валидным TransitionArray; требование безопасности.
pub unsafe fn set_key_of<B: WriteBarrierHook>(
    array: Tagged<TransitionArray>,
    n: u32,
    value: Tagged<Name>,
    mode: WriteBarrierMode,
    barrier: &mut B,
) {
    // SAFETY: контракт функции — валидный TransitionArray.
    unsafe {
        assert_transition_in_bounds(array, n);
        element_member(array, to_key_index(n))
            .store_with_barrier(array.unchecked_cast::<HeapObject>(), value.unchecked_cast::<Object>(), mode, barrier);
    }
}

/// Сырая цель перехода как MaybeObject (GetRawTarget эталона).
///
/// Вход: `array`; `n` меньше числа переходов. Выход: сырая цель.
/// Зависимости: [`assert_transition_in_bounds`], [`element_member`]. Побочные эффекты: паника вне счётчика.
///
/// # Safety
/// Объект обязан быть валидным TransitionArray; требование безопасности.
pub unsafe fn get_raw_target_of(array: Tagged<TransitionArray>, n: u32) -> Tagged<MaybeObject> {
    // SAFETY: контракт функции — валидный TransitionArray.
    unsafe {
        assert_transition_in_bounds(array, n);
        element_member(array, to_target_index(n)).load().unchecked_cast::<MaybeObject>()
    }
}

/// Цель перехода приведением к Map (GetTarget эталона; weak-семантика
/// MaybeObject-слоя в порте — те же биты без проверки cleared-пути).
///
/// Вход: `array`; `n` меньше числа переходов. Выход: целевая Map.
/// Зависимости: [`get_raw_target_of`]. Побочные эффекты: паника вне счётчика.
///
/// # Safety
/// Слот обязан содержать живую слабую Map; требование безопасности.
pub unsafe fn get_target_of(array: Tagged<TransitionArray>, n: u32) -> Tagged<Map> {
    // SAFETY: контракт функции — валидный TransitionArray с живой целью.
    unsafe {
        get_raw_target_of(array, n).unchecked_cast::<Map>()
    }
}

/// Записывает сырую цель перехода (SetRawTarget эталона с проверками:
/// значение обязано быть слабой неочищенной ссылкой — младшие биты 11).
///
/// Вход: `array`; `n` меньше числа переходов; `value` слабая ссылка. Выход: нет.
/// Зависимости: [`assert_transition_in_bounds`], [`element_member`].
/// Побочные эффекты: записывает слот без барьера (weak-запись эталона); паника при сильной ссылке.
///
/// # Safety
/// Объект обязан быть валидным TransitionArray; требование безопасности.
pub unsafe fn set_raw_target_of(array: Tagged<TransitionArray>, n: u32, value: Tagged<MaybeObject>) {
    // SAFETY: контракт функции — валидный TransitionArray.
    unsafe {
        assert_transition_in_bounds(array, n);
        assert!(
            value.ptr() != 0 && (value.ptr() & 0b11) == 0b11,
            "цель перехода обязана быть слабой неочищенной ссылкой"
        );
        element_member(array, to_target_index(n)).store_no_write_barrier(value.unchecked_cast::<Object>());
    }
}

/// Записывает пару ключ+цель перехода (Set эталона; приватный в оригинале,
/// здесь аллокационная запись фабричного слоя).
///
/// Вход: `array`; `n` меньше числа переходов; `key`; `target`. Выход: нет.
/// Зависимости: [`set_key_of`], [`set_raw_target_of`]. Побочные эффекты: записывает оба слота.
///
/// # Safety
/// Объект обязан быть валидным TransitionArray; требование безопасности.
pub unsafe fn set_transition_of(array: Tagged<TransitionArray>, n: u32, key: Tagged<Name>, target: Tagged<MaybeObject>) {
    // SAFETY: контракт функции — валидный TransitionArray.
    unsafe {
        assert_transition_in_bounds(array, n);
        element_member(array, to_key_index(n)).store_no_write_barrier(key.unchecked_cast::<Object>());
        set_raw_target_of(array, n, target);
    }
}

/// Адрес слота ключа перехода (GetKeySlot эталона: HeapObjectSlot как адрес).
///
/// Вход: `array`; `n` меньше числа переходов. Выход: адрес слота.
/// Зависимости: [`assert_transition_in_bounds`]. Побочные эффекты: паника вне счётчика.
///
/// # Safety
/// Объект обязан быть валидным TransitionArray; требование безопасности.
pub unsafe fn key_slot_address_of(array: Tagged<TransitionArray>, n: u32) -> usize {
    // SAFETY: контракт функции — валидный TransitionArray.
    unsafe {
        assert_transition_in_bounds(array, n);
        untagged(array.ptr()) + 16 + to_key_index(n) as usize * 8
    }
}

/// Адрес слота цели перехода (GetTargetSlot эталона).
///
/// Вход: `array`; `n` меньше числа переходов. Выход: адрес слота.
/// Зависимости: [`assert_transition_in_bounds`]. Побочные эффекты: паника вне счётчика.
///
/// # Safety
/// Объект обязан быть валидным TransitionArray; требование безопасности.
pub unsafe fn target_slot_address_of(array: Tagged<TransitionArray>, n: u32) -> usize {
    // SAFETY: контракт функции — валидный TransitionArray.
    unsafe {
        assert_transition_in_bounds(array, n);
        untagged(array.ptr()) + 16 + to_target_index(n) as usize * 8
    }
}

/// Есть ли prototype transitions: слот 0 не Smi-нуль (acquire в эталоне).
///
/// Вход: `array`. Выход: признак наличия.
/// Зависимости: [`element_member`]. Побочные эффекты: нет.
///
/// # Safety
/// Объект обязан быть валидным TransitionArray; требование безопасности.
pub unsafe fn has_prototype_transitions(array: Tagged<TransitionArray>) -> bool {
    // SAFETY: контракт функции — валидный TransitionArray.
    unsafe {
        element_member(array, K_TA_PROTOTYPE_TRANSITIONS_INDEX).acquire_load().ptr() != 0
    }
}

/// Prototype transitions массив с проверкой наличия (GetPrototypeTransitions эталона).
///
/// Вход: `array`. Выход: WeakFixedArray prototype-кеша.
/// Зависимости: [`has_prototype_transitions`], [`element_member`]. Побочные эффекты: паника без кеша.
///
/// # Safety
/// Объект обязан быть валидным TransitionArray; требование безопасности.
pub unsafe fn prototype_transitions_of(array: Tagged<TransitionArray>) -> Tagged<WeakFixedArray> {
    // SAFETY: контракт функции — валидный TransitionArray.
    unsafe {
        assert!(has_prototype_transitions(array), "prototype transitions отсутствуют");
        element_member(array, K_TA_PROTOTYPE_TRANSITIONS_INDEX).acquire_load().unchecked_cast::<WeakFixedArray>()
    }
}

/// Записывает prototype transitions release-записью с барьером
/// (SetPrototypeTransitions эталона).
///
/// Вход: `array`; `value`; `mode`; `barrier`. Выход: нет.
/// Зависимости: [`element_member`]. Побочные эффекты: записывает слот и вызывает барьер.
///
/// # Safety
/// Объект обязан быть валидным TransitionArray; требование безопасности.
pub unsafe fn set_prototype_transitions_of<B: WriteBarrierHook>(
    array: Tagged<TransitionArray>,
    value: Tagged<WeakFixedArray>,
    mode: WriteBarrierMode,
    barrier: &mut B,
) {
    // SAFETY: контракт функции — валидный TransitionArray.
    unsafe {
        element_member(array, K_TA_PROTOTYPE_TRANSITIONS_INDEX)
            .release_store_with_barrier(array.unchecked_cast::<HeapObject>(), value.unchecked_cast::<Object>(), mode, barrier);
    }
}

/// Есть ли side-step transitions: слот 1 не Smi-нуль.
///
/// Вход: `array`. Выход: признак наличия.
/// Зависимости: [`element_member`]. Побочные эффекты: нет.
///
/// # Safety
/// Объект обязан быть валидным TransitionArray; требование безопасности.
pub unsafe fn has_side_step_transitions(array: Tagged<TransitionArray>) -> bool {
    // SAFETY: контракт функции — валидный TransitionArray.
    unsafe {
        element_member(array, K_TA_SIDE_STEP_TRANSITIONS_INDEX).load().ptr() != 0
    }
}

/// Side-step transitions массив с проверкой наличия (GetSideStepTransitions эталона).
///
/// Вход: `array`. Выход: WeakFixedArray side-step кеша.
/// Зависимости: [`has_side_step_transitions`], [`element_member`]. Побочные эффекты: паника без кеша.
///
/// # Safety
/// Объект обязан быть валидным TransitionArray; требование безопасности.
pub unsafe fn side_step_transitions_of(array: Tagged<TransitionArray>) -> Tagged<WeakFixedArray> {
    // SAFETY: контракт функции — валидный TransitionArray.
    unsafe {
        assert!(has_side_step_transitions(array), "side-step transitions отсутствуют");
        element_member(array, K_TA_SIDE_STEP_TRANSITIONS_INDEX).load().unchecked_cast::<WeakFixedArray>()
    }
}

/// Записывает side-step transitions с барьером (SetSideStepTransitions эталона).
///
/// Вход: `array`; `value`; `mode`; `barrier`. Выход: нет.
/// Зависимости: [`element_member`]. Побочные эффекты: записывает слот и вызывает барьер.
///
/// # Safety
/// Объект обязан быть валидным TransitionArray; требование безопасности.
pub unsafe fn set_side_step_transitions_of<B: WriteBarrierHook>(
    array: Tagged<TransitionArray>,
    value: Tagged<WeakFixedArray>,
    mode: WriteBarrierMode,
    barrier: &mut B,
) {
    // SAFETY: контракт функции — валидный TransitionArray.
    unsafe {
        element_member(array, K_TA_SIDE_STEP_TRANSITIONS_INDEX)
            .store_with_barrier(array.unchecked_cast::<HeapObject>(), value.unchecked_cast::<Object>(), mode, barrier);
    }
}

/// Ссылка на элементный слот WeakFixedArray по адресу и индексу.
///
/// Вход: `address`; `index`. Выход: ссылка на слот.
/// Зависимости: нет. Побочные эффекты: нет.
///
/// # Safety
/// Индекс обязан быть внутри массива; требование безопасности.
unsafe fn weak_element_member<'a>(address: usize, index: u32) -> &'a TaggedMember<Object> {
    // SAFETY: контракт помощника — валидный WeakFixedArray.
    unsafe {
        &*((address + 16 + index as usize * 8) as *const TaggedMember<Object>)
    }
}

/// Число prototype-переходов: Smi в слоте 0 кеша при непустой длине
/// (NumberOfPrototypeTransitions эталона).
///
/// Вход: `proto`. Выход: число записей кеша.
/// Зависимости: [`weak_element_member`]. Побочные эффекты: паника при отрицательном Smi.
///
/// # Safety
/// Объект обязан быть валидным WeakFixedArray; требование безопасности.
pub unsafe fn number_of_prototype_transitions_of(proto: Tagged<WeakFixedArray>) -> u32 {
    // SAFETY: контракт функции — валидный WeakFixedArray.
    unsafe {
        let length = std::ptr::read((untagged(proto.ptr()) + 8) as *const u32);
        if length == 0 {
            return 0;
        }
        let transitions = weak_element_member(untagged(proto.ptr()), K_PROTO_TRANSITION_NUMBER_OF_ENTRIES_OFFSET)
            .load()
            .unchecked_cast::<Smi>()
            .value();
        assert!(transitions >= 0, "число prototype-переходов отрицательно");
        transitions as u32
    }
}

/// Записывает число prototype-переходов в слот 0 кеша Smi без барьера.
///
/// Вход: `proto`; `value`. Выход: нет.
/// Зависимости: [`weak_element_member`]. Побочные эффекты: записывает слот.
///
/// # Safety
/// Объект обязан быть валидным изменяемым WeakFixedArray; требование безопасности.
pub unsafe fn set_number_of_prototype_transitions_of(proto: Tagged<WeakFixedArray>, value: u32) {
    // SAFETY: контракт функции — валидный изменяемый WeakFixedArray.
    unsafe {
        weak_element_member(untagged(proto.ptr()), K_PROTO_TRANSITION_NUMBER_OF_ENTRIES_OFFSET)
            .store_no_write_barrier(
                from_int(i32::try_from(value).expect("число prototype-переходов вне i32")).unchecked_cast::<Object>(),
            );
    }
}

#[cfg(test)]
mod tests {
    use super::super::smi::from_int;
    use super::super::tagged::{Map, MaybeObject, Name, Object, Tagged, TransitionArray, WeakFixedArray};
    use super::super::tagged_field::{NoWriteBarrier, RecordingBarrier, WriteBarrierMode};
    use super::super::transition_array::*;

    /// Буфер TransitionArray на 16 + 7 слотов и WeakFixedArray на 16 + 3 слота.
    #[repr(align(8))]
    struct Buffer([u8; 72]);
    #[repr(align(8))]
    struct WeakBuffer([u8; 40]);

    /// Проверяет счётчик переходов, ключи, цели и prototype-слоты.
    #[test]
    fn transition_array_entries() {
        assert_eq!(K_TA_PROTOTYPE_TRANSITIONS_INDEX, 0);
        assert_eq!(K_TA_SIDE_STEP_TRANSITIONS_INDEX, 1);
        assert_eq!(K_TA_TRANSITION_LENGTH_INDEX, 2);
        assert_eq!(K_TA_FIRST_INDEX, 3);
        assert_eq!(K_TA_ENTRY_KEY_INDEX, 0);
        assert_eq!(K_TA_ENTRY_TARGET_INDEX, 1);
        assert_eq!(K_TA_ENTRY_SIZE, 2);
        assert_eq!(K_TA_NOT_FOUND, -1);
        assert_eq!(K_MAX_ELEMENTS_FOR_LINEAR_SEARCH, 32);
        assert_eq!(K_PROTO_TRANSITION_HEADER_SIZE, 1);
        assert_eq!(K_MAX_CACHED_PROTOTYPE_TRANSITIONS, 256);
        assert_eq!(to_key_index(2), 7);
        assert_eq!(to_target_index(2), 8);
        assert_eq!(length_for_transitions(2), 7);
        let mut buf = Buffer([0u8; 72]);
        let base = std::ptr::addr_of_mut!(buf.0) as usize;
        let array = Tagged::<TransitionArray>::from_heap_address(base);
        let mut barrier = RecordingBarrier::default();
        // SAFETY: объект внутри валидного выровненного буфера.
        unsafe {
            std::ptr::write((base + 8) as *mut u32, 7);
            assert_eq!(array_length_of(array), 7);
            assert_eq!(capacity_of(array), 2);
            assert_eq!(number_of_transitions_of(array), 0);
            assert!(!has_prototype_transitions(array));
            assert!(!has_side_step_transitions(array));
            set_number_of_transitions_of(array, 2);
            assert_eq!(number_of_transitions_of(array), 2);
            let key0 = Tagged::<Name>::from_raw(0x1a01);
            let target0 = Tagged::<MaybeObject>::from_raw(0x1a03);
            set_key_of(array, 0, key0, WriteBarrierMode::UpdateWriteBarrier, &mut barrier);
            assert_eq!(barrier.calls, 1);
            set_raw_target_of(array, 0, target0);
            assert_eq!(get_key_of(array, 0), key0);
            assert_eq!(get_raw_target_of(array, 0), target0);
            assert_eq!(get_target_of(array, 0), Tagged::<Map>::from_raw(target0.ptr()));
            assert_eq!(key_slot_address_of(array, 0), base + 16 + 3 * 8);
            assert_eq!(target_slot_address_of(array, 0), base + 16 + 4 * 8);
            let key1 = Tagged::<Name>::from_raw(0x1a05);
            let target1 = Tagged::<Map>::from_raw(0x1a07);
            set_transition_of(array, 1, key1, target1.unchecked_cast::<MaybeObject>());
            assert_eq!(get_key_of(array, 1), key1);
            assert_eq!(get_target_of(array, 1), target1);
            // Prototype transitions: WeakFixedArray с finger-счётом в слоте 0.
            let mut weak_buf = WeakBuffer([0u8; 40]);
            let weak_base = std::ptr::addr_of_mut!(weak_buf.0) as usize;
            let proto = Tagged::<WeakFixedArray>::from_heap_address(weak_base);
            std::ptr::write((weak_base + 8) as *mut u32, 3);
            assert_eq!(number_of_prototype_transitions_of(proto), 0);
            set_number_of_prototype_transitions_of(proto, 2);
            assert_eq!(number_of_prototype_transitions_of(proto), 2);
            set_prototype_transitions_of(array, proto, WriteBarrierMode::UpdateWriteBarrier, &mut barrier);
            assert!(has_prototype_transitions(array));
            assert_eq!(prototype_transitions_of(array), proto);
            let side = Tagged::<WeakFixedArray>::from_raw(0x1a09);
            set_side_step_transitions_of(array, side, WriteBarrierMode::SkipWriteBarrier, &mut NoWriteBarrier);
            assert!(has_side_step_transitions(array));
            assert_eq!(side_step_transitions_of(array).ptr(), side.ptr());
            let _smi = from_int(2);
            let _obj = Tagged::<Object>::from_raw(0x1a0b);
        }
    }

    /// Проверяет панику SetRawTarget для не-слабого значения (DCHECK оригинала).
    #[test]
    #[should_panic]
    fn set_raw_target_strong_value_panics() {
        let mut buf = Buffer([0u8; 72]);
        let base = std::ptr::addr_of_mut!(buf.0) as usize;
        let array = Tagged::<TransitionArray>::from_heap_address(base);
        // SAFETY: объект валиден; паника ожидаема по DCHECK оригинала.
        unsafe {
            std::ptr::write((base + 8) as *mut u32, 7);
            std::ptr::write((base + 16 + 2 * 8) as *mut usize, from_int(1).ptr());
            set_raw_target_of(array, 0, Tagged::<MaybeObject>::from_raw(0x1a21));
        }
    }
}
