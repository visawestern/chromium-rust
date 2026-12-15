//! Порт ядра `Name` из `v8/src/objects/name.h` и `name-inl.h` эталона R0:
//! поле сырого хеша и классификация его младших битов.
//!
//! Соответствие имён: `raw_hash_field_` → аксессоры [`raw_hash_field`]/
//! [`raw_hash_field_acquire`]/[`set_raw_hash_field`]/
//! [`set_raw_hash_field_release`], `set_raw_hash_field_if_empty` →
//! [`set_raw_hash_field_if_empty`] (CAS от пустого значения как в
//! string.cc оригинала), `HashFieldType` → [`HashFieldType`],
//! `HasHashCode` → [`has_hash_code`], предикаты битов →
//! [`is_hash_field_computed`]/[`is_forwarding_index`]/
//! [`is_internalized_forwarding_index`]/[`is_external_forwarding_index`].
//! Вычисление самого хеша (ComputeAndSetRawHash с хешером строк) —
//! слой strings-хеширования; здесь только поле и его классификация.
//! Раскладка: map-слово @0, raw_hash_field u32 @8.

use super::tagged::{Name, Tagged, K_HEAP_OBJECT_TAG};
use crate::base::bit_field::{BitField, BitFieldValue};
use std::sync::atomic::{AtomicU32, Ordering};

/// Смещение сырого поля хеша в объекте Name.
pub const K_NAME_RAW_HASH_FIELD_OFFSET: usize = 8;
/// Пустое значение поля хеша (HashFieldType::kEmpty = 0b11).
pub const K_EMPTY_HASH_FIELD: u32 = 3;
/// Маска бита «хеш не вычислен» (kHashNotComputedMask).
pub const K_HASH_NOT_COMPUTED_MASK: u32 = 1;

/// Тип младших двух битов поля хеша (HashFieldType в эталоне).
#[repr(u32)]
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum HashFieldType {
    /// Комитед-хеш (0b10).
    Hash = 0b10,
    /// Целочисленный индекс (0b00).
    IntegerIndex = 0b00,
    /// Forwarding-индекс (0b01).
    ForwardingIndex = 0b01,
    /// Пусто, хеш не вычислен (0b11).
    Empty = 0b11,
}

impl HashFieldType {
    /// Числовое значение типа поля.
    pub const fn value(self) -> u32 {
        self as u32
    }
}

impl BitFieldValue<u32> for HashFieldType {
    /// Преобразует тип поля в базовое слово приведением.
    fn to_base(self) -> u32 {
        self.value()
    }

    /// Преобразует слово обратно в тип поля; недопустимые значения паникуют.
    fn from_base(value: u32) -> Self {
        match value {
            0b10 => HashFieldType::Hash,
            0b00 => HashFieldType::IntegerIndex,
            0b01 => HashFieldType::ForwardingIndex,
            0b11 => HashFieldType::Empty,
            _ => panic!("недопустимый HashFieldType из битового поля: {value}"),
        }
    }
}

/// Биты типа поля хеша (HashFieldTypeBits: сдвиг 0, размер 2).
pub type HashFieldTypeBits = BitField<HashFieldType, u32, 0, 2>;
/// Бит internalized forwarding индекса (сдвиг 2 размер 1).
pub type IsInternalizedForwardingIndexBit = BitField<bool, u32, 2, 1>;
/// Бит external forwarding индекса (сдвиг 3 размер 1).
pub type IsExternalForwardingIndexBit = BitField<bool, u32, 3, 1>;

/// Адрес объекта имени без тега.
///
/// Вход: `name`. Выход: адрес в куче. Зависимости: нет. Побочные эффекты: нет.
const fn name_address(name: Tagged<Name>) -> usize {
    name.ptr().wrapping_sub(K_HEAP_OBJECT_TAG)
}

/// Атомарное представление поля хеша имени.
///
/// Вход: `name`. Выход: ссылка на AtomicU32 поля.
/// Зависимости: [`name_address`]. Побочные эффекты: нет.
///
/// # Safety
/// Имя обязано быть валидным объектом Name; требование безопасности.
unsafe fn hash_atomic<'a>(name: Tagged<Name>) -> &'a AtomicU32 {
    // SAFETY: контракт помощника — валидное выровненное поле хеша.
    unsafe {
        &*((name_address(name) + K_NAME_RAW_HASH_FIELD_OFFSET) as *const AtomicU32)
    }
}

/// Расслабленно читает сырое поле хеша.
///
/// Вход: `name`. Выход: значение поля.
/// Зависимости: [`hash_atomic`]. Побочные эффекты: нет.
///
/// # Safety
/// Имя обязано быть валидным объектом Name; требование безопасности.
pub unsafe fn raw_hash_field(name: Tagged<Name>) -> u32 {
    // SAFETY: контракт функции — валидное имя.
    unsafe {
        hash_atomic(name).load(Ordering::Relaxed)
    }
}

/// Читает сырое поле хеша с acquire.
///
/// Вход: `name`. Выход: значение поля.
/// Зависимости: [`hash_atomic`]. Побочные эффекты: нет.
///
/// # Safety
/// Имя обязано быть валидным объектом Name; требование безопасности.
pub unsafe fn raw_hash_field_acquire(name: Tagged<Name>) -> u32 {
    // SAFETY: контракт функции — валидное имя.
    unsafe {
        hash_atomic(name).load(Ordering::Acquire)
    }
}

/// Расслабленно записывает сырое поле хеша.
///
/// Вход: `name`; `hash`. Выход: нет.
/// Зависимости: [`hash_atomic`]. Побочные эффекты: записывает поле.
///
/// # Safety
/// Имя обязано быть валидным объектом Name; требование безопасности.
pub unsafe fn set_raw_hash_field(name: Tagged<Name>, hash: u32) {
    // SAFETY: контракт функции — валидное имя.
    unsafe {
        hash_atomic(name).store(hash, Ordering::Relaxed);
    }
}

/// Записывает сырое поле хеша с release.
///
/// Вход: `name`; `hash`. Выход: нет.
/// Зависимости: [`hash_atomic`]. Побочные эффекты: записывает поле.
///
/// # Safety
/// Имя обязано быть валидным объектом Name; требование безопасности.
pub unsafe fn set_raw_hash_field_release(name: Tagged<Name>, hash: u32) {
    // SAFETY: контракт функции — валидное имя.
    unsafe {
        hash_atomic(name).store(hash, Ordering::Release);
    }
}

/// Записывает поле только из пустого значения CAS-ом (set_raw_hash_field_if_empty).
///
/// Вход: `name`; `hash`. Выход: true, если запись состоялась (в оригинале
/// результат игнорируется; здесь возвращается для проверяемости).
/// Зависимости: [`hash_atomic`]. Побочные эффекты: возможная запись.
///
/// # Safety
/// Имя обязано быть валидным объектом Name; требование безопасности.
pub unsafe fn set_raw_hash_field_if_empty(name: Tagged<Name>, hash: u32) -> bool {
    // SAFETY: контракт функции — валидное имя.
    unsafe {
        hash_atomic(name)
            .compare_exchange(K_EMPTY_HASH_FIELD, hash, Ordering::SeqCst, Ordering::SeqCst)
            .is_ok()
    }
}

/// Тип поля хеша по младшим двум битам сырого значения.
///
/// Вход: `raw_hash_field`. Выход: тип поля.
/// Зависимости: [`HashFieldTypeBits`]. Побочные эффекты: нет.
pub fn hash_field_type_of(raw_hash_field: u32) -> HashFieldType {
    HashFieldTypeBits::decode(raw_hash_field)
}

/// Вычислен ли хеш по биту маски (IsHashFieldComputed в эталоне).
///
/// Вход: `raw_hash_field`. Выход: true при нулевом бите маски.
/// Зависимости: нет. Побочные эффекты: нет.
pub const fn is_hash_field_computed(raw_hash_field: u32) -> bool {
    (raw_hash_field & K_HASH_NOT_COMPUTED_MASK) == 0
}

/// Является ли значение forwarding-индексом.
///
/// Вход: `raw_hash_field`. Выход: сравнение типа поля с kForwardingIndex.
/// Зависимости: [`hash_field_type_of`]. Побочные эффекты: нет.
pub fn is_forwarding_index(raw_hash_field: u32) -> bool {
    hash_field_type_of(raw_hash_field) == HashFieldType::ForwardingIndex
}

/// Является ли значение internalized forwarding-индексом (тип и бит 2).
///
/// Вход: `raw_hash_field`. Выход: обе проверки битов.
/// Зависимости: [`IsInternalizedForwardingIndexBit`]. Побочные эффекты: нет.
pub fn is_internalized_forwarding_index(raw_hash_field: u32) -> bool {
    is_forwarding_index(raw_hash_field) && IsInternalizedForwardingIndexBit::decode(raw_hash_field)
}

/// Является ли значение external forwarding-индексом (тип и бит 3).
///
/// Вход: `raw_hash_field`. Выход: обе проверки битов.
/// Зависимости: [`IsExternalForwardingIndexBit`]. Побочные эффекты: нет.
pub fn is_external_forwarding_index(raw_hash_field: u32) -> bool {
    is_forwarding_index(raw_hash_field) && IsExternalForwardingIndexBit::decode(raw_hash_field)
}

/// Есть ли у имени хеш или forwarding-индекс (HasHashCode в эталоне).
///
/// Вход: `name`. Выход: computed по маске или forwarding по типу.
/// Зависимости: [`raw_hash_field`]. Побочные эффекты: нет.
///
/// # Safety
/// Имя обязано быть валидным объектом Name; требование безопасности.
pub unsafe fn has_hash_code(name: Tagged<Name>) -> bool {
    // SAFETY: контракт функции — валидное имя.
    unsafe {
        let field = raw_hash_field(name);
        is_hash_field_computed(field) || is_forwarding_index(field)
    }
}

/// Биты значения хеша (HashBits: сдвиг 2 размер 30).
pub type HashBits = BitField<u32, u32, 2, 30>;
/// Биты значения array index (сдвиг 2 размер 24).
pub type ArrayIndexValueBits = BitField<u32, u32, 2, 24>;
/// Биты длины array index строки (сдвиг 26 размер 6).
pub type ArrayIndexLengthBits = BitField<u32, u32, 26, 6>;
/// Биты forwarding-индекса (сдвиг 4 размер 28).
pub type ForwardingIndexValueBits = BitField<u32, u32, 4, 28>;
/// Максимальная длина кэшируемого array index в символах.
pub const K_MAX_CACHED_ARRAY_INDEX_LENGTH: i32 = 7;
/// Максимальный array index (kMaxUInt32 - 1).
pub const K_MAX_ARRAY_INDEX: u32 = u32::MAX - 1;
/// Максимум символов для разбора array index.
pub const K_MAX_ARRAY_INDEX_SIZE: u32 = 10;
/// Максимум символов для разбора integer index на 64-битной цели (min(16, 20)).
pub const K_MAX_INTEGER_INDEX_SIZE: u32 = 16;
/// Битов значения array index.
pub const K_ARRAY_INDEX_VALUE_BITS: u32 = 24;
/// Маска значения array index.
pub const K_ARRAY_INDEX_VALUE_MASK: u32 = (1u32 << 24) - 1;
/// Битов длины array index строки.
pub const K_ARRAY_INDEX_LENGTH_BITS: u32 = 6;
/// Маска «не кэшированный array index»: старшие биты длины и тип поля.
pub const K_DOES_NOT_CONTAIN_CACHED_ARRAY_INDEX_MASK: u32 = (!7u32 << 26) | 0b11;

/// Создаёт поле хеша из значения и типа (CreateHashFieldValue эталона).
///
/// Вход: `hash`; `ty` не forwarding. Выход: упакованное поле.
/// Зависимости: [`HashBits`]. Побочные эффекты: нет.
pub fn create_hash_field_value(hash: u32, ty: HashFieldType) -> u32 {
    assert!(!matches!(ty, HashFieldType::ForwardingIndex), "CreateHashFieldValue запрещает forwarding-тип");
    HashBits::encode(hash & HashBits::MAX) | HashFieldTypeBits::encode(ty)
}

/// Декодирует значение хеша из сырого поля (HashBits::decode).
///
/// Вход: `raw_hash_field`. Выход: 30-битное значение хеша.
/// Зависимости: [`HashBits`]. Побочные эффекты: нет.
pub fn hash_bits_decode(raw_hash_field: u32) -> u32 {
    HashBits::decode(raw_hash_field)
}

/// Тип поля равен kHash (IsHash в эталоне).
///
/// Вход: `raw_hash_field`. Выход: сравнение типа.
/// Зависимости: [`hash_field_type_of`]. Побочные эффекты: нет.
pub fn is_hash(raw_hash_field: u32) -> bool {
    matches!(hash_field_type_of(raw_hash_field), HashFieldType::Hash)
}

/// Тип поля равен kIntegerIndex (IsIntegerIndex в эталоне).
///
/// Вход: `raw_hash_field`. Выход: сравнение типа.
/// Зависимости: [`hash_field_type_of`]. Побочные эффекты: нет.
pub fn is_integer_index(raw_hash_field: u32) -> bool {
    matches!(hash_field_type_of(raw_hash_field), HashFieldType::IntegerIndex)
}

/// Содержит ли поле кэшированный array index (ContainsCachedArrayIndex).
///
/// Вход: `raw_hash_field`. Выход: сравнение с маской-отрицанием.
/// Зависимости: нет. Побочные эффекты: нет.
pub const fn contains_cached_array_index(raw_hash_field: u32) -> bool {
    (raw_hash_field & K_DOES_NOT_CONTAIN_CACHED_ARRAY_INDEX_MASK) == 0
}

/// Создаёт поле internalized forwarding-индекса (CreateInternalizedForwardingIndex).
///
/// Вход: `index`. Выход: упакованное поле.
/// Зависимости: [`ForwardingIndexValueBits`]. Побочные эффекты: нет.
pub fn create_internalized_forwarding_index(index: u32) -> u32 {
    ForwardingIndexValueBits::encode(index)
        | IsExternalForwardingIndexBit::encode(false)
        | IsInternalizedForwardingIndexBit::encode(true)
        | HashFieldTypeBits::encode(HashFieldType::ForwardingIndex)
}

/// Создаёт поле external forwarding-индекса (CreateExternalForwardingIndex).
///
/// Вход: `index`. Выход: упакованное поле.
/// Зависимости: [`ForwardingIndexValueBits`]. Побочные эффекты: нет.
pub fn create_external_forwarding_index(index: u32) -> u32 {
    ForwardingIndexValueBits::encode(index)
        | IsExternalForwardingIndexBit::encode(true)
        | IsInternalizedForwardingIndexBit::encode(false)
        | HashFieldTypeBits::encode(HashFieldType::ForwardingIndex)
}

/// Хеш имени по полю (Name::hash без forwarding-таблицы: невычисленное
/// поле паникует с указанием слоя forwarding-таблицы).
///
/// Вход: `name`. Выход: 30-битное значение хеша.
/// Зависимости: [`raw_hash_field_acquire`], [`hash_bits_decode`]. Побочные эффекты: нет.
///
/// # Safety
/// Имя обязано быть валидным объектом Name; требование безопасности.
pub unsafe fn hash_of(name: Tagged<Name>) -> u32 {
    // SAFETY: контракт функции — валидное имя.
    unsafe {
        let field = raw_hash_field_acquire(name);
        assert!(
            is_hash_field_computed(field),
            "Name::hash: поле не вычислено (forwarding-таблица — слой строковой таблицы)"
        );
        hash_bits_decode(field)
    }
}

/// Опциональный хеш имени: None при невычисленном или forwarding поле.
///
/// Вход: `name`. Выход: Some(hash) только при computed-поле.
/// Зависимости: [`raw_hash_field_acquire`], [`hash_bits_decode`]. Побочные эффекты: нет.
///
/// # Safety
/// Имя обязано быть валидным объектом Name; требование безопасности.
pub unsafe fn try_get_hash(name: Tagged<Name>) -> Option<u32> {
    // SAFETY: контракт функции — валидное имя.
    unsafe {
        let field = raw_hash_field_acquire(name);
        if is_hash_field_computed(field) {
            Some(hash_bits_decode(field))
        } else {
            None
        }
    }
}

#[cfg(test)]
mod tests {
    use super::super::name::*;
    use super::super::tagged::{Name, Tagged};

    /// Выровненный буфер имени на 16 байтов заголовка строки.
    #[repr(align(8))]
    struct NameBuffer([u8; 16]);

    /// Проверяет поле хеша имени, CAS-пустоту и классификацию битов.
    #[test]
    fn name_hash_field() {
        assert_eq!(K_NAME_RAW_HASH_FIELD_OFFSET, 8);
        assert_eq!(K_EMPTY_HASH_FIELD, 3);
        assert_eq!(K_HASH_NOT_COMPUTED_MASK, 1);
        let mut buf = NameBuffer([0u8; 16]);
        let name = Tagged::<Name>::from_heap_address(std::ptr::addr_of_mut!(buf.0) as usize);
        // SAFETY: имя внутри валидного выровненного буфера.
        unsafe {
            set_raw_hash_field(name, K_EMPTY_HASH_FIELD);
            assert!(!has_hash_code(name));
            assert!(set_raw_hash_field_if_empty(name, 0x1234));
            assert_eq!(raw_hash_field(name), 0x1234);
            assert!(!set_raw_hash_field_if_empty(name, 0x99));
            assert_eq!(raw_hash_field(name), 0x1234);
            assert!(has_hash_code(name));
            set_raw_hash_field_release(name, 5);
            assert_eq!(raw_hash_field_acquire(name), 5);
            assert!(is_forwarding_index(5));
            assert!(is_internalized_forwarding_index(5));
            assert!(!is_external_forwarding_index(5));
            assert!(!is_hash_field_computed(5));
            assert!(is_hash_field_computed(0x1234));
            assert_eq!(hash_field_type_of(5), HashFieldType::ForwardingIndex);
            assert_eq!(hash_field_type_of(2), HashFieldType::Hash);
            assert_eq!(hash_field_type_of(0), HashFieldType::IntegerIndex);
            assert_eq!(hash_field_type_of(3), HashFieldType::Empty);
        }
    }

    /// Проверяет упаковку hash-поля, cached array index и forwarding-индексы.
    #[test]
    fn hash_field_packing() {
        use super::super::name::*;
        assert_eq!(K_MAX_CACHED_ARRAY_INDEX_LENGTH, 7);
        assert_eq!(K_MAX_ARRAY_INDEX, u32::MAX - 1);
        assert_eq!(K_MAX_ARRAY_INDEX_SIZE, 10);
        assert_eq!(K_MAX_INTEGER_INDEX_SIZE, 16);
        assert_eq!(K_ARRAY_INDEX_VALUE_BITS, 24);
        assert_eq!(K_ARRAY_INDEX_VALUE_MASK, (1u32 << 24) - 1);
        assert_eq!(K_ARRAY_INDEX_LENGTH_BITS, 6);
        assert_eq!(hash_bits_decode(0x1234_5679), 0x1234_5679 >> 2);
        let packed = create_hash_field_value(0x3fff_ffff, HashFieldType::Hash);
        assert_eq!(packed, (0x3fff_ffffu32 << 2) | 2);
        assert_eq!(create_hash_field_value(0x7fff_ffff, HashFieldType::Hash), packed);
        assert!(is_hash(packed));
        assert!(is_integer_index(0));
        assert!(contains_cached_array_index((42u32 << 2) | (2u32 << 26)));
        assert!(!contains_cached_array_index((42u32 << 2) | (8u32 << 26)));
        assert!(!contains_cached_array_index(packed));
        let internalized = create_internalized_forwarding_index(1000);
        assert!(is_forwarding_index(internalized));
        assert!(is_internalized_forwarding_index(internalized));
        assert!(!is_external_forwarding_index(internalized));
        let external = create_external_forwarding_index(1000);
        assert!(is_external_forwarding_index(external));
        assert!(!is_internalized_forwarding_index(external));
    }

    /// Проверяет hash() и try_get_hash по вычисленному полю.
    #[test]
    fn name_hash_accessors() {
        let mut buf = NameBuffer([0u8; 16]);
        let name = Tagged::<Name>::from_heap_address(std::ptr::addr_of_mut!(buf.0) as usize);
        // SAFETY: имя внутри валидного выровненного буфера.
        unsafe {
            set_raw_hash_field(name, create_hash_field_value(12345, HashFieldType::Hash));
            assert_eq!(hash_of(name), 12345);
            assert_eq!(try_get_hash(name), Some(12345));
            set_raw_hash_field(name, K_EMPTY_HASH_FIELD);
            assert_eq!(try_get_hash(name), None);
        }
    }
}
