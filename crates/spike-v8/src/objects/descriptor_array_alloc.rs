//! `DescriptorArray::Allocate` и `DescriptorArray::Initialize`
//! (objects.cc, descriptor-array.h) эталона R0: маршрут пустого или
//! аллоцируемого массива, размер SizeFor и инициализация заголовка,
//! флагов FastIterable Unknown, enum cache и undefined-заполнение слотов.
//!
//! Вход: число дескрипторов, slack, пустой enum cache и undefined-слово
//! вызывающего слоя, режим барьера.
//! Выход: маршрут с размером и инициализированный массив.
//! Зависимости: сеттеры descriptor_array_header и K_MAX_NUMBER_OF_DESCRIPTORS порта.
//! Побочные эффекты: записывает заголовок и слоты массива; паника при DCHECK.
//! Безопасности: unsafe функция Initialize требует валидный массив и кэш.


use super::descriptor_array_header::{
    set_enum_cache, set_flags_relaxed, set_number_of_all_descriptors, set_number_of_descriptors,
};
use super::property_details::K_MAX_NUMBER_OF_DESCRIPTORS;
use super::tagged::{DescriptorArray, EnumCache, Object, Tagged, K_HEAP_OBJECT_TAG};
use super::tagged_field::{WriteBarrierHook, WriteBarrierMode};

/// Размер заголовка DescriptorArray в байтах (OFFSET_OF_DATA_START).
pub const K_DESCRIPTOR_ARRAY_ALLOC_HEADER: i32 = 24;
/// Размер записи дескриптора в байтах (kEntrySize * kTaggedSize).
pub const K_DESCRIPTOR_ARRAY_ALLOC_ENTRY: i32 = 24;

/// SizeFor эталона: заголовок плюс все записи.
pub fn descriptor_array_size_for_of(number_of_all_descriptors: i32) -> i32 {
    assert!(number_of_all_descriptors >= 0, "DescriptorArray::SizeFor: число неотрицательно");
    K_DESCRIPTOR_ARRAY_ALLOC_HEADER + number_of_all_descriptors * K_DESCRIPTOR_ARRAY_ALLOC_ENTRY
}

/// Маршрут DescriptorArray::Allocate.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum DescriptorAllocRoute {
    /// Канонический пустой массив корней при nof+slack == 0.
    EmptyDescriptorArray,
    /// Аллокация фабрикой вызывающего с полным числом и размером.
    Allocate {
        /// number_of_all_descriptors.
        number_of_all_descriptors: i32,
        /// Размер в байтах.
        size: i32,
    },
}

/// Allocate эталона: нулевая сумма даёт пустой массив, иначе аллокацию.
pub fn descriptor_array_allocate_route_of(nof_descriptors: i32, slack: i32) -> DescriptorAllocRoute {
    assert!(nof_descriptors >= 0 && slack >= 0, "DescriptorArray::Allocate: длины неотрицательны");
    let all = nof_descriptors + slack;
    if all == 0 {
        DescriptorAllocRoute::EmptyDescriptorArray
    } else {
        DescriptorAllocRoute::Allocate {
            number_of_all_descriptors: all,
            size: descriptor_array_size_for_of(all),
        }
    }
}

/// Initialize эталона: all/count заголовка, пустой enum cache, флаги
/// FastIterable Unknown и undefined-заполнение всех слотов записей.
///
/// Вход: `descriptors`; `empty_enum_cache`; `undefined_word`;
/// `nof_descriptors`; `slack`; `mode`; `barrier`.
/// Выход: нет.
/// Зависимости: сеттеры заголовка порта.
/// Побочные эффекты: записывает заголовок и слоты; паника при DCHECK_LE.
///
/// # Safety
/// Массив обязан быть валидным DescriptorArray достаточной длины,
/// enum cache — валидным объектом; требование безопасности.
pub unsafe fn descriptor_array_initialize_of<B: WriteBarrierHook>(
    descriptors: Tagged<DescriptorArray>,
    empty_enum_cache: Tagged<EnumCache>,
    undefined_word: Tagged<Object>,
    nof_descriptors: i32,
    slack: i32,
    mode: WriteBarrierMode,
    barrier: &mut B,
) {
    // SAFETY: контракт функции — валидный массив вызывающего.
    unsafe {
        assert!(nof_descriptors >= 0 && slack >= 0, "DescriptorArray::Initialize: длины неотрицательны");
        assert!(
            nof_descriptors + slack <= K_MAX_NUMBER_OF_DESCRIPTORS,
            "DescriptorArray::Initialize: не больше kMaxNumberOfDescriptors"
        );
        set_number_of_all_descriptors(descriptors, (nof_descriptors + slack) as i16);
        set_number_of_descriptors(descriptors, nof_descriptors as i16);
        set_enum_cache(descriptors, empty_enum_cache, mode, barrier);
        set_flags_relaxed(descriptors, super::descriptor_array::FastIterableState::Unknown as u32);
        let address = descriptors.ptr().wrapping_sub(K_HEAP_OBJECT_TAG);
        for i in 0..(nof_descriptors + slack) as usize * 3 {
            let slot = (address + K_DESCRIPTOR_ARRAY_ALLOC_HEADER as usize + i * 8) as *mut usize;
            std::ptr::write(slot, undefined_word.ptr());
        }
    }
}

#[cfg(test)]
mod tests {
    use super::super::descriptor_array::{
        fast_iterable, get_details, get_key, get_value, number_of_all_descriptors as all_count, number_of_descriptors as count,
        set_number_of_descriptors as set_count,
    };
    use super::super::descriptor_array_alloc::*;
    use super::super::descriptor_array_header::enum_cache;
    use super::super::property_details::K_MAX_NUMBER_OF_DESCRIPTORS;
    use super::super::tagged::{DescriptorArray, EnumCache, Object, Tagged};
    use super::super::tagged_field::{NoWriteBarrier, WriteBarrierMode};

    /// Буферы: дескрипторы (256), enum cache (24), undefined-слово.
    #[repr(align(8))]
    struct DescriptorBuffer([u8; 256]);
    #[repr(align(8))]
    struct EnumCacheBuffer([u8; 24]);

    /// Создаёт дескрипторы и пустой enum cache.
    ///
    /// # Safety
    /// Буферы обязаны быть валидными; требование безопасности.
    unsafe fn make_objects(desc_buf: &mut DescriptorBuffer, cache_buf: &mut EnumCacheBuffer) -> (Tagged<DescriptorArray>, Tagged<EnumCache>) {
        (
            Tagged::<DescriptorArray>::from_heap_address(std::ptr::addr_of_mut!(desc_buf.0) as usize),
            Tagged::<EnumCache>::from_heap_address(std::ptr::addr_of_mut!(cache_buf.0) as usize),
        )
    }

    /// Проверяет размер массива дескрипторов.
    #[test]
    fn size_for() {
        assert_eq!(descriptor_array_size_for_of(0), 24);
        assert_eq!(descriptor_array_size_for_of(2), 24 + 2 * 24);
        assert_eq!(descriptor_array_size_for_of(K_MAX_NUMBER_OF_DESCRIPTORS), 24 + K_MAX_NUMBER_OF_DESCRIPTORS * 24);
    }

    /// Проверяет маршрут Allocate: пустой массив или аллокация.
    #[test]
    fn allocate_route() {
        assert_eq!(descriptor_array_allocate_route_of(0, 0), DescriptorAllocRoute::EmptyDescriptorArray);
        assert_eq!(
            descriptor_array_allocate_route_of(3, 0),
            DescriptorAllocRoute::Allocate { number_of_all_descriptors: 3, size: 24 + 72 }
        );
        assert_eq!(
            descriptor_array_allocate_route_of(2, 3),
            DescriptorAllocRoute::Allocate { number_of_all_descriptors: 5, size: 24 + 120 }
        );
    }

    /// Проверяет панику отрицательной длины (DCHECK оригинала).
    #[test]
    #[should_panic]
    fn negative_route_panics() {
        let _ = descriptor_array_allocate_route_of(-1, 0);
    }

    /// Проверяет Initialize: заголовок, флаги, enum cache и заполнение undefined.
    #[test]
    fn initialize_header_and_slots() {
        let mut desc_buf = DescriptorBuffer([0u8; 256]);
        let mut cache_buf = EnumCacheBuffer([0u8; 24]);
        let undefined = Tagged::<Object>::from_raw(super::super::smi::from_int(0x4D).ptr());
        // SAFETY: объекты внутри валидных буферов теста.
        unsafe {
            let (descriptors, cache) = make_objects(&mut desc_buf, &mut cache_buf);
            descriptor_array_initialize_of(descriptors, cache, undefined, 2, 1, WriteBarrierMode::SkipWriteBarrier, &mut NoWriteBarrier);
            assert_eq!(i32::from(all_count(descriptors)), 3);
            assert_eq!(i32::from(count(descriptors)), 2);
            assert_eq!(enum_cache(descriptors), cache);
            assert_eq!(fast_iterable(descriptors), super::super::descriptor_array::FastIterableState::Unknown);
            // Действующие 2 записи заполнены undefined.
            for i in 0..2 {
                assert_eq!(get_key(descriptors, i).ptr(), undefined.ptr());
                assert_eq!(get_details(descriptors, i).as_smi().ptr(), undefined.ptr());
                assert_eq!(get_value(descriptors, i).ptr(), undefined.ptr());
            }
            // Slack-запись тоже заполнена: временно расширяем счётчик.
            set_count(descriptors, 3);
            assert_eq!(get_key(descriptors, 2).ptr(), undefined.ptr());
            assert_eq!(get_details(descriptors, 2).as_smi().ptr(), undefined.ptr());
            assert_eq!(get_value(descriptors, 2).ptr(), undefined.ptr());
            set_count(descriptors, 2);
        }
    }

    /// Проверяет панику длины сверх максимума (DCHECK_LE оригинала).
    #[test]
    #[should_panic]
    fn initialize_over_max_panics() {
        let mut desc_buf = DescriptorBuffer([0u8; 256]);
        let mut cache_buf = EnumCacheBuffer([0u8; 24]);
        let undefined = Tagged::<Object>::from_raw(0x4D01);
        // SAFETY: объекты валидны; паника ожидаема.
        unsafe {
            let (descriptors, cache) = make_objects(&mut desc_buf, &mut cache_buf);
            descriptor_array_initialize_of(
                descriptors,
                cache,
                undefined,
                K_MAX_NUMBER_OF_DESCRIPTORS,
                1,
                WriteBarrierMode::SkipWriteBarrier,
                &mut NoWriteBarrier,
            );
        }
    }
}
