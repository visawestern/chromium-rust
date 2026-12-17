//! `ModuleDecoder::CheckMismatchedCounts`/`CheckDataSegmentsCount`
//! (`module-decoder-impl.h`) эталона R0.
//!
//! Вход: счётчики функций и сегментов данных, наличие кода и DataCount.
//! Выход: исход проверки (успех, отсутствие кода, несоответствие данных).
//! Зависимости: нет.
//! Побочные эффекты: нет.
//! Ошибки эталона пишутся в декодер; здесь исход-перечисление.
//! Безопасности: unsafe нет.


/// Исход проверки согласованности счётчиков.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum MismatchedCountsOutcome {
    /// Проверки прошли.
    Ok,
    /// Код-секция отсутствует при объявленных функциях.
    MissingCodeSection {
        /// Объявленное число функций.
        num_declared_functions: u32,
    },
    /// Число сегментов данных не совпадает с DataCount.
    DataSegmentsMismatch {
        /// Фактическое число сегментов.
        data_segments_count: u32,
        /// Ожидаемое число из DataCount.
        expected: u32,
    },
}

/// CheckDataSegmentsCount эталона: если секция DataCount встречалась, число
/// сегментов данных обязано совпасть с объявленным.
pub const fn check_data_segments_count_of(
    has_data_count_section: bool,
    data_segments_count: u32,
    num_declared_data_segments: u32,
) -> MismatchedCountsOutcome {
    if has_data_count_section && data_segments_count != num_declared_data_segments {
        MismatchedCountsOutcome::DataSegmentsMismatch {
            data_segments_count,
            expected: num_declared_data_segments,
        }
    } else {
        MismatchedCountsOutcome::Ok
    }
}

/// CheckMismatchedCounts эталона: код-секция при объявленных функциях,
/// затем согласованность DataCount и сегментов.
pub fn check_mismatched_counts_of(
    num_declared_functions: u32,
    num_imported_functions: u32,
    functions_len: usize,
    first_non_imported_code_is_set: bool,
    has_data_count_section: bool,
    data_segments_count: u32,
    num_declared_data_segments: u32,
) -> MismatchedCountsOutcome {
    if num_declared_functions != 0 {
        assert!(
            (num_imported_functions as usize) < functions_len,
            "CheckMismatchedCounts: импортированные меньше числа функций"
        );
        if !first_non_imported_code_is_set {
            return MismatchedCountsOutcome::MissingCodeSection {
                num_declared_functions,
            };
        }
    }
    check_data_segments_count_of(
        has_data_count_section,
        data_segments_count,
        num_declared_data_segments,
    )
}

#[cfg(test)]
mod tests {
    use super::super::wasm_module_count_checks::*;

    /// Проверяет отсутствие кода при объявленных функциях.
    #[test]
    fn missing_code_section() {
        assert_eq!(
            check_mismatched_counts_of(3, 1, 2, false, false, 0, 0),
            MismatchedCountsOutcome::MissingCodeSection {
                num_declared_functions: 3
            }
        );
        // Код присутствует: проверка проходит.
        assert_eq!(
            check_mismatched_counts_of(3, 1, 2, true, false, 0, 0),
            MismatchedCountsOutcome::Ok
        );
        // Нет объявленных функций: код не нужен.
        assert_eq!(
            check_mismatched_counts_of(0, 0, 0, false, false, 0, 0),
            MismatchedCountsOutcome::Ok
        );
    }

    /// Проверяет согласованность DataCount и сегментов данных.
    #[test]
    fn data_segments_count() {
        assert_eq!(
            check_data_segments_count_of(true, 2, 2),
            MismatchedCountsOutcome::Ok
        );
        assert_eq!(
            check_data_segments_count_of(true, 2, 3),
            MismatchedCountsOutcome::DataSegmentsMismatch {
                data_segments_count: 2,
                expected: 3
            }
        );
        // Секция DataCount не встречалась: несоответствие допустимо.
        assert_eq!(
            check_data_segments_count_of(false, 2, 3),
            MismatchedCountsOutcome::Ok
        );
    }

    /// Полная проверка: сначала функции, затем данные.
    #[test]
    fn mismatched_order() {
        assert_eq!(
            check_mismatched_counts_of(1, 0, 1, true, true, 5, 4),
            MismatchedCountsOutcome::DataSegmentsMismatch {
                data_segments_count: 5,
                expected: 4
            }
        );
        // Отсутствие кода важнее несоответствия данных.
        assert_eq!(
            check_mismatched_counts_of(1, 0, 1, false, true, 5, 4),
            MismatchedCountsOutcome::MissingCodeSection {
                num_declared_functions: 1
            }
        );
    }

    /// DCHECK: импортированные меньше общего числа функций.
    #[test]
    #[should_panic]
    fn imported_out_of_range_panics() {
        let _ = check_mismatched_counts_of(1, 2, 2, true, false, 0, 0);
    }
}
