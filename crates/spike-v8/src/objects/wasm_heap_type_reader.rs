//! Чтение `HeapType` из байтов (`value_type_reader::read_heap_type` в
//! `function-body-decoder-impl.h`) эталона R0.
//!
//! Вход: байты функции, позиция, включённые возможности, набор обнаруженных
//! возможностей и опции чтения.
//! Выход: `ValueType` heap-типа и длина кодировки либо ошибка.
//! Зависимости: [`super::wasm_constants`], [`super::wasm_decoder_leb`],
//! [`super::wasm_feature_sets`], [`super::wasm_heap_type`],
//! [`super::wasm_limits`], [`super::wasm_value_type`] и общие опции/ошибки из
//! [`super::wasm_value_type_reader`].
//! Побочные эффекты: добавляет exnref в обнаруженные возможности.
//! ValidationTag эталона моделируется флагом `validate`; сообщения декодера
//! заменены вариантами ошибок.
//! Безопасности: unsafe нет.

use super::wasm_constants::{
    K_ANY_REF_CODE, K_ARRAY_REF_CODE, K_CONT_REF_CODE, K_EQ_REF_CODE, K_EXACT_CODE,
    K_EXN_REF_CODE, K_EXTERN_REF_CODE, K_FUNC_REF_CODE, K_I31_REF_CODE, K_NO_CONT_CODE,
    K_NO_EXN_CODE, K_NO_EXTERN_CODE, K_NO_FUNC_CODE, K_NO_WAITQUEUE_CODE, K_NONE_CODE,
    K_SHARED_FLAG_CODE, K_STRING_REF_CODE, K_STRING_VIEW_ITER_CODE,
    K_STRING_VIEW_WTF16_CODE, K_STRING_VIEW_WTF8_CODE, K_STRUCT_REF_CODE,
    K_WAITQUEUE_REF_CODE,
};
use super::wasm_decoder_leb::{read_leb_i33, LebError};
use super::wasm_feature_sets::{
    WasmDetectedFeature, WasmDetectedFeatures, WasmEnabledFeature, WasmEnabledFeatures,
};
use super::wasm_heap_type::heap_type_from_code_of;
use super::wasm_limits::K_V8_MAX_WASM_TYPES;
use super::wasm_value_type::{
    Exactness, RefTypeKind, SharedFlag, ValueType, K_HAS_INDEX_OR_SENTINEL_MASK,
    K_IS_EXACT_MASK, K_IS_REF_MASK, K_IS_SHARED_MASK, K_PAYLOAD_SHIFT,
    K_REF_TYPE_KIND_SHIFT,
};
use super::wasm_value_type_reader::{
    bottom_type, read_byte_at, read_u32_at, ValueTypeReadError, ValueTypeReaderOptions,
};

/// Читает знаковый LEB33 по позиции; выход — значение и длина.
fn read_i33_at(bytes: &[u8], position: usize) -> Result<(i64, u32), ValueTypeReadError> {
    let slice = bytes
        .get(position..)
        .ok_or(ValueTypeReadError::ReachedEnd)?;
    match read_leb_i33(slice) {
        Ok(result) => Ok((result.value, result.length)),
        Err(LebError::ReachedEnd) => Err(ValueTypeReadError::ReachedEnd),
        Err(error) => Err(ValueTypeReadError::Leb(error)),
    }
}

/// Собирает индексированную ссылку из полей; выход — ValueType.
pub(crate) fn indexed_heap_type(
    type_index: u32,
    shared: SharedFlag,
    kind: RefTypeKind,
    exactness: Exactness,
) -> ValueType {
    let bits = K_IS_REF_MASK
        | K_HAS_INDEX_OR_SENTINEL_MASK
        | (type_index << K_PAYLOAD_SHIFT)
        | ((kind as u32) << K_REF_TYPE_KIND_SHIFT)
        | ((shared as u32) << K_IS_SHARED_MASK.trailing_zeros())
        | ((exactness as u32) << K_IS_EXACT_MASK.trailing_zeros());
    ValueType::from_bits(bits)
}

/// Читает heap-тип (read_heap_type эталона).
///
/// Вход: байты, позиция, включённые возможности, набор обнаруженных
/// возможностей и опции. Выход: ValueType и длина кодировки. Зависимости:
/// [`read_i33_at`], [`read_u32_at`], [`heap_type_from_code_of`],
/// [`indexed_heap_type`]. Побочные эффекты: добавляет exnref в обнаруженные.
pub fn read_heap_type_of(
    bytes: &[u8],
    position: usize,
    enabled: WasmEnabledFeatures,
    detected: &mut WasmDetectedFeatures,
    options: ValueTypeReaderOptions,
) -> Result<(ValueType, u32), ValueTypeReadError> {
    let (heap_index, mut length) = read_i33_at(bytes, position)?;
    let mut exactness = Exactness::Inexact;
    let type_index;
    if heap_index < 0 {
        if options.validate && heap_index < -64 {
            return Err(ValueTypeReadError::UnknownHeapType(heap_index));
        }
        let mut code = (heap_index as u8) & 0x7f;
        let mut is_shared = SharedFlag::Unshared;
        if code == K_SHARED_FLAG_CODE {
            if options.validate && !enabled.contains(WasmEnabledFeature::Shared) {
                return Err(ValueTypeReadError::FeatureDisabled(
                    WasmEnabledFeature::Shared,
                ));
            }
            code = read_byte_at(bytes, position + length as usize)?;
            length += 1;
            is_shared = SharedFlag::Shared;
        }
        match code {
            K_NO_FUNC_CODE | K_FUNC_REF_CODE => {
                if options.validate && is_shared == SharedFlag::Shared {
                    return Err(ValueTypeReadError::SharedTypeUnsupported);
                }
                return Ok((heap_type_from_code_of(code, is_shared), length));
            }
            K_EQ_REF_CODE | K_I31_REF_CODE | K_STRUCT_REF_CODE | K_ARRAY_REF_CODE
            | K_ANY_REF_CODE | K_NONE_CODE | K_NO_EXTERN_CODE | K_EXTERN_REF_CODE => {
                return Ok((heap_type_from_code_of(code, is_shared), length));
            }
            K_NO_EXN_CODE | K_EXN_REF_CODE => {
                if options.validate
                    && detected.contains(WasmDetectedFeature::LegacyEh)
                    && !options.allow_mixed_eh_for_testing
                {
                    return Err(ValueTypeReadError::MixedExceptionHandling);
                }
                if options.validate && is_shared == SharedFlag::Shared {
                    return Err(ValueTypeReadError::SharedTypeUnsupported);
                }
                detected.add(WasmDetectedFeature::Exnref);
                return Ok((heap_type_from_code_of(code, is_shared), length));
            }
            K_STRING_REF_CODE | K_STRING_VIEW_WTF8_CODE | K_STRING_VIEW_WTF16_CODE
            | K_STRING_VIEW_ITER_CODE => {
                if options.validate && !enabled.contains(WasmEnabledFeature::Stringref) {
                    return Err(ValueTypeReadError::FeatureDisabled(
                        WasmEnabledFeature::Stringref,
                    ));
                }
                if options.validate && is_shared == SharedFlag::Shared {
                    return Err(ValueTypeReadError::SharedTypeUnsupported);
                }
                return Ok((heap_type_from_code_of(code, is_shared), length));
            }
            K_NO_CONT_CODE | K_CONT_REF_CODE => {
                if options.validate && !enabled.contains(WasmEnabledFeature::Wasmfx) {
                    return Err(ValueTypeReadError::FeatureDisabled(
                        WasmEnabledFeature::Wasmfx,
                    ));
                }
                if options.validate && is_shared == SharedFlag::Shared {
                    return Err(ValueTypeReadError::SharedTypeUnsupported);
                }
                return Ok((heap_type_from_code_of(code, is_shared), length));
            }
            K_WAITQUEUE_REF_CODE | K_NO_WAITQUEUE_CODE => {
                if options.validate && !enabled.contains(WasmEnabledFeature::Shared) {
                    return Err(ValueTypeReadError::FeatureDisabled(
                        WasmEnabledFeature::Shared,
                    ));
                }
                return Ok((heap_type_from_code_of(code, is_shared), length));
            }
            K_EXACT_CODE => {
                if options.validate && !enabled.contains(WasmEnabledFeature::CustomDescriptors) {
                    return Err(ValueTypeReadError::FeatureDisabled(
                        WasmEnabledFeature::CustomDescriptors,
                    ));
                }
                let (nested_index, index_length) = read_u32_at(bytes, position + 1)?;
                type_index = nested_index;
                exactness = Exactness::Exact;
                length += index_length;
            }
            _ => {
                if !options.validate {
                    return Ok((bottom_type(), length));
                }
                return Err(ValueTypeReadError::UnknownHeapType(heap_index));
            }
        }
    } else {
        type_index = heap_index as u32;
    }
    if options.validate && type_index >= K_V8_MAX_WASM_TYPES as u32 {
        return Err(ValueTypeReadError::TypeIndexTooLarge(type_index));
    }
    Ok((
        indexed_heap_type(
            type_index,
            SharedFlag::Unshared,
            RefTypeKind::Other,
            exactness,
        ),
        length,
    ))
}

#[cfg(test)]
mod tests {
    use super::super::wasm_constants::{K_EXACT_CODE, K_FUNC_REF_CODE, K_SHARED_FLAG_CODE};
    use super::super::wasm_decoder_leb::LebError;
    use super::super::wasm_feature_sets::{
        all_enabled_features, none_enabled_features, WasmDetectedFeatures, WasmEnabledFeature,
    };
    use super::super::wasm_heap_type_reader::*;
    use super::super::wasm_leb_helper::write_i32v;
    use super::super::wasm_value_type::{GenericKind, SharedFlag};
    use super::super::wasm_value_type_reader::{ValueTypeReadError, ValueTypeReaderOptions};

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

    /// Без валидации проверки возможностей и предела пропускаются.
    #[test]
    fn no_validation_skips_checks() {
        let (type_of, _) = read_heap_type_of(
            &[K_SHARED_FLAG_CODE, K_FUNC_REF_CODE],
            0,
            none_enabled_features(),
            &mut detected(),
            no_validation(),
        )
        .unwrap();
        assert_eq!(type_of.generic_kind(), GenericKind::K_FUNC);
        assert_eq!(type_of.is_shared(), SharedFlag::Shared);

        let mut bytes = Vec::new();
        write_i32v(&mut bytes, 1_000_000);
        let (type_of, _) = read_heap_type_of(
            &bytes,
            0,
            all_enabled_features(),
            &mut detected(),
            no_validation(),
        )
        .unwrap();
        assert_eq!(type_of.payload(), 1_000_000);

        let (type_of, _) = read_heap_type_of(
            &[0x7e],
            0,
            all_enabled_features(),
            &mut detected(),
            no_validation(),
        )
        .unwrap();
        assert!(type_of.is_bottom());
    }

    /// Ошибки heap-типа: shared, exact, неизвестный код и предел индекса.
    #[test]
    fn heap_type_errors() {
        let error = read_heap_type_of(
            &[K_SHARED_FLAG_CODE, K_FUNC_REF_CODE],
            0,
            none_enabled_features(),
            &mut detected(),
            options(),
        )
        .unwrap_err();
        assert_eq!(
            error,
            ValueTypeReadError::FeatureDisabled(WasmEnabledFeature::Shared)
        );

        let error = read_heap_type_of(
            &[K_SHARED_FLAG_CODE, K_FUNC_REF_CODE],
            0,
            all_enabled_features(),
            &mut detected(),
            options(),
        )
        .unwrap_err();
        assert_eq!(error, ValueTypeReadError::SharedTypeUnsupported);

        let error = read_heap_type_of(
            &[K_EXACT_CODE, 3],
            0,
            none_enabled_features(),
            &mut detected(),
            options(),
        )
        .unwrap_err();
        assert_eq!(
            error,
            ValueTypeReadError::FeatureDisabled(WasmEnabledFeature::CustomDescriptors)
        );

        let error = read_heap_type_of(
            &[0x7e],
            0,
            all_enabled_features(),
            &mut detected(),
            options(),
        )
        .unwrap_err();
        assert_eq!(error, ValueTypeReadError::UnknownHeapType(-2));

        let mut bytes = Vec::new();
        write_i32v(&mut bytes, 1_000_000);
        let error = read_heap_type_of(
            &bytes,
            0,
            all_enabled_features(),
            &mut detected(),
            options(),
        )
        .unwrap_err();
        assert_eq!(error, ValueTypeReadError::TypeIndexTooLarge(1_000_000));
    }

    /// Обрезанный и переполненный LEB дают ошибки.
    #[test]
    fn heap_type_leb_errors() {
        let error = read_heap_type_of(
            &[],
            0,
            all_enabled_features(),
            &mut detected(),
            options(),
        )
        .unwrap_err();
        assert_eq!(error, ValueTypeReadError::ReachedEnd);

        let error = read_heap_type_of(
            &[0x80, 0x80, 0x80, 0x80, 0x80],
            0,
            all_enabled_features(),
            &mut detected(),
            options(),
        )
        .unwrap_err();
        assert_eq!(error, ValueTypeReadError::Leb(LebError::LengthOverflow));
    }

}
