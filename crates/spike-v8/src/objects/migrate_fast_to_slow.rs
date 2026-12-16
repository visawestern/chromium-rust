//! Полный цикл миграции быстрых свойств в NameDictionary из
//! `MigrateFastToSlow` (js-objects.cc эталона R0): план шагов по
//! дескрипторам и запись в предоставленный словарь вызывающего.
//!
//! Вход: карта и дескрипторы вызывающего слоя, слова словаря,
//! sentinel-слова undefined/hole и колбэк чтения быстрых полей.
//! Выход: список шагов миграции (ключ, источник значения, словарные
//! детали, нужда в копии HeapNumber) и число вставленных записей.
//! Зависимости: [`super::name_dictionary`] (план хранилища, детали,
//! вставка), [`super::hash_table`] (пробы), `name::hash_of` и
//! `smi::from_int`/`to_int` существующего порта.
//! Побочные эффекты: записывает слова предоставленного словаря;
//! паника при неполной ёмкости или неизвестном источнике.
//! Безопасности: unsafe функции требуют валидные Map/DescriptorArray.


use super::descriptor_array::{get_details, get_key, get_strong_value};
use super::name::hash_of;
use super::name_dictionary::{dictionary_details_for_migration_of, field_storage_of, find_insertion_entry_of, FieldStoragePlan};
use super::property_details::{PropertyDetails, PropertyLocation};
use super::smi::{from_int, to_int};
use super::tagged::{DescriptorArray, Map, Name, Object, Tagged};

pub use super::name_dictionary::K_PROPERTY_ARRAY_DATA_START;
use super::hash_table::{NAME_DICTIONARY_ELEMENTS_START_INDEX, NAME_DICTIONARY_ENTRY_SIZE, NAME_DICTIONARY_ENTRY_VALUE_INDEX};

/// Источник значения мигрируемого свойства.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum MigrationValueSource {
    /// Чтение быстрого поля объекта по плану хранилища (слой объекта).
    FastProperty(FieldStoragePlan),
    /// Сильное значение дескриптора (Descriptor локация).
    DescriptorStrong(Tagged<Object>),
}

/// Шаг миграции одного дескриптора.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct MigrationStep {
    /// Индекс дескриптора.
    pub index: i32,
    /// Ключ свойства.
    pub key: Tagged<Name>,
    /// Источник значения.
    pub source: MigrationValueSource,
    /// Словарные детали (индекс словаря 0).
    pub details: PropertyDetails,
    /// Double-поле Data требует копии HeapNumber фабрикой вызывающего.
    pub needs_heap_number_copy: bool,
}

/// План MigrateFastToSlow-цикла эталона: для каждого собственного
/// дескриптора ключ, источник значения по локации и словарные детали.
///
/// Вход: `map`; `descriptors`; `real_size`; `const_tracking`.
/// Выход: шаги в порядке дескрипторов.
/// Зависимости: [`field_storage_of`], [`dictionary_details_for_migration_of`].
/// Побочные эффекты: нет.
///
/// # Safety
/// Карта и дескрипторы обязаны быть валидными; требование безопасности.
pub unsafe fn plan_fast_to_slow_migration_of(
    map: Tagged<Map>,
    descriptors: Tagged<DescriptorArray>,
    real_size: i32,
    const_tracking: bool,
) -> Vec<MigrationStep> {
    // SAFETY: контракт функции — валидные объекты вызывающего.
    unsafe {
        let mut steps = Vec::with_capacity(real_size as usize);
        for i in 0..real_size {
            let details = get_details(descriptors, i);
            let (source, needs_heap_number_copy) = if details.location() == PropertyLocation::Field {
                (
                    MigrationValueSource::FastProperty(field_storage_of(map, details)),
                    details.kind() == super::property_details::PropertyKind::Data
                        && details.representation() == super::representation::Representation::double(),
                )
            } else {
                (MigrationValueSource::DescriptorStrong(get_strong_value(descriptors, i)), false)
            };
            steps.push(MigrationStep {
                index: i,
                key: get_key(descriptors, i),
                source,
                details: dictionary_details_for_migration_of(details, const_tracking),
                needs_heap_number_copy,
            });
        }
        steps
    }
}

/// Следующий индекс перечисления словаря после миграции
/// (set_next_enumeration_index(real_size + 1) эталона).
pub const fn next_enumeration_index_of(real_size: i32) -> i32 {
    real_size + 1
}

/// Индекс ключа записи в словаре: EntryToIndex формы NameDictionary.
const fn entry_key_index(entry: u32) -> usize {
    (NAME_DICTIONARY_ELEMENTS_START_INDEX as u32 + entry * NAME_DICTIONARY_ENTRY_SIZE as u32) as usize
}

/// Записывает шаги миграции в предоставленный словарь вызывающего
/// (NameDictionary::Add без роста: ёмкость обязана быть достаточной):
/// пробы до не-ключа, запись ключа/значения/деталей, ElementAdded.
///
/// Вход: `dictionary_words` (FixedArray-словарь целиком), `steps`,
/// sentinel-слова `undefined_word`/`hole_word`, `value_for` — чтение
/// значения шага слоем объекта/фабрики вызывающего.
/// Выход: число вставленных записей.
/// Зависимости: [`find_insertion_entry_of`], [`hash_of`].
/// Побочные эффекты: записывает слова словаря и счётчик элементов;
/// паника при невозможности вставки (таблица полна).
///
/// # Safety
/// Слова обязаны быть валидным NameDictionary; ключи шагов — валидные Name; требование безопасности.
pub unsafe fn apply_migration_to_dictionary_of<F: FnMut(&MigrationStep) -> usize>(
    dictionary_words: &mut [usize],
    steps: &[MigrationStep],
    undefined_word: usize,
    hole_word: usize,
    value_for: &mut F,
) -> i32 {
    // SAFETY: контракт функции — валидный словарь вызывающего.
    unsafe {
        let capacity = to_int(Tagged::<Object>::from_raw(dictionary_words[2])) as u32;
        let mut inserted = 0;
        for step in steps {
            let hash = hash_of(step.key);
            let entry = {
                let key_at = |entry: u32| dictionary_words[entry_key_index(entry)];
                let is_key = |word: usize| word != undefined_word && word != hole_word;
                find_insertion_entry_of(capacity, hash, &key_at, &is_key)
            };
            let value = match step.source {
                MigrationValueSource::DescriptorStrong(word) => word.ptr(),
                MigrationValueSource::FastProperty(_) => value_for(step),
            };
            let key_index = entry_key_index(entry);
            assert_eq!(dictionary_words[key_index], undefined_word, "вставка только в пустую запись");
            dictionary_words[key_index] = step.key.ptr();
            dictionary_words[key_index + NAME_DICTIONARY_ENTRY_VALUE_INDEX as usize] = value;
            dictionary_words[key_index + 2] = step.details.as_smi().ptr();
            let nof = to_int(Tagged::<Object>::from_raw(dictionary_words[0]));
            dictionary_words[0] = from_int(nof + 1).ptr();
            inserted += 1;
        }
        inserted
    }
}

#[cfg(test)]
mod tests {
    use super::super::descriptor_array::{set_details as descriptor_set_details, set_key as descriptor_set_key};
    use super::super::map::{set_instance_size_in_words, set_inobject_properties_start_or_constructor_function_index};
    use super::super::map_bits::set_number_of_own_descriptors;
    use super::super::map_fields::set_instance_descriptors;
    use super::super::migrate_fast_to_slow::*;
    use super::super::name_dictionary::FieldStoragePlan;
    use super::super::name::{create_hash_field_value, HashFieldType};
    use super::super::property_details::{PropertyConstness, PropertyDetails, PropertyKind, PropertyLocation, NONE};
    use super::super::representation::Representation;
    use super::super::smi::{from_int, to_int};
    use super::super::tagged::{DescriptorArray, Map, MaybeObject, Name, Object, Tagged};

    /// Буферы фаз: имя (16), карта (72), дескрипторы (128).
    #[repr(align(8))]
    struct NameBuffer([u8; 16]);
    #[repr(align(8))]
    struct MapBuffer([u8; 72]);
    #[repr(align(8))]
    struct DescriptorBuffer([u8; 128]);

    /// Создаёт имя с заданным хешем.
    fn make_name(buf: &mut NameBuffer, hash: u32) -> Tagged<Name> {
        let field = create_hash_field_value(hash, HashFieldType::Hash);
        buf.0[8..12].copy_from_slice(&field.to_le_bytes());
        Tagged::<Name>::from_heap_address(std::ptr::addr_of!(buf.0) as usize)
    }

    /// Запись фикстуры: ключ, вид, локация, constness, представление, слово слота.
    type Entry = (Tagged<Name>, PropertyKind, PropertyLocation, PropertyConstness, Representation, Tagged<Object>);

    /// Создаёт карту с дескрипторами из записей.
    ///
    /// # Safety
    /// Буферы обязаны быть валидными; требование безопасности.
    unsafe fn make_map(
        map_buf: &mut MapBuffer,
        desc_buf: &mut DescriptorBuffer,
        entries: &[Entry],
    ) -> (Tagged<Map>, Tagged<DescriptorArray>) {
        // SAFETY: контракт помощника — валидные буферы вызывающего.
        unsafe {
            let map = Tagged::<Map>::from_heap_address(std::ptr::addr_of_mut!(map_buf.0) as usize);
            let descriptors = Tagged::<DescriptorArray>::from_heap_address(std::ptr::addr_of_mut!(desc_buf.0) as usize);
            std::ptr::write((std::ptr::addr_of_mut!(desc_buf.0) as usize + 10) as *mut u16, entries.len() as u16);
            for (i, (key, kind, location, constness, representation, slot)) in entries.iter().enumerate() {
                let details = PropertyDetails::for_fast_without_index(*kind, NONE, *location, *constness, *representation);
                descriptor_set_key(descriptors, i as i32, *key, super::super::tagged_field::WriteBarrierMode::SkipWriteBarrier, &mut super::super::tagged_field::NoWriteBarrier);
                descriptor_set_details(descriptors, i as i32, details, super::super::tagged_field::WriteBarrierMode::SkipWriteBarrier, &mut super::super::tagged_field::NoWriteBarrier);
                super::super::descriptor_array::set_value(
                    descriptors,
                    i as i32,
                    slot.unchecked_cast::<MaybeObject>(),
                    super::super::tagged_field::WriteBarrierMode::SkipWriteBarrier,
                    &mut super::super::tagged_field::NoWriteBarrier,
                );
            }
            set_instance_descriptors(map, descriptors);
            set_number_of_own_descriptors(map, entries.len() as i32);
            (map, descriptors)
        }
    }

    /// Проверяет план миграции по дескрипторам и карте.
    #[test]
    fn migration_plan() {
        let mut k0_buf = NameBuffer([0u8; 16]);
        let mut k1_buf = NameBuffer([0u8; 16]);
        let mut k2_buf = NameBuffer([0u8; 16]);
        let mut map_buf = MapBuffer([0u8; 72]);
        let mut desc_buf = DescriptorBuffer([0u8; 128]);
        let k0 = make_name(&mut k0_buf, 5);
        let k1 = make_name(&mut k1_buf, 5);
        let k2 = make_name(&mut k2_buf, 20);
        let accessor_value = Tagged::<Object>::from_raw(0x5803);
        let hole = Tagged::<Object>::from_raw(0x5701);
        // SAFETY: все объекты внутри валидных буферов теста.
        unsafe {
            let (map, descriptors) = make_map(
                &mut map_buf,
                &mut desc_buf,
                &[
                    (k0, PropertyKind::Data, PropertyLocation::Field, PropertyConstness::Mutable, Representation::tagged(), hole),
                    (k1, PropertyKind::Data, PropertyLocation::Field, PropertyConstness::Const, Representation::double(), hole),
                    (k2, PropertyKind::Accessor, PropertyLocation::Descriptor, PropertyConstness::Const, Representation::tagged(), accessor_value),
                ],
            );
            set_instance_size_in_words(map, 12);
            set_inobject_properties_start_or_constructor_function_index(map, 8);
            descriptor_set_details(
                descriptors,
                0,
                PropertyDetails::for_fast(PropertyKind::Data, NONE, PropertyLocation::Field, PropertyConstness::Mutable, Representation::tagged(), 0, true),
                super::super::tagged_field::WriteBarrierMode::SkipWriteBarrier,
                &mut super::super::tagged_field::NoWriteBarrier,
            );
            descriptor_set_details(
                descriptors,
                1,
                PropertyDetails::for_fast(PropertyKind::Data, NONE, PropertyLocation::Field, PropertyConstness::Const, Representation::double(), 16, false),
                super::super::tagged_field::WriteBarrierMode::SkipWriteBarrier,
                &mut super::super::tagged_field::NoWriteBarrier,
            );
            let steps = plan_fast_to_slow_migration_of(map, descriptors, 3, true);
            assert_eq!(steps.len(), 3);
            assert_eq!(steps[0].index, 0);
            assert_eq!(steps[0].key, k0);
            assert!(!steps[0].needs_heap_number_copy);
            match steps[0].source {
                MigrationValueSource::FastProperty(plan) => {
                    assert!(plan.is_in_object);
                    assert_eq!(plan.offset_in_words, 0);
                    assert_eq!(plan.first_field_offset_in_storage, 64);
                }
                other => panic!("ожидался FastProperty, получено {other:?}"),
            }
            assert!(steps[1].needs_heap_number_copy);
            match steps[1].source {
                MigrationValueSource::FastProperty(plan) => {
                    assert!(!plan.is_in_object);
                    assert!(plan.is_double);
                    assert_eq!(plan.first_field_offset_in_storage, K_PROPERTY_ARRAY_DATA_START);
                }
                other => panic!("ожидался FastProperty, получено {other:?}"),
            }
            assert_eq!(steps[1].details.constness(), PropertyConstness::Const);
            assert_eq!(steps[2].source, MigrationValueSource::DescriptorStrong(accessor_value));
            assert_eq!(steps[2].details.location(), PropertyLocation::Field);
            assert_eq!(next_enumeration_index_of(3), 4);
        }
    }

    /// Проверяет запись шагов в предоставленный словарь.
    #[test]
    fn apply_migration_to_dictionary() {
        let mut k0_buf = NameBuffer([0u8; 16]);
        let mut k1_buf = NameBuffer([0u8; 16]);
        let mut k2_buf = NameBuffer([0u8; 16]);
        let k0 = make_name(&mut k0_buf, 5);
        let k1 = make_name(&mut k1_buf, 5);
        let k2 = make_name(&mut k2_buf, 20);
        let undefined_word = 0x4d01usize;
        let hole_word = 0x4d03usize;
        // Ёмкость 16: 6 + 16*3 слов.
        let mut words = vec![undefined_word; 54];
        words[0] = from_int(0).ptr();
        words[1] = from_int(0).ptr();
        words[2] = from_int(16).ptr();
        let details0 = PropertyDetails::for_dictionary(PropertyKind::Data, NONE, PropertyConstness::Mutable, 0);
        let details1 = PropertyDetails::for_dictionary(PropertyKind::Data, NONE, PropertyConstness::Const, 0);
        let details2 = PropertyDetails::for_dictionary(PropertyKind::Accessor, NONE, PropertyConstness::Const, 0);
        let steps = vec![
            MigrationStep { index: 0, key: k0, source: MigrationValueSource::FastProperty(FieldStoragePlan { offset_in_words: 0, is_in_object: true, is_double: false, inobject_property_count: 4, first_field_offset_in_storage: 64, storage_offset_bytes: 64 }), details: details0, needs_heap_number_copy: false },
            MigrationStep { index: 1, key: k1, source: MigrationValueSource::FastProperty(FieldStoragePlan { offset_in_words: 2, is_in_object: false, is_double: true, inobject_property_count: 4, first_field_offset_in_storage: K_PROPERTY_ARRAY_DATA_START, storage_offset_bytes: K_PROPERTY_ARRAY_DATA_START + 16 }), details: details1, needs_heap_number_copy: true },
            MigrationStep { index: 2, key: k2, source: MigrationValueSource::DescriptorStrong(Tagged::<Object>::from_raw(0x5803)), details: details2, needs_heap_number_copy: false },
        ];
        let mut calls = 0;
        let mut values = [0x5901usize, 0x5903].into_iter();
        let mut value_for = |_step: &MigrationStep| {
            calls += 1;
            values.next().unwrap()
        };
        let inserted = {
            // SAFETY: слова буфера валидны как NameDictionary теста.
            unsafe { apply_migration_to_dictionary_of(&mut words, &steps, undefined_word, hole_word, &mut value_for) }
        };
        assert_eq!(inserted, 3);
        assert_eq!(calls, 2);
        assert_eq!(to_int(Tagged::<Object>::from_raw(words[0])), 3);
        // k0 hash 5 → entry 5 → index 21.
        assert_eq!(words[21], k0.ptr());
        assert_eq!(words[22], 0x5901);
        assert_eq!(words[23], details0.as_smi().ptr());
        // k1 тот же hash → коллизия → entry 6 → index 24.
        assert_eq!(words[24], k1.ptr());
        assert_eq!(words[25], 0x5903);
        assert_eq!(words[26], details1.as_smi().ptr());
        // k2 hash 20 → entry 4 → index 18; значение из DescriptorStrong.
        assert_eq!(words[18], k2.ptr());
        assert_eq!(words[19], 0x5803);
        assert_eq!(words[20], details2.as_smi().ptr());
    }
}
