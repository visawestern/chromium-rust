//! `Map::GetOrCreatePrototypeInfo` обеих форм и
//! `Map::SetShouldBeFastPrototypeMap` (map.cc) эталона R0 поверх
//! слотов PrototypeInfo порта и держателя раунда 221.
//!
//! Вход: предикаты существующего PrototypeInfo, closure info и флага
//! ленивой оптимизации вызывающего слоя; значение should_be_fast.
//! Выход: переиспользование/создание PrototypeInfo и решение записи.
//! Зависимости: нет (отслеживаемость — предикат вызывающего).
//! Побочные эффекты: нет.
//! Безопасности: unsafe нет.


/// Исход GetOrCreatePrototypeInfo.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PrototypeInfoOutcome {
    /// Существующий PrototypeInfo переиспользуется.
    ReuseExisting,
    /// Создан новый фабрикой вызывающего и записан в карту.
    CreateNew {
        /// Скопировать ли closure info в новый объект.
        copy_closure_info: bool,
    },
}

/// Решение GetOrCreatePrototypeInfo: существующий PrototypeInfo
/// переиспользуется; иначе создаётся новый с передачей closure info
/// только при включённой ленивой оптимизации и наличии info.
pub const fn get_or_create_prototype_info_of(
    existing_is_prototype_info: bool,
    has_closure_info: bool,
    lazy_func_opt_enabled: bool,
) -> PrototypeInfoOutcome {
    if existing_is_prototype_info {
        return PrototypeInfoOutcome::ReuseExisting;
    }
    PrototypeInfoOutcome::CreateNew {
        copy_closure_info: lazy_func_opt_enabled && has_closure_info,
    }
}

/// Receiver-форма GetOrCreatePrototypeInfo с DCHECK отслеживаемости
/// прототипа (assert) и тем же решением.
pub fn get_or_create_prototype_info_for_receiver_of(
    trackable: bool,
    existing_is_prototype_info: bool,
    has_closure_info: bool,
    lazy_func_opt_enabled: bool,
) -> PrototypeInfoOutcome {
    assert!(trackable, "GetOrCreatePrototypeInfo: прототип обязан быть отслеживаемым");
    get_or_create_prototype_info_of(existing_is_prototype_info, has_closure_info, lazy_func_opt_enabled)
}

/// Исход SetShouldBeFastPrototypeMap.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SetShouldBeFastOutcome {
    /// False при отсутствии PrototypeInfo: неявное значение по умолчанию.
    NoopImplicitDefault,
    /// Записать значение в PrototypeInfo.
    Write {
        /// Записываемое значение.
        value: bool,
    },
}

/// Решение SetShouldBeFastPrototypeMap: false без PrototypeInfo ничего
/// не делает, иначе значение записывается.
pub const fn set_should_be_fast_outcome_of(value: bool, has_prototype_info: bool) -> SetShouldBeFastOutcome {
    if !value && !has_prototype_info {
        SetShouldBeFastOutcome::NoopImplicitDefault
    } else {
        SetShouldBeFastOutcome::Write { value }
    }
}

#[cfg(test)]
mod tests {
    use super::super::prototype_info_create::*;

    /// Проверяет переиспользование и создание PrototypeInfo.
    #[test]
    fn get_or_create_decisions() {
        assert_eq!(
            get_or_create_prototype_info_of(true, true, true),
            PrototypeInfoOutcome::ReuseExisting
        );
        assert_eq!(
            get_or_create_prototype_info_of(false, true, true),
            PrototypeInfoOutcome::CreateNew { copy_closure_info: true }
        );
        assert_eq!(
            get_or_create_prototype_info_of(false, true, false),
            PrototypeInfoOutcome::CreateNew { copy_closure_info: false }
        );
        assert_eq!(
            get_or_create_prototype_info_of(false, false, true),
            PrototypeInfoOutcome::CreateNew { copy_closure_info: false }
        );
    }

    /// Проверяет решение SetShouldBeFastPrototypeMap.
    #[test]
    fn should_be_fast_decisions() {
        assert_eq!(
            set_should_be_fast_outcome_of(false, false),
            SetShouldBeFastOutcome::NoopImplicitDefault
        );
        assert_eq!(
            set_should_be_fast_outcome_of(false, true),
            SetShouldBeFastOutcome::Write { value: false }
        );
        assert_eq!(
            set_should_be_fast_outcome_of(true, false),
            SetShouldBeFastOutcome::Write { value: true }
        );
    }

    /// Проверяет панику receiver-формы для неотслеживаемого прототипа (DCHECK оригинала).
    #[test]
    #[should_panic]
    fn receiver_form_untrackable_panics() {
        let _ = get_or_create_prototype_info_for_receiver_of(false, false, true, true);
    }

    /// Проверяет успешную receiver-форму с переиспользованием.
    #[test]
    fn receiver_form_trackable() {
        assert_eq!(
            get_or_create_prototype_info_for_receiver_of(true, true, true, true),
            PrototypeInfoOutcome::ReuseExisting
        );
    }
}
