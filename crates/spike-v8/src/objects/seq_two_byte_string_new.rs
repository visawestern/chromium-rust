//! Шаги подтипа `SeqTwoByteString` для `FactoryBase::NewRawStringWithMap`
//! (string.h, string-inl.h, factory-base.cc) эталона R0 поверх
//! seq_two_byte_string и raw_string_new порта.
//!
//! Вход: параметры длины/карты/аллокации вызывающего слоя.
//! Выход: совместимость карты, kMaxSize подтипа и маршрут аллокации.
//! Зависимости: [`super::seq_two_byte_string`], [`super::raw_string_new`],
//! [`super::string`], [`super::primitive_array_base`].
//! Побочные эффекты: нет; паника при нарушении DCHECK; аллокация и
//! инициализация заголовка остаются слою вызывающего.
//! Безопасности: unsafe нет.


use super::primitive_array_base::object_pointer_align;
use super::raw_string_new::{raw_string_length_outcome_of, RawStringLengthOutcome};
use super::seq_two_byte_string::{size_for, K_SEQ_TWO_BYTE_HEADER_SIZE, K_TWO_BYTE_CHAR_SIZE};
use super::string::K_STRING_MAX_LENGTH;

/// IsCompatibleMap эталона: карта подтипа обычная или shared.
///
/// Вход: `is_seq_map`; `is_shared_seq_map`. Выход: совместима ли карта.
/// Зависимости: нет. Побочные эффекты: нет.
pub const fn is_compatible_map_of(is_seq_map: bool, is_shared_seq_map: bool) -> bool {
    is_seq_map || is_shared_seq_map
}

/// kMaxSize подтипа (ObjectTraits<SeqTwoByteString>): выравнивание
/// kMaxCharsSize (kMaxLength × 2) + заголовка.
///
/// Вход: нет. Выход: максимальный размер объекта.
/// Зависимости: [`object_pointer_align`]. Побочные эффекты: нет.
pub const fn max_size_for() -> u32 {
    object_pointer_align(
        (K_STRING_MAX_LENGTH * K_TWO_BYTE_CHAR_SIZE as u32 + K_SEQ_TWO_BYTE_HEADER_SIZE as u32) as i32,
    ) as u32
}

/// Вход маршрута NewWithMap: длина, карта и тип аллокации.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct NewWithMapInput {
    /// Требуемая длина.
    pub length: i32,
    /// SeqTwoByteString::IsCompatibleMap.
    pub compatible_map: bool,
    /// StringShape(map).IsShared().
    pub map_is_shared: bool,
    /// RefineAllocationTypeForInPlaceInternalizableString совпал с allocation.
    pub refined_allocation_matches: bool,
    /// ObjectTraits<SeqTwoByteString>::kMaxSize.
    pub max_size: i32,
}

/// Маршрут NewWithMap.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum NewWithMapPlan {
    /// Ошибка длины InvalidStringLength.
    ThrowInvalidStringLength,
    /// Аллокация с immortal map и инициализация заголовка длиной.
    Allocate {
        /// Размер объекта.
        size: i32,
        /// Длина для set_length.
        length_to_set: u32,
    },
}

/// NewWithMap эталона: DCHECK совместимости карты и уточнения аллокации,
/// затем решение по длине раунда 252. Аллокация, set_length и
/// set_raw_hash_field остаются слою вызывающего.
///
/// Вход: `input`. Выход: [`NewWithMapPlan`].
/// Зависимости: [`raw_string_length_outcome_of`], [`size_for`],
/// [`K_STRING_MAX_LENGTH`].
/// Побочные эффекты: паника при нарушении DCHECK.
pub fn new_with_map_plan_of(input: &NewWithMapInput) -> NewWithMapPlan {
    assert!(input.compatible_map, "NewRawStringWithMap: карта совместима с подтипом");
    assert!(
        input.map_is_shared || input.refined_allocation_matches,
        "NewRawStringWithMap: уточнение аллокации сохраняет тип"
    );
    match raw_string_length_outcome_of(input.length, K_STRING_MAX_LENGTH, &size_for, input.max_size) {
        RawStringLengthOutcome::ThrowInvalidStringLength => NewWithMapPlan::ThrowInvalidStringLength,
        RawStringLengthOutcome::Ok { size } => NewWithMapPlan::Allocate {
            size,
            length_to_set: input.length as u32,
        },
    }
}

#[cfg(test)]
mod tests {
    use super::super::seq_two_byte_string::{size_for, K_SEQ_TWO_BYTE_HEADER_SIZE, K_TWO_BYTE_CHAR_SIZE};
    use super::super::seq_two_byte_string_new::*;
    use super::super::string::K_STRING_MAX_LENGTH;

    /// Проверяет IsCompatibleMap: обычная или shared карта подтипа.
    #[test]
    fn compatible_map() {
        assert!(is_compatible_map_of(true, false));
        assert!(is_compatible_map_of(false, true));
        assert!(!is_compatible_map_of(false, false));
    }

    /// Проверяет kMaxSize и статический assert эталона для двухбайтного
    /// символа: запаса хватает ровно на kMaxLength символов.
    #[test]
    fn max_size() {
        let max_size = max_size_for();
        let expected = (K_STRING_MAX_LENGTH * K_TWO_BYTE_CHAR_SIZE as u32
            + K_SEQ_TWO_BYTE_HEADER_SIZE as u32
            + 7)
            & !7;
        assert_eq!(max_size, expected);
        assert!(
            (max_size - K_SEQ_TWO_BYTE_HEADER_SIZE as u32) / K_TWO_BYTE_CHAR_SIZE as u32
                >= K_STRING_MAX_LENGTH
        );
        assert!(size_for(K_STRING_MAX_LENGTH as i32) <= max_size as i32);
    }

    /// Проверяет маршрут NewWithMap: допустимая длина даёт аллокацию,
    /// сверх максимума строки и отрицательная — ошибку длины.
    #[test]
    fn new_with_map_routes() {
        let valid = NewWithMapInput {
            length: 3,
            compatible_map: true,
            map_is_shared: false,
            refined_allocation_matches: true,
            max_size: max_size_for() as i32,
        };
        assert_eq!(
            new_with_map_plan_of(&valid),
            NewWithMapPlan::Allocate {
                size: size_for(3),
                length_to_set: 3,
            }
        );
        let too_long = NewWithMapInput {
            length: K_STRING_MAX_LENGTH as i32 + 1,
            ..valid
        };
        assert_eq!(
            new_with_map_plan_of(&too_long),
            NewWithMapPlan::ThrowInvalidStringLength
        );
        let negative = NewWithMapInput { length: -1, ..valid };
        assert_eq!(
            new_with_map_plan_of(&negative),
            NewWithMapPlan::ThrowInvalidStringLength
        );
    }

    /// Проверяет DCHECK совместимости карты.
    #[test]
    #[should_panic]
    fn incompatible_map_panics() {
        let input = NewWithMapInput {
            length: 3,
            compatible_map: false,
            map_is_shared: false,
            refined_allocation_matches: true,
            max_size: max_size_for() as i32,
        };
        let _ = new_with_map_plan_of(&input);
    }

    /// Проверяет DCHECK_IMPLIES уточнения типа аллокации для не-shared
    /// карты.
    #[test]
    #[should_panic]
    fn unrefined_allocation_panics() {
        let input = NewWithMapInput {
            length: 3,
            compatible_map: true,
            map_is_shared: false,
            refined_allocation_matches: false,
            max_size: max_size_for() as i32,
        };
        let _ = new_with_map_plan_of(&input);
    }

    /// Проверяет, что shared карта не требует уточнения аллокации.
    #[test]
    fn shared_map_skips_refinement() {
        let input = NewWithMapInput {
            length: 3,
            compatible_map: true,
            map_is_shared: true,
            refined_allocation_matches: false,
            max_size: max_size_for() as i32,
        };
        assert!(matches!(
            new_with_map_plan_of(&input),
            NewWithMapPlan::Allocate { .. }
        ));
    }
}
