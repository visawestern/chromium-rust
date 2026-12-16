//! Тесты этапа TDD для [`super::string_array_index`] (реализация добавляется после падения).

use super::name::{
    contains_cached_array_index, is_hash_field_computed, is_integer_index, raw_hash_field,
    K_MAX_ARRAY_INDEX_SIZE, K_MAX_CACHED_ARRAY_INDEX_LENGTH,
};
use super::string::length;
use super::string_character_stream::StringCharacterStream;
use super::string_hasher::decode_array_index_from_hash_field;
use super::tagged::{String, Tagged};

/// Десятичная ли цифра (IsDecimalDigit).
pub const fn is_decimal_digit(c: u16) -> bool {
    c >= b'0' as u16 && c <= b'9' as u16
}

/// Добавляет цифру к массиву-индексу с проверкой переполнения
/// (TryAddArrayIndexChar): максимум 4294967294.
pub fn try_add_array_index_char(index: &mut u32, c: u16) -> bool {
    assert!(is_decimal_digit(c), "TryAddArrayIndexChar: десятичная цифра");
    let d = (c - b'0' as u16) as u32;
    // Максимум 4294967294: предыдущее значение не больше 429496729
    // при d <= 4 или 429496728 при d >= 5; (d+3)>>3 без ветвления.
    if *index > 429496729 - ((d + 3) >> 3) {
        return false;
    }
    *index = (*index) * 10 + d;
    true
}

/// Добавляет цифру к integer index с проверкой безопасного предела
/// (TryAddIntegerIndexChar): не больше kMaxSafeIntegerUint64.
pub fn try_add_integer_index_char(index: &mut u64, c: u16) -> bool {
    assert!(is_decimal_digit(c), "TryAddIntegerIndexChar: десятичная цифра");
    let d = u64::from(c - b'0' as u16);
    *index = (*index) * 10 + d;
    *index <= super::string_hasher::K_MAX_SAFE_INTEGER_U64
}

/// Источник символов для StringToIndex (Stream эталона).
pub trait CharacterSource {
    /// Следующий символ; источник обязан содержать символ.
    ///
    /// # Safety
    /// Источник обязан быть валидным и непустым; требование безопасности.
    unsafe fn next_char(&mut self) -> u16;

    /// Есть ли ещё символы.
    ///
    /// # Safety
    /// Источник обязан быть валидным; требование безопасности.
    unsafe fn has_more(&mut self) -> bool;
}

impl CharacterSource for StringCharacterStream {
    /// # Safety
    /// Поток обязан держать валидную непустую строку.
    /// Требование безопасности.
    unsafe fn next_char(&mut self) -> u16 {
        // SAFETY: контракт метода.
        unsafe { self.get_next() }
    }

    /// # Safety
    /// Поток обязан держать валидную строку.
    /// Требование безопасности.
    unsafe fn has_more(&mut self) -> bool {
        // SAFETY: контракт метода.
        unsafe { StringCharacterStream::has_more(self) }
    }
}

/// Накопитель индекса StringToIndex (index_t эталона).
pub trait IndexAccumulator: Copy {
    /// Начальное значение из первой цифры.
    fn from_digit(digit: u32) -> Self;

    /// Добавляет цифру с проверкой предела; false при переполнении.
    fn try_add(&mut self, c: u16) -> bool;
}

impl IndexAccumulator for u32 {
    /// Начальное значение массива-индекса.
    fn from_digit(digit: u32) -> Self {
        digit
    }

    /// Добавляет цифру с пределом массива-индекса.
    fn try_add(&mut self, c: u16) -> bool {
        try_add_array_index_char(self, c)
    }
}

impl IndexAccumulator for u64 {
    /// Начальное значение integer index.
    fn from_digit(digit: u32) -> Self {
        u64::from(digit)
    }

    /// Добавляет цифру с пределом безопасного целого.
    fn try_add(&mut self, c: u16) -> bool {
        try_add_integer_index_char(self, c)
    }
}

/// Разбор индекса из потока символов (StringToIndex): ведущий ноль
/// допустим только единственным символом, дальше цифры с проверкой
/// предела накопителя. Целевая платформа 64-битная, поэтому для
/// integer index используется u64-ветка эталона.
///
/// Вход: `source`. Выход: значение индекса или None.
/// Зависимости: [`CharacterSource`], [`IndexAccumulator`].
/// Побочные эффекты: продвигает источник.
///
/// # Safety
/// Источник обязан быть валидным и непустым; требование безопасности.
pub unsafe fn string_to_index_of<S: CharacterSource, I: IndexAccumulator>(
    source: &mut S,
) -> Option<I> {
    // SAFETY: контракт функции.
    let first = unsafe { source.next_char() };
    if first == b'0' as u16 {
        // SAFETY: контракт функции.
        return if unsafe { source.has_more() } {
            None
        } else {
            Some(I::from_digit(0))
        };
    }
    if !is_decimal_digit(first) {
        return None;
    }
    let mut index = I::from_digit((first - b'0' as u16) as u32);
    // SAFETY: контракт функции.
    while unsafe { source.has_more() } {
        // SAFETY: контракт функции.
        let c = unsafe { source.next_char() };
        if !is_decimal_digit(c) {
            return None;
        }
        if !index.try_add(c) {
            return None;
        }
    }
    Some(index)
}

/// Разбор массива-индекса (режим kToArrayIndex).
///
/// Вход: `source`. Выход: u32-индекс или None.
/// Зависимости: [`string_to_index_of`]. Побочные эффекты: см. там.
///
/// # Safety
/// Источник обязан быть валидным и непустым; требование безопасности.
pub unsafe fn string_to_array_index_of<S: CharacterSource>(source: &mut S) -> Option<u32> {
    // SAFETY: контракт функции.
    unsafe { string_to_index_of::<S, u32>(source) }
}

/// Разбор integer index (режим kToIntegerIndex).
///
/// Вход: `source`. Выход: u64-индекс или None.
/// Зависимости: [`string_to_index_of`]. Побочные эффекты: см. там.
///
/// # Safety
/// Источник обязан быть валидным и непустым; требование безопасности.
pub unsafe fn string_to_integer_index_of<S: CharacterSource>(source: &mut S) -> Option<u64> {
    // SAFETY: контракт функции.
    unsafe { string_to_index_of::<S, u64>(source) }
}

/// Исход решения AsArrayIndex по хеш-полю.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ArrayIndexOutcome {
    /// Кешированный индекс: готовое значение.
    Cached {
        /// Значение индекса.
        index: u32,
    },
    /// Не индекс: хеш вычислен и это не integer index.
    NotIndex,
    /// Медленный путь SlowAsArrayIndex.
    Slow,
}

/// Решение AsArrayIndex по сырому хеш-полю: кеш, отказ или медленный
/// путь. Декодирование с seed (V8_ENABLE_SEEDED_ARRAY_INDEX_HASH)
/// совпадает с обычным без флага.
pub fn array_index_outcome_of(raw_hash_field: u32) -> ArrayIndexOutcome {
    if contains_cached_array_index(raw_hash_field) {
        return ArrayIndexOutcome::Cached {
            index: decode_array_index_from_hash_field(raw_hash_field),
        };
    }
    if is_hash_field_computed(raw_hash_field) && !is_integer_index(raw_hash_field) {
        return ArrayIndexOutcome::NotIndex;
    }
    ArrayIndexOutcome::Slow
}

/// Исход SlowAsArrayIndex по длине.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SlowIndexOutcome {
    /// Длина не больше кешируемой: нужен EnsureRawHash.
    NeedsHash,
    /// Длина вне диапазона: не индекс.
    NotIndex,
    /// Разбор символов потоком.
    Parse,
}

/// Решение SlowAsArrayIndex по длине строки.
pub const fn slow_array_index_outcome_of(length: u32) -> SlowIndexOutcome {
    if length <= K_MAX_CACHED_ARRAY_INDEX_LENGTH as u32 {
        return SlowIndexOutcome::NeedsHash;
    }
    if length == 0 || length > K_MAX_ARRAY_INDEX_SIZE {
        return SlowIndexOutcome::NotIndex;
    }
    SlowIndexOutcome::Parse
}

/// Решение SlowAsIntegerIndex по длине строки (предел 16).
pub const fn slow_integer_index_outcome_of(length: u32) -> SlowIndexOutcome {
    if length <= K_MAX_CACHED_ARRAY_INDEX_LENGTH as u32 {
        return SlowIndexOutcome::NeedsHash;
    }
    if length == 0 || length > super::name::K_MAX_INTEGER_INDEX_SIZE {
        return SlowIndexOutcome::NotIndex;
    }
    SlowIndexOutcome::Parse
}

/// AsArrayIndex эталона: кеш хеш-поля, отказ для вычисленного не-индекса,
/// иначе SlowAsArrayIndex (EnsureRawHash при короткой строке или разбор
/// потока StringCharacterStream).
///
/// Вход: `string`; `ensure_raw_hash` (вычисление хеша слоем вызывающего).
/// Выход: значение индекса или None.
/// Зависимости: [`array_index_outcome_of`], [`slow_array_index_outcome_of`],
/// [`StringCharacterStream`], [`string_to_array_index_of`], [`raw_hash_field`].
/// Побочные эффекты: вызывает `ensure_raw_hash`; паника для внешних строк.
///
/// # Safety
/// Строка и части обязаны быть валидными String; требование безопасности.
pub unsafe fn as_array_index_of(
    string: Tagged<String>,
    ensure_raw_hash: &impl Fn() -> u32,
) -> Option<u32> {
    // SAFETY: контракт функции.
    let field = unsafe { raw_hash_field(string.unchecked_cast()) };
    match array_index_outcome_of(field) {
        ArrayIndexOutcome::Cached { index } => Some(index),
        ArrayIndexOutcome::NotIndex => None,
        ArrayIndexOutcome::Slow => {
            // SAFETY: контракт функции.
            let string_length = unsafe { length(string) };
            match slow_array_index_outcome_of(string_length) {
                SlowIndexOutcome::NeedsHash => {
                    let field = ensure_raw_hash();
                    if !is_integer_index(field) {
                        return None;
                    }
                    Some(decode_array_index_from_hash_field(field))
                }
                SlowIndexOutcome::NotIndex => None,
                SlowIndexOutcome::Parse => {
                    let mut stream = StringCharacterStream::new();
                    // SAFETY: контракт функции.
                    unsafe { stream.reset(string, 0) };
                    // SAFETY: контракт функции.
                    unsafe { string_to_array_index_of(&mut stream) }
                }
            }
        }
    }
}

/// AsIntegerIndex эталона: кеш хеш-поля, отказ для вычисленного
/// не-индекса, иначе SlowAsIntegerIndex (EnsureRawHash при короткой
/// строке или разбор потока с пределом безопасного целого).
///
/// Вход: `string`; `ensure_raw_hash` (вычисление хеша слоем вызывающего).
/// Выход: значение индекса u64 или None.
/// Зависимости: [`array_index_outcome_of`], [`slow_integer_index_outcome_of`],
/// [`StringCharacterStream`], [`string_to_integer_index_of`], [`raw_hash_field`].
/// Побочные эффекты: вызывает `ensure_raw_hash`; паника для внешних строк.
///
/// # Safety
/// Строка и части обязаны быть валидными String; требование безопасности.
pub unsafe fn as_integer_index_of(
    string: Tagged<String>,
    ensure_raw_hash: &impl Fn() -> u32,
) -> Option<u64> {
    // SAFETY: контракт функции.
    let field = unsafe { raw_hash_field(string.unchecked_cast()) };
    match array_index_outcome_of(field) {
        ArrayIndexOutcome::Cached { index } => Some(u64::from(index)),
        ArrayIndexOutcome::NotIndex => None,
        ArrayIndexOutcome::Slow => {
            // SAFETY: контракт функции.
            let string_length = unsafe { length(string) };
            match slow_integer_index_outcome_of(string_length) {
                SlowIndexOutcome::NeedsHash => {
                    let field = ensure_raw_hash();
                    if !is_integer_index(field) {
                        return None;
                    }
                    Some(u64::from(decode_array_index_from_hash_field(field)))
                }
                SlowIndexOutcome::NotIndex => None,
                SlowIndexOutcome::Parse => {
                    let mut stream = StringCharacterStream::new();
                    // SAFETY: контракт функции.
                    unsafe { stream.reset(string, 0) };
                    // SAFETY: контракт функции.
                    unsafe { string_to_integer_index_of(&mut stream) }
                }
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::super::instance_type::SEQ_ONE_BYTE_STRING_TYPE;
    use super::super::map::set_instance_type;
    use super::super::map_word::MapWord;
    use super::super::name::{create_hash_field_value, set_raw_hash_field, HashFieldType, K_EMPTY_HASH_FIELD};
    use super::super::seq_one_byte_string::seq_set_chars;
    use super::super::string::set_length;
    use super::super::string_array_index::*;
    use super::super::string_hasher::make_array_index_hash;
    use super::super::tagged::{Map, String, Tagged};

    /// Выровненный буфер строки на 48 байт.
    #[repr(align(8))]
    struct StringBuffer([u8; 48]);

    /// Выровненный буфер карты на 72 байта.
    #[repr(align(8))]
    struct MapBytes([u8; 72]);

    /// Создаёт карту и строку с заданным хеш-полем и символами.
    fn with_string<R>(raw_hash_field: u32, chars: &[u8], f: impl FnOnce(Tagged<String>) -> R) -> R {
        let mut map_buf = MapBytes([0u8; 72]);
        let map = Tagged::<Map>::from_heap_address(std::ptr::addr_of_mut!(map_buf.0) as usize);
        let mut buf = StringBuffer([0u8; 48]);
        let base = std::ptr::addr_of_mut!(buf.0) as usize;
        let string = Tagged::<String>::from_heap_address(base);
        // SAFETY: карта и строка внутри валидных выровненных буферов.
        unsafe {
            set_instance_type(map, SEQ_ONE_BYTE_STRING_TYPE);
            std::ptr::write(base as *mut usize, MapWord::from_map(map).ptr());
            set_length(string, chars.len() as u32);
            seq_set_chars(string.unchecked_cast(), 0, chars);
            set_raw_hash_field(string.unchecked_cast(), raw_hash_field);
        }
        f(string)
    }

    /// Источник символов теста: срез с курсором.
    struct SliceSource<'a> {
        chars: &'a [u16],
        position: usize,
    }

    impl CharacterSource for SliceSource<'_> {
        /// # Safety
        /// Источник теста валиден и непуст по построению.
        /// Требование безопасности.
        unsafe fn next_char(&mut self) -> u16 {
            let c = self.chars[self.position];
            self.position += 1;
            c
        }

        /// # Safety
        /// Источник теста валиден.
        /// Требование безопасности.
        unsafe fn has_more(&mut self) -> bool {
            self.position < self.chars.len()
        }
    }

    /// Разбирает integer index из ASCII-байтов.
    fn parse_integer(bytes: &[u8]) -> Option<u64> {
        let chars = bytes.iter().map(|b| u16::from(*b)).collect::<Vec<_>>();
        assert!(!chars.is_empty(), "тестовый поток непуст");
        let mut source = SliceSource {
            chars: &chars,
            position: 0,
        };
        // SAFETY: источник валиден и непуст.
        unsafe { string_to_integer_index_of(&mut source) }
    }

    /// Разбирает индекс из ASCII-байтов.
    fn parse(bytes: &[u8]) -> Option<u32> {
        let chars = bytes.iter().map(|b| u16::from(*b)).collect::<Vec<_>>();
        assert!(!chars.is_empty(), "тестовый поток непуст");
        let mut source = SliceSource {
            chars: &chars,
            position: 0,
        };
        // SAFETY: источник валиден и непуст.
        unsafe { string_to_array_index_of(&mut source) }
    }

    /// Проверяет решение по хеш-полю: кешированный индекс, не индекс и
    /// медленный путь.
    #[test]
    fn array_index_outcome() {
        assert_eq!(
            array_index_outcome_of(make_array_index_hash(42, 2)),
            ArrayIndexOutcome::Cached { index: 42 }
        );
        assert_eq!(
            array_index_outcome_of(create_hash_field_value(0x1234, HashFieldType::Hash)),
            ArrayIndexOutcome::NotIndex
        );
        assert_eq!(array_index_outcome_of(0x2000_0000), ArrayIndexOutcome::Slow);
        assert_eq!(array_index_outcome_of(K_EMPTY_HASH_FIELD), ArrayIndexOutcome::Slow);
    }

    /// Проверяет разбор строки в массив-индекс: ведущий ноль, цифры,
    /// нецифры и переполнение.
    #[test]
    fn string_to_array_index() {
        assert_eq!(parse(b"123"), Some(123));
        assert_eq!(parse(b"0"), Some(0));
        assert_eq!(parse(b"01"), None);
        assert_eq!(parse(b"1a"), None);
        assert_eq!(parse(b"a1"), None);
        assert_eq!(parse(b"4294967294"), Some(4294967294));
        assert_eq!(parse(b"4294967295"), None);
        let mut index = 429496729u32;
        assert!(!try_add_array_index_char(&mut index, u16::from(b'5')));
        let mut index = 429496728u32;
        assert!(try_add_array_index_char(&mut index, u16::from(b'4')));
    }

    /// Проверяет DCHECK десятичной цифры в TryAddArrayIndexChar.
    #[test]
    #[should_panic]
    fn try_add_non_digit_panics() {
        let mut index = 0u32;
        let _ = try_add_array_index_char(&mut index, u16::from(b'a'));
    }

    /// Проверяет ветви SlowAsArrayIndex по длине.
    #[test]
    fn slow_outcome() {
        assert_eq!(slow_array_index_outcome_of(0), SlowIndexOutcome::NeedsHash);
        assert_eq!(slow_array_index_outcome_of(7), SlowIndexOutcome::NeedsHash);
        assert_eq!(slow_array_index_outcome_of(8), SlowIndexOutcome::Parse);
        assert_eq!(slow_array_index_outcome_of(10), SlowIndexOutcome::Parse);
        assert_eq!(slow_array_index_outcome_of(11), SlowIndexOutcome::NotIndex);
    }

    /// Проверяет разбор integer index: 64-битное значение и предел
    /// безопасного целого.
    #[test]
    fn string_to_integer_index() {
        assert_eq!(parse_integer(b"123"), Some(123));
        assert_eq!(parse_integer(b"0"), Some(0));
        assert_eq!(parse_integer(b"01"), None);
        assert_eq!(parse_integer(b"1a"), None);
        assert_eq!(parse_integer(b"9007199254740991"), Some(9_007_199_254_740_991));
        assert_eq!(parse_integer(b"9007199254740992"), None);
        let mut index = 900_719_925_474_099u64;
        assert!(!try_add_integer_index_char(&mut index, u16::from(b'2')));
        let mut index = 900_719_925_474_099u64;
        assert!(try_add_integer_index_char(&mut index, u16::from(b'1')));
        assert_eq!(index, 9_007_199_254_740_991);
    }

    /// Проверяет ветви SlowAsIntegerIndex по длине (предел 16).
    #[test]
    fn slow_integer_outcome() {
        assert_eq!(slow_integer_index_outcome_of(0), SlowIndexOutcome::NeedsHash);
        assert_eq!(slow_integer_index_outcome_of(7), SlowIndexOutcome::NeedsHash);
        assert_eq!(slow_integer_index_outcome_of(8), SlowIndexOutcome::Parse);
        assert_eq!(slow_integer_index_outcome_of(16), SlowIndexOutcome::Parse);
        assert_eq!(slow_integer_index_outcome_of(17), SlowIndexOutcome::NotIndex);
    }

    /// Проверяет полный AsIntegerIndex: кеш, отказ и обе ветки медленного
    /// пути.
    #[test]
    fn as_integer_index() {
        with_string(make_array_index_hash(42, 2), b"42", |string| {
            // SAFETY: строка в валидном буфере.
            unsafe {
                assert_eq!(
                    as_integer_index_of(string, &|| panic!("EnsureRawHash не нужен")),
                    Some(42)
                );
            }
        });
        with_string(create_hash_field_value(0x1234, HashFieldType::Hash), b"ab", |string| {
            // SAFETY: строка в валидном буфере.
            unsafe {
                assert_eq!(
                    as_integer_index_of(string, &|| panic!("EnsureRawHash не нужен")),
                    None
                );
            }
        });
        with_string(K_EMPTY_HASH_FIELD, b"123", |string| {
            // SAFETY: строка в валидном буфере.
            unsafe {
                assert_eq!(
                    as_integer_index_of(string, &|| make_array_index_hash(123, 3)),
                    Some(123)
                );
            }
        });
        with_string(K_EMPTY_HASH_FIELD, b"1234567890123456", |string| {
            // SAFETY: строка в валидном буфере.
            unsafe {
                assert_eq!(
                    as_integer_index_of(string, &|| panic!("для длинной строки разбор потоком")),
                    Some(1_234_567_890_123_456)
                );
            }
        });
    }

    /// Проверяет полный AsArrayIndex: кеш без EnsureRawHash, отказ для
    /// вычисленного не-индекса и медленный путь.
    #[test]
    fn as_array_index() {
        with_string(make_array_index_hash(42, 2), b"42", |string| {
            // SAFETY: строка в валидном буфере.
            unsafe {
                assert_eq!(
                    as_array_index_of(string, &|| panic!("EnsureRawHash не нужен")),
                    Some(42)
                );
            }
        });
        with_string(create_hash_field_value(0x1234, HashFieldType::Hash), b"ab", |string| {
            // SAFETY: строка в валидном буфере.
            unsafe {
                assert_eq!(
                    as_array_index_of(string, &|| panic!("EnsureRawHash не нужен")),
                    None
                );
            }
        });
        with_string(K_EMPTY_HASH_FIELD, b"123", |string| {
            // SAFETY: строка в валидном буфере.
            unsafe {
                assert_eq!(
                    as_array_index_of(string, &|| make_array_index_hash(123, 3)),
                    Some(123)
                );
            }
        });
        with_string(K_EMPTY_HASH_FIELD, b"12345678", |string| {
            // SAFETY: строка в валидном буфере.
            unsafe {
                assert_eq!(
                    as_array_index_of(string, &|| panic!("для длинной строки разбор потоком")),
                    Some(12345678)
                );
            }
        });
    }
}
