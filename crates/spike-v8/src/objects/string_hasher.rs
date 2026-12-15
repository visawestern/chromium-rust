//! Порт `StringHasher` и `RunningStringHasher` из
//! `v8/src/strings/string-hasher.h` и `string-hasher-inl.h` эталона R0 для
//! целевой конфигурации (64-бит, дефолтный секрет rapidhash, seeded
//! array-index hash выключен — сверено с gn args в hash_seed.rs).
//!
//! Соответствие имён: `RunningStringHasher` → [`RunningStringHasher`],
//! `HashSequentialString` → [`hash_sequential_u8`]/
//! [`hash_sequential_u16`], `MakeArrayIndexHash` →
//! [`make_array_index_hash`], `DecodeArrayIndexFromHashField` →
//! [`decode_array_index_from_hash_field`], `GetTrivialHash` →
//! [`get_trivial_hash`], `ConvertRawHashToUsableHash` →
//! [`convert_raw_hash_to_usable_hash`], `IsOnly8Bit` → [`is_only_8bit`],
//! `SeededStringHasher` → [`seeded_string_hasher`]. Rapidhash-ядро —
//! перенесённый порт из base/hashing (сверен с настоящим заголовком
//! векторами). SIMD-ветка IsOnly8Bit даёт тот же булев результат, что и
//! скалярная проверка здесь.

use super::hash_seed::HashSeed;
use super::name::{
    contains_cached_array_index, create_hash_field_value, ArrayIndexValueBits, HashFieldType,
    K_MAX_ARRAY_INDEX, K_MAX_ARRAY_INDEX_SIZE, K_MAX_INTEGER_INDEX_SIZE,
};
use crate::base::hashing::rapidhash_with_secret;

/// Хеш при нулевом результате (kZeroHash эталона): зарезервированное значение.
pub const K_ZERO_HASH: u32 = 27;
/// Максимальная длина, для которой считается содержательный хеш.
pub const K_MAX_HASH_CALC_LENGTH: u32 = 16383;
/// Максимальный безопасный целочисленный индекс (2^53 - 1).
pub const K_MAX_SAFE_INTEGER_U64: u64 = 9_007_199_254_740_991;

/// Преобразует сырой 64-битный хеш в usable: маска 30 бит и замена нуля.
pub fn convert_raw_hash_to_usable_hash(raw_hash: u64) -> u32 {
    let hash = (raw_hash & 0x3fff_ffff) as u32;
    if hash == 0 {
        K_ZERO_HASH
    } else {
        hash
    }
}

/// Инкрементальный хешер символов (RunningStringHasher в эталоне).
#[derive(Debug, Clone, Copy)]
pub struct RunningStringHasher {
    running_hash_: u32,
}

impl RunningStringHasher {
    /// Создаёт хешер с начальным зерном.
    pub const fn new(seed: u32) -> Self {
        RunningStringHasher { running_hash_: seed }
    }

    /// Добавляет символ в running hash (AddCharacter эталона, wrap-арифметика).
    pub fn add_character(&mut self, c: u16) {
        self.running_hash_ = self.running_hash_.wrapping_add(u32::from(c));
        self.running_hash_ = self.running_hash_.wrapping_add(self.running_hash_ << 10);
        self.running_hash_ ^= self.running_hash_ >> 6;
    }

    /// Завершает хеш с финальным микшированием (Finalize эталона).
    pub fn finalize(&mut self) -> u32 {
        self.running_hash_ = self.running_hash_.wrapping_add(self.running_hash_ << 3);
        self.running_hash_ ^= self.running_hash_ >> 11;
        self.running_hash_ = self.running_hash_.wrapping_add(self.running_hash_ << 15);
        convert_raw_hash_to_usable_hash(u64::from(self.running_hash_))
    }
}

/// Тривиальный хеш длинных строк по длине (GetTrivialHash эталона).
///
/// Вход: `length` больше K_MAX_HASH_CALC_LENGTH (DCHECK как assert).
/// Выход: поле хеша типа kHash от длины.
/// Зависимости: [`create_hash_field_value`]. Побочные эффекты: нет.
pub fn get_trivial_hash(length: u32) -> u32 {
    assert!(length > K_MAX_HASH_CALC_LENGTH, "GetTrivialHash требует длину больше максимума расчёта");
    create_hash_field_value(length, HashFieldType::Hash)
}

/// Собирает поле array-index хеша (MakeArrayIndexHash без сидирования
/// целевой конфигурации: значение сдвигается на 2, длина — на 26,
/// wrap-семантика u32 оригинала при больших значениях).
///
/// Вход: `value`; `length` не больше 10. Выход: поле хеша.
/// Зависимости: нет. Побочные эффекты: нет.
pub fn make_array_index_hash(value: u32, length: u32) -> u32 {
    assert!(length <= K_MAX_ARRAY_INDEX_SIZE, "MakeArrayIndexHash: длина больше максимума");
    value.wrapping_shl(2) | (length << 26)
}

/// Декодирует значение array index из поля хеша.
///
/// Вход: `raw_hash_field`. Выход: значение индекса.
/// Зависимости: [`ArrayIndexValueBits`]. Побочные эффекты: нет.
pub fn decode_array_index_from_hash_field(raw_hash_field: u32) -> u32 {
    ArrayIndexValueBits::decode(raw_hash_field)
}

/// Все ли символы uc16 помещаются в Latin1 (IsOnly8Bit эталона, скалярная форма).
///
/// Вход: `chars`. Выход: true при всех кодах не больше 0xFF.
/// Зависимости: нет. Побочные эффекты: нет.
pub fn is_only_8bit(chars: &[u16]) -> bool {
    chars.iter().all(|c| *c <= 0xff)
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum IndexParseResult {
    Success(u64),
    NonIndex,
    Overflow(u64, usize),
}

/// Разбирает начало как array index по правилам TryParseArrayIndex (64-бит).
fn try_parse_array_index(chars: &[u16]) -> IndexParseResult {
    let length = chars.len();
    debug_assert!(length >= 1 && length <= K_MAX_INTEGER_INDEX_SIZE as usize);
    let first = u32::from(chars[0]).wrapping_sub(u32::from(b'0'));
    if first > 9 {
        return IndexParseResult::NonIndex;
    }
    let mut index = u64::from(first);
    if index == 0 {
        if length > 1 {
            return IndexParseResult::NonIndex;
        }
        return IndexParseResult::Success(0);
    }
    if length as u32 > K_MAX_ARRAY_INDEX_SIZE {
        return IndexParseResult::Overflow(index, 1);
    }
    for (i, c) in chars.iter().enumerate().skip(1) {
        let val = u32::from(*c).wrapping_sub(u32::from(b'0'));
        if val > 9 {
            return IndexParseResult::NonIndex;
        }
        index = index.wrapping_mul(10).wrapping_add(u64::from(val));
        let _ = i;
    }
    if index > u64::from(K_MAX_ARRAY_INDEX) {
        return IndexParseResult::Overflow(index, length);
    }
    debug_assert!(index < 10u64.pow(length as u32));
    debug_assert!(index >= 10u64.pow(length as u32 - 1));
    IndexParseResult::Success(index)
}

/// Продолжает разбор как integer index с места i (TryParseIntegerIndex, 64-бит).
fn try_parse_integer_index(chars: &[u16], start: usize, start_index: u64) -> IndexParseResult {
    let mut index = start_index;
    for c in &chars[start..] {
        let val = u32::from(*c).wrapping_sub(u32::from(b'0'));
        if val > 9 {
            return IndexParseResult::NonIndex;
        }
        index = index.wrapping_mul(10).wrapping_add(u64::from(val));
    }
    if index > K_MAX_SAFE_INTEGER_U64 {
        return IndexParseResult::Overflow(index, chars.len());
    }
    IndexParseResult::Success(index)
}

/// Хеш последовательности однобайтных символов (HashSequentialString<u8>).
///
/// Вход: `chars`; `seed`; `out_one_byte_content` — флаг при разборе.
/// Выход: готовое поле Name::raw_hash_field.
/// Зависимости: [`rapidhash_with_secret`], разбор индексов. Побочные эффекты: нет.
pub fn hash_sequential_u8(chars: &[u8], seed: &HashSeed, mut out_one_byte_content: Option<&mut bool>) -> u32 {
    let length = chars.len() as u32;
    if (1..=K_MAX_INTEGER_INDEX_SIZE).contains(&length) {
        let wide: Vec<u16> = chars.iter().map(|b| u16::from(*b)).collect();
        match try_parse_array_index(&wide) {
            IndexParseResult::Success(index) => {
                if let Some(out) = out_one_byte_content {
                    *out = true;
                }
                return make_array_index_hash(index as u32, length);
            }
            IndexParseResult::Overflow(index, next) => {
                if let IndexParseResult::Success(_) = try_parse_integer_index(&wide, next, index) {
                    if let Some(out) = out_one_byte_content.as_deref_mut() {
                        *out = true;
                    }
                    let usable = convert_raw_hash_to_usable_hash(rapidhash_with_secret(
                        chars,
                        seed.seed(),
                        seed.secret(),
                    ));
                    let mut hash = create_hash_field_value(usable, HashFieldType::IntegerIndex);
                    if contains_cached_array_index(hash) {
                        hash |= 8 << 26;
                    }
                    return hash;
                }
            }
            IndexParseResult::NonIndex => {}
        }
        if let Some(out) = out_one_byte_content.as_deref_mut() {
            *out = true;
        }
        return create_hash_field_value(
            convert_raw_hash_to_usable_hash(rapidhash_with_secret(chars, seed.seed(), seed.secret())),
            HashFieldType::Hash,
        );
    }
    if length > K_MAX_HASH_CALC_LENGTH {
        return get_trivial_hash(length);
    }
    if let Some(out) = out_one_byte_content {
        *out = true;
    }
    create_hash_field_value(
        convert_raw_hash_to_usable_hash(rapidhash_with_secret(chars, seed.seed(), seed.secret())),
        HashFieldType::Hash,
    )
}

/// Хеш последовательности двухбайтных символов uc16 (HashSequentialString<u16>).
///
/// Вход: `chars`; `seed`; `out_one_byte_content` — флаг при разборе.
/// Выход: готовое поле Name::raw_hash_field.
/// Зависимости: [`rapidhash_with_secret`], разбор индексов. Побочные эффекты: нет.
pub fn hash_sequential_u16(chars: &[u16], seed: &HashSeed, out_one_byte_content: Option<&mut bool>) -> u32 {
    let length = chars.len() as u32;
    if (1..=K_MAX_INTEGER_INDEX_SIZE).contains(&length) {
        match try_parse_array_index(chars) {
            IndexParseResult::Success(index) => {
                if let Some(out) = out_one_byte_content {
                    *out = true;
                }
                return make_array_index_hash(index as u32, length);
            }
            IndexParseResult::Overflow(index, next) => {
                if let IndexParseResult::Success(_) = try_parse_integer_index(chars, next, index) {
                    let usable = convert_raw_hash_to_usable_hash(rapid_hash_u16(chars, seed, out_one_byte_content));
                    let mut hash = create_hash_field_value(usable, HashFieldType::IntegerIndex);
                    if contains_cached_array_index(hash) {
                        hash |= 8 << 26;
                    }
                    return hash;
                }
            }
            IndexParseResult::NonIndex => {}
        }
        return create_hash_field_value(
            convert_raw_hash_to_usable_hash(rapid_hash_u16(chars, seed, out_one_byte_content)),
            HashFieldType::Hash,
        );
    }
    if length > K_MAX_HASH_CALC_LENGTH {
        return get_trivial_hash(length);
    }
    create_hash_field_value(
        convert_raw_hash_to_usable_hash(rapid_hash_u16(chars, seed, out_one_byte_content)),
        HashFieldType::Hash,
    )
}

/// Rapidhash по uc16: Latin1-диапазон хэшируется как однобайтный, иначе по LE-байтам.
fn rapid_hash_u16(chars: &[u16], seed: &HashSeed, out_one_byte_content: Option<&mut bool>) -> u64 {
    if is_only_8bit(chars) {
        if let Some(out) = out_one_byte_content {
            *out = true;
        }
        let bytes: Vec<u8> = chars.iter().map(|c| *c as u8).collect();
        rapidhash_with_secret(&bytes, seed.seed(), seed.secret())
    } else {
        if let Some(out) = out_one_byte_content {
            *out = false;
        }
        let mut bytes = Vec::with_capacity(chars.len() * 2);
        for c in chars {
            bytes.extend_from_slice(&c.to_le_bytes());
        }
        rapidhash_with_secret(&bytes, seed.seed(), seed.secret())
    }
}

/// Хешер для C-строковых имён словарей (SeededStringHasher::operator()).
///
/// Вход: `name` — CString из strlen-семантики; `seed`. Выход: хеш как usize поля.
/// Зависимости: [`hash_sequential_u8`]. Побочные эффекты: нет.
pub fn seeded_string_hasher(name: &std::ffi::CStr, seed: &HashSeed) -> usize {
    hash_sequential_u8(name.to_bytes(), seed, None) as usize
}

#[cfg(test)]
mod tests {
    use super::super::hash_seed::HashSeed;
    use super::super::name::HashFieldType;
    use super::super::string_hasher::*;

    /// Проверяет RunningStringHasher на ручном проходе символов.
    #[test]
    fn running_hasher_vectors() {
        let mut hasher = RunningStringHasher::new(0);
        assert_eq!(hasher.finalize(), 27);
        let mut hasher = RunningStringHasher::new(0);
        for c in "a".encode_utf16() {
            hasher.add_character(c);
        }
        assert_ne!(hasher.finalize(), 27);
        let mut hasher = RunningStringHasher::new(7);
        for c in "hello".encode_utf16() {
            hasher.add_character(c);
        }
        let first = hasher.finalize();
        assert_ne!(first, 27);
        let mut again = RunningStringHasher::new(7);
        for c in "hello".encode_utf16() {
            again.add_character(c);
        }
        assert_eq!(again.finalize(), first);
    }

    /// Проверяет array-index и integer-index ветки HashSequentialString.
    #[test]
    fn sequential_index_hashes() {
        let seed = HashSeed::default();
        assert_eq!(hash_sequential_u8(b"0", &seed, None), make_array_index_hash(0, 1));
        assert_eq!(hash_sequential_u8(b"42", &seed, None), make_array_index_hash(42, 2));
        assert_eq!(decode_array_index_from_hash_field(make_array_index_hash(42, 2)), 42);
        assert_eq!(decode_array_index_from_hash_field(make_array_index_hash(0, 1)), 0);
        let big = hash_sequential_u8(b"9007199254740991", &seed, None);
        assert_eq!(super::super::name::hash_field_type_of(big), HashFieldType::IntegerIndex);
{}        let one_byte = hash_sequential_u8(b"123456789012345", &seed, None);
        assert_eq!(super::super::name::hash_field_type_of(one_byte), HashFieldType::IntegerIndex);
        let text = hash_sequential_u8(b"hello", &seed, None);
        assert_eq!(super::super::name::hash_field_type_of(text), HashFieldType::Hash);
        assert_ne!(text, 0);
        let mut flag = false;
        let _ = hash_sequential_u8(b"hello", &seed, Some(&mut flag));
        assert!(flag);
        let mut flag2 = false;
        let _ = hash_sequential_u8(b"42", &seed, Some(&mut flag2));
        assert!(flag2);
    }

    /// Проверяет двухбайтный путь: равенство с однобайтным для Latin1 и trivial-hash.
    #[test]
    fn sequential_two_byte_and_trivial() {
        let seed = HashSeed::default();
        let latin: Vec<u16> = "hello".encode_utf16().collect();
        assert_eq!(hash_sequential_u16(&latin, &seed, None), hash_sequential_u8(b"hello", &seed, None));
        let wide: Vec<u16> = "héllo😀".encode_utf16().collect();
        let mut wide_flag = true;
        let wide_hash = hash_sequential_u16(&wide, &seed, Some(&mut wide_flag));
        assert!(!wide_flag);
        assert_eq!(super::super::name::hash_field_type_of(wide_hash), HashFieldType::Hash);
        assert!(is_only_8bit(&latin));
        assert!(!is_only_8bit(&wide));
        assert_eq!(
            get_trivial_hash(20_000),
            super::super::name::create_hash_field_value(20_000, HashFieldType::Hash)
        );
        let long = vec![b'a'; 20_000];
        assert_eq!(hash_sequential_u8(&long, &seed, None), get_trivial_hash(20_000));
        let name = std::ffi::CString::new("hello").unwrap();
        assert_eq!(seeded_string_hasher(&name, &seed), hash_sequential_u8(b"hello", &seed, None) as usize);
        assert_eq!(convert_raw_hash_to_usable_hash(0), 27);
        assert_eq!(convert_raw_hash_to_usable_hash(u64::MAX), (1u32 << 30) - 1);
    }
}
