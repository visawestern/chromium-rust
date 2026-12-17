//! Порт `DecodeLocalDecls` (`function-body-decoder.cc`) эталона R0: локальные
//! объявления функции.
//!
//! Вход: тело функции, параметры сигнатуры, модуль (для валидации) и
//! включённые возможности.
//! Выход: [`BodyLocalDecls`] (размер кодировки, число локальных, их типы) или
//! ошибка.
//! Зависимости: [`super::wasm_decoder_leb`],
//! [`super::wasm_value_type_reader`], [`super::wasm_value_type_validation`].
//! Побочные эффекты: заполняет переданную структуру; обнаруженные
//! возможности собираются локально (unused_detected_features эталона).
//! ValidationTag эталона моделируется флагом в опциях чтения; ошибки
//! декодера заменены вариантами [`LocalDeclsError`]. Без валидации порт всё
//! равно возвращает ошибки на усечённых данных и проверяет предел локальных:
//! эталон в этих ветках полагается на корректный вход.
//! Безопасности: unsafe нет.

use super::wasm_feature_sets::{WasmDetectedFeatures, WasmEnabledFeatures};
use super::wasm_limits::K_V8_MAX_WASM_FUNCTION_LOCALS;
use super::wasm_module::WasmModule;
use super::wasm_value_type::ValueType;
use super::wasm_value_type_reader::{
    read_u32_at, ValueTypeReadError, ValueTypeReaderOptions,
};
use super::wasm_value_type_validation::{populate, validate_value_type_of};

/// Результат декодирования локальных объявлений (BodyLocalDecls эталона).
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct BodyLocalDecls {
    /// Размер закодированных объявлений.
    pub encoded_size: u32,
    /// Общее число локальных (включая параметры).
    pub num_locals: u32,
    /// Типы локальных; None, пока массив не выделен (nullptr эталона).
    pub local_types: Option<Vec<ValueType>>,
}

/// Ошибка декодирования локальных объявлений.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum LocalDeclsError {
    /// Неверный LEB числа групп.
    InvalidLocalDeclsCount,
    /// Групп больше половины оставшихся байтов.
    LocalDeclsCountTooBig,
    /// Неверный LEB числа локальных в группе.
    InvalidLocalCount,
    /// Суммарное число локальных больше предела V8.
    LocalCountTooLarge,
    /// Ошибка чтения или проверки value-типа.
    ValueType(ValueTypeReadError),
    /// Валидация требует модуль.
    MissingModule,
}

/// Декодирует локальные объявления (DecodeLocals + обёртка DecodeLocalDecls).
///
/// Вход: включённые возможности, заполняемая структура, модуль (нужен при
/// валидации), параметры сигнатуры, тело функции и опции чтения. Выход: Ok
/// или ошибка; при успехе структура заполнена. Зависимости:
/// [`read_u32_at`], [`super::wasm_value_type_reader::read_value_type_of`],
/// [`validate_value_type_of`], [`populate`]. Побочные эффекты: изменяет
/// `decls`; обнаруженные возможности локальны. Паникует, если `decls` уже
/// заполнена (DCHECK эталона) или параметров больше предела локальных.
pub fn decode_local_decls(
    enabled: WasmEnabledFeatures,
    decls: &mut BodyLocalDecls,
    module: Option<&WasmModule>,
    parameters: &[ValueType],
    body: &[u8],
    options: ValueTypeReaderOptions,
) -> Result<(), LocalDeclsError> {
    decls.encoded_size = 0;
    assert!(
        decls.local_types.is_none(),
        "BodyLocalDecls: local_types ещё не выделен"
    );
    assert_eq!(decls.num_locals, 0, "BodyLocalDecls: num_locals равен нулю");
    if options.validate && module.is_none() {
        return Err(LocalDeclsError::MissingModule);
    }
    let mut detected = WasmDetectedFeatures::default();
    let (entries, entries_length) =
        read_u32_at(body, 0).map_err(|_| LocalDeclsError::InvalidLocalDeclsCount)?;
    if body.len() / 2 < entries as usize {
        return Err(LocalDeclsError::LocalDeclsCountTooBig);
    }
    let mut decoded_locals: Vec<(u32, ValueType)> = Vec::with_capacity(entries as usize);
    let mut total_length = entries_length as usize;
    let mut num_locals = parameters.len() as u32;
    for _ in 0..entries {
        let (count, count_length) =
            read_u32_at(body, total_length).map_err(|_| LocalDeclsError::InvalidLocalCount)?;
        assert!(
            num_locals as usize <= K_V8_MAX_WASM_FUNCTION_LOCALS,
            "DecodeLocals: локальных не больше предела"
        );
        if count as usize > K_V8_MAX_WASM_FUNCTION_LOCALS - num_locals as usize {
            return Err(LocalDeclsError::LocalCountTooLarge);
        }
        total_length += count_length as usize;
        let (mut type_of, type_length) =
            super::wasm_value_type_reader::read_value_type_of(
                body,
                total_length,
                enabled,
                &mut detected,
                options,
            )
            .map_err(LocalDeclsError::ValueType)?;
        validate_value_type_of(type_of, module, options.validate)
            .map_err(LocalDeclsError::ValueType)?;
        if let Some(module) = module {
            populate(&mut type_of, module);
        } else {
            assert!(
                !options.validate,
                "DecodeLocals: без модуля только без валидации"
            );
        }
        total_length += type_length as usize;
        num_locals += count;
        decoded_locals.push((count, type_of));
    }
    if num_locals > 0 {
        let mut local_types = Vec::with_capacity(num_locals as usize);
        local_types.extend_from_slice(parameters);
        for (count, type_of) in decoded_locals {
            for _ in 0..count {
                local_types.push(type_of);
            }
        }
        decls.local_types = Some(local_types);
    }
    decls.encoded_size = total_length as u32;
    decls.num_locals = num_locals;
    Ok(())
}

/// Обёртка без валидации (перегрузка DecodeLocalDecls с NoValidationTag).
///
/// Вход: возможности, структура и тело. Выход: Ok или ошибка.
/// Зависимости: [`decode_local_decls`] с пустой сигнатурой и без модуля.
/// Побочные эффекты: заполняет `decls`.
pub fn decode_local_decls_without_validation(
    enabled: WasmEnabledFeatures,
    decls: &mut BodyLocalDecls,
    body: &[u8],
) -> Result<(), LocalDeclsError> {
    decode_local_decls(
        enabled,
        decls,
        None,
        &[],
        body,
        ValueTypeReaderOptions {
            validate: false,
            ..ValueTypeReaderOptions::default()
        },
    )
}

/// Обёртка полной валидации для тестов
/// (ValidateAndDecodeLocalDeclsForTesting эталона).
///
/// Вход: возможности, структура, модуль и тело. Выход: Ok или ошибка.
/// Зависимости: [`decode_local_decls`] с пустой сигнатурой и валидацией.
/// Побочные эффекты: заполняет `decls`.
pub fn validate_and_decode_local_decls_for_testing(
    enabled: WasmEnabledFeatures,
    decls: &mut BodyLocalDecls,
    module: &WasmModule,
    body: &[u8],
) -> Result<(), LocalDeclsError> {
    decode_local_decls(
        enabled,
        decls,
        Some(module),
        &[],
        body,
        ValueTypeReaderOptions::default(),
    )
}

#[cfg(test)]
mod tests {
    use super::super::wasm_constants::{
        K_EXN_REF_CODE, K_F64_CODE, K_I32_CODE, K_I64_CODE, K_REF_NULL_CODE, K_VOID_CODE,
    };
    use super::super::wasm_feature_sets::all_enabled_features;
    use super::super::wasm_function_body_decoder::*;
    use super::super::wasm_function_signature::FunctionSignature;
    use super::super::wasm_leb_helper::write_u32v;
    use super::super::wasm_limits::K_V8_MAX_WASM_FUNCTION_LOCALS;
    use super::super::wasm_module::WasmModule;
    use super::super::wasm_module_primitives::K_NO_SUPER_TYPE;
    use super::super::wasm_type_definition::TypeDefinition;
    use super::super::wasm_value_type::{NumericKind, SharedFlag, ValueType};
    use super::super::wasm_value_type_reader::{ValueTypeReadError, ValueTypeReaderOptions};

    /// Опции без валидации (как DecodeLocalDecls-обёртка эталона).
    fn no_validation() -> ValueTypeReaderOptions {
        ValueTypeReaderOptions {
            validate: false,
            ..ValueTypeReaderOptions::default()
        }
    }

    /// i32-тип для ожиданий.
    fn i32_type() -> ValueType {
        ValueType::primitive(NumericKind::K_I32)
    }

    /// i64-тип для ожиданий.
    fn i64_type() -> ValueType {
        ValueType::primitive(NumericKind::K_I64)
    }

    /// f32-тип для ожиданий.
    fn f32_type() -> ValueType {
        ValueType::primitive(NumericKind::K_F32)
    }

    /// f64-тип для ожиданий.
    fn f64_type() -> ValueType {
        ValueType::primitive(NumericKind::K_F64)
    }

    /// Нулевое число объявлений: encoded_size, параметры и их число.
    #[test]
    fn decodes_no_entries() {
        let mut decls = BodyLocalDecls::default();
        decode_local_decls(
            all_enabled_features(),
            &mut decls,
            None,
            &[i32_type(), i64_type()],
            &[0],
            no_validation(),
        )
        .unwrap();
        assert_eq!(decls.encoded_size, 1);
        assert_eq!(decls.num_locals, 2);
        assert_eq!(decls.local_types, Some(vec![i32_type(), i64_type()]));
    }

    /// Несколько групп локальных после параметров.
    #[test]
    fn decodes_entries_with_parameters() {
        let mut decls = BodyLocalDecls::default();
        decode_local_decls(
            all_enabled_features(),
            &mut decls,
            None,
            &[f32_type()],
            &[2, 1, K_I64_CODE, 2, K_F64_CODE],
            no_validation(),
        )
        .unwrap();
        assert_eq!(decls.encoded_size, 5);
        assert_eq!(decls.num_locals, 4);
        assert_eq!(
            decls.local_types,
            Some(vec![f32_type(), i64_type(), f64_type(), f64_type()])
        );
    }

    /// Число групп больше половины оставшихся байтов отклоняется заранее.
    #[test]
    fn rejects_big_entries_count() {
        let mut decls = BodyLocalDecls {
            encoded_size: 7,
            ..BodyLocalDecls::default()
        };
        let error = decode_local_decls(
            all_enabled_features(),
            &mut decls,
            None,
            &[],
            &[2],
            no_validation(),
        )
        .unwrap_err();
        assert_eq!(error, LocalDeclsError::LocalDeclsCountTooBig);
        assert_eq!(decls.encoded_size, 0);
        assert_eq!(decls.local_types, None);
    }

    /// Число локальных сверх предела V8 отклоняется.
    #[test]
    fn rejects_too_many_locals() {
        let mut body = vec![1];
        write_u32v(&mut body, K_V8_MAX_WASM_FUNCTION_LOCALS as u32 + 1);
        body.push(K_I32_CODE);
        let mut decls = BodyLocalDecls::default();
        let error = decode_local_decls(
            all_enabled_features(),
            &mut decls,
            None,
            &[],
            &body,
            no_validation(),
        )
        .unwrap_err();
        assert_eq!(error, LocalDeclsError::LocalCountTooLarge);
    }

    /// Неверный count-LEB группы даёт InvalidLocalCount.
    #[test]
    fn rejects_invalid_local_count() {
        let mut decls = BodyLocalDecls::default();
        let error = decode_local_decls(
            all_enabled_features(),
            &mut decls,
            None,
            &[],
            &[1, 0x80],
            no_validation(),
        )
        .unwrap_err();
        assert_eq!(error, LocalDeclsError::InvalidLocalCount);
    }

    /// Пустое тело не содержит даже числа групп.
    #[test]
    fn rejects_empty_body() {
        let mut decls = BodyLocalDecls::default();
        let error = decode_local_decls(
            all_enabled_features(),
            &mut decls,
            None,
            &[],
            &[],
            no_validation(),
        )
        .unwrap_err();
        assert_eq!(error, LocalDeclsError::InvalidLocalDeclsCount);
    }

    /// Exnref-локаль читается и не требует индекса типа.
    #[test]
    fn decodes_exnref_local() {
        let module = WasmModule::new();
        let mut decls = BodyLocalDecls::default();
        decode_local_decls(
            all_enabled_features(),
            &mut decls,
            Some(&module),
            &[],
            &[1, 1, K_EXN_REF_CODE],
            ValueTypeReaderOptions::default(),
        )
        .unwrap();
        assert_eq!(decls.num_locals, 1);
        assert!(decls.local_types.unwrap()[0].is_non_nullable());
    }

    /// Неизвестный тип локальной отклоняется валидацией чтения.
    #[test]
    fn rejects_invalid_value_type() {
        let mut decls = BodyLocalDecls::default();
        let error = decode_local_decls(
            all_enabled_features(),
            &mut decls,
            Some(&WasmModule::new()),
            &[],
            &[1, 1, K_VOID_CODE],
            ValueTypeReaderOptions::default(),
        )
        .unwrap_err();
        assert_eq!(
            error,
            LocalDeclsError::ValueType(ValueTypeReadError::InvalidValueType(K_VOID_CODE))
        );
    }

    /// Индекс типа проверяется по модулю.
    #[test]
    fn validates_type_index_against_module() {
        let mut decls = BodyLocalDecls::default();
        let error = decode_local_decls(
            all_enabled_features(),
            &mut decls,
            Some(&WasmModule::new()),
            &[],
            &[1, 1, K_REF_NULL_CODE, 5],
            ValueTypeReaderOptions::default(),
        )
        .unwrap_err();
        assert_eq!(
            error,
            LocalDeclsError::ValueType(ValueTypeReadError::TypeIndexOutOfBounds(5))
        );
    }

    /// Без модуля при валидации декодирование отклоняется.
    #[test]
    fn rejects_missing_module() {
        let mut decls = BodyLocalDecls::default();
        let error = decode_local_decls(
            all_enabled_features(),
            &mut decls,
            None,
            &[],
            &[1, 1, K_I32_CODE],
            ValueTypeReaderOptions::default(),
        )
        .unwrap_err();
        assert_eq!(error, LocalDeclsError::MissingModule);
    }

    /// Populate переносит shared и вид ссылки из модуля.
    #[test]
    fn populates_local_type_from_module() {
        let mut module = WasmModule::new();
        module.add_type_for_testing(TypeDefinition::function(
            FunctionSignature::build(&[], &[]),
            K_NO_SUPER_TYPE,
            true,
            SharedFlag::Shared,
        ));
        let mut decls = BodyLocalDecls::default();
        decode_local_decls(
            all_enabled_features(),
            &mut decls,
            Some(&module),
            &[],
            &[1, 1, K_REF_NULL_CODE, 0],
            ValueTypeReaderOptions::default(),
        )
        .unwrap();
        let local = decls.local_types.unwrap()[0];
        assert_eq!(local.is_shared(), SharedFlag::Shared);
        assert_eq!(
            local.ref_type_kind(),
            super::super::wasm_value_type::RefTypeKind::Function
        );
    }

    /// Обёртки без валидации и для тестов делегируют в ядро.
    #[test]
    fn wrappers_delegate() {
        let mut decls = BodyLocalDecls::default();
        decode_local_decls_without_validation(
            all_enabled_features(),
            &mut decls,
            &[0],
        )
        .unwrap();
        assert_eq!(decls.encoded_size, 1);
        assert_eq!(decls.num_locals, 0);
        assert_eq!(decls.local_types, None);

        let module = WasmModule::new();
        let mut decls = BodyLocalDecls::default();
        validate_and_decode_local_decls_for_testing(
            all_enabled_features(),
            &mut decls,
            &module,
            &[0],
        )
        .unwrap();
        assert_eq!(decls.encoded_size, 1);
    }

    /// Заполненная структура нарушает DCHECK_NULL эталона.
    #[test]
    #[should_panic]
    fn rejects_non_empty_decls() {
        let mut decls = BodyLocalDecls {
            encoded_size: 0,
            num_locals: 0,
            local_types: Some(Vec::new()),
        };
        let _ = decode_local_decls(
            all_enabled_features(),
            &mut decls,
            None,
            &[],
            &[0],
            no_validation(),
        );
    }
}
