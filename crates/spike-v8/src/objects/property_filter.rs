//! PropertyFilter и `Object::FilterKey` из `objects/property-details.h`
//! и `objects-inl.h` эталона R0.
//!
//! Вход: слово фильтра, признак символа и приватности ключа.
//! Выход: решение отбрасывания ключа и константы фильтров.
//! Зависимости: атрибуты PropertyDetails порта.
//! Побочные эффекты: нет.
//! Безопасности: unsafe нет.


/// Все свойства.
pub const ALL_PROPERTIES: u32 = 0;
/// Только записываемые.
pub const ONLY_WRITABLE: u32 = 1;
/// Только перечислимые.
pub const ONLY_ENUMERABLE: u32 = 2;
/// Только конфигурируемые.
pub const ONLY_CONFIGURABLE: u32 = 4;
/// Пропускать строки.
pub const SKIP_STRINGS: u32 = 8;
/// Пропускать символы.
pub const SKIP_SYMBOLS: u32 = 16;
/// Только приватные имена.
pub const PRIVATE_NAMES_ONLY: u32 = 32;
/// Перечислимые строки (ONLY_ENUMERABLE | SKIP_SYMBOLS).
pub const ENUMERABLE_STRINGS: u32 = ONLY_ENUMERABLE | SKIP_SYMBOLS;

/// Object::FilterKey эталона: private-only режим оставляет только приватные
/// имена; иначе символы отбрасываются при SKIP_SYMBOLS или приватности,
/// строки при SKIP_STRINGS.
///
/// Вход: `filter`; `is_symbol`; `is_any_private`; `is_any_private_name`.
/// Выход: true если ключ отбрасывается.
/// Зависимости: нет. Побочные эффекты: нет.
pub const fn filter_key_of(filter: u32, is_symbol: bool, is_any_private: bool, is_any_private_name: bool) -> bool {
    if filter == PRIVATE_NAMES_ONLY {
        if !is_symbol {
            return true;
        }
        return !is_any_private_name;
    }
    if is_symbol {
        if filter & SKIP_SYMBOLS != 0 {
            return true;
        }
        if is_any_private {
            return true;
        }
    } else if filter & SKIP_STRINGS != 0 {
        return true;
    }
    false
}

#[cfg(test)]
mod tests {
    use super::super::property_details::{DONT_DELETE, DONT_ENUM, READ_ONLY};
    use super::super::property_filter::*;

    /// Проверяет значения констант и статические равенства атрибутам эталона.
    #[test]
    fn filter_constants() {
        assert_eq!(ALL_PROPERTIES, 0);
        assert_eq!(ONLY_WRITABLE, 1);
        assert_eq!(ONLY_ENUMERABLE, 2);
        assert_eq!(ONLY_CONFIGURABLE, 4);
        assert_eq!(SKIP_STRINGS, 8);
        assert_eq!(SKIP_SYMBOLS, 16);
        assert_eq!(PRIVATE_NAMES_ONLY, 32);
        assert_eq!(ENUMERABLE_STRINGS, 18);
        assert_eq!(ONLY_WRITABLE, READ_ONLY);
        assert_eq!(ONLY_ENUMERABLE, DONT_ENUM);
        assert_eq!(ONLY_CONFIGURABLE, DONT_DELETE);
    }

    /// Проверяет ветки Object::FilterKey эталона.
    #[test]
    fn filter_key_branches() {
        // private-only: строка отбрасывается, приватное имя сохраняется, прочий символ отбрасывается.
        assert!(filter_key_of(PRIVATE_NAMES_ONLY, false, false, false));
        assert!(!filter_key_of(PRIVATE_NAMES_ONLY, true, true, true));
        assert!(filter_key_of(PRIVATE_NAMES_ONLY, true, false, false));
        // символ при SKIP_SYMBOLS отбрасывается.
        assert!(filter_key_of(ENUMERABLE_STRINGS, true, false, false));
        // строка при SKIP_STRINGS отбрасывается.
        assert!(filter_key_of(SKIP_STRINGS, false, false, false));
        // приватный символ при ALL_PROPERTIES отбрасывается.
        assert!(filter_key_of(ALL_PROPERTIES, true, true, false));
        // обычный символ и строка остаются.
        assert!(!filter_key_of(ALL_PROPERTIES, true, false, false));
        assert!(!filter_key_of(ALL_PROPERTIES, false, false, false));
        // ENUMERABLE_STRINGS сохраняет строку.
        assert!(!filter_key_of(ENUMERABLE_STRINGS, false, false, false));
    }
}
