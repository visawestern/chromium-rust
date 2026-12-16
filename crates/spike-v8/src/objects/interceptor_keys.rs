//! Interceptor-слой ключей из `CollectInterceptorKeys`,
//! `CollectInterceptorKeysInternal` и `FilterForEnumerableProperties`
//! (keys.cc) эталона R0 поверх ключей раундов 205-213.
//!
//! Вход: флаги interceptor-а, фильтр, результат enumerator/query
//! вызывающего слоя и атрибуты.
//! Выход: ранний выход, исход вызова и действие по записи.
//! Зависимости: PropertyFilter/атрибуты порта.
//! Побочные эффекты: нет.
//! Безопасности: unsafe нет.


use super::property_details::DONT_ENUM;
use super::property_filter::ONLY_ENUMERABLE;

/// Ранний выход CollectInterceptorKeys: нет interceptor нужного вида.
pub const fn collect_interceptor_keys_early_of(has_indexed_interceptor: bool, has_named_interceptor: bool, is_indexed: bool) -> bool {
    if is_indexed {
        !has_indexed_interceptor
    } else {
        !has_named_interceptor
    }
}

/// Исход CollectInterceptorKeysInternal после вызова enumerator.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum InterceptorKeysOutcome {
    /// Исключение в interceptor: проброс вызывающему.
    Exception,
    /// Успех без ключей (нет enumerator или undefined результат).
    Success,
    /// Фильтрация результата по перечислимости query.
    FilterForEnumerableProperties,
    /// Добавление ключей результата с конверсией индексов.
    AddKeys {
        /// Конверсия в array index для indexed interceptor.
        convert_to_array_index: bool,
    },
}

/// Исход внутреннего вызова: без enumerator или undefined результат — успех;
/// исключение пробрасывается; ONLY_ENUMERABLE с query фильтрует;
/// иначе ключи добавляются с конверсией indexed.
pub const fn interceptor_keys_outcome_of(
    filter: u32,
    has_enumerator: bool,
    call_threw: bool,
    result_is_undefined: bool,
    has_query: bool,
    is_indexed: bool,
) -> InterceptorKeysOutcome {
    if !has_enumerator {
        return InterceptorKeysOutcome::Success;
    }
    if call_threw {
        return InterceptorKeysOutcome::Exception;
    }
    if result_is_undefined {
        return InterceptorKeysOutcome::Success;
    }
    if filter & ONLY_ENUMERABLE != 0 && has_query {
        return InterceptorKeysOutcome::FilterForEnumerableProperties;
    }
    InterceptorKeysOutcome::AddKeys {
        convert_to_array_index: is_indexed,
    }
}

/// Действие по записи результата в FilterForEnumerableProperties.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum FilterEntryAction {
    /// Пропустить запись.
    Skip,
    /// Добавить элемент ключом.
    AddKey,
}

/// Решение по записи: несуществующая запись и null-атрибуты пропускаются,
/// нулевой бит DONT_ENUM атрибутов добавляет ключ.
pub const fn filter_entry_action_of(has_entry: bool, query_attributes_is_null: bool, attributes_value: i32) -> FilterEntryAction {
    if !has_entry {
        return FilterEntryAction::Skip;
    }
    if query_attributes_is_null {
        return FilterEntryAction::Skip;
    }
    if attributes_value & DONT_ENUM as i32 == 0 {
        FilterEntryAction::AddKey
    } else {
        FilterEntryAction::Skip
    }
}

#[cfg(test)]
mod tests {
    use super::super::interceptor_keys::*;
    use super::super::property_details::DONT_ENUM;
    use super::super::property_filter::{ALL_PROPERTIES, ONLY_ENUMERABLE};

    /// Проверяет ранний выход при отсутствии interceptor нужного вида.
    #[test]
    fn interceptor_gate() {
        assert!(!collect_interceptor_keys_early_of(true, true, true));
        assert!(!collect_interceptor_keys_early_of(true, true, false));
        assert!(collect_interceptor_keys_early_of(false, true, true));
        assert!(collect_interceptor_keys_early_of(true, false, false));
    }

    /// Проверяет исход внутреннего вызова interceptor.
    #[test]
    fn interceptor_outcome_matrix() {
        // Нет enumerator: успех без ключей.
        assert_eq!(
            interceptor_keys_outcome_of(ALL_PROPERTIES, false, false, false, true, true),
            InterceptorKeysOutcome::Success
        );
        // Исключение в enumerator: проброс (проверяется до undefined).
        assert_eq!(
            interceptor_keys_outcome_of(ALL_PROPERTIES, true, true, true, false, false),
            InterceptorKeysOutcome::Exception
        );
        // Undefined результат: успех.
        assert_eq!(
            interceptor_keys_outcome_of(ALL_PROPERTIES, true, false, true, false, false),
            InterceptorKeysOutcome::Success
        );
        // ONLY_ENUMERABLE и query: фильтрация по перечислимости.
        assert_eq!(
            interceptor_keys_outcome_of(ONLY_ENUMERABLE, true, false, false, true, false),
            InterceptorKeysOutcome::FilterForEnumerableProperties
        );
        // Иначе добавление ключей с конверсией индексов.
        assert_eq!(
            interceptor_keys_outcome_of(ALL_PROPERTIES, true, false, false, true, true),
            InterceptorKeysOutcome::AddKeys { convert_to_array_index: true }
        );
        assert_eq!(
            interceptor_keys_outcome_of(ALL_PROPERTIES, true, false, false, false, false),
            InterceptorKeysOutcome::AddKeys { convert_to_array_index: false }
        );
    }

    /// Проверяет решение по записи в FilterForEnumerableProperties.
    #[test]
    fn filter_entry_actions() {
        assert_eq!(filter_entry_action_of(false, false, 0), FilterEntryAction::Skip);
        assert_eq!(filter_entry_action_of(true, true, 0), FilterEntryAction::Skip);
        assert_eq!(filter_entry_action_of(true, false, DONT_ENUM as i32), FilterEntryAction::Skip);
        assert_eq!(filter_entry_action_of(true, false, 0), FilterEntryAction::AddKey);
    }
}
