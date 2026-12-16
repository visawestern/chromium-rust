//! `String::IsInPlaceInternalizable` и
//! `IsInPlaceInternalizableExcludingExternal` (string-inl.h) эталона R0
//! по InstanceType.
//!
//! Вход: числовой InstanceType вызывающего слоя.
//! Выход: предикаты внутренней размещаемости.
//! Зависимости: [`super::instance_type`].
//! Побочные эффекты: нет.
//! Перегрузка по `Tagged<String>` (чтение карты объекта) остаётся слою
//! кучи/хэндлов.
//! Безопасности: unsafe нет.


use super::instance_type::{
    is_external_string, EXTERNAL_ONE_BYTE_STRING_TYPE, EXTERNAL_TWO_BYTE_STRING_TYPE,
    SEQ_ONE_BYTE_STRING_TYPE, SEQ_TWO_BYTE_STRING_TYPE, SHARED_EXTERNAL_ONE_BYTE_STRING_TYPE,
    SHARED_EXTERNAL_TWO_BYTE_STRING_TYPE, SHARED_SEQ_ONE_BYTE_STRING_TYPE,
    SHARED_SEQ_TWO_BYTE_STRING_TYPE,
};

/// IsInPlaceInternalizable по InstanceType: последовательные и внешние
/// строки обоих видов, обычные и shared.
///
/// Вход: `instance_type`. Выход: размещаема ли на месте.
/// Зависимости: константы instance_type. Побочные эффекты: нет.
pub const fn is_in_place_internalizable_of(instance_type: u16) -> bool {
    matches!(
        instance_type,
        SEQ_TWO_BYTE_STRING_TYPE
            | SEQ_ONE_BYTE_STRING_TYPE
            | SHARED_SEQ_TWO_BYTE_STRING_TYPE
            | SHARED_SEQ_ONE_BYTE_STRING_TYPE
            | EXTERNAL_TWO_BYTE_STRING_TYPE
            | EXTERNAL_ONE_BYTE_STRING_TYPE
            | SHARED_EXTERNAL_TWO_BYTE_STRING_TYPE
            | SHARED_EXTERNAL_ONE_BYTE_STRING_TYPE
    )
}

/// IsInPlaceInternalizableExcludingExternal: размещаема и не внешняя.
///
/// Вход: `instance_type`. Выход: размещаема ли на месте без внешних.
/// Зависимости: [`is_in_place_internalizable_of`], [`is_external_string`].
/// Побочные эффекты: нет.
pub const fn is_in_place_internalizable_excluding_external_of(instance_type: u16) -> bool {
    is_in_place_internalizable_of(instance_type) && !is_external_string(instance_type)
}

#[cfg(test)]
mod tests {
    use super::super::instance_type::*;
    use super::super::string_in_place_internalizable::*;

    /// Проверяет точный набор типов IsInPlaceInternalizable: обычные,
    /// shared и внешние последовательные строки обоих видов, но не
    /// остальные.
    #[test]
    fn internalizable_types() {
        for instance_type in [
            SEQ_TWO_BYTE_STRING_TYPE,
            SEQ_ONE_BYTE_STRING_TYPE,
            SHARED_SEQ_TWO_BYTE_STRING_TYPE,
            SHARED_SEQ_ONE_BYTE_STRING_TYPE,
            EXTERNAL_TWO_BYTE_STRING_TYPE,
            EXTERNAL_ONE_BYTE_STRING_TYPE,
            SHARED_EXTERNAL_TWO_BYTE_STRING_TYPE,
            SHARED_EXTERNAL_ONE_BYTE_STRING_TYPE,
        ] {
            assert!(is_in_place_internalizable_of(instance_type), "тип {instance_type}");
        }
        for instance_type in [
            CONS_TWO_BYTE_STRING_TYPE,
            SLICED_ONE_BYTE_STRING_TYPE,
            THIN_TWO_BYTE_STRING_TYPE,
            INTERNALIZED_ONE_BYTE_STRING_TYPE,
            UNCACHED_EXTERNAL_TWO_BYTE_STRING_TYPE,
            SHARED_UNCACHED_EXTERNAL_ONE_BYTE_STRING_TYPE,
            0,
        ] {
            assert!(!is_in_place_internalizable_of(instance_type), "тип {instance_type}");
        }
    }

    /// Проверяет вариант без внешних строк.
    #[test]
    fn excluding_external() {
        assert!(is_in_place_internalizable_excluding_external_of(SEQ_ONE_BYTE_STRING_TYPE));
        assert!(is_in_place_internalizable_excluding_external_of(SHARED_SEQ_TWO_BYTE_STRING_TYPE));
        assert!(!is_in_place_internalizable_excluding_external_of(EXTERNAL_ONE_BYTE_STRING_TYPE));
        assert!(!is_in_place_internalizable_excluding_external_of(SHARED_EXTERNAL_TWO_BYTE_STRING_TYPE));
        assert!(!is_in_place_internalizable_excluding_external_of(CONS_ONE_BYTE_STRING_TYPE));
    }
}
