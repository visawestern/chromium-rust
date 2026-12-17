//! `wasm::SectionName` и `ModuleDecoder::CheckSectionOrder`
//! (`module-decoder.cc`, `module-decoder-impl.h`) эталона R0.
//!
//! Вход: код секции.
//! Выход: имя секции или результат проверки порядка.
//! Зависимости: [`super::wasm_constants`].
//! Побочные эффекты: проверка обновляет ожидаемую секцию и множество
//! встреченных неупорядоченных.
//! Коды custom-секций в эталоне не гарантированы; здесь маркеры из
//! wasm_constants.
//! Безопасности: unsafe нет.


use super::wasm_constants::{
    K_BRANCH_HINTS_SECTION_CODE, K_BUILD_ID_SECTION_CODE, K_BUILD_ID_STRING,
    K_BRANCH_HINTS_STRING, K_CODE_SECTION_CODE, K_COMPILATION_PRIORITY_SECTION_CODE,
    K_COMPILATION_PRIORITY_STRING, K_DATA_COUNT_SECTION_CODE, K_DATA_SECTION_CODE,
    K_DEBUG_INFO_SECTION_CODE, K_DEBUG_INFO_STRING,
    K_ELEMENT_SECTION_CODE, K_EXPORT_SECTION_CODE, K_EXTERNAL_DEBUG_INFO_SECTION_CODE,
    K_EXTERNAL_DEBUG_INFO_STRING, K_FIRST_SECTION_IN_MODULE, K_FIRST_UNORDERED_SECTION,
    K_FUNCTION_SECTION_CODE, K_GLOBAL_SECTION_CODE, K_IMPORT_SECTION_CODE,
    K_INST_TRACE_SECTION_CODE, K_INST_TRACE_STRING, K_LAST_KNOWN_MODULE_SECTION,
    K_MEMORY_SECTION_CODE, K_NAME_SECTION_CODE, K_NAME_STRING, K_SOURCE_MAPPING_URL_SECTION_CODE,
    K_SOURCE_MAPPING_URL_STRING, K_START_SECTION_CODE, K_STRING_REF_SECTION_CODE,
    K_TABLE_SECTION_CODE, K_TAG_SECTION_CODE, K_TYPE_SECTION_CODE, K_UNKNOWN_SECTION_CODE,
};

/// Имя секции (SectionName эталона).
pub fn section_name_of(code: i8) -> &'static str {
    match code {
        K_UNKNOWN_SECTION_CODE => "Unknown",
        K_TYPE_SECTION_CODE => "Type",
        K_IMPORT_SECTION_CODE => "Import",
        K_FUNCTION_SECTION_CODE => "Function",
        K_TABLE_SECTION_CODE => "Table",
        K_MEMORY_SECTION_CODE => "Memory",
        K_GLOBAL_SECTION_CODE => "Global",
        K_EXPORT_SECTION_CODE => "Export",
        K_START_SECTION_CODE => "Start",
        K_CODE_SECTION_CODE => "Code",
        K_ELEMENT_SECTION_CODE => "Element",
        K_DATA_SECTION_CODE => "Data",
        K_TAG_SECTION_CODE => "Tag",
        K_STRING_REF_SECTION_CODE => "StringRef",
        K_DATA_COUNT_SECTION_CODE => "DataCount",
        K_NAME_SECTION_CODE => K_NAME_STRING,
        K_SOURCE_MAPPING_URL_SECTION_CODE => K_SOURCE_MAPPING_URL_STRING,
        K_DEBUG_INFO_SECTION_CODE => K_DEBUG_INFO_STRING,
        K_EXTERNAL_DEBUG_INFO_SECTION_CODE => K_EXTERNAL_DEBUG_INFO_STRING,
        K_BUILD_ID_SECTION_CODE => K_BUILD_ID_STRING,
        K_INST_TRACE_SECTION_CODE => K_INST_TRACE_STRING,
        K_BRANCH_HINTS_SECTION_CODE => K_BRANCH_HINTS_STRING,
        K_COMPILATION_PRIORITY_SECTION_CODE => K_COMPILATION_PRIORITY_STRING,
        _ => "<unknown>",
    }
}

/// Результат проверки порядка секций.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SectionOrderOutcome {
    /// Порядок корректен.
    Ok,
    /// Упорядоченная секция не по порядку.
    UnexpectedSection {
        /// Код секции.
        section_code: i8,
        /// Минимально ожидаемый код.
        expected_at_least: i8,
    },
    /// Неупорядоченная секция повторилась.
    DuplicateSection {
        /// Код секции.
        section_code: i8,
    },
    /// Нарушено относительное ограничение.
    WrongRelativeOrder {
        /// Код секции.
        section_code: i8,
        /// Секция, перед которой текущая обязана идти.
        after: i8,
    },
}

/// Состояние проверки порядка секций (поля ModuleDecoder).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct SectionOrderChecker {
    next_ordered_section: i8,
    seen_unordered: u32,
}

impl Default for SectionOrderChecker {
    /// Начальное состояние: ожидается первая секция модуля.
    fn default() -> Self {
        Self::new()
    }
}

impl SectionOrderChecker {
    /// Начальное состояние (next_ordered_section_ = kFirstSectionInModule).
    pub const fn new() -> Self {
        Self {
            next_ordered_section: K_FIRST_SECTION_IN_MODULE,
            seen_unordered: 0,
        }
    }

    /// Текущая ожидаемая упорядоченная секция.
    pub const fn next_ordered_section(&self) -> i8 {
        self.next_ordered_section
    }

    /// Битовый признак уже встреченной неупорядоченной секции.
    fn has_seen_unordered_section(&self, section_code: i8) -> bool {
        (self.seen_unordered & (1 << (section_code - K_FIRST_UNORDERED_SECTION))) != 0
    }

    /// Помечает неупорядоченную секцию встреченной.
    fn set_seen_unordered_section(&mut self, section_code: i8) {
        self.seen_unordered |= 1 << (section_code - K_FIRST_UNORDERED_SECTION);
    }

    /// CheckSectionOrder эталона: порядок упорядоченных секций, уникальность
    /// неупорядоченных и их относительные ограничения; unknown/custom
    /// игнорируются.
    pub fn check_section_order(&mut self, section_code: i8) -> SectionOrderOutcome {
        // Проверка порядка упорядоченных секций.
        if (K_FIRST_SECTION_IN_MODULE..K_FIRST_UNORDERED_SECTION).contains(&section_code) {
            if section_code < self.next_ordered_section {
                return SectionOrderOutcome::UnexpectedSection {
                    section_code,
                    expected_at_least: self.next_ordered_section,
                };
            }
            self.next_ordered_section = section_code + 1;
            return SectionOrderOutcome::Ok;
        }

        // Unknown/custom секции не проверяются и могут повторяться.
        if section_code == K_UNKNOWN_SECTION_CODE {
            return SectionOrderOutcome::Ok;
        }
        if section_code > K_LAST_KNOWN_MODULE_SECTION {
            return SectionOrderOutcome::Ok;
        }

        // Стандартные неупорядоченные секции: уникальность.
        assert!(
            (K_FIRST_UNORDERED_SECTION..=K_LAST_KNOWN_MODULE_SECTION).contains(&section_code),
            "CheckSectionOrder: неупорядоченная секция"
        );
        if self.has_seen_unordered_section(section_code) {
            return SectionOrderOutcome::DuplicateSection { section_code };
        }
        self.set_seen_unordered_section(section_code);

        // Относительное ограничение: всё <= before идёт до секции, всё
        // >= after — после неё.
        let mut check_order = |before: i8, after: i8| -> SectionOrderOutcome {
            assert!(before < after, "CheckSectionOrder: before < after");
            if self.next_ordered_section > after {
                return SectionOrderOutcome::WrongRelativeOrder {
                    section_code,
                    after,
                };
            }
            if self.next_ordered_section <= before {
                self.next_ordered_section = before + 1;
            }
            SectionOrderOutcome::Ok
        };

        match section_code {
            K_DATA_COUNT_SECTION_CODE => check_order(K_ELEMENT_SECTION_CODE, K_CODE_SECTION_CODE),
            K_TAG_SECTION_CODE => check_order(K_MEMORY_SECTION_CODE, K_GLOBAL_SECTION_CODE),
            K_STRING_REF_SECTION_CODE => {
                check_order(K_MEMORY_SECTION_CODE, K_GLOBAL_SECTION_CODE)
            }
            _ => SectionOrderOutcome::Ok,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::super::wasm_constants::{
        K_CODE_SECTION_CODE, K_DATA_COUNT_SECTION_CODE, K_ELEMENT_SECTION_CODE,
        K_FIRST_SECTION_IN_MODULE, K_GLOBAL_SECTION_CODE, K_MEMORY_SECTION_CODE,
        K_NAME_SECTION_CODE, K_TAG_SECTION_CODE, K_TYPE_SECTION_CODE,
        K_UNKNOWN_SECTION_CODE,
    };
    use super::super::wasm_section_order::*;

    /// Имена секций для стандартных, custom и неизвестных кодов.
    #[test]
    fn section_names() {
        assert_eq!(section_name_of(K_UNKNOWN_SECTION_CODE), "Unknown");
        assert_eq!(section_name_of(K_TYPE_SECTION_CODE), "Type");
        assert_eq!(section_name_of(K_MEMORY_SECTION_CODE), "Memory");
        assert_eq!(section_name_of(K_DATA_COUNT_SECTION_CODE), "DataCount");
        assert_eq!(section_name_of(K_NAME_SECTION_CODE), "name");
        assert_eq!(section_name_of(99), "<unknown>");
    }

    /// Упорядоченные секции идут по возрастанию, повтор запрещён.
    #[test]
    fn ordered_sections() {
        let mut checker = SectionOrderChecker::new();
        assert_eq!(checker.next_ordered_section(), K_FIRST_SECTION_IN_MODULE);
        for code in K_FIRST_SECTION_IN_MODULE..=K_ELEMENT_SECTION_CODE {
            assert_eq!(checker.check_section_order(code), SectionOrderOutcome::Ok, "{code}");
        }
        assert_eq!(
            checker.check_section_order(K_TYPE_SECTION_CODE),
            SectionOrderOutcome::UnexpectedSection {
                section_code: K_TYPE_SECTION_CODE,
                expected_at_least: K_ELEMENT_SECTION_CODE + 1
            }
        );
    }

    /// Неупорядоченная секция data count между element и code проходит,
    /// дубль запрещён, а после code — нарушение относительного порядка.
    #[test]
    fn unordered_sections() {
        let mut checker = SectionOrderChecker::new();
        for code in K_FIRST_SECTION_IN_MODULE..K_CODE_SECTION_CODE {
            assert_eq!(checker.check_section_order(code), SectionOrderOutcome::Ok, "{code}");
        }
        // data count перед code: next поднимается до code.
        assert_eq!(checker.check_section_order(K_DATA_COUNT_SECTION_CODE), SectionOrderOutcome::Ok);
        assert_eq!(checker.next_ordered_section(), K_CODE_SECTION_CODE);
        assert_eq!(checker.check_section_order(K_CODE_SECTION_CODE), SectionOrderOutcome::Ok);
        assert_eq!(
            checker.check_section_order(K_DATA_COUNT_SECTION_CODE),
            SectionOrderOutcome::DuplicateSection {
                section_code: K_DATA_COUNT_SECTION_CODE
            }
        );
        // Свежий чекер: code уже прошёл, data count после него недопустим.
        let mut checker = SectionOrderChecker::new();
        for code in K_FIRST_SECTION_IN_MODULE..=K_CODE_SECTION_CODE {
            assert_eq!(checker.check_section_order(code), SectionOrderOutcome::Ok, "{code}");
        }
        assert_eq!(
            checker.check_section_order(K_DATA_COUNT_SECTION_CODE),
            SectionOrderOutcome::WrongRelativeOrder {
                section_code: K_DATA_COUNT_SECTION_CODE,
                after: K_CODE_SECTION_CODE
            }
        );
    }

    /// Проверяет относительные ограничения тега и stringref, а также
    /// игнорирование unknown/custom секций.
    #[test]
    fn tag_and_stringref() {
        let mut checker = SectionOrderChecker::new();
        for code in K_FIRST_SECTION_IN_MODULE..=K_MEMORY_SECTION_CODE {
            assert_eq!(checker.check_section_order(code), SectionOrderOutcome::Ok, "{code}");
        }
        // Тег между memory и global допустим и поднимает next до global.
        assert_eq!(checker.check_section_order(K_TAG_SECTION_CODE), SectionOrderOutcome::Ok);
        assert_eq!(checker.next_ordered_section(), K_GLOBAL_SECTION_CODE);
        let mut checker = SectionOrderChecker::new();
        for code in K_FIRST_SECTION_IN_MODULE..=K_GLOBAL_SECTION_CODE {
            assert_eq!(checker.check_section_order(code), SectionOrderOutcome::Ok, "{code}");
        }
        assert_eq!(
            checker.check_section_order(K_TAG_SECTION_CODE),
            SectionOrderOutcome::WrongRelativeOrder {
                section_code: K_TAG_SECTION_CODE,
                after: K_GLOBAL_SECTION_CODE
            }
        );
        // Unknown и custom-секции не влияют на порядок.
        let mut checker = SectionOrderChecker::new();
        assert_eq!(checker.check_section_order(K_UNKNOWN_SECTION_CODE), SectionOrderOutcome::Ok);
        assert_eq!(checker.check_section_order(K_UNKNOWN_SECTION_CODE), SectionOrderOutcome::Ok);
        assert_eq!(checker.check_section_order(K_NAME_SECTION_CODE), SectionOrderOutcome::Ok);
        assert_eq!(checker.next_ordered_section(), K_FIRST_SECTION_IN_MODULE);
    }
}
