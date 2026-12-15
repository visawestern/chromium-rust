//! Порт ядра `DescriptorArray` и `EnumCache` из
//! `v8/src/objects/descriptor-array.h` и `descriptor-array-inl.h`
//! эталона R0 для 64-битной цели.
//!
//! Соответствие имён: заголовок → [`number_of_all_descriptors`] и др.,
//! `FastIterableState` → [`FastIterableState`], `enum_cache` →
//! [`enum_cache`]/[`set_enum_cache`], записи → [`get_key`]/[`get_details`]/
//! [`get_value`]/[`set_key`]/[`set_details`]/[`set_value`]/[`set`],
//! `GetSortedKey*` → [`get_sorted_key`]/[`get_sorted_key_index`]/
//! [`set_sorted_key`], `GetOffsetInWords` → [`get_offset_in_words`],
//! `LinearSearch`/`Search` → [`linear_search`]/[`search`],
//! `SizeFor`/`OffsetOfDescriptorAt` → [`size_for`]/
//! [`offset_of_descriptor_at`], `GetFirstPointerSlot`/
//! `GetDescriptorSlot` → [`first_pointer_slot_address`]/
//! [`descriptor_slot_address`]. Раскладка: счётчики u16 @8/@10, flags
//! u32 @12, enum_cache @16, записи (key/details/value по 8) с @24,
//! запись 24 байта. InternalIndex оригинала выражен i32-номером
//! (-1 = not found). Бинарный поиск поверх Name::hash (слой string_hasher);
//! Append/Sort/Generalize и FieldType-развёртка — следующие слои.

use super::property_details::{PropertyDetails, PropertyLocation};
use super::tagged::{
    DescriptorArray, HeapObject, MaybeObject, Name, Object, Smi, Tagged, K_HEAP_OBJECT_TAG,
};
use super::tagged_field::{WriteBarrierHook, WriteBarrierMode};
use super::tagged_member::TaggedMember;

pub use super::descriptor_array_header::*;
pub use super::descriptor_array_sort::*;

/// Смещение number_of_all_descriptors в DescriptorArray.
pub const K_DESCRIPTOR_ARRAY_ALL_COUNT_OFFSET: usize = 8;
/// Смещение number_of_descriptors в DescriptorArray.
pub const K_DESCRIPTOR_ARRAY_COUNT_OFFSET: usize = 10;
/// Смещение flags в DescriptorArray.
pub const K_DESCRIPTOR_ARRAY_FLAGS_OFFSET: usize = 12;
/// Смещение enum_cache в DescriptorArray.
pub const K_DESCRIPTOR_ARRAY_ENUM_CACHE_OFFSET: usize = 16;
/// Размер заголовка DescriptorArray (смещение первой записи).
pub const K_DESCRIPTOR_ARRAY_HEADER_SIZE: i32 = 24;
/// Размер одной записи дескриптора в байтах (3 слова).
pub const K_DESCRIPTOR_ARRAY_ENTRY_SIZE: i32 = 24;
/// Смещение ключа внутри записи.
pub const K_DESCRIPTOR_ARRAY_KEY_OFFSET: usize = 0;
/// Смещение деталей внутри записи.
pub const K_DESCRIPTOR_ARRAY_DETAILS_OFFSET: usize = 8;
/// Смещение значения внутри записи.
pub const K_DESCRIPTOR_ARRAY_VALUE_OFFSET: usize = 16;
/// Индекс ключа записи (kEntryKeyIndex).
pub const K_ENTRY_KEY_INDEX: i32 = 0;
/// Индекс деталей записи (kEntryDetailsIndex).
pub const K_ENTRY_DETAILS_INDEX: i32 = 1;
/// Индекс значения записи (kEntryValueIndex).
pub const K_ENTRY_VALUE_INDEX: i32 = 2;
/// Число слов записи (kEntrySize).
pub const K_ENTRY_SIZE: i32 = 3;
/// Не найдено: индекс отсутствует.
pub const K_NOT_FOUND_INDEX: i32 = -1;
/// Максимум элементов линейного поиска (kMaxElementsForLinearSearch).
pub const K_MAX_ELEMENTS_FOR_LINEAR_SEARCH: i32 = 32;
/// Смещение keys в EnumCache.
pub const K_ENUM_CACHE_KEYS_OFFSET: usize = 8;
/// Смещение indices в EnumCache.
pub const K_ENUM_CACHE_INDICES_OFFSET: usize = 16;
/// Размер объекта EnumCache в байтах.
pub const K_ENUM_CACHE_SIZE: usize = 24;

/// Адрес объекта массива без тега.
///
/// Вход: `descriptors`. Выход: адрес в куче. Зависимости: нет. Побочные эффекты: нет.
const fn array_address(descriptors: Tagged<DescriptorArray>) -> usize {
    descriptors.ptr().wrapping_sub(K_HEAP_OBJECT_TAG)
}

/// Ссылка на TaggedMember-поле массива по смещению.
///
/// Вход: `descriptors`; `offset`. Выход: ссылка на член поля.
/// Зависимости: [`array_address`]. Побочные эффекты: нет.
///
/// # Safety
/// Смещение обязано указывать на валидное поле DescriptorArray; требование безопасности.
unsafe fn member_at<'a, T>(descriptors: Tagged<DescriptorArray>, offset: usize) -> &'a TaggedMember<T> {
    // SAFETY: контракт помощника — валидное поле массива по смещению.
    unsafe {
        &*((array_address(descriptors) + offset) as *const TaggedMember<T>)
    }
}

/// Проверяет номер записи по действующему числу (всегда активная проверка порта).
///
/// Вход: `descriptors`; `descriptor_number`. Выход: нет; паника при выходе.
/// Зависимости: [`number_of_descriptors`]. Побочные эффекты: паника при нарушении.
///
/// # Safety
/// Массив обязан быть валидным DescriptorArray; требование безопасности.
unsafe fn assert_descriptor(descriptors: Tagged<DescriptorArray>, descriptor_number: i32) {
    // SAFETY: контракт помощника — валидный массив.
    unsafe {
        assert!(
            descriptor_number >= 0 && descriptor_number < i32::from(number_of_descriptors(descriptors)),
            "номер дескриптора за пределами действующих"
        );
    }
}

/// Адрес слота enum_cache (GetFirstPointerSlot в эталоне).
///
/// Вход: `descriptors`. Выход: адрес поля enum_cache.
/// Зависимости: [`array_address`]. Побочные эффекты: нет.
pub const fn first_pointer_slot_address(descriptors: Tagged<DescriptorArray>) -> usize {
    array_address(descriptors) + K_DESCRIPTOR_ARRAY_ENUM_CACHE_OFFSET
}

/// Адрес слота записи (GetDescriptorSlot в эталоне); допустим адрес за последней.
pub const fn descriptor_slot_address(descriptors: Tagged<DescriptorArray>, descriptor: i32) -> usize {
    array_address(descriptors) + offset_of_descriptor_at(descriptor) as usize
}

/// Читает ключ записи relaxed-загрузкой (GetKey в эталоне).
///
/// Вход: `descriptors`; `descriptor_number`. Выход: ключ-имя.
/// Зависимости: [`member_at`], [`assert_descriptor`]. Побочные эффекты: нет.
///
/// # Safety
/// Массив обязан быть валидным DescriptorArray; требование безопасности.
pub unsafe fn get_key(descriptors: Tagged<DescriptorArray>, descriptor_number: i32) -> Tagged<Name> {
    // SAFETY: контракт функции — валидный массив.
    unsafe {
        assert_descriptor(descriptors, descriptor_number);
        member_at::<Name>(descriptors, K_DESCRIPTOR_ARRAY_HEADER_SIZE as usize + (descriptor_number as usize) * 24 + K_DESCRIPTOR_ARRAY_KEY_OFFSET)
            .relaxed_load()
    }
}

/// Записывает ключ relaxed-записью и консервативно ломает fast-iterable.
///
/// Вход: `descriptors`; `descriptor_number`; `key`; `mode`; `barrier`. Выход: нет.
/// Зависимости: [`member_at`], [`set_fast_iterable_if`]. Побочные эффекты: записывает поле и флаги.
///
/// # Safety
/// Массив обязан быть валидным DescriptorArray; требование безопасности.
pub unsafe fn set_key<B: WriteBarrierHook>(
    descriptors: Tagged<DescriptorArray>,
    descriptor_number: i32,
    key: Tagged<Name>,
    mode: WriteBarrierMode,
    barrier: &mut B,
) {
    // SAFETY: контракт функции — валидный массив.
    unsafe {
        assert_descriptor(descriptors, descriptor_number);
        member_at::<Name>(descriptors, K_DESCRIPTOR_ARRAY_HEADER_SIZE as usize + (descriptor_number as usize) * 24 + K_DESCRIPTOR_ARRAY_KEY_OFFSET)
            .relaxed_store_with_barrier(descriptors.unchecked_cast::<HeapObject>(), key, mode, barrier);
        set_fast_iterable_if(descriptors, FastIterableState::Unknown, FastIterableState::JsonFast);
    }
}

/// Читает значение записи relaxed-загрузкой (GetValue в эталоне).
///
/// Вход: `descriptors`; `descriptor_number`. Выход: возможно слабое значение.
/// Зависимости: [`member_at`], [`assert_descriptor`]. Побочные эффекты: нет.
///
/// # Safety
/// Массив обязан быть валидным DescriptorArray; требование безопасности.
pub unsafe fn get_value(descriptors: Tagged<DescriptorArray>, descriptor_number: i32) -> Tagged<MaybeObject> {
    // SAFETY: контракт функции — валидный массив.
    unsafe {
        assert_descriptor(descriptors, descriptor_number);
        member_at::<MaybeObject>(descriptors, K_DESCRIPTOR_ARRAY_HEADER_SIZE as usize + (descriptor_number as usize) * 24 + K_DESCRIPTOR_ARRAY_VALUE_OFFSET)
            .relaxed_load()
    }
}

/// Читает значение с приведением к Object без проверки (GetStrongValue).
///
/// Вход: `descriptors`; `descriptor_number`. Выход: значение как Object.
/// Зависимости: [`get_value`]. Побочные эффекты: нет.
///
/// # Safety
/// Массив обязан быть валидным DescriptorArray; требование безопасности.
pub unsafe fn get_strong_value(descriptors: Tagged<DescriptorArray>, descriptor_number: i32) -> Tagged<Object> {
    // SAFETY: контракт функции — валидный массив.
    unsafe {
        get_value(descriptors, descriptor_number).unchecked_cast()
    }
}

/// Записывает значение записи relaxed-записью (SetValue в эталоне).
///
/// Вход: `descriptors`; `descriptor_number`; `value`; `mode`; `barrier`. Выход: нет.
/// Зависимости: [`member_at`], [`assert_descriptor`]. Побочные эффекты: записывает поле и вызывает барьер.
///
/// # Safety
/// Массив обязан быть валидным DescriptorArray; требование безопасности.
pub unsafe fn set_value<B: WriteBarrierHook>(
    descriptors: Tagged<DescriptorArray>,
    descriptor_number: i32,
    value: Tagged<MaybeObject>,
    mode: WriteBarrierMode,
    barrier: &mut B,
) {
    // SAFETY: контракт функции — валидный массив.
    unsafe {
        assert_descriptor(descriptors, descriptor_number);
        member_at::<MaybeObject>(descriptors, K_DESCRIPTOR_ARRAY_HEADER_SIZE as usize + (descriptor_number as usize) * 24 + K_DESCRIPTOR_ARRAY_VALUE_OFFSET)
            .relaxed_store_with_barrier(descriptors.unchecked_cast::<HeapObject>(), value, mode, barrier);
    }
}

/// Читает детали записи из Smi-слота (GetDetails в эталоне).
///
/// Вход: `descriptors`; `descriptor_number`. Выход: PropertyDetails.
/// Зависимости: [`member_at`], [`PropertyDetails::from_smi`]. Побочные эффекты: нет.
///
/// # Safety
/// Массив обязан быть валидным DescriptorArray; требование безопасности.
pub unsafe fn get_details(descriptors: Tagged<DescriptorArray>, descriptor_number: i32) -> PropertyDetails {
    // SAFETY: контракт функции — валидный массив.
    unsafe {
        assert_descriptor(descriptors, descriptor_number);
        PropertyDetails::from_smi(
            member_at::<Smi>(descriptors, K_DESCRIPTOR_ARRAY_HEADER_SIZE as usize + (descriptor_number as usize) * 24 + K_DESCRIPTOR_ARRAY_DETAILS_OFFSET)
                .relaxed_load(),
        )
    }
}

/// Записывает детали записи Smi-значением (SetDetails в эталоне).
///
/// Вход: `descriptors`; `descriptor_number`; `details`; `mode`; `barrier`. Выход: нет.
/// Зависимости: [`member_at`], [`PropertyDetails::as_smi`]. Побочные эффекты: записывает поле и вызывает барьер.
///
/// # Safety
/// Массив обязан быть валидным DescriptorArray; требование безопасности.
pub unsafe fn set_details<B: WriteBarrierHook>(
    descriptors: Tagged<DescriptorArray>,
    descriptor_number: i32,
    details: PropertyDetails,
    mode: WriteBarrierMode,
    barrier: &mut B,
) {
    // SAFETY: контракт функции — валидный массив.
    unsafe {
        assert_descriptor(descriptors, descriptor_number);
        member_at::<Smi>(descriptors, K_DESCRIPTOR_ARRAY_HEADER_SIZE as usize + (descriptor_number as usize) * 24 + K_DESCRIPTOR_ARRAY_DETAILS_OFFSET)
            .relaxed_store_with_barrier(descriptors.unchecked_cast::<HeapObject>(), details.as_smi(), mode, barrier);
    }
}

/// Устанавливает всю запись: ключ, детали, значение (Set в эталоне).
///
/// Вход: `descriptors`; `descriptor_number`; `key`; `value`; `details`; `mode`; `barrier`.
/// Выход: нет. Зависимости: [`set_key`], [`set_details`], [`set_value`].
/// Побочные эффекты: записывает три поля и вызывает барьер до трёх раз.
///
/// # Safety
/// Массив обязан быть валидным DescriptorArray; требование безопасности.
pub unsafe fn set<B: WriteBarrierHook>(
    descriptors: Tagged<DescriptorArray>,
    descriptor_number: i32,
    key: Tagged<Name>,
    value: Tagged<MaybeObject>,
    details: PropertyDetails,
    mode: WriteBarrierMode,
    barrier: &mut B,
) {
    // SAFETY: контракт функции — валидный массив; fast-iterable ломает SetKey.
    unsafe {
        set_key(descriptors, descriptor_number, key, mode, barrier);
        set_details(descriptors, descriptor_number, details, mode, barrier);
        set_value(descriptors, descriptor_number, value, mode, barrier);
        debug_assert_ne!(fast_iterable(descriptors), FastIterableState::JsonFast);
    }
}

/// Индекс записи по указателю её деталей (GetSortedKeyIndex в эталоне).
///
/// Вход: `descriptors`; `descriptor_number`. Выход: указатель из деталей.
/// Зависимости: [`get_details`]. Побочные эффекты: нет.
///
/// # Safety
/// Массив обязан быть валидным DescriptorArray; требование безопасности.
pub unsafe fn get_sorted_key_index(descriptors: Tagged<DescriptorArray>, descriptor_number: i32) -> i32 {
    // SAFETY: контракт функции — валидный массив.
    unsafe {
        get_details(descriptors, descriptor_number).pointer()
    }
}

/// Ключ записи по указателю из деталей другой записи (GetSortedKey).
///
/// Вход: `descriptors`; `descriptor_number`. Выход: ключ.
/// Зависимости: [`get_sorted_key_index`], [`get_key`]. Побочные эффекты: нет.
///
/// # Safety
/// Массив обязан быть валидным DescriptorArray; требование безопасности.
pub unsafe fn get_sorted_key(descriptors: Tagged<DescriptorArray>, descriptor_number: i32) -> Tagged<Name> {
    // SAFETY: контракт функции — валидный массив.
    unsafe {
        get_key(descriptors, get_sorted_key_index(descriptors, descriptor_number))
    }
}

/// Записывает указатель в деталях записи (SetSortedKey в эталоне).
///
/// Вход: `descriptors`; `descriptor_number`; `pointer`; `mode`; `barrier`. Выход: нет.
/// Зависимости: [`get_details`], [`set_details`]. Побочные эффекты: записывает детали.
///
/// # Safety
/// Массив обязан быть валидным DescriptorArray; требование безопасности.
pub unsafe fn set_sorted_key<B: WriteBarrierHook>(
    descriptors: Tagged<DescriptorArray>,
    descriptor_number: i32,
    pointer: i32,
    mode: WriteBarrierMode,
    barrier: &mut B,
) {
    // SAFETY: контракт функции — валидный массив.
    unsafe {
        let details = get_details(descriptors, descriptor_number).set_pointer(pointer);
        set_details(descriptors, descriptor_number, details, mode, barrier);
    }
}

/// Смещение поля объекта в словах (GetOffsetInWords эталона; расположение kField).
///
/// Вход: `descriptors`; `descriptor_number`. Выход: смещение в словах.
/// Зависимости: [`get_details`]. Побочные эффекты: нет.
///
/// # Safety
/// Массив обязан быть валидным DescriptorArray; требование безопасности.
pub unsafe fn get_offset_in_words(descriptors: Tagged<DescriptorArray>, descriptor_number: i32) -> i32 {
    // SAFETY: контракт функции — валидный массив.
    unsafe {
        let details = get_details(descriptors, descriptor_number);
        assert!(matches!(details.location(), PropertyLocation::Field), "GetOffsetInWords требует kField");
        i32::from(details.field_offset())
    }
}

/// Линейный поиск имени по первым valid записям; -1 если не найдено.
///
/// Вход: `descriptors`; `name`; `valid_descriptors` не больше действующих.
/// Выход: номер записи или K_NOT_FOUND_INDEX.
/// Зависимости: [`get_key`], [`number_of_descriptors`]. Побочные эффекты: нет.
///
/// # Safety
/// Массив обязан быть валидным DescriptorArray; требование безопасности.
pub unsafe fn linear_search(descriptors: Tagged<DescriptorArray>, name: Tagged<Name>, valid_descriptors: i32) -> i32 {
    // SAFETY: контракт функции — валидный массив.
    unsafe {
        assert!(valid_descriptors <= i32::from(number_of_descriptors(descriptors)), "valid больше действующих");
        for i in 0..valid_descriptors {
            if get_key(descriptors, i) == name {
                return i;
            }
        }
        K_NOT_FOUND_INDEX
    }
}

/// Поиск имени: линейный для малых/конкурентных, бинарный по хешам
/// отсортированных ключей иначе (ключи обязаны иметь вычисленный хеш).
///
/// Вход: `descriptors`; `name`; `valid_descriptors`; `concurrent_search`.
/// Выход: номер записи или K_NOT_FOUND_INDEX.
/// Зависимости: [`linear_search`], [`super::name::hash_of`]. Побочные эффекты: нет.
///
/// # Safety
/// Массив обязан быть валидным DescriptorArray; требование безопасности.
pub unsafe fn search(
    descriptors: Tagged<DescriptorArray>,
    name: Tagged<Name>,
    valid_descriptors: i32,
    concurrent_search: bool,
) -> i32 {
    // SAFETY: контракт функции — валидный массив.
    unsafe {
        if valid_descriptors == 0 {
            return K_NOT_FOUND_INDEX;
        }
        if valid_descriptors <= K_MAX_ELEMENTS_FOR_LINEAR_SEARCH || concurrent_search {
            return linear_search(descriptors, name, valid_descriptors);
        }
        // Бинарный путь оригинала: поиск по отсортированным хешам ключей,
        // затем проход коллизий до первого несовпавшего хеша.
        let end = i32::from(number_of_descriptors(descriptors));
        debug_assert!(valid_descriptors <= end);
        let hash = super::name::hash_of(name);
        let (mut low, mut high) = (0i32, end);
        while low < high {
            let mid = low + (high - low) / 2;
            if super::name::hash_of(get_sorted_key(descriptors, mid)) < hash {
                low = mid + 1;
            } else {
                high = mid;
            }
        }
        let mut number = low;
        while number < end {
            let index = get_sorted_key_index(descriptors, number);
            let entry = get_key(descriptors, index);
            if entry == name {
                return if index >= valid_descriptors { K_NOT_FOUND_INDEX } else { index };
            }
            if super::name::hash_of(entry) != hash {
                break;
            }
            number += 1;
        }
        K_NOT_FOUND_INDEX
    }
}

#[cfg(test)]
mod tests {
    use super::super::descriptor_array::*;
    use super::super::property_details::{PropertyDetails, PropertyKind, Representation, DONT_ENUM, NONE, READ_ONLY};
    use super::super::tagged::{DescriptorArray, EnumCache, FixedArray, MaybeObject, Name, Tagged};
    use super::super::tagged_field::{NoWriteBarrier, RecordingBarrier, WriteBarrierMode};

    /// Буферы дескрипторного массива на 3 записи, enum cache и карты нет.
    #[repr(align(8))]
    struct ArrayBuffer([u8; 96]);
    #[repr(align(8))]
    struct CacheBuffer([u8; 24]);

    /// Проверяет заголовок, записи, fast-iterable и линейный поиск.
    #[test]
    fn descriptor_array_header_and_entries() {
        assert_eq!(K_DESCRIPTOR_ARRAY_HEADER_SIZE, 24);
        assert_eq!(K_DESCRIPTOR_ARRAY_ENTRY_SIZE, 24);
        assert_eq!(K_DESCRIPTOR_ARRAY_KEY_OFFSET, 0);
        assert_eq!(K_DESCRIPTOR_ARRAY_DETAILS_OFFSET, 8);
        assert_eq!(K_DESCRIPTOR_ARRAY_VALUE_OFFSET, 16);
        assert_eq!(size_for(3), 96);
        assert_eq!(offset_of_descriptor_at(2), 72);
        assert_eq!(K_NOT_FOUND_INDEX, -1);
        let mut buf = ArrayBuffer([0u8; 96]);
        let mut cache_buf = CacheBuffer([0u8; 24]);
        let base = std::ptr::addr_of_mut!(buf.0) as usize;
        let cache_base = std::ptr::addr_of_mut!(cache_buf.0) as usize;
        let descriptors = Tagged::<DescriptorArray>::from_heap_address(base);
        let cache = Tagged::<EnumCache>::from_heap_address(cache_base);
        let mut barrier = RecordingBarrier::default();
        // SAFETY: массив внутри валидного выровненного буфера на 3 записи.
        unsafe {
            set_number_of_all_descriptors(descriptors, 3);
            assert_eq!(number_of_all_descriptors(descriptors), 3);
            set_number_of_descriptors(descriptors, 2);
            assert_eq!(number_of_descriptors(descriptors), 2);
            assert_eq!(number_of_slack_descriptors(descriptors), 1);
            assert_eq!(number_of_entries(descriptors), 2);
            assert_eq!(std::ptr::read((base + 10) as *const u16), 2);
            set_fast_iterable(descriptors, FastIterableState::JsonFast);
            assert_eq!(fast_iterable(descriptors), FastIterableState::JsonFast);
            set_fast_iterable_if(descriptors, FastIterableState::Unknown, FastIterableState::JsonFast);
            assert_eq!(fast_iterable(descriptors), FastIterableState::Unknown);
            set_fast_iterable_if(descriptors, FastIterableState::JsonSlow, FastIterableState::JsonFast);
            assert_eq!(fast_iterable(descriptors), FastIterableState::Unknown);
            set_enum_cache(descriptors, cache, WriteBarrierMode::UpdateWriteBarrier, &mut barrier);
            assert_eq!(barrier.calls, 1);
            assert_eq!(enum_cache(descriptors), cache);
            let keys = Tagged::<FixedArray>::from_heap_address(cache_base + 0x100);
            let indices = Tagged::<FixedArray>::from_heap_address(cache_base + 0x200);
            set_enum_cache_keys(cache, keys, WriteBarrierMode::SkipWriteBarrier, &mut NoWriteBarrier);
            set_enum_cache_indices(cache, indices, WriteBarrierMode::SkipWriteBarrier, &mut NoWriteBarrier);
            assert_eq!(enum_cache_keys(cache), keys);
            assert_eq!(enum_cache_indices(cache), indices);
            let key0 = Tagged::<Name>::from_raw(0x2001);
            let key1 = Tagged::<Name>::from_raw(0x2009);
            let details0 = PropertyDetails::for_dictionary(PropertyKind::Data, READ_ONLY, super::super::property_details::PropertyConstness::Mutable, 3);
            let details1 = PropertyDetails::for_fast_without_index(
                PropertyKind::Accessor,
                DONT_ENUM,
                super::super::property_details::PropertyLocation::Field,
                super::super::property_details::PropertyConstness::Mutable,
                Representation::double(),
            );
            set(descriptors, 0, key0, Tagged::<MaybeObject>::from_raw(0x1001), details0, WriteBarrierMode::UpdateWriteBarrier, &mut barrier);
            assert_eq!(fast_iterable(descriptors), FastIterableState::Unknown);
            set(descriptors, 1, key1, Tagged::<MaybeObject>::from_raw(0x1009), details1.set_pointer(0), WriteBarrierMode::UpdateWriteBarrier, &mut barrier);
            assert_eq!(get_key(descriptors, 0), key0);
            assert_eq!(get_key(descriptors, 1), key1);
            assert_eq!(get_details(descriptors, 0), details0);
            assert_eq!(get_value(descriptors, 1).ptr(), 0x1009);
            assert_eq!(get_strong_value(descriptors, 1).ptr(), 0x1009);
            assert_eq!(get_sorted_key_index(descriptors, 1), 0);
            assert_eq!(get_sorted_key(descriptors, 1), key0);
            assert_eq!(get_offset_in_words(descriptors, 1), 0);
            assert_eq!(linear_search(descriptors, key1, 2), 1);
            assert_eq!(linear_search(descriptors, key0, 2), 0);
            assert_eq!(linear_search(descriptors, Tagged::<Name>::from_raw(0x9999), 2), K_NOT_FOUND_INDEX);
            assert_eq!(search(descriptors, key1, 2, false), 1);
            assert_eq!(descriptor_slot_address(descriptors, 1), base + 48);
            assert_eq!(first_pointer_slot_address(descriptors), base + 16);
            let _ = NONE;
        }
    }

    /// Проверяет бинарный поиск по 33 записям, отсортированным по хешу ключа.
    #[test]
    fn binary_search_sorted_descriptors() {
        use super::super::hash_seed::HashSeed;
        use super::super::property_details::{PropertyConstness, PropertyKind};
        use super::super::string_hasher::hash_sequential_u8;
        let seed = HashSeed::default();
        let mut name_bufs: Vec<Box<[u8; 16]>> = (0..33).map(|_| Box::new([0u8; 16])).collect();
        let mut tags: Vec<Tagged<Name>> = Vec::new();
        let mut hashes: Vec<u32> = Vec::new();
        for (i, buf) in name_bufs.iter_mut().enumerate() {
            let text = format!("n{i:02}");
            let raw = hash_sequential_u8(text.as_bytes(), &seed, None);
            buf[8..12].copy_from_slice(&raw.to_le_bytes());
            tags.push(Tagged::<Name>::from_heap_address(buf.as_mut_ptr() as usize));
            hashes.push(super::super::name::hash_bits_decode(raw));
        }
        let mut order: Vec<usize> = (0..33).collect();
        order.sort_by_key(|&i| hashes[i]);
        let mut words = vec![0u64; 102];
        let base = words.as_mut_ptr() as usize;
        let descriptors = Tagged::<DescriptorArray>::from_heap_address(base);
        let mut barrier = RecordingBarrier::default();
        // SAFETY: буферы валидны и выровнены; записи отсортированы по хешу в деталях.
        unsafe {
            set_number_of_all_descriptors(descriptors, 33);
            set_number_of_descriptors(descriptors, 33);
            for (slot, &sorted_original) in order.iter().enumerate() {
                let details = PropertyDetails::for_dictionary(
                    PropertyKind::Data,
                    NONE,
                    PropertyConstness::Mutable,
                    0,
                )
                .set_pointer(sorted_original as i32);
                set(
                    descriptors,
                    slot as i32,
                    tags[slot],
                    Tagged::<MaybeObject>::from_raw(0x1001),
                    details,
                    WriteBarrierMode::SkipWriteBarrier,
                    &mut barrier,
                );
            }
            for &original in order.iter() {
                assert_eq!(search(descriptors, tags[original], 33, false), original as i32);
            }
            let mut absent_buf = Box::new([0u8; 16]);
            let absent_raw = hash_sequential_u8(b"zz", &seed, None);
            absent_buf[8..12].copy_from_slice(&absent_raw.to_le_bytes());
            let absent = Tagged::<Name>::from_heap_address(absent_buf.as_mut_ptr() as usize);
            assert_eq!(search(descriptors, absent, 33, false), K_NOT_FOUND_INDEX);
            assert_eq!(search(descriptors, tags[order[0]], 0, false), K_NOT_FOUND_INDEX);
        }
    }
}
