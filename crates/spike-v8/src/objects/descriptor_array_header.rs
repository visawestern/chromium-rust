//! Заголовок DescriptorArray и EnumCache из descriptor-array.h эталона
//! (вынесен из descriptor_array.rs по пределу 600 строк; реэкспорт оттуда).

use super::descriptor_array::{
    K_DESCRIPTOR_ARRAY_ALL_COUNT_OFFSET, K_DESCRIPTOR_ARRAY_COUNT_OFFSET, K_DESCRIPTOR_ARRAY_ENTRY_SIZE,
    K_DESCRIPTOR_ARRAY_ENUM_CACHE_OFFSET, K_DESCRIPTOR_ARRAY_FLAGS_OFFSET, K_DESCRIPTOR_ARRAY_HEADER_SIZE,
    K_ENTRY_DETAILS_INDEX, K_ENTRY_KEY_INDEX, K_ENTRY_SIZE, K_ENTRY_VALUE_INDEX, K_ENUM_CACHE_INDICES_OFFSET,
    K_ENUM_CACHE_KEYS_OFFSET,
};
use super::tagged::{DescriptorArray, EnumCache, FixedArray, HeapObject, Tagged, K_HEAP_OBJECT_TAG};
use super::tagged_field::{WriteBarrierHook, WriteBarrierMode};
use super::tagged_member::TaggedMember;
use crate::base::bit_field::{BitField, BitFieldValue};
use std::sync::atomic::{AtomicU16, AtomicU32, Ordering};

/// Адрес объекта enum cache без тега.
///
/// Вход: `cache`. Выход: адрес в куче. Зависимости: нет. Побочные эффекты: нет.
const fn cache_address(cache: Tagged<EnumCache>) -> usize {
    cache.ptr().wrapping_sub(K_HEAP_OBJECT_TAG)
}

/// Состояние JSON-быстрой итерации дескрипторов (FastIterableState).
#[repr(u32)]
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum FastIterableState {
    /// Быстро итерируемо.
    JsonFast = 0b00,
    /// Медленно итерируемо.
    JsonSlow = 0b01,
    /// Неизвестно.
    Unknown = 0b11,
}

impl FastIterableState {
    /// Числовое значение состояния.
    pub const fn value(self) -> u32 {
        self as u32
    }
}

impl BitFieldValue<u32> for FastIterableState {
    /// Преобразует состояние в базовое слово приведением.
    fn to_base(self) -> u32 {
        self.value()
    }

    /// Преобразует слово обратно в состояние; недопустимые значения паникуют.
    fn from_base(value: u32) -> Self {
        match value {
            0b00 => FastIterableState::JsonFast,
            0b01 => FastIterableState::JsonSlow,
            0b11 => FastIterableState::Unknown,
            _ => panic!("недопустимое FastIterableState из битового поля: {value}"),
        }
    }
}

/// Биты fast-iterable состояния во флаге (сдвиг 0 размер 2).
pub type FastIterableBits = BitField<FastIterableState, u32, 0, 2>;

/// Адрес объекта массива без тега.
///
/// Вход: `descriptors`. Выход: адрес в куче. Зависимости: нет. Побочные эффекты: нет.
const fn array_address(descriptors: Tagged<DescriptorArray>) -> usize {
    descriptors.ptr().wrapping_sub(K_HEAP_OBJECT_TAG)
}

/// Атомарное u16 поле по смещению от адреса объекта.
///
/// Вход: `address`; `offset`. Выход: ссылка на AtomicU16.
/// Зависимости: нет. Побочные эффекты: нет.
///
/// # Safety
/// Смещение обязано указывать на валидное выровненное поле; требование безопасности.
unsafe fn atomic_u16_at<'a>(address: usize, offset: usize) -> &'a AtomicU16 {
    // SAFETY: контракт помощника — валидное выровненное поле по смещению.
    unsafe {
        &*((address + offset) as *const AtomicU16)
    }
}

/// Атомарное u32 поле по смещению от адреса объекта.
///
/// Вход: `address`; `offset`. Выход: ссылка на AtomicU32.
/// Зависимости: нет. Побочные эффекты: нет.
///
/// # Safety
/// Смещение обязано указывать на валидное выровненное поле; требование безопасности.
unsafe fn atomic_u32_at<'a>(address: usize, offset: usize) -> &'a AtomicU32 {
    // SAFETY: контракт помощника — валидное выровненное поле по смещению.
    unsafe {
        &*((address + offset) as *const AtomicU32)
    }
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

/// Ссылка на TaggedMember-поле enum cache по смещению.
///
/// Вход: `cache`; `offset`. Выход: ссылка на член поля.
/// Зависимости: [`cache_address`]. Побочные эффекты: нет.
///
/// # Safety
/// Смещение обязано указывать на валидное поле EnumCache; требование безопасности.
unsafe fn cache_member_at<'a, T>(cache: Tagged<EnumCache>, offset: usize) -> &'a TaggedMember<T> {
    // SAFETY: контракт помощника — валидное поле EnumCache по смещению.
    unsafe {
        &*((cache_address(cache) + offset) as *const TaggedMember<T>)
    }
}

/// Размер для заданного числа всех дескрипторов (SizeFor в эталоне).
///
/// Вход: `number_of_all`. Выход: header + n * 24 с wrap-арифметикой.
/// Зависимости: нет. Побочные эффекты: нет.
pub const fn size_for(number_of_all: i32) -> i32 {
    K_DESCRIPTOR_ARRAY_HEADER_SIZE.wrapping_add(number_of_all.wrapping_mul(K_DESCRIPTOR_ARRAY_ENTRY_SIZE))
}

/// Смещение записи от начала объекта (OffsetOfDescriptorAt в эталоне).
///
/// Вход: `descriptor`. Выход: смещение в байтах.
/// Зависимости: нет. Побочные эффекты: нет.
pub const fn offset_of_descriptor_at(descriptor: i32) -> i32 {
    K_DESCRIPTOR_ARRAY_HEADER_SIZE.wrapping_add(descriptor.wrapping_mul(K_DESCRIPTOR_ARRAY_ENTRY_SIZE))
}

/// Индекс ключа записи в плоском массиве слов (ToKeyIndex эталона).
pub const fn to_key_index(descriptor_number: i32) -> i32 {
    descriptor_number.wrapping_mul(K_ENTRY_SIZE).wrapping_add(K_ENTRY_KEY_INDEX)
}

/// Индекс деталей записи в плоском массиве слов (ToDetailsIndex эталона).
pub const fn to_details_index(descriptor_number: i32) -> i32 {
    descriptor_number.wrapping_mul(K_ENTRY_SIZE).wrapping_add(K_ENTRY_DETAILS_INDEX)
}

/// Индекс значения записи в плоском массиве слов (ToValueIndex эталона).
pub const fn to_value_index(descriptor_number: i32) -> i32 {
    descriptor_number.wrapping_mul(K_ENTRY_SIZE).wrapping_add(K_ENTRY_VALUE_INDEX)
}

/// Число всех дескрипторов со slack (acquire-загрузка как в эталоне).
///
/// Вход: `descriptors`. Выход: значение поля как i16.
/// Зависимости: [`atomic_u16_at`]. Побочные эффекты: нет.
///
/// # Safety
/// Массив обязан быть валидным DescriptorArray; требование безопасности.
pub unsafe fn number_of_all_descriptors(descriptors: Tagged<DescriptorArray>) -> i16 {
    // SAFETY: контракт функции — валидный массив.
    unsafe {
        atomic_u16_at(array_address(descriptors), K_DESCRIPTOR_ARRAY_ALL_COUNT_OFFSET)
            .load(Ordering::Acquire) as i16
    }
}

/// Записывает число всех дескрипторов release-записью.
///
/// Вход: `descriptors`; `value`. Выход: нет.
/// Зависимости: [`atomic_u16_at`]. Побочные эффекты: записывает поле.
///
/// # Safety
/// Массив обязан быть валидным DescriptorArray; требование безопасности.
pub unsafe fn set_number_of_all_descriptors(descriptors: Tagged<DescriptorArray>, value: i16) {
    // SAFETY: контракт функции — валидный массив.
    unsafe {
        atomic_u16_at(array_address(descriptors), K_DESCRIPTOR_ARRAY_ALL_COUNT_OFFSET)
            .store(value as u16, Ordering::Release);
    }
}

/// Число действующих дескрипторов (relaxed как в эталоне).
///
/// Вход: `descriptors`. Выход: значение поля как i16.
/// Зависимости: [`atomic_u16_at`]. Побочные эффекты: нет.
///
/// # Safety
/// Массив обязан быть валидным DescriptorArray; требование безопасности.
pub unsafe fn number_of_descriptors(descriptors: Tagged<DescriptorArray>) -> i16 {
    // SAFETY: контракт функции — валидный массив.
    unsafe {
        atomic_u16_at(array_address(descriptors), K_DESCRIPTOR_ARRAY_COUNT_OFFSET)
            .load(Ordering::Relaxed) as i16
    }
}

/// Записывает число действующих дескрипторов relaxed-записью.
///
/// Вход: `descriptors`; `value`. Выход: нет.
/// Зависимости: [`atomic_u16_at`]. Побочные эффекты: записывает поле.
///
/// # Safety
/// Массив обязан быть валидным DescriptorArray; требование безопасности.
pub unsafe fn set_number_of_descriptors(descriptors: Tagged<DescriptorArray>, value: i16) {
    // SAFETY: контракт функции — валидный массив.
    unsafe {
        atomic_u16_at(array_address(descriptors), K_DESCRIPTOR_ARRAY_COUNT_OFFSET)
            .store(value as u16, Ordering::Relaxed);
    }
}

/// Флаги массива relaxed-загрузкой.
///
/// Вход: `descriptors`. Выход: значение флагов.
/// Зависимости: [`atomic_u32_at`]. Побочные эффекты: нет.
///
/// # Safety
/// Массив обязан быть валидным DescriptorArray; требование безопасности.
pub unsafe fn flags_relaxed(descriptors: Tagged<DescriptorArray>) -> u32 {
    // SAFETY: контракт функции — валидный массив.
    unsafe {
        atomic_u32_at(array_address(descriptors), K_DESCRIPTOR_ARRAY_FLAGS_OFFSET).load(Ordering::Relaxed)
    }
}

/// Записывает флаги массива relaxed-записью.
///
/// Вход: `descriptors`; `value`. Выход: нет.
/// Зависимости: [`atomic_u32_at`]. Побочные эффекты: записывает поле.
///
/// # Safety
/// Массив обязан быть валидным DescriptorArray; требование безопасности.
pub unsafe fn set_flags_relaxed(descriptors: Tagged<DescriptorArray>, value: u32) {
    // SAFETY: контракт функции — валидный массив.
    unsafe {
        atomic_u32_at(array_address(descriptors), K_DESCRIPTOR_ARRAY_FLAGS_OFFSET)
            .store(value, Ordering::Relaxed);
    }
}

/// Число slack-дескрипторов (все минус действующие).
///
/// Вход: `descriptors`. Выход: разность полей.
/// Зависимости: [`number_of_all_descriptors`], [`number_of_descriptors`]. Побочные эффекты: нет.
///
/// # Safety
/// Массив обязан быть валидным DescriptorArray; требование безопасности.
pub unsafe fn number_of_slack_descriptors(descriptors: Tagged<DescriptorArray>) -> i16 {
    // SAFETY: контракт функции — валидный массив.
    unsafe {
        number_of_all_descriptors(descriptors) - number_of_descriptors(descriptors)
    }
}

/// Число записей (number_of_entries равно действующему числу).
///
/// Вход: `descriptors`. Выход: значение как i32.
/// Зависимости: [`number_of_descriptors`]. Побочные эффекты: нет.
///
/// # Safety
/// Массив обязан быть валидным DescriptorArray; требование безопасности.
pub unsafe fn number_of_entries(descriptors: Tagged<DescriptorArray>) -> i32 {
    // SAFETY: контракт функции — валидный массив.
    unsafe {
        i32::from(number_of_descriptors(descriptors))
    }
}

/// Fast-iterable состояние из флагов.
///
/// Вход: `descriptors`. Выход: состояние.
/// Зависимости: [`flags_relaxed`], [`FastIterableBits`]. Побочные эффекты: нет.
///
/// # Safety
/// Массив обязан быть валидным DescriptorArray; требование безопасности.
pub unsafe fn fast_iterable(descriptors: Tagged<DescriptorArray>) -> FastIterableState {
    // SAFETY: контракт функции — валидный массив.
    unsafe {
        FastIterableBits::decode(flags_relaxed(descriptors))
    }
}

/// Записывает fast-iterable состояние обновлением флагов.
///
/// Вход: `descriptors`; `value`. Выход: нет.
/// Зависимости: [`flags_relaxed`], [`set_flags_relaxed`]. Побочные эффекты: записывает флаги.
///
/// # Safety
/// Массив обязан быть валидным DescriptorArray; требование безопасности.
pub unsafe fn set_fast_iterable(descriptors: Tagged<DescriptorArray>, value: FastIterableState) {
    // SAFETY: контракт функции — валидный массив.
    unsafe {
        let flags = FastIterableBits::update(flags_relaxed(descriptors), value);
        set_flags_relaxed(descriptors, flags);
    }
}

/// Записывает состояние только при совпадении текущего со старым.
///
/// Вход: `descriptors`; `new_value`; `if_value`. Выход: нет.
/// Зависимости: [`flags_relaxed`], [`set_flags_relaxed`]. Побочные эффекты: возможная запись флагов.
///
/// # Safety
/// Массив обязан быть валидным DescriptorArray; требование безопасности.
pub unsafe fn set_fast_iterable_if(
    descriptors: Tagged<DescriptorArray>,
    new_value: FastIterableState,
    if_value: FastIterableState,
) {
    // SAFETY: контракт функции — валидный массив.
    unsafe {
        let flags = flags_relaxed(descriptors);
        if FastIterableBits::decode(flags) == if_value {
            set_flags_relaxed(descriptors, FastIterableBits::update(flags, new_value));
        }
    }
}

/// Читает enum cache массива.
///
/// Вход: `descriptors`. Выход: кэш перечисления.
/// Зависимости: [`member_at`]. Побочные эффекты: нет.
///
/// # Safety
/// Массив обязан быть валидным DescriptorArray; требование безопасности.
pub unsafe fn enum_cache(descriptors: Tagged<DescriptorArray>) -> Tagged<EnumCache> {
    // SAFETY: контракт функции — валидный массив.
    unsafe {
        member_at::<EnumCache>(descriptors, K_DESCRIPTOR_ARRAY_ENUM_CACHE_OFFSET).load()
    }
}

/// Записывает enum cache с барьером.
///
/// Вход: `descriptors`; `value`; `mode`; `barrier`. Выход: нет.
/// Зависимости: [`member_at`]. Побочные эффекты: записывает поле и вызывает барьер.
///
/// # Safety
/// Массив обязан быть валидным DescriptorArray; требование безопасности.
pub unsafe fn set_enum_cache<B: WriteBarrierHook>(
    descriptors: Tagged<DescriptorArray>,
    value: Tagged<EnumCache>,
    mode: WriteBarrierMode,
    barrier: &mut B,
) {
    // SAFETY: контракт функции — валидный массив.
    unsafe {
        member_at::<EnumCache>(descriptors, K_DESCRIPTOR_ARRAY_ENUM_CACHE_OFFSET)
            .store_with_barrier(descriptors.unchecked_cast::<HeapObject>(), value, mode, barrier);
    }
}

/// Читает ключи enum cache.
///
/// Вход: `cache`. Выход: массив ключей.
/// Зависимости: [`cache_member_at`]. Побочные эффекты: нет.
///
/// # Safety
/// Объект обязан быть валидным EnumCache; требование безопасности.
pub unsafe fn enum_cache_keys(cache: Tagged<EnumCache>) -> Tagged<FixedArray> {
    // SAFETY: контракт функции — валидный enum cache.
    unsafe {
        cache_member_at::<FixedArray>(cache, K_ENUM_CACHE_KEYS_OFFSET).load()
    }
}

/// Записывает ключи enum cache с барьером.
///
/// Вход: `cache`; `value`; `mode`; `barrier`. Выход: нет.
/// Зависимости: [`cache_member_at`]. Побочные эффекты: записывает поле и вызывает барьер.
///
/// # Safety
/// Объект обязан быть валидным EnumCache; требование безопасности.
pub unsafe fn set_enum_cache_keys<B: WriteBarrierHook>(
    cache: Tagged<EnumCache>,
    value: Tagged<FixedArray>,
    mode: WriteBarrierMode,
    barrier: &mut B,
) {
    // SAFETY: контракт функции — валидный enum cache.
    unsafe {
        cache_member_at::<FixedArray>(cache, K_ENUM_CACHE_KEYS_OFFSET)
            .store_with_barrier(cache.unchecked_cast::<HeapObject>(), value, mode, barrier);
    }
}

/// Читает индексы enum cache.
///
/// Вход: `cache`. Выход: массив индексов.
/// Зависимости: [`cache_member_at`]. Побочные эффекты: нет.
///
/// # Safety
/// Объект обязан быть валидным EnumCache; требование безопасности.
pub unsafe fn enum_cache_indices(cache: Tagged<EnumCache>) -> Tagged<FixedArray> {
    // SAFETY: контракт функции — валидный enum cache.
    unsafe {
        cache_member_at::<FixedArray>(cache, K_ENUM_CACHE_INDICES_OFFSET).load()
    }
}

/// Записывает индексы enum cache с барьером.
///
/// Вход: `cache`; `value`; `mode`; `barrier`. Выход: нет.
/// Зависимости: [`cache_member_at`]. Побочные эффекты: записывает поле и вызывает барьер.
///
/// # Safety
/// Объект обязан быть валидным EnumCache; требование безопасности.
pub unsafe fn set_enum_cache_indices<B: WriteBarrierHook>(
    cache: Tagged<EnumCache>,
    value: Tagged<FixedArray>,
    mode: WriteBarrierMode,
    barrier: &mut B,
) {
    // SAFETY: контракт функции — валидный enum cache.
    unsafe {
        cache_member_at::<FixedArray>(cache, K_ENUM_CACHE_INDICES_OFFSET)
            .store_with_barrier(cache.unchecked_cast::<HeapObject>(), value, mode, barrier);
    }
}

