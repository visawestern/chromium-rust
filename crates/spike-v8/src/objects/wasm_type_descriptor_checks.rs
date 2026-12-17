//! Проверки полей `descriptor`/`describes` определения типа
//! (`module-decoder-impl.h`) эталона R0.
//!
//! Вход: индексы дескриптора/описываемого типа, размер таблицы типов,
//! вид типа и флаг возможности.
//! Выход: исход проверки (успех, возможность выключена, границы, не
//! структура, не строго раньше текущего).
//! Зависимости: нет.
//! Побочные эффекты: нет.
//! Ошибки декодера моделируются исходом-перечислением.
//! Безопасности: unsafe нет.


/// Результат проверки поля `descriptor`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum DescriptorOutcome {
    /// Проверка прошла.
    Ok,
    /// Синтаксис использован без --wasm-custom-descriptors.
    FeatureDisabled,
    /// Индекс за пределами таблицы типов.
    IndexOutOfBounds {
        /// Индекс дескриптора.
        descriptor: u32,
        /// Число типов.
        types: usize,
    },
    /// `descriptor` допустим только у структуры.
    NotStruct,
}

/// Проверяет использование `descriptor` (порядок декодера: флаг
/// возможности, границы, вид типа).
pub const fn check_descriptor_of(
    descriptor: u32,
    types_size: usize,
    is_struct: bool,
    custom_descriptors_enabled: bool,
) -> DescriptorOutcome {
    if !custom_descriptors_enabled {
        return DescriptorOutcome::FeatureDisabled;
    }
    if descriptor as usize >= types_size {
        return DescriptorOutcome::IndexOutOfBounds {
            descriptor,
            types: types_size,
        };
    }
    if !is_struct {
        return DescriptorOutcome::NotStruct;
    }
    DescriptorOutcome::Ok
}

/// Результат проверки поля `describes`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum DescribesOutcome {
    /// Проверка прошла.
    Ok,
    /// Синтаксис использован без --wasm-custom-descriptors.
    FeatureDisabled,
    /// `describes` обязан указывать на более ранний тип.
    NotBeforeCurrent {
        /// Индекс describes.
        describes: u32,
        /// Индекс текущего типа.
        current: u32,
    },
}

/// Проверяет использование `describes`: флаг возможности и строго
/// меньший индекс, чем текущий тип.
pub const fn check_describes_of(
    describes: u32,
    current_type_index: u32,
    custom_descriptors_enabled: bool,
) -> DescribesOutcome {
    if !custom_descriptors_enabled {
        return DescribesOutcome::FeatureDisabled;
    }
    if describes >= current_type_index {
        return DescribesOutcome::NotBeforeCurrent {
            describes,
            current: current_type_index,
        };
    }
    DescribesOutcome::Ok
}

#[cfg(test)]
mod tests {
    use super::super::wasm_type_descriptor_checks::*;

    /// Проверка `descriptor`: флаг возможности, границы, только структура.
    #[test]
    fn descriptor_checks() {
        assert_eq!(
            check_descriptor_of(0, 3, true, false),
            DescriptorOutcome::FeatureDisabled
        );
        assert_eq!(
            check_descriptor_of(3, 3, true, true),
            DescriptorOutcome::IndexOutOfBounds {
                descriptor: 3,
                types: 3
            }
        );
        assert_eq!(
            check_descriptor_of(1, 3, false, true),
            DescriptorOutcome::NotStruct
        );
        assert_eq!(check_descriptor_of(1, 3, true, true), DescriptorOutcome::Ok);
        assert_eq!(check_descriptor_of(2, 3, true, true), DescriptorOutcome::Ok);
    }

    /// Проверка `describes`: флаг возможности и строго меньший индекс.
    #[test]
    fn describes_checks() {
        assert_eq!(
            check_describes_of(0, 1, false),
            DescribesOutcome::FeatureDisabled
        );
        assert_eq!(
            check_describes_of(2, 2, true),
            DescribesOutcome::NotBeforeCurrent {
                describes: 2,
                current: 2
            }
        );
        assert_eq!(
            check_describes_of(3, 2, true),
            DescribesOutcome::NotBeforeCurrent {
                describes: 3,
                current: 2
            }
        );
        assert_eq!(check_describes_of(1, 2, true), DescribesOutcome::Ok);
    }
}
