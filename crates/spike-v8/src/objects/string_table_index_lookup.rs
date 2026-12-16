//! Решение `StringTable::Data::TryStringToIndexOrLookupExisting`
//! (string-table.cc) эталона R0 по хеш-полю источника: forwarding index,
//! кешированный array index, неподдерживаемый индекс или поиск в таблице.
//!
//! Вход: сырое поле хеша источника, окно (start/length) и длина источника,
//! пересчёт хеша замыканием вызывающего слоя.
//! Выход: исход классификации.
//! Зависимости: [`super::name`].
//! Побочные эффекты: нет; чтение символов, хэшер и forwarding-таблица
//! остаются слою вызывающего.
//! Безопасности: unsafe нет.


use super::name::{
    contains_cached_array_index, is_hash_field_computed, is_integer_index,
    is_internalized_forwarding_index, ForwardingIndexValueBits,
};

/// Исход классификации хеш-поля источника.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SourceHashOutcome {
    /// Forwarding index пригодного хеша: разыменовать в forwarding-таблице.
    ForwardingIndex {
        /// Индекс forwarding-таблицы.
        index: u32,
    },
    /// Кешированный array index: вернуть Smi (декодирование с seed —
    /// слой хэшера вызывающего).
    CachedArrayIndex {
        /// Поле с кешированным индексом.
        raw_hash_field: u32,
    },
    /// Некешированный integer index: ResultSentinel::kUnsupported.
    UnsupportedIndex,
    /// Поиск в таблице строк с данным хешем.
    Lookup {
        /// Итоговое поле хеша.
        raw_hash_field: u32,
        /// Пересчитывался ли хеш в этом вызове.
        recomputed_hash: bool,
    },
}

/// Пригоден ли хеш источника: не нарезка (start == 0) и длина совпадает.
///
/// Вход: `start`; `length`; `source_length`.
/// Выход: пригоден ли хеш. Зависимости: нет. Побочные эффекты: нет.
pub const fn is_source_hash_usable_of(start: u32, length: u32, source_length: u32) -> bool {
    start == 0 && length == source_length
}

/// Классификация TryStringToIndexOrLookupExisting в порядке ветвей
/// эталона: forwarding index только при пригодном хеше; иначе при
/// невычисленном поле или непригодном хеше он пересчитывается; затем
/// кешированный array index, integer index или поиск.
///
/// Вход: `raw_hash_field`; `start`; `length`; `source_length`;
/// `recompute_hash` (хэшер вызывающего слоя).
/// Выход: [`SourceHashOutcome`].
/// Зависимости: [`is_source_hash_usable_of`], [`super::name`].
/// Побочные эффекты: вызывает `recompute_hash` при необходимости.
pub fn source_hash_outcome_of(
    raw_hash_field: u32,
    start: u32,
    length: u32,
    source_length: u32,
    recompute_hash: &impl Fn() -> u32,
) -> SourceHashOutcome {
    let is_source_hash_usable = is_source_hash_usable_of(start, length, source_length);
    if is_internalized_forwarding_index(raw_hash_field) && is_source_hash_usable {
        return SourceHashOutcome::ForwardingIndex {
            index: ForwardingIndexValueBits::decode(raw_hash_field),
        };
    }
    let mut raw_hash_field = raw_hash_field;
    let mut recomputed_hash = false;
    if !is_hash_field_computed(raw_hash_field) || !is_source_hash_usable {
        raw_hash_field = recompute_hash();
        recomputed_hash = true;
    }
    if contains_cached_array_index(raw_hash_field) {
        return SourceHashOutcome::CachedArrayIndex { raw_hash_field };
    }
    if is_integer_index(raw_hash_field) {
        return SourceHashOutcome::UnsupportedIndex;
    }
    SourceHashOutcome::Lookup {
        raw_hash_field,
        recomputed_hash,
    }
}

#[cfg(test)]
mod tests {
    use super::super::name::{create_hash_field_value, create_internalized_forwarding_index, HashFieldType, K_EMPTY_HASH_FIELD};
    use super::super::string_table_index_lookup::*;

    /// Проверяет forwarding index при пригодном хеше источника и его
    /// пересчёт при непригодном.
    #[test]
    fn forwarding_index_paths() {
        let raw = create_internalized_forwarding_index(5);
        assert_eq!(
            source_hash_outcome_of(raw, 0, 4, 4, &|| panic!("хеш пересчитывать нельзя")),
            SourceHashOutcome::ForwardingIndex { index: 5 }
        );
        let recomputed = create_hash_field_value(7, HashFieldType::Hash);
        assert_eq!(
            source_hash_outcome_of(raw, 1, 3, 4, &|| recomputed),
            SourceHashOutcome::Lookup {
                raw_hash_field: recomputed,
                recomputed_hash: true
            }
        );
    }

    /// Проверяет кешированный array index и неподдерживаемый integer
    /// index без пересчёта хеша.
    #[test]
    fn array_index_paths() {
        assert!(is_source_hash_usable_of(0, 3, 3));
        assert!(!is_source_hash_usable_of(1, 3, 3));
        assert!(!is_source_hash_usable_of(0, 2, 3));
        assert_eq!(
            source_hash_outcome_of(0, 0, 3, 3, &|| panic!("хеш пересчитывать нельзя")),
            SourceHashOutcome::CachedArrayIndex { raw_hash_field: 0 }
        );
        assert_eq!(
            source_hash_outcome_of(0x2000_0000, 0, 3, 3, &|| panic!("хеш пересчитывать нельзя")),
            SourceHashOutcome::UnsupportedIndex
        );
    }

    /// Проверяет обычный поиск: готовый хеш и пересчёт пустого поля.
    #[test]
    fn lookup_paths() {
        let raw = create_hash_field_value(0x1234, HashFieldType::Hash);
        assert_eq!(
            source_hash_outcome_of(raw, 0, 2, 2, &|| panic!("хеш пересчитывать нельзя")),
            SourceHashOutcome::Lookup {
                raw_hash_field: raw,
                recomputed_hash: false
            }
        );
        let recomputed = create_hash_field_value(9, HashFieldType::Hash);
        assert_eq!(
            source_hash_outcome_of(K_EMPTY_HASH_FIELD, 0, 2, 2, &|| recomputed),
            SourceHashOutcome::Lookup {
                raw_hash_field: recomputed,
                recomputed_hash: true
            }
        );
    }
}
