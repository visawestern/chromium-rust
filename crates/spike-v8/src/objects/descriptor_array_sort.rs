//! Порт `SortImpl`, `Sort`, `SwapSortedKeys`, `Append` и
//! `CheckNameCollisionDuringInsertion` из `descriptor-array-inl.h` и
//! `objects.cc` эталона R0 для 64-битной цели.
//!
//! Соответствие имён: `SwapSortedKeys` → [`swap_sorted_keys`],
//! `SortImpl` → [`sort_impl`], `Sort` → [`sort`], `Append` → [`append`]
//! (Descriptor-триплет оригинала развёрнут в key/value/details),
//! `CheckNameCollisionDuringInsertion` → [`check_name_collision`].
//! Сортировка переставляет только pointer-поля деталей кучей по хешу
//! ключа (GetSortedKey(i)->hash()), записи физически не двигаются.

use super::descriptor_array::{
    get_sorted_key, get_sorted_key_index, linear_search, number_of_all_descriptors, number_of_descriptors,
    set, set_number_of_descriptors, set_sorted_key, K_MAX_ELEMENTS_FOR_LINEAR_SEARCH, K_NOT_FOUND_INDEX,
};
use super::name::hash_of;
use super::property_details::PropertyDetails;
use super::tagged::{DescriptorArray, MaybeObject, Name, Tagged};
use super::tagged_field::{NoWriteBarrier, WriteBarrierHook, WriteBarrierMode};

/// Записывает pointer поле без барьера (внутренние перестановки сортировки;
/// детали — Smi, барьер для Smi-поля в оригинале no-op).
///
/// Вход: `descriptors`; `descriptor_number`; `pointer`. Выход: нет.
/// Зависимости: [`set_sorted_key`]. Побочные эффекты: записывает детали.
///
/// # Safety
/// Массив обязан быть валидным DescriptorArray; требование безопасности.
unsafe fn set_pointer_quiet(descriptors: Tagged<DescriptorArray>, descriptor_number: i32, pointer: i32) {
    // SAFETY: контракт помощника — валидный массив; режим пропуска барьера.
    unsafe {
        let mut barrier = NoWriteBarrier;
        set_sorted_key(descriptors, descriptor_number, pointer, WriteBarrierMode::SkipWriteBarrier, &mut barrier);
    }
}

/// Меняет местами pointer-поля двух записей (SwapSortedKeys эталона).
///
/// Вход: `descriptors`; `first`; `second`; `mode`; `barrier`. Выход: нет.
/// Зависимости: [`get_sorted_key_index`], [`set_sorted_key`]. Побочные эффекты: записывает оба поля.
///
/// # Safety
/// Массив обязан быть валидным DescriptorArray; требование безопасности.
pub unsafe fn swap_sorted_keys<B: WriteBarrierHook>(
    descriptors: Tagged<DescriptorArray>,
    first: i32,
    second: i32,
    mode: WriteBarrierMode,
    barrier: &mut B,
) {
    // SAFETY: контракт функции — валидный массив.
    unsafe {
        let first_key = get_sorted_key_index(descriptors, first);
        let second_key = get_sorted_key_index(descriptors, second);
        set_sorted_key(descriptors, first, second_key, mode, barrier);
        set_sorted_key(descriptors, second, first_key, mode, barrier);
    }
}

/// Кучей сортирует pointer-поля по хешу ключа (SortImpl в эталоне).
///
/// Вход: `descriptors`; `len` равное числу действующих дескрипторов.
/// Выход: нет. Зависимости: [`swap_sorted_keys`], [`hash_of`].
/// Побочные эффекты: переписывает pointer-поля всех записей.
///
/// # Safety
/// Массив обязан быть валидным DescriptorArray с вычисленными хешами ключей; требование безопасности.
pub unsafe fn sort_impl(descriptors: Tagged<DescriptorArray>, len: i32) {
    // SAFETY: контракт функции — валидный массив заданной длины.
    unsafe {
        assert_eq!(len, i32::from(number_of_descriptors(descriptors)), "SortImpl: длина не равна числу дескрипторов");
        let mut quiet = NoWriteBarrier;
        for i in 0..len {
            set_pointer_quiet(descriptors, i, i);
        }
        let mut max_parent_index = (len / 2) - 1;
        let mut i = max_parent_index;
        while i >= 0 {
            let mut parent_index = i;
            let parent_hash = hash_of(get_sorted_key(descriptors, i));
            while parent_index <= max_parent_index {
                let mut child_index = 2 * parent_index + 1;
                let mut child_hash = hash_of(get_sorted_key(descriptors, child_index));
                if child_index + 1 < len {
                    let right_hash = hash_of(get_sorted_key(descriptors, child_index + 1));
                    if right_hash > child_hash {
                        child_index += 1;
                        child_hash = right_hash;
                    }
                }
                if child_hash <= parent_hash {
                    break;
                }
                swap_sorted_keys(descriptors, parent_index, child_index, WriteBarrierMode::SkipWriteBarrier, &mut quiet);
                parent_index = child_index;
            }
            i -= 1;
        }
        let mut remaining = len - 1;
        while remaining > 0 {
            swap_sorted_keys(descriptors, 0, remaining, WriteBarrierMode::SkipWriteBarrier, &mut quiet);
            let mut parent_index = 0;
            let parent_hash = hash_of(get_sorted_key(descriptors, 0));
            max_parent_index = (remaining / 2) - 1;
            while parent_index <= max_parent_index {
                let mut child_index = parent_index * 2 + 1;
                let mut child_hash = hash_of(get_sorted_key(descriptors, child_index));
                if child_index + 1 < remaining {
                    let right_hash = hash_of(get_sorted_key(descriptors, child_index + 1));
                    if right_hash > child_hash {
                        child_index += 1;
                        child_hash = right_hash;
                    }
                }
                if child_hash <= parent_hash {
                    break;
                }
                swap_sorted_keys(descriptors, parent_index, child_index, WriteBarrierMode::SkipWriteBarrier, &mut quiet);
                parent_index = child_index;
            }
            remaining -= 1;
        }
    }
}

/// Сортирует дескрипторы при длине больше линейного порога (Sort эталона).
///
/// Вход: `descriptors`. Выход: нет.
/// Зависимости: [`sort_impl`], [`number_of_descriptors`]. Побочные эффекты: переписывает pointer-поля.
///
/// # Safety
/// Массив обязан быть валидным DescriptorArray; требование безопасности.
pub unsafe fn sort(descriptors: Tagged<DescriptorArray>) {
    // SAFETY: контракт функции — валидный массив.
    unsafe {
        let len = i32::from(number_of_descriptors(descriptors));
        if len <= K_MAX_ELEMENTS_FOR_LINEAR_SEARCH {
            return;
        }
        sort_impl(descriptors, len);
    }
}

/// Проверяет отсутствие дубликата имени среди совпадающих хешей назад от вставки.
///
/// Вход: `descriptors`; `key`; `desc_hash`; `insertion_index`. Выход: нет;
/// паника при равенстве ключа (CHECK оригинала как assert).
/// Зависимости: [`get_sorted_key`], [`hash_of`]. Побочные эффекты: паника при дубликате.
///
/// # Safety
/// Массив обязан быть валидным DescriptorArray; требование безопасности.
unsafe fn check_name_collision(
    descriptors: Tagged<DescriptorArray>,
    key: Tagged<Name>,
    desc_hash: u32,
    insertion_index: i32,
) {
    debug_assert!(insertion_index >= 0);
    debug_assert!(insertion_index <= i32::from(number_of_all_descriptors(descriptors)));
    if insertion_index <= 0 {
        return;
    }
    // SAFETY: контракт помощника — валидный массив после вставки.
    unsafe {
        let mut i = insertion_index;
        while i > 0 {
            let current_key = get_sorted_key(descriptors, i - 1);
            if hash_of(current_key) != desc_hash {
                return;
            }
            assert!(current_key != key, "Append: дублирующее имя дескриптора");
            i -= 1;
        }
    }
}

/// Добавляет запись в конец с ведением сортировки (Append эталона;
/// Descriptor-триплет оригинала развёрнут в параметры).
///
/// Вход: `descriptors`; `key`; `value`; `details`; `mode`; `barrier`.
/// Выход: нет. Зависимости: [`set`], [`sort_impl`], [`check_name_collision`].
/// Побочные эффекты: записывает запись, счётчик и pointer-поля при сортировке.
///
/// # Safety
/// Массив обязан быть валидным DescriptorArray с запасом ёмкости; требование безопасности.
pub unsafe fn append<B: WriteBarrierHook>(
    descriptors: Tagged<DescriptorArray>,
    key: Tagged<Name>,
    value: Tagged<MaybeObject>,
    details: PropertyDetails,
    mode: WriteBarrierMode,
    barrier: &mut B,
) {
    // SAFETY: контракт функции — валидный массив с запасом.
    unsafe {
        let descriptor_number = i32::from(number_of_descriptors(descriptors));
        let new_number = descriptor_number + 1;
        assert!(
            new_number <= i32::from(number_of_all_descriptors(descriptors)),
            "Append: превышена ёмкость DescriptorArray"
        );
        set_number_of_descriptors(descriptors, new_number as i16);
        set(descriptors, descriptor_number, key, value, details, mode, barrier);
        debug_assert_ne!(
            super::descriptor_array::fast_iterable(descriptors),
            super::descriptor_array::FastIterableState::JsonFast
        );
        if new_number <= K_MAX_ELEMENTS_FOR_LINEAR_SEARCH {
            assert_eq!(
                linear_search(descriptors, key, descriptor_number),
                K_NOT_FOUND_INDEX,
                "Append: дублирующее имя дескриптора"
            );
            return;
        }
        if new_number == K_MAX_ELEMENTS_FOR_LINEAR_SEARCH + 1 {
            sort_impl(descriptors, new_number);
            let desc_hash = hash_of(key);
            // Индекс вставки оригинала — desc->GetSortedKeyIndex() (pointer деталей).
            check_name_collision(descriptors, key, desc_hash, details.pointer());
            return;
        }
        let desc_hash = hash_of(key);
        let mut collision_hash = 0u32;
        let mut insertion = descriptor_number;
        while insertion > 0 {
            collision_hash = hash_of(get_sorted_key(descriptors, insertion - 1));
            if collision_hash <= desc_hash {
                break;
            }
            let shifted = get_sorted_key_index(descriptors, insertion - 1);
            set_pointer_quiet(descriptors, insertion, shifted);
            insertion -= 1;
        }
        set_pointer_quiet(descriptors, insertion, descriptor_number);
        if collision_hash != desc_hash {
            return;
        }
        check_name_collision(descriptors, key, desc_hash, insertion);
    }
}

#[cfg(test)]
mod tests {
    use super::super::descriptor_array::*;
    use super::super::descriptor_array_sort::*;
    use super::super::hash_seed::HashSeed;
    use super::super::name::hash_of;
    use super::super::property_details::{PropertyConstness, PropertyDetails, PropertyKind, NONE};
    use super::super::smi::from_int;
    use super::super::string_hasher::hash_sequential_u8;
    use super::super::tagged::{DescriptorArray, MaybeObject, Name, Tagged};
    use super::super::tagged_field::{NoWriteBarrier, WriteBarrierMode};

    /// Буферы имён и массива дескрипторов фикстуры.
    struct Fixture {
        words: Vec<u64>,
        _name_bufs: Vec<[u8; 16]>,
        tags: Vec<Tagged<Name>>,
    }

    impl Fixture {
        /// Собирает 40 имён n00..n39 с вычисленными полями хеша и пустой массив.
        fn new() -> Self {
            let seed = HashSeed::default();
            let mut name_bufs: Vec<[u8; 16]> = (0..40).map(|_| [0u8; 16]).collect();
            let mut tags = Vec::new();
            for (i, buf) in name_bufs.iter_mut().enumerate() {
                let text = format!("n{i:02}");
                let raw = hash_sequential_u8(text.as_bytes(), &seed, None);
                buf[8..12].copy_from_slice(&raw.to_le_bytes());
                tags.push(Tagged::<Name>::from_heap_address(buf.as_mut_ptr() as usize));
            }
            Fixture { words: vec![0u64; 123], _name_bufs: name_bufs, tags }
        }

        /// Тегированный массив дескрипторов фикстуры.
        fn descriptors(&mut self) -> Tagged<DescriptorArray> {
            Tagged::<DescriptorArray>::from_heap_address(self.words.as_mut_ptr() as usize)
        }

        /// Детали словарной записи для имени с номером i.
        fn details(i: i32) -> PropertyDetails {
            PropertyDetails::for_dictionary(PropertyKind::Data, NONE, PropertyConstness::Mutable, i)
        }
    }

    /// Проверяет Append через границу сортировки и бинарный поиск после неё.
    #[test]
    fn append_crossing_sort_boundary() {
        let mut fixture = Fixture::new();
        let descriptors = fixture.descriptors();
        // SAFETY: буферы валидны, ёмкость 40 задекларирована.
        unsafe {
            set_number_of_all_descriptors(descriptors, 40);
            set_number_of_descriptors(descriptors, 0);
            for (i, tag) in fixture.tags.iter().enumerate() {
                append(
                    descriptors,
                    *tag,
                    Tagged::<MaybeObject>::from_raw(from_int(i as i32).ptr()),
                    Fixture::details(i as i32),
                    WriteBarrierMode::SkipWriteBarrier,
                    &mut NoWriteBarrier,
                );
            }
            assert_eq!(number_of_descriptors(descriptors), 40);
            let mut previous = 0u32;
            for rank in 0..40 {
                let key = get_sorted_key(descriptors, rank);
                let hash = hash_of(key);
                assert!(hash >= previous, "порядок хешей нарушен на ранге {rank}");
                previous = hash;
            }
            for (i, tag) in fixture.tags.iter().enumerate() {
                assert_eq!(search(descriptors, *tag, 40, false), i as i32);
            }
        }
    }

    /// Проверяет SwapSortedKeys и явный sort на малых массивах.
    #[test]
    fn swap_sorted_keys_direct() {
        let mut fixture = Fixture::new();
        let descriptors = fixture.descriptors();
        let mut barrier = crate::objects::tagged_field::RecordingBarrier::default();
        // SAFETY: буферы валидны, ёмкость задекларирована.
        unsafe {
            set_number_of_all_descriptors(descriptors, 40);
            set_number_of_descriptors(descriptors, 2);
            set(
                descriptors,
                0,
                fixture.tags[3],
                Tagged::<MaybeObject>::from_raw(0x1001),
                Fixture::details(0).set_pointer(0),
                WriteBarrierMode::SkipWriteBarrier,
                &mut barrier,
            );
            set(
                descriptors,
                1,
                fixture.tags[7],
                Tagged::<MaybeObject>::from_raw(0x1009),
                Fixture::details(1).set_pointer(1),
                WriteBarrierMode::SkipWriteBarrier,
                &mut barrier,
            );
            swap_sorted_keys(descriptors, 0, 1, WriteBarrierMode::SkipWriteBarrier, &mut barrier);
            assert_eq!(get_sorted_key(descriptors, 0), fixture.tags[7]);
            assert_eq!(get_sorted_key(descriptors, 1), fixture.tags[3]);
            sort(descriptors);
            assert_eq!(get_sorted_key(descriptors, 0), fixture.tags[7]);
        }
    }

    /// Проверяет панику Append при дублирующем ключе.
    #[test]
    #[should_panic]
    fn append_duplicate_panics() {
        let mut fixture = Fixture::new();
        let descriptors = fixture.descriptors();
        // SAFETY: буферы валидны; дубликат обязан паниковать.
        unsafe {
            set_number_of_all_descriptors(descriptors, 40);
            set_number_of_descriptors(descriptors, 0);
            append(
                descriptors,
                fixture.tags[0],
                Tagged::<MaybeObject>::from_raw(0x1001),
                Fixture::details(0),
                WriteBarrierMode::SkipWriteBarrier,
                &mut NoWriteBarrier,
            );
            append(
                descriptors,
                fixture.tags[0],
                Tagged::<MaybeObject>::from_raw(0x1009),
                Fixture::details(1),
                WriteBarrierMode::SkipWriteBarrier,
                &mut NoWriteBarrier,
            );
        }
    }
}
