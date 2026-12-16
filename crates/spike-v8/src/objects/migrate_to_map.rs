//! `JSObject::MigrateToMap`, маршрут `MigrateFastToFast`,
//! `Map::InstancesNeedRewriting` и `Map::GetFieldCounts` (js-objects.cc,
//! map.cc) эталона R0 поверх планов раундов 197-229.
//!
//! Вход: признаки карт/дескрипторов и размеры вызывающего слоя.
//! Выход: вид миграции, маршрут быстрой миграции, необходимость
//! перезаписи и размеры, счётчики полей по constness.
//! Зависимости: DescriptorArray get_details порта.
//! Побочные эффекты: нет; паника при CHECK/DCHECK оригинала.
//! Безопасности: unsafe функция чтения дескрипторов требует валидный массив.


use super::descriptor_array::get_details;
use super::property_details::{PropertyConstness, PropertyLocation};
use super::tagged::{DescriptorArray, Tagged};

/// Вид миграции MigrateToMap эталона.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum MigrateKind {
    /// Карты совпали: ничего.
    Noop,
    /// Словарная в словарную: только установка карты.
    SlowToSlow,
    /// Быстрая в быструю: MigrateFastToFast.
    FastToFast,
    /// Быстрая в словарную: MigrateFastToSlow.
    FastToSlow,
}

/// MigrateToMap: совпадение карт — выход; словарная старая требует
/// словарной новой (CHECK) и просто ставит карту; иначе быстрая ветка
/// по новой карте.
pub fn migrate_kind_of(same_map: bool, old_is_dictionary_map: bool, new_is_dictionary_map: bool) -> MigrateKind {
    if same_map {
        return MigrateKind::Noop;
    }
    if old_is_dictionary_map {
        assert!(new_is_dictionary_map, "MigrateToMap: словарная старая карта требует словарной новой (MigrateSlowToFast иначе)");
        return MigrateKind::SlowToSlow;
    }
    if !new_is_dictionary_map {
        MigrateKind::FastToFast
    } else {
        MigrateKind::FastToSlow
    }
}

/// Маршрут MigrateFastToFast.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum FastToFastRoute {
    /// Просто установить карту (опционально инициализировав double-бокс).
    SetMap {
        /// Поле double: выделить HeapNumber с hole NaN и записать.
        initialize_double_box: bool,
    },
    /// Расширить backing store и инициализировать новую запись.
    GrowBackingStore {
        /// Прирост PropertyArray.
        grow_by: i32,
        /// Значение новой записи — HeapNumber hole NaN вместо uninitialized.
        initialize_double: bool,
    },
    /// Общая перезапись экземпляра (проверка InstancesNeedRewriting).
    GeneralRewrite,
}

/// Маршрут MigrateFastToFast: в регулярной транзиции равные поля,
/// Descriptor-запись или место в хранилище дают установку карты;
/// иначе рост backing store на unused+1. Нерегулярная транзиция идёт
/// в общую перезапись.
#[allow(clippy::too_many_arguments)]
pub fn fast_to_fast_route_of(
    is_regular_transition: bool,
    nof_equal: bool,
    last_details_location_descriptor: bool,
    field_index_is_inobject: bool,
    outobject_array_index: i32,
    property_array_length: u32,
    unused_property_fields: i32,
    last_details_representation_is_double: bool,
) -> FastToFastRoute {
    if !is_regular_transition {
        return FastToFastRoute::GeneralRewrite;
    }
    if nof_equal {
        return FastToFastRoute::SetMap { initialize_double_box: false };
    }
    if last_details_location_descriptor {
        return FastToFastRoute::SetMap { initialize_double_box: false };
    }
    if field_index_is_inobject || (outobject_array_index as u32) < property_array_length {
        return FastToFastRoute::SetMap {
            initialize_double_box: last_details_representation_is_double,
        };
    }
    assert!(unused_property_fields >= 0, "MigrateFastToFast: unused неотрицателен");
    FastToFastRoute::GrowBackingStore {
        grow_by: unused_property_fields + 1,
        initialize_double: last_details_representation_is_double,
    }
}

/// InstancesNeedRewriting эталона: переписать если число полей изменилось
/// или сменился double-признак любого дескриптора; иначе достаточно
/// установки карты, если in-object не уменьшился или все поля помещаются
/// в новый in-object размер равный полям плюс unused.
pub fn instances_need_rewriting_of(
    target_number_of_fields: i32,
    old_number_of_fields: i32,
    any_double_representation_mismatch: bool,
    target_inobject: i32,
    old_inobject: i32,
    target_unused: i32,
) -> bool {
    assert!(
        target_number_of_fields >= old_number_of_fields,
        "InstancesNeedRewriting: целевое число полей не меньше старого"
    );
    if target_number_of_fields != old_number_of_fields {
        return true;
    }
    if any_double_representation_mismatch {
        return true;
    }
    if target_inobject == old_inobject {
        return false;
    }
    assert!(target_inobject < old_inobject, "InstancesNeedRewriting: in-object только уменьшился");
    if target_number_of_fields <= target_inobject {
        assert!(
            target_number_of_fields + target_unused == target_inobject,
            "InstancesNeedRewriting: сумма полей и unused равна in-object"
        );
        return false;
    }
    true
}

/// Размеры общей перезаписи MigrateFastToFast: total = поля + unused,
/// external = total − in-object (DCHECK неотрицательности как assert).
pub const fn migration_rewrite_sizes_of(number_of_fields: i32, inobject: i32, unused: i32) -> (i32, i32) {
    let total_size = number_of_fields + unused;
    let external = total_size - inobject;
    assert!(external >= 0, "MigrateFastToFast: external неотрицателен");
    (total_size, external)
}

/// GetFieldCounts эталона: число Field-записей по constness.
///
/// # Safety
/// Дескрипторы обязаны быть валидным DescriptorArray; требование безопасности.
pub unsafe fn get_field_counts_of(descriptors: Tagged<DescriptorArray>, nof: i32) -> (i32, i32) {
    // SAFETY: контракт функции — валидный массив вызывающего.
    unsafe {
        let mut mutable_count = 0;
        let mut const_count = 0;
        for i in 0..nof {
            let details = get_details(descriptors, i);
            if details.location() == PropertyLocation::Field {
                match details.constness() {
                    PropertyConstness::Mutable => mutable_count += 1,
                    PropertyConstness::Const => const_count += 1,
                }
            }
        }
        (mutable_count, const_count)
    }
}

#[cfg(test)]
mod tests {
    use super::super::descriptor_array::{set_details as descriptor_set_details, set_key as descriptor_set_key};
    use super::super::migrate_to_map::*;
    use super::super::property_details::{PropertyConstness, PropertyDetails, PropertyKind, PropertyLocation, NONE};
    use super::super::representation::Representation;
    use super::super::tagged::{DescriptorArray, Name, Tagged};
    use super::super::tagged_field::{NoWriteBarrier, WriteBarrierMode};

    /// Буферы: дескрипторы (128), имя (16).
    #[repr(align(8))]
    struct DescriptorBuffer([u8; 128]);
    #[repr(align(8))]
    struct NameBuffer([u8; 16]);

    /// Дескрипторы из (локация, constness) записей.
    ///
    /// # Safety
    /// Буферы обязаны быть валидными; требование безопасности.
    unsafe fn make_descriptors(desc_buf: &mut DescriptorBuffer, name_buf: &mut NameBuffer, entries: &[(PropertyLocation, PropertyConstness)]) -> Tagged<DescriptorArray> {
        // SAFETY: контракт помощника — валидные буферы вызывающего.
        unsafe {
            let name = Tagged::<Name>::from_heap_address(std::ptr::addr_of!(name_buf.0) as usize);
            let descriptors = Tagged::<DescriptorArray>::from_heap_address(std::ptr::addr_of_mut!(desc_buf.0) as usize);
            std::ptr::write((std::ptr::addr_of_mut!(desc_buf.0) as usize + 10) as *mut u16, entries.len() as u16);
            let hole = Tagged::<super::super::tagged::Object>::from_raw(0x5801);
            for (i, (location, constness)) in entries.iter().enumerate() {
                let details = PropertyDetails::for_fast_without_index(PropertyKind::Data, NONE, *location, *constness, Representation::tagged());
                descriptor_set_key(descriptors, i as i32, name, WriteBarrierMode::SkipWriteBarrier, &mut NoWriteBarrier);
                descriptor_set_details(descriptors, i as i32, details, WriteBarrierMode::SkipWriteBarrier, &mut NoWriteBarrier);
                super::super::descriptor_array::set_value(
                    descriptors,
                    i as i32,
                    hole.unchecked_cast::<super::super::tagged::MaybeObject>(),
                    WriteBarrierMode::SkipWriteBarrier,
                    &mut NoWriteBarrier,
                );
            }
            descriptors
        }
    }

    /// Проверяет диспетчеризацию MigrateToMap.
    #[test]
    fn migrate_kind_dispatch() {
        assert_eq!(migrate_kind_of(true, false, false), MigrateKind::Noop);
        assert_eq!(migrate_kind_of(false, true, true), MigrateKind::SlowToSlow);
        assert_eq!(migrate_kind_of(false, false, false), MigrateKind::FastToFast);
        assert_eq!(migrate_kind_of(false, false, true), MigrateKind::FastToSlow);
    }

    /// Проверяет CHECK dictionary режима при словарной старой карте.
    #[test]
    #[should_panic]
    fn slow_to_fast_check_panics() {
        let _ = migrate_kind_of(false, true, false);
    }

    /// Проверяет маршрут MigrateFastToFast в регулярной транзиции.
    #[test]
    fn fast_to_fast_routes() {
        use FastToFastRoute::{GeneralRewrite, GrowBackingStore, SetMap};
        // Нерегулярная транзиция: общая перезапись.
        assert_eq!(fast_to_fast_route_of(false, true, true, true, 0, 4, 0, false), GeneralRewrite);
        // Равное число полей: просто карта.
        assert_eq!(fast_to_fast_route_of(true, true, false, false, 9, 4, 0, false), SetMap { initialize_double_box: false });
        // Descriptor последняя: просто карта.
        assert_eq!(fast_to_fast_route_of(true, false, true, false, 9, 4, 0, true), SetMap { initialize_double_box: false });
        // in-object: карта с double-боксом.
        assert_eq!(fast_to_fast_route_of(true, false, false, true, 9, 4, 0, true), SetMap { initialize_double_box: true });
        // место в backing store: карта с double-боксом.
        assert_eq!(fast_to_fast_route_of(true, false, false, false, 2, 4, 0, true), SetMap { initialize_double_box: true });
        // нет места: рост на unused+1 с double-значением.
        assert_eq!(
            fast_to_fast_route_of(true, false, false, false, 9, 4, 2, true),
            GrowBackingStore { grow_by: 3, initialize_double: true }
        );
        assert_eq!(
            fast_to_fast_route_of(true, false, false, false, 9, 4, 2, false),
            GrowBackingStore { grow_by: 3, initialize_double: false }
        );
    }

    /// Проверяет InstancesNeedRewriting.
    #[test]
    fn instances_need_rewriting_branches() {
        // Добавлены поля.
        assert!(instances_need_rewriting_of(5, 4, false, 4, 4, 0));
        // Smi заменён double.
        assert!(instances_need_rewriting_of(4, 4, true, 4, 4, 0));
        // Ничего не меняется.
        assert!(!instances_need_rewriting_of(4, 4, false, 4, 4, 0));
        // In-object уменьшился, все поля помещаются.
        assert!(!instances_need_rewriting_of(3, 3, false, 3, 4, 0));
        // In-object уменьшился, поля не помещаются.
        assert!(instances_need_rewriting_of(4, 4, false, 3, 4, 0));
    }

    /// Проверяет панику суммы полей и in-object (DCHECK оригинала).
    #[test]
    #[should_panic]
    fn instances_need_rewriting_sum_panics() {
        let _ = instances_need_rewriting_of(3, 3, false, 3, 4, 2);
    }

    /// Проверяет размеры общей перезаписи.
    #[test]
    fn rewrite_sizes() {
        assert_eq!(migration_rewrite_sizes_of(3, 2, 1), (4, 2));
        assert_eq!(migration_rewrite_sizes_of(3, 2, 0), (3, 1));
    }

    /// Проверяет панику отрицательного внешнего размера (DCHECK).
    #[test]
    #[should_panic]
    fn rewrite_sizes_negative_panics() {
        let _ = migration_rewrite_sizes_of(1, 4, -1);
    }

    /// Проверяет GetFieldCounts.
    #[test]
    fn field_counts() {
        let mut desc_buf = DescriptorBuffer([0u8; 128]);
        let mut name_buf = NameBuffer([0u8; 16]);
        // SAFETY: буферы валидны.
        unsafe {
            let descriptors = make_descriptors(
                &mut desc_buf,
                &mut name_buf,
                &[
                    (PropertyLocation::Field, PropertyConstness::Mutable),
                    (PropertyLocation::Descriptor, PropertyConstness::Const),
                    (PropertyLocation::Field, PropertyConstness::Const),
                    (PropertyLocation::Field, PropertyConstness::Mutable),
                ],
            );
            assert_eq!(get_field_counts_of(descriptors, 4), (2, 1));
            assert_eq!(get_field_counts_of(descriptors, 2), (1, 0));
        }
    }
}
