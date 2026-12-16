//! Хвост `MigrateFastToSlow` (js-objects.cc): усадка размера
//! экземпляра, установка карты/свойств и очистка in-object пространства
//! через `FieldIndex::ForPropertyIndex` (field-index-inl.h) эталона R0.
//!
//! Вход: размеры экземпляров, in-object счётчик и старт вызывающего слоя,
//! слова объекта.
//! Выход: план хвоста (дельта, усадка, очищаемые смещения) и запись нулей.
//! Зависимости: `offset_of_element_at` PropertyArray порта.
//! Побочные эффекты: записывает слова объекта при очистке.
//! Безопасности: unsafe нет (границы проверяются паникой).


use super::name_dictionary::K_PROPERTY_ARRAY_DATA_START;
use super::property_array::offset_of_element_at;

/// План FieldIndex::ForPropertyIndex: in-object смещение от начала объекта
/// либо индекс в PropertyArray.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct PropertyIndexPlan {
    /// Поле в объекте (иначе в PropertyArray).
    pub is_in_object: bool,
    /// Смещение в словах от начала хранилища.
    pub offset_in_words: i32,
    /// Начало данных хранилища в байтах.
    pub first_field_offset_in_storage: usize,
    /// Число in-object свойств карты.
    pub inobject_property_count: i32,
}

/// ForPropertyIndex эталона: in-object смещение (start + индекс) слов,
/// вне объекта — OffsetOfElementAt(index − count) в словах от начала
/// PropertyArray с хранилищем от 8 байт.
pub fn property_index_plan_of(property_index: i32, inobject_property_count: i32, inobject_start_words: u8) -> PropertyIndexPlan {
    if property_index < inobject_property_count {
        PropertyIndexPlan {
            is_in_object: true,
            offset_in_words: inobject_start_words as i32 + property_index,
            first_field_offset_in_storage: inobject_start_words as usize * 8,
            inobject_property_count,
        }
    } else {
        PropertyIndexPlan {
            is_in_object: false,
            offset_in_words: offset_of_element_at(property_index - inobject_property_count) / 8,
            first_field_offset_in_storage: K_PROPERTY_ARRAY_DATA_START,
            inobject_property_count,
        }
    }
}

/// План хвоста MigrateFastToSlow: дельта размеров (DCHECK неотрицательной
/// как assert), усадка при положительной дельте и in-object смещения
/// очищаемых полей.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct MigrateFastToSlowTailPlan {
    /// Старый размер минус новый.
    pub instance_size_delta: i32,
    /// Требуется NotifyObjectSizeChange.
    pub shrink_object: bool,
    /// Смещения в словах очищаемых in-object полей.
    pub cleared_inobject_field_offsets_in_words: Vec<i32>,
}

/// Строит план хвоста по размерам и in-object раскладке новой карты.
pub fn migrate_fast_to_slow_tail_plan_of(
    old_instance_size: i32,
    new_instance_size: i32,
    inobject_properties: i32,
    inobject_start_words: u8,
) -> MigrateFastToSlowTailPlan {
    let instance_size_delta = old_instance_size - new_instance_size;
    assert!(instance_size_delta >= 0, "MigrateFastToSlow: размер экземпляра только уменьшается");
    let cleared_inobject_field_offsets_in_words = (0..inobject_properties)
        .map(|i| property_index_plan_of(i, inobject_properties, inobject_start_words).offset_in_words)
        .collect();
    MigrateFastToSlowTailPlan {
        instance_size_delta,
        shrink_object: instance_size_delta > 0,
        cleared_inobject_field_offsets_in_words,
    }
}

/// Записывает нулевое Smi-слово в каждое очищаемое in-object поле
/// предоставленных слов объекта; за пределами слов паника границы.
pub fn clear_inobject_fields_of(object_words: &mut [usize], plan: &MigrateFastToSlowTailPlan, smi_zero_word: usize) {
    for offset in &plan.cleared_inobject_field_offsets_in_words {
        let index = *offset as usize;
        assert!(index < object_words.len(), "MigrateFastToSlow: in-object поле вне слов объекта");
        object_words[index] = smi_zero_word;
    }
}

#[cfg(test)]
mod tests {
    use super::super::migrate_to_slow_tail::*;

    /// Проверяет план FieldIndex::ForPropertyIndex.
    #[test]
    fn property_index_plans() {
        let in_object = property_index_plan_of(0, 3, 4);
        assert!(in_object.is_in_object);
        assert_eq!(in_object.offset_in_words, 4);
        assert_eq!(in_object.first_field_offset_in_storage, 32);
        assert_eq!(in_object.inobject_property_count, 3);
        let last_in_object = property_index_plan_of(2, 3, 4);
        assert!(last_in_object.is_in_object);
        assert_eq!(last_in_object.offset_in_words, 6);
        // Первый вне объекта: PropertyArray offset 0 (заголовок 16 байт → слово 2).
        let first_out = property_index_plan_of(3, 3, 4);
        assert!(!first_out.is_in_object);
        assert_eq!(first_out.offset_in_words, 2);
        assert_eq!(first_out.first_field_offset_in_storage, 16);
        // Третий вне объекта: элемент 2 (32 байта → слово 4).
        let third_out = property_index_plan_of(5, 3, 4);
        assert!(!third_out.is_in_object);
        assert_eq!(third_out.offset_in_words, 4);
    }

    /// Проверяет план хвоста: усадка и очищаемые in-object смещения.
    #[test]
    fn tail_plan() {
        let plan = migrate_fast_to_slow_tail_plan_of(96, 64, 2, 4);
        assert_eq!(plan.instance_size_delta, 32);
        assert!(plan.shrink_object);
        assert_eq!(plan.cleared_inobject_field_offsets_in_words, vec![4, 5]);
        let same = migrate_fast_to_slow_tail_plan_of(64, 64, 0, 4);
        assert_eq!(same.instance_size_delta, 0);
        assert!(!same.shrink_object);
        assert!(same.cleared_inobject_field_offsets_in_words.is_empty());
    }

    /// Проверяет панику роста размера экземпляра (DCHECK оригинала).
    #[test]
    #[should_panic]
    fn tail_plan_growing_panics() {
        let _ = migrate_fast_to_slow_tail_plan_of(64, 96, 0, 4);
    }

    /// Проверяет очистку in-object полей предоставленных слов объекта.
    #[test]
    fn clear_inobject_fields() {
        let plan = migrate_fast_to_slow_tail_plan_of(96, 64, 2, 4);
        let mut words = vec![0xABCDusize; 8];
        clear_inobject_fields_of(&mut words, &plan, 0);
        assert_eq!(words, vec![0xABCD, 0xABCD, 0xABCD, 0xABCD, 0, 0, 0xABCD, 0xABCD]);
    }

    /// Проверяет панику очистки за пределами слов (граница порта).
    #[test]
    #[should_panic]
    fn clear_beyond_words_panics() {
        let plan = migrate_fast_to_slow_tail_plan_of(96, 64, 2, 7);
        let mut words = vec![0usize; 8];
        clear_inobject_fields_of(&mut words, &plan, 0);
    }
}
