//! Чтение `ValueType` из байтов (`value_type_reader::read_value_type` в
//! `function-body-decoder-impl.h`) эталона R0 и общие опции/ошибки слоя.
//!
//! Вход: байты функции, позиция, включённые возможности, набор обнаруженных
//! возможностей и опции чтения.
//! Выход: `ValueType` и длина кодировки либо ошибка.
//! Зависимости: [`super::wasm_constants`], [`super::wasm_feature_sets`],
//! [`super::wasm_heap_type`], [`super::wasm_heap_type_reader`],
//! [`super::wasm_value_type`].
//! Побочные эффекты: добавляет exnref в обнаруженные возможности.
//! ValidationTag эталона моделируется флагом `validate` в опциях; флаги
//! `v8_flags` передаются параметрами (allow_mixed_eh_for_testing,
//! hardware_supports_simd), а сообщения декодера заменены вариантами ошибок.
//! Безопасности: unsafe нет.

use super::wasm_constants::{
    K_ANY_REF_CODE, K_ARRAY_REF_CODE, K_CONT_REF_CODE, K_EQ_REF_CODE, K_EXACT_CODE,
    K_EXN_REF_CODE, K_EXTERN_REF_CODE, K_F16_CODE, K_F32_CODE, K_F64_CODE,
    K_FUNC_REF_CODE, K_I16_CODE, K_I32_CODE, K_I64_CODE, K_I8_CODE, K_NO_CONT_CODE,
    K_NO_EXN_CODE, K_NO_EXTERN_CODE, K_NO_FUNC_CODE, K_NO_WAITQUEUE_CODE, K_NONE_CODE,
    K_REF_CODE, K_REF_NULL_CODE, K_S128_CODE, K_STRING_REF_CODE, K_STRING_VIEW_ITER_CODE,
    K_STRING_VIEW_WTF16_CODE, K_STRING_VIEW_WTF8_CODE, K_STRUCT_REF_CODE, K_VOID_CODE,
    K_WAITQUEUE_REF_CODE, K_I31_REF_CODE,
};
use super::wasm_decoder_leb::{read_leb_u32, LebError};
use super::wasm_feature_sets::{
    WasmDetectedFeature, WasmDetectedFeatures, WasmEnabledFeature, WasmEnabledFeatures,
};
use super::wasm_heap_type::heap_type_from_code_of;
use super::wasm_heap_type_reader::read_heap_type_of;
use super::wasm_value_type::{
    GenericKind, Nullability, NumericKind, SharedFlag, ValueType,
};

/// Параметры чтения, соответствующие ValidationTag и флагам эталона.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct ValueTypeReaderOptions {
    /// Включает проверки ValidationTag (иначе UNREACHABLE эталона).
    pub validate: bool,
    /// Результат CheckHardwareSupportsSimd эталона.
    pub hardware_supports_simd: bool,
    /// Флаг wasm_allow_mixed_eh_for_testing эталона.
    pub allow_mixed_eh_for_testing: bool,
    /// Флаг correctness_fuzzer_suppressions эталона (FATAL без SIMD).
    pub correctness_fuzzer_suppressions: bool,
}

impl Default for ValueTypeReaderOptions {
    /// Значения по умолчанию: валидация и SIMD включены, смешение EH запрещено.
    fn default() -> Self {
        Self {
            validate: true,
            hardware_supports_simd: true,
            allow_mixed_eh_for_testing: false,
            correctness_fuzzer_suppressions: false,
        }
    }
}

/// Ошибка чтения value-типа (сообщения DecodeError эталона).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ValueTypeReadError {
    /// Данные кончились.
    ReachedEnd,
    /// Ошибка LEB-декодирования.
    Leb(LebError),
    /// Неизвестный heap-тип (значение i33).
    UnknownHeapType(i64),
    /// Shared function reference не поддерживается.
    SharedTypeUnsupported,
    /// Смешение legacy и нового exception handling.
    MixedExceptionHandling,
    /// Возможность не включена.
    FeatureDisabled(WasmEnabledFeature),
    /// Индекс типа больше предела V8.
    TypeIndexTooLarge(u32),
    /// Nullable string view не существует.
    NullableStringView,
    /// SIMD недоступен на железе.
    SimdUnsupported,
    /// Неизвестный код value-типа.
    InvalidValueType(u8),
    /// Bottom-тип недопустим при проверке.
    BottomType,
    /// Индекс типа вне модуля.
    TypeIndexOutOfBounds(u32),
    /// Для проверки с валидацией не передан модуль.
    MissingModule,
}

/// Читает байт по позиции; выход — байт, зависимость — срез.
pub(crate) fn read_byte_at(bytes: &[u8], position: usize) -> Result<u8, ValueTypeReadError> {
    bytes
        .get(position)
        .copied()
        .ok_or(ValueTypeReadError::ReachedEnd)
}

/// Читает беззнаковый LEB32 по позиции; выход — значение и длина.
pub(crate) fn read_u32_at(
    bytes: &[u8],
    position: usize,
) -> Result<(u32, u32), ValueTypeReadError> {
    let slice = bytes
        .get(position..)
        .ok_or(ValueTypeReadError::ReachedEnd)?;
    match read_leb_u32(slice) {
        Ok(result) => Ok((result.value, result.length)),
        Err(LebError::ReachedEnd) => Err(ValueTypeReadError::ReachedEnd),
        Err(error) => Err(ValueTypeReadError::Leb(error)),
    }
}

/// Bottom-тип (kWasmBottom эталона); выход — ValueType.
pub(crate) fn bottom_type() -> ValueType {
    ValueType::generic(
        GenericKind::K_BOTTOM,
        Nullability::Nullable,
        SharedFlag::Unshared,
    )
}

/// Читает value-тип (read_value_type эталона).
///
/// Вход: байты, позиция, включённые возможности, обнаруженные возможности
/// и опции. Выход: ValueType и длина. Зависимости: [`read_heap_type_of`],
/// [`read_byte_at`], [`heap_type_from_code_of`]. Побочные эффекты:
/// добавляет exnref; без валидации неизвестный код паникует (UNREACHABLE).
pub fn read_value_type_of(
    bytes: &[u8],
    position: usize,
    enabled: WasmEnabledFeatures,
    detected: &mut WasmDetectedFeatures,
    options: ValueTypeReaderOptions,
) -> Result<(ValueType, u32), ValueTypeReadError> {
    let code = read_byte_at(bytes, position)?;
    match code {
        K_EQ_REF_CODE | K_I31_REF_CODE | K_STRUCT_REF_CODE | K_ARRAY_REF_CODE
        | K_ANY_REF_CODE | K_NONE_CODE | K_NO_EXTERN_CODE | K_NO_FUNC_CODE
        | K_EXTERN_REF_CODE | K_FUNC_REF_CODE => {
            return Ok((heap_type_from_code_of(code, SharedFlag::Unshared), 1));
        }
        K_NO_EXN_CODE | K_EXN_REF_CODE => {
            if options.validate
                && detected.contains(WasmDetectedFeature::LegacyEh)
                && !options.allow_mixed_eh_for_testing
            {
                return Err(ValueTypeReadError::MixedExceptionHandling);
            }
            detected.add(WasmDetectedFeature::Exnref);
            let type_of = heap_type_from_code_of(code, SharedFlag::Unshared);
            return Ok((
                if code == K_EXN_REF_CODE {
                    type_of.as_non_null()
                } else {
                    type_of
                },
                1,
            ));
        }
        K_STRING_REF_CODE | K_STRING_VIEW_WTF8_CODE | K_STRING_VIEW_WTF16_CODE
        | K_STRING_VIEW_ITER_CODE => {
            if options.validate && !enabled.contains(WasmEnabledFeature::Stringref) {
                return Err(ValueTypeReadError::FeatureDisabled(
                    WasmEnabledFeature::Stringref,
                ));
            }
            let type_of = heap_type_from_code_of(code, SharedFlag::Unshared);
            return Ok((
                if code == K_STRING_REF_CODE {
                    type_of
                } else {
                    type_of.as_non_null()
                },
                1,
            ));
        }
        K_WAITQUEUE_REF_CODE | K_NO_WAITQUEUE_CODE => {
            if options.validate && !enabled.contains(WasmEnabledFeature::Shared) {
                return Err(ValueTypeReadError::FeatureDisabled(
                    WasmEnabledFeature::Shared,
                ));
            }
            return Ok((
                heap_type_from_code_of(code, SharedFlag::Unshared).as_non_null(),
                1,
            ));
        }
        K_CONT_REF_CODE | K_NO_CONT_CODE => {
            if options.validate && !enabled.contains(WasmEnabledFeature::Wasmfx) {
                return Err(ValueTypeReadError::FeatureDisabled(
                    WasmEnabledFeature::Wasmfx,
                ));
            }
            let type_of = heap_type_from_code_of(code, SharedFlag::Unshared);
            return Ok((
                if code == K_CONT_REF_CODE {
                    type_of.as_non_null()
                } else {
                    type_of
                },
                1,
            ));
        }
        K_I32_CODE => return Ok((ValueType::primitive(NumericKind::K_I32), 1)),
        K_I64_CODE => return Ok((ValueType::primitive(NumericKind::K_I64), 1)),
        K_F32_CODE => return Ok((ValueType::primitive(NumericKind::K_F32), 1)),
        K_F64_CODE => return Ok((ValueType::primitive(NumericKind::K_F64), 1)),
        K_REF_CODE | K_REF_NULL_CODE => {
            let nullability = if code == K_REF_NULL_CODE {
                Nullability::Nullable
            } else {
                Nullability::NonNullable
            };
            let (heap_type, length) = read_heap_type_of(
                bytes,
                position + 1,
                enabled,
                detected,
                options,
            )?;
            if options.validate
                && heap_type.is_string_view()
                && nullability == Nullability::Nullable
            {
                return Err(ValueTypeReadError::NullableStringView);
            }
            if heap_type.is_bottom() {
                return Ok((bottom_type(), length + 1));
            }
            return Ok((heap_type.as_nullable(nullability), length + 1));
        }
        K_S128_CODE => {
            if options.validate && !options.hardware_supports_simd {
                if options.correctness_fuzzer_suppressions {
                    panic!("Aborting on missing Wasm SIMD support");
                }
                return Err(ValueTypeReadError::SimdUnsupported);
            }
            return Ok((ValueType::primitive(NumericKind::K_S128), 1));
        }
        K_VOID_CODE | K_I8_CODE | K_I16_CODE | K_F16_CODE | K_EXACT_CODE => {}
        _ => {}
    }
    // UNREACHABLE эталона без валидации: неизвестный код не должен встречаться.
    if !options.validate {
        panic!("read_value_type: неизвестный код {code:#x}");
    }
    Err(ValueTypeReadError::InvalidValueType(code))
}

#[cfg(test)]
mod tests {
    use super::super::wasm_constants::{
        K_EXACT_CODE, K_EXN_REF_CODE, K_F32_CODE, K_F64_CODE, K_FUNC_REF_CODE,
        K_I32_CODE, K_I64_CODE, K_REF_CODE, K_REF_NULL_CODE, K_S128_CODE,
        K_STRING_REF_CODE, K_STRING_VIEW_WTF8_CODE, K_VOID_CODE,
    };
    use super::super::wasm_feature_sets::{
        all_enabled_features, none_enabled_features, WasmDetectedFeature,
        WasmDetectedFeatures, WasmEnabledFeature,
    };
    use super::super::wasm_value_type::{Exactness, GenericKind, NumericKind, ValueType};
    use super::super::wasm_value_type_reader::*;

    /// Пустой набор обнаруженных возможностей.
    fn detected() -> WasmDetectedFeatures {
        WasmDetectedFeatures::default()
    }

    /// Опции по умолчанию (валидация, SIMD есть).
    fn options() -> ValueTypeReaderOptions {
        ValueTypeReaderOptions::default()
    }

    /// Опции без валидации (NoValidationTag эталона).
    fn no_validation() -> ValueTypeReaderOptions {
        ValueTypeReaderOptions {
            validate: false,
            ..options()
        }
    }

    /// Без валидации проверки возможностей, nullable views, SIMD и EH
    /// пропускаются.
    #[test]
    fn no_validation_skips_checks() {
        assert!(
            read_value_type_of(
                &[K_STRING_REF_CODE],
                0,
                none_enabled_features(),
                &mut detected(),
                no_validation(),
            )
            .is_ok()
        );
        assert!(
            read_value_type_of(
                &[K_REF_NULL_CODE, K_STRING_VIEW_WTF8_CODE],
                0,
                all_enabled_features(),
                &mut detected(),
                no_validation(),
            )
            .is_ok()
        );
        let no_simd = ValueTypeReaderOptions {
            hardware_supports_simd: false,
            ..no_validation()
        };
        assert!(
            read_value_type_of(
                &[K_S128_CODE],
                0,
                all_enabled_features(),
                &mut detected(),
                no_simd,
            )
            .is_ok()
        );
        let mut detected_features = detected();
        detected_features.add(WasmDetectedFeature::LegacyEh);
        assert!(
            read_value_type_of(
                &[K_EXN_REF_CODE],
                0,
                all_enabled_features(),
                &mut detected_features,
                no_validation(),
            )
            .is_ok()
        );
    }

    /// Флаг подавления ошибок фаззера превращает отсутствие SIMD в FATAL.
    #[test]
    #[should_panic(expected = "Aborting on missing Wasm SIMD support")]
    fn simd_fuzzer_suppression_panics() {
        let options = ValueTypeReaderOptions {
            hardware_supports_simd: false,
            correctness_fuzzer_suppressions: true,
            ..options()
        };
        let _ = read_value_type_of(
            &[K_S128_CODE],
            0,
            all_enabled_features(),
            &mut detected(),
            options,
        );
    }

    /// Числовые типы читаются одним байтом.
    #[test]
    fn reads_numeric_types() {
        let cases = [
            (K_I32_CODE, ValueType::primitive(NumericKind::K_I32)),
            (K_I64_CODE, ValueType::primitive(NumericKind::K_I64)),
            (K_F32_CODE, ValueType::primitive(NumericKind::K_F32)),
            (K_F64_CODE, ValueType::primitive(NumericKind::K_F64)),
            (K_S128_CODE, ValueType::primitive(NumericKind::K_S128)),
        ];
        for (byte, expected) in cases {
            let (type_of, length) = read_value_type_of(
                &[byte],
                0,
                all_enabled_features(),
                &mut detected(),
                options(),
            )
            .unwrap();
            assert_eq!(type_of, expected);
            assert_eq!(length, 1);
        }
    }

    /// Абстрактные ссылки читаются как nullable, exnref требует поддержки.
    #[test]
    fn reads_abstract_refs() {
        let mut detected_features = detected();
        let (type_of, length) = read_value_type_of(
            &[K_FUNC_REF_CODE],
            0,
            all_enabled_features(),
            &mut detected_features,
            options(),
        )
        .unwrap();
        assert_eq!(type_of.generic_kind(), GenericKind::K_FUNC);
        assert!(type_of.is_nullable());
        assert_eq!(length, 1);

        let mut detected_features = detected();
        let (type_of, _) = read_value_type_of(
            &[K_EXN_REF_CODE],
            0,
            all_enabled_features(),
            &mut detected_features,
            options(),
        )
        .unwrap();
        assert!(type_of.is_non_nullable());
        assert!(detected_features.contains(WasmDetectedFeature::Exnref));
    }

    /// Смешение старого и нового exception handling отклоняется.
    #[test]
    fn rejects_mixed_exception_handling() {
        let mut detected_features = detected();
        detected_features.add(WasmDetectedFeature::LegacyEh);
        let error = read_value_type_of(
            &[K_EXN_REF_CODE],
            0,
            all_enabled_features(),
            &mut detected_features,
            options(),
        )
        .unwrap_err();
        assert_eq!(error, ValueTypeReadError::MixedExceptionHandling);
        let mut detected_features = detected();
        detected_features.add(WasmDetectedFeature::LegacyEh);
        let allowed = ValueTypeReaderOptions {
            allow_mixed_eh_for_testing: true,
            ..options()
        };
        assert!(
            read_value_type_of(
                &[K_EXN_REF_CODE],
                0,
                all_enabled_features(),
                &mut detected_features,
                allowed
            )
            .is_ok()
        );
    }

    /// Stringref и string views: флаг, nullable-запрет и non-null views.
    #[test]
    fn reads_string_types() {
        let error = read_value_type_of(
            &[K_STRING_REF_CODE],
            0,
            none_enabled_features(),
            &mut detected(),
            options(),
        )
        .unwrap_err();
        assert_eq!(
            error,
            ValueTypeReadError::FeatureDisabled(WasmEnabledFeature::Stringref)
        );

        let (type_of, _) = read_value_type_of(
            &[K_STRING_REF_CODE],
            0,
            all_enabled_features(),
            &mut detected(),
            options(),
        )
        .unwrap();
        assert!(type_of.is_nullable());

        let (type_of, _) = read_value_type_of(
            &[K_STRING_VIEW_WTF8_CODE],
            0,
            all_enabled_features(),
            &mut detected(),
            options(),
        )
        .unwrap();
        assert!(type_of.is_non_nullable());

        let error = read_value_type_of(
            &[K_REF_NULL_CODE, K_STRING_VIEW_WTF8_CODE],
            0,
            all_enabled_features(),
            &mut detected(),
            options(),
        )
        .unwrap_err();
        assert_eq!(error, ValueTypeReadError::NullableStringView);
    }

    /// Индексированные ссылки сохраняют индекс, nullable и exactness.
    #[test]
    fn reads_indexed_refs() {
        let (type_of, length) = read_value_type_of(
            &[K_REF_NULL_CODE, 5],
            0,
            all_enabled_features(),
            &mut detected(),
            options(),
        )
        .unwrap();
        assert!(type_of.has_index());
        assert_eq!(type_of.payload(), 5);
        assert!(type_of.is_nullable());
        assert_eq!(length, 2);

        let (type_of, _) = read_value_type_of(
            &[K_REF_CODE, 5],
            0,
            all_enabled_features(),
            &mut detected(),
            options(),
        )
        .unwrap();
        assert!(type_of.is_non_nullable());

        let (type_of, length) = read_value_type_of(
            &[K_REF_NULL_CODE, K_EXACT_CODE, 3],
            0,
            all_enabled_features(),
            &mut detected(),
            options(),
        )
        .unwrap();
        assert_eq!(type_of.payload(), 3);
        assert_eq!(type_of.exactness(), Exactness::Exact);
        assert_eq!(length, 3);
    }

    /// Неизвестный код value-типа: ошибка при валидации и паника без неё.
    #[test]
    fn invalid_value_type() {
        let error = read_value_type_of(
            &[K_VOID_CODE],
            0,
            all_enabled_features(),
            &mut detected(),
            options(),
        )
        .unwrap_err();
        assert_eq!(error, ValueTypeReadError::InvalidValueType(K_VOID_CODE));
    }

    /// Неизвестный код без валидации паникует (UNREACHABLE эталона).
    #[test]
    #[should_panic]
    fn invalid_value_type_without_validation_panics() {
        let options = ValueTypeReaderOptions {
            validate: false,
            ..options()
        };
        let _ = read_value_type_of(
            &[K_VOID_CODE],
            0,
            all_enabled_features(),
            &mut detected(),
            options,
        );
    }
}
