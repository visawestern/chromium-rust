//! AddKey/AddKeys и конверсия ключей KeyAccumulator из
//! `KeyAccumulator::AddKey` (keys.cc) и
//! `OrderedHashSet::ConvertToKeysArray` (ordered-hash-table.cc) эталона R0.
//!
//! Вход: фильтр, признаки ключа (символ/приватность/строка/индекс),
//! флаг затенения и режим конверсии.
//! Выход: решение добавления/пропуска/числовой конверсии и исход
//! конверсии массива ключей.
//! Зависимости: PropertyFilter и атрибуты порта.
//! Побочные эффекты: нет; паника при нарушении DCHECK.
//! Безопасности: unsafe нет.


use super::property_filter::PRIVATE_NAMES_ONLY;

/// Режим конверсии добавляемого ключа (AddKeyConversion эталона).
#[repr(i32)]
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum AddKeyConversion {
    /// Оставить ключ как есть.
    DoNotConvert = 0,
    /// Строку-индекс конвертировать в число.
    ConvertToArrayIndex = 1,
}

impl AddKeyConversion {
    /// Числовое значение режима.
    pub const fn value(self) -> i32 {
        self as i32
    }
}

/// Решение AddKey по одному ключу.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum AddKeyOutcome {
    /// Ключ отфильтрован или затенён.
    Skip,
    /// Добавить ключ как есть.
    AddKey,
    /// Добавить числовой ключ после конверсии строки-индекса.
    AddNumber {
        /// Значение индекса.
        index: u32,
    },
}

/// AddKey эталона без isolate: фильтр по приватности/символам/строкам,
/// проверка затенения и конверсия строки-индекса при
/// CONVERT_TO_ARRAY_INDEX; иначе ключ как есть.
///
/// Вход: `filter`; `is_symbol`; `is_any_private`; `is_any_private_name`;
/// `is_shadowed`; `convert`; `is_string`; `as_array_index`.
/// Выход: решение. Зависимости: нет. Побочные эффекты: нет.
#[allow(clippy::too_many_arguments)]
pub fn add_key_outcome_of(
    filter: u32,
    is_symbol: bool,
    is_any_private: bool,
    is_any_private_name: bool,
    is_shadowed: bool,
    convert: AddKeyConversion,
    is_string: bool,
    as_array_index: Option<u32>,
) -> AddKeyOutcome {
    if filter == PRIVATE_NAMES_ONLY {
        if !is_symbol {
            return AddKeyOutcome::Skip;
        }
        if !is_any_private_name {
            return AddKeyOutcome::Skip;
        }
    } else if is_symbol {
        if filter & super::property_filter::SKIP_SYMBOLS != 0 {
            return AddKeyOutcome::Skip;
        }
        if is_any_private {
            return AddKeyOutcome::Skip;
        }
    } else if filter & super::property_filter::SKIP_STRINGS != 0 {
        return AddKeyOutcome::Skip;
    }
    if is_shadowed {
        return AddKeyOutcome::Skip;
    }
    if convert == AddKeyConversion::ConvertToArrayIndex {
        if let (true, Some(index)) = (is_string, as_array_index) {
            return AddKeyOutcome::AddNumber { index };
        }
    }
    AddKeyOutcome::AddKey
}

/// Режим конверсии итогового массива ключей (GetKeysConversion эталона).
#[repr(i32)]
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum GetKeysConversion {
    /// Числа остаются числами.
    KeepNumbers = 0,
    /// Ключи конвертируются в строки.
    ConvertToString = 1,
    /// Числовых ключей быть не должно.
    NoNumbers = 2,
}

/// Исход конверсии одного ключа при линейной записи.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum KeysConversionOutcome {
    /// Ключ остаётся как есть.
    Keep,
    /// Индекс конвертируется в uint32-строку фабрикой вызывающего.
    ConvertToUint32String {
        /// Значение индекса.
        index: u32,
    },
    /// Не индекс: ключ обязан быть Name (CHECK оригинала как assert).
    AssertName,
}

/// ConvertToKeysArray конверсия: при ConvertToString индекс становится
/// строкой, иначе ключ обязан быть Name; при NoNumbers индекс запрещён
/// (DCHECK как assert); KeepNumbers сохраняет.
pub fn keys_conversion_outcome_of(convert: GetKeysConversion, to_array_index: Option<u32>) -> KeysConversionOutcome {
    match convert {
        GetKeysConversion::ConvertToString => match to_array_index {
            Some(index) => KeysConversionOutcome::ConvertToUint32String { index },
            None => KeysConversionOutcome::AssertName,
        },
        GetKeysConversion::NoNumbers => {
            assert!(to_array_index.is_none(), "ConvertToKeysArray: числовой ключ при NoNumbers");
            KeysConversionOutcome::Keep
        }
        GetKeysConversion::KeepNumbers => KeysConversionOutcome::Keep,
    }
}

#[cfg(test)]
mod tests {
    use super::super::add_keys::*;
    use super::super::property_filter::{ALL_PROPERTIES, PRIVATE_NAMES_ONLY, SKIP_STRINGS, SKIP_SYMBOLS};

    /// Проверяет матрицу решений AddKey.
    #[test]
    fn add_key_matrix() {
        // private-only: строка пропускается, приватный символ добавляется, прочий символ пропускается.
        assert_eq!(
            add_key_outcome_of(PRIVATE_NAMES_ONLY, false, false, false, false, AddKeyConversion::DoNotConvert, false, None),
            AddKeyOutcome::Skip
        );
        assert_eq!(
            add_key_outcome_of(PRIVATE_NAMES_ONLY, true, true, true, false, AddKeyConversion::DoNotConvert, false, None),
            AddKeyOutcome::AddKey
        );
        assert_eq!(
            add_key_outcome_of(PRIVATE_NAMES_ONLY, true, false, false, false, AddKeyConversion::DoNotConvert, false, None),
            AddKeyOutcome::Skip
        );
        // обычный режим: символы при SKIP_SYMBOLS и приватные пропускаются.
        assert_eq!(
            add_key_outcome_of(SKIP_SYMBOLS, true, false, false, false, AddKeyConversion::DoNotConvert, false, None),
            AddKeyOutcome::Skip
        );
        assert_eq!(
            add_key_outcome_of(ALL_PROPERTIES, true, true, false, false, AddKeyConversion::DoNotConvert, false, None),
            AddKeyOutcome::Skip
        );
        // строки при SKIP_STRINGS пропускаются.
        assert_eq!(
            add_key_outcome_of(SKIP_STRINGS, false, false, false, false, AddKeyConversion::DoNotConvert, false, None),
            AddKeyOutcome::Skip
        );
        // затенённый ключ пропускается.
        assert_eq!(
            add_key_outcome_of(ALL_PROPERTIES, false, false, false, true, AddKeyConversion::DoNotConvert, false, None),
            AddKeyOutcome::Skip
        );
        // конверсия строки-индекса в число.
        assert_eq!(
            add_key_outcome_of(ALL_PROPERTIES, false, false, false, false, AddKeyConversion::ConvertToArrayIndex, true, Some(42)),
            AddKeyOutcome::AddNumber { index: 42 }
        );
        // без индекса или без конверсии остаётся ключ.
        assert_eq!(
            add_key_outcome_of(ALL_PROPERTIES, false, false, false, false, AddKeyConversion::ConvertToArrayIndex, true, None),
            AddKeyOutcome::AddKey
        );
        assert_eq!(
            add_key_outcome_of(ALL_PROPERTIES, false, false, false, false, AddKeyConversion::DoNotConvert, true, Some(42)),
            AddKeyOutcome::AddKey
        );
    }

    /// Проверяет значения AddKeyConversion эталона.
    #[test]
    fn conversion_values() {
        assert_eq!(AddKeyConversion::DoNotConvert.value(), 0);
        assert_eq!(AddKeyConversion::ConvertToArrayIndex.value(), 1);
    }

    /// Проверяет конверсию GetKeysConversion при линейной записи массива.
    #[test]
    fn get_keys_conversion_matrix() {
        assert_eq!(
            keys_conversion_outcome_of(GetKeysConversion::ConvertToString, Some(7)),
            KeysConversionOutcome::ConvertToUint32String { index: 7 }
        );
        assert_eq!(
            keys_conversion_outcome_of(GetKeysConversion::ConvertToString, None),
            KeysConversionOutcome::AssertName
        );
        assert_eq!(keys_conversion_outcome_of(GetKeysConversion::KeepNumbers, Some(7)), KeysConversionOutcome::Keep);
        assert_eq!(keys_conversion_outcome_of(GetKeysConversion::KeepNumbers, None), KeysConversionOutcome::Keep);
        assert_eq!(keys_conversion_outcome_of(GetKeysConversion::NoNumbers, None), KeysConversionOutcome::Keep);
    }

    /// Проверяет панику NoNumbers при числовом ключе (DCHECK оригинала).
    #[test]
    #[should_panic]
    fn no_numbers_with_index_panics() {
        let _ = keys_conversion_outcome_of(GetKeysConversion::NoNumbers, Some(3));
    }
}
