//! `ClassBoilerplate` из `objects/literal-objects.h` эталона R0
//! (вынесено из literal_objects.rs по пределу 600 строк; реэкспорт оттуда).
//! Раскладка поверх Struct (8): arguments_count Smi @8,
//! static/instance property и elements шаблоны Object и computed
//! FixedArray по полям эталона; заголовок 64.

use super::tagged::{FixedArray, HeapObject, Object, Tagged, ClassBoilerplate};
use super::tagged_field::{WriteBarrierHook, WriteBarrierMode};
use super::literal_objects::{member_at, set_smi_at, smi_at, untagged, K_CB_ARGUMENTS_COUNT_OFFSET, K_CB_INSTANCE_COMPUTED_PROPERTIES_OFFSET, K_CB_INSTANCE_ELEMENTS_TEMPLATE_OFFSET, K_CB_INSTANCE_PROPERTIES_TEMPLATE_OFFSET, K_CB_STATIC_COMPUTED_PROPERTIES_OFFSET, K_CB_STATIC_ELEMENTS_TEMPLATE_OFFSET, K_CB_STATIC_PROPERTIES_TEMPLATE_OFFSET};
use crate::base::bit_field::{BitField, BitFieldValue};

/// Вид значения computed-записи класса (ValueKind в эталоне).
#[repr(u32)]
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ClassValueKind {
    /// Данные.
    Data = 0,
    /// Геттер.
    Getter = 1,
    /// Сеттер.
    Setter = 2,
    /// Авто-аксессор.
    AutoAccessor = 3,
}

impl ClassValueKind {
    /// Числовое значение вида.
    pub const fn value(self) -> u32 {
        self as u32
    }
}

impl BitFieldValue<u32> for ClassValueKind {
    /// Преобразует значение в базовое слово.
    fn to_base(self) -> u32 {
        self.value()
    }

    /// Преобразует слово обратно; недопустимые паникуют.
    fn from_base(value: u32) -> Self {
        match value {
            0 => ClassValueKind::Data,
            1 => ClassValueKind::Getter,
            2 => ClassValueKind::Setter,
            3 => ClassValueKind::AutoAccessor,
            _ => panic!("недопустимый ClassValueKind из битового поля: {value}"),
        }
    }
}

/// Поле вида значения computed-записи (сдвиг 0 размер 2).
pub type ValueKindBits = BitField<ClassValueKind, u32, 0, 2>;
/// Поле индекса ключа computed-записи (сдвиг 2 размер 29).
pub type KeyIndexBits = BitField<u32, u32, 2, 29>;

/// Кодирует слово computed-записи класса
/// (ComputedEntryFlags эталона: вид в младших 2 битах, индекс выше).
///
/// Вход: `kind`; `key_index`. Выход: слово записи.
/// Зависимости: нет. Побочные эффекты: паника при индексе вне 29 бит.
pub fn encode_computed_entry(kind: ClassValueKind, key_index: u32) -> u32 {
    ValueKindBits::encode(kind) | KeyIndexBits::encode(key_index)
}

/// Вид значения из слова computed-записи.
///
/// Вход: `word`. Выход: вид значения. Зависимости: нет. Побочные эффекты: нет.
pub fn computed_entry_value_kind(word: u32) -> ClassValueKind {
    ValueKindBits::decode(word)
}

/// Индекс ключа из слова computed-записи.
///
/// Вход: `word`. Выход: индекс ключа. Зависимости: нет. Побочные эффекты: нет.
pub fn computed_entry_key_index(word: u32) -> u32 {
    KeyIndexBits::decode(word)
}


macro_rules! lit_slot {
    ($getter:ident, $setter:ident, $host:ty, $ty:ty, $offset:ident) => {
        /// Читает слот обычной загрузкой.
        ///
        /// Вход: `info`. Выход: значение слота. Зависимости: [`member_at`]. Побочные эффекты: нет.
        ///
        /// # Safety
        /// Объект обязан быть валидным владельцем слота; требование безопасности.
        pub unsafe fn $getter(info: Tagged<$host>) -> Tagged<$ty> {
            // SAFETY: контракт аксессора — валидный владелец слота.
            unsafe {
                member_at::<$ty>(untagged(info.ptr()), $offset).load()
            }
        }

        /// Записывает слот с барьером.
        ///
        /// Вход: `info`; `value`; `mode`; `barrier`. Выход: нет.
        /// Зависимости: [`member_at`]. Побочные эффекты: записывает слот и вызывает барьер.
        ///
        /// # Safety
        /// Объект обязан быть валидным владельцем слота; требование безопасности.
        pub unsafe fn $setter<B: WriteBarrierHook>(
            info: Tagged<$host>,
            value: Tagged<$ty>,
            mode: WriteBarrierMode,
            barrier: &mut B,
        ) {
            // SAFETY: контракт аксессора — валидный владелец слота.
            unsafe {
                member_at::<$ty>(untagged(info.ptr()), $offset)
                    .store_with_barrier(info.unchecked_cast::<HeapObject>(), value, mode, barrier);
            }
        }
    };
}

lit_slot!(static_properties_template_of, set_static_properties_template, ClassBoilerplate, Object, K_CB_STATIC_PROPERTIES_TEMPLATE_OFFSET);
lit_slot!(static_elements_template_of, set_static_elements_template, ClassBoilerplate, Object, K_CB_STATIC_ELEMENTS_TEMPLATE_OFFSET);
lit_slot!(static_computed_properties_of, set_static_computed_properties, ClassBoilerplate, FixedArray, K_CB_STATIC_COMPUTED_PROPERTIES_OFFSET);
lit_slot!(instance_properties_template_of, set_instance_properties_template, ClassBoilerplate, Object, K_CB_INSTANCE_PROPERTIES_TEMPLATE_OFFSET);
lit_slot!(instance_elements_template_of, set_instance_elements_template, ClassBoilerplate, Object, K_CB_INSTANCE_ELEMENTS_TEMPLATE_OFFSET);
lit_slot!(instance_computed_properties_of, set_instance_computed_properties, ClassBoilerplate, FixedArray, K_CB_INSTANCE_COMPUTED_PROPERTIES_OFFSET);

/// Читает arguments_count_ как Smi int.
///
/// Вход: `boilerplate`. Выход: число аргументов DefineClass.
/// Зависимости: [`smi_at`]. Побочные эффекты: нет.
///
/// # Safety
/// Объект обязан быть валидным ClassBoilerplate; требование безопасности.
pub unsafe fn arguments_count_of(boilerplate: Tagged<ClassBoilerplate>) -> i32 {
    // SAFETY: контракт функции — валидный ClassBoilerplate.
    unsafe {
        smi_at(untagged(boilerplate.ptr()), K_CB_ARGUMENTS_COUNT_OFFSET)
    }
}

/// Записывает arguments_count_ без барьера.
///
/// Вход: `boilerplate`; `value`. Выход: нет.
/// Зависимости: [`set_smi_at`]. Побочные эффекты: записывает слот.
///
/// # Safety
/// Объект обязан быть валидным изменяемым ClassBoilerplate; требование безопасности.
pub unsafe fn set_arguments_count(boilerplate: Tagged<ClassBoilerplate>, value: i32) {
    // SAFETY: контракт функции — валидный изменяемый ClassBoilerplate.
    unsafe {
        set_smi_at(untagged(boilerplate.ptr()), K_CB_ARGUMENTS_COUNT_OFFSET, value);
    }
}

