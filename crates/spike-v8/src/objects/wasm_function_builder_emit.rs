//! Эмиссия байткода `WasmFunctionBuilder` (`wasm-module-builder.cc/.h`)
//! эталона R0: байты, LEB, опкоды с префиксами и immediate.
//!
//! Вход: буфер тела функции, опкод и immediate.
//! Выход: байты в буфере.
//! Зависимости: [`super::wasm_leb_helper`], [`super::wasm_opcodes`],
//! [`super::wasm_init_expr`], [`super::wasm_init_expr_opcodes`],
//! [`super::wasm_init_expr_writer`], [`super::wasm_module_builder_types`],
//! [`super::wasm_value_type`].
//! Побочные эффекты: дописывает байты в буфер.
//! ZoneBuffer моделируется `Vec<u8>`.
//! Безопасности: unsafe нет.

use super::wasm_init_expr_opcodes::{
    K_EXPR_F32_CONST, K_EXPR_F64_CONST, K_EXPR_I32_CONST, K_EXPR_I64_CONST,
};
use super::wasm_leb_helper::{write_i32v, write_i64v, write_u32v, write_u64v};
use super::wasm_module_builder_types::{write_heap_type, write_value_type};
use super::wasm_opcodes::{K_EXPR_LOCAL_GET, K_EXPR_LOCAL_SET, K_EXPR_LOCAL_TEE, K_SIMD_PREFIX};
use super::wasm_value_type::ValueType;

/// Пишет один байт (EmitByte эталона).
///
/// Вход: буфер и байт. Выход: нет. Побочные эффекты: дописывает байт.
pub fn emit_byte(body: &mut Vec<u8>, value: u8) {
    body.push(value);
}

/// Пишет знаковый LEB32 (EmitI32V эталона).
///
/// Вход: буфер и значение. Выход: нет. Побочные эффекты: дописывает LEB.
pub fn emit_i32v(body: &mut Vec<u8>, value: i32) {
    write_i32v(body, value);
}

/// Пишет беззнаковый LEB32 (EmitU32V эталона).
///
/// Вход: буфер и значение. Выход: нет. Побочные эффекты: дописывает LEB.
pub fn emit_u32v(body: &mut Vec<u8>, value: u32) {
    write_u32v(body, value);
}

/// Пишет беззнаковый LEB64 (EmitU64V эталона).
///
/// Вход: буфер и значение. Выход: нет. Побочные эффекты: дописывает LEB.
pub fn emit_u64v(body: &mut Vec<u8>, value: u64) {
    write_u64v(body, value);
}

/// Пишет однобайтовый опкод (Emit эталона).
///
/// Вход: буфер и wasm-опкод. Выход: нет. Побочные эффекты: дописывает байт;
/// паникует, если опкод больше 0xFF (DCHECK эталона).
pub fn emit(body: &mut Vec<u8>, opcode: u32) {
    assert!(opcode <= 0xFF, "Emit: опкод не больше 0xFF");
    body.push(opcode as u8);
}

/// Пишет префиксный опкод (EmitWithPrefix эталона).
///
/// Вход: буфер и wasm-опкод. Выход: нет. Зависимости:
/// [`K_SIMD_PREFIX`]. Побочные эффекты: дописывает префикс и LEB-хвост;
/// паникует при опкоде не больше 0xFF (DCHECK эталона) и неверном SIMD-префиксе.
pub fn emit_with_prefix(body: &mut Vec<u8>, opcode: u32) {
    assert!(opcode > 0xFF, "EmitWithPrefix: опкод больше 0xFF");
    if opcode > 0xFFFF {
        assert_eq!(
            u32::from(K_SIMD_PREFIX),
            opcode >> 12,
            "EmitWithPrefix: SIMD-префикс"
        );
        body.push(K_SIMD_PREFIX);
        write_u32v(body, opcode & 0xFFF);
    } else {
        body.push((opcode >> 8) as u8);
        write_u32v(body, opcode & 0xff);
    }
}

/// Пишет опкод и u8-immediate (EmitWithU8 эталона).
///
/// Вход: буфер, опкод и immediate. Выход: нет. Побочные эффекты:
/// дописывает два байта.
pub fn emit_with_u8(body: &mut Vec<u8>, opcode: u8, immediate: u8) {
    body.push(opcode);
    body.push(immediate);
}

/// Пишет опкод и два u8-immediate (EmitWithU8U8 эталона).
///
/// Вход: буфер, опкод и два immediate. Выход: нет. Побочные эффекты:
/// дописывает три байта.
pub fn emit_with_u8_u8(body: &mut Vec<u8>, opcode: u8, imm1: u8, imm2: u8) {
    body.push(opcode);
    body.push(imm1);
    body.push(imm2);
}

/// Пишет опкод и i32v-immediate (EmitWithI32V эталона).
///
/// Вход: буфер, опкод и immediate. Выход: нет. Побочные эффекты:
/// дописывает опкод и LEB.
pub fn emit_with_i32v(body: &mut Vec<u8>, opcode: u8, immediate: i32) {
    body.push(opcode);
    write_i32v(body, immediate);
}

/// Пишет опкод и u32v-immediate (EmitWithU32V эталона).
///
/// Вход: буфер, опкод и immediate. Выход: нет. Побочные эффекты:
/// дописывает опкод и LEB.
pub fn emit_with_u32v(body: &mut Vec<u8>, opcode: u8, immediate: u32) {
    body.push(opcode);
    write_u32v(body, immediate);
}

/// Пишет local.get (EmitGetLocal эталона).
///
/// Вход: буфер и индекс локального. Выход: нет. Зависимости:
/// [`emit_with_u32v`], [`K_EXPR_LOCAL_GET`]. Побочные эффекты:
/// дописывает опкод и LEB.
pub fn emit_get_local(body: &mut Vec<u8>, local_index: u32) {
    emit_with_u32v(body, K_EXPR_LOCAL_GET as u8, local_index);
}

/// Пишет local.set (EmitSetLocal эталона).
///
/// Вход: буфер и индекс локального. Выход: нет. Зависимости:
/// [`emit_with_u32v`], [`K_EXPR_LOCAL_SET`]. Побочные эффекты:
/// дописывает опкод и LEB.
pub fn emit_set_local(body: &mut Vec<u8>, local_index: u32) {
    emit_with_u32v(body, K_EXPR_LOCAL_SET as u8, local_index);
}

/// Пишет local.tee (EmitTeeLocal эталона).
///
/// Вход: буфер и индекс локального. Выход: нет. Зависимости:
/// [`emit_with_u32v`], [`K_EXPR_LOCAL_TEE`]. Побочные эффекты:
/// дописывает опкод и LEB.
pub fn emit_tee_local(body: &mut Vec<u8>, local_index: u32) {
    emit_with_u32v(body, K_EXPR_LOCAL_TEE as u8, local_index);
}

/// Пишет heap-тип (EmitHeapType эталона).
///
/// Вход: буфер и тип. Выход: нет. Зависимости: [`write_heap_type`].
/// Побочные эффекты: дописывает байты.
pub fn emit_heap_type(body: &mut Vec<u8>, type_of: ValueType) {
    write_heap_type(body, type_of);
}

/// Пишет value-тип (EmitValueType эталона).
///
/// Вход: буфер и тип. Выход: нет. Зависимости: [`write_value_type`].
/// Побочные эффекты: дописывает байты.
pub fn emit_value_type(body: &mut Vec<u8>, type_of: ValueType) {
    write_value_type(body, type_of);
}

/// Пишет i32.const (EmitI32Const эталона).
///
/// Вход: буфер и значение. Выход: нет. Побочные эффекты: дописывает опкод и
/// LEB.
pub fn emit_i32_const(body: &mut Vec<u8>, value: i32) {
    emit_with_i32v(body, K_EXPR_I32_CONST as u8, value);
}

/// Пишет i64.const (EmitI64Const эталона).
///
/// Вход: буфер и значение. Выход: нет. Побочные эффекты: дописывает опкод и
/// LEB.
pub fn emit_i64_const(body: &mut Vec<u8>, value: i64) {
    body.push(K_EXPR_I64_CONST as u8);
    write_i64v(body, value);
}

/// Пишет f32.const (EmitF32Const эталона).
///
/// Вход: буфер и значение. Выход: нет. Побочные эффекты: дописывает опкод и
/// little-endian биты.
pub fn emit_f32_const(body: &mut Vec<u8>, value: f32) {
    body.push(K_EXPR_F32_CONST as u8);
    body.extend_from_slice(&value.to_le_bytes());
}

/// Пишет f64.const (EmitF64Const эталона).
///
/// Вход: буфер и значение. Выход: нет. Побочные эффекты: дописывает опкод и
/// little-endian биты.
pub fn emit_f64_const(body: &mut Vec<u8>, value: f64) {
    body.push(K_EXPR_F64_CONST as u8);
    body.extend_from_slice(&value.to_le_bytes());
}

/// Дописывает готовый код (EmitCode эталона).
///
/// Вход: буфер и байты кода. Выход: нет. Побочные эффекты: дописывает байты.
pub fn emit_code(body: &mut Vec<u8>, code: &[u8]) {
    body.extend_from_slice(code);
}

/// Пишет init-выражение с end (EmitFromInitializerExpression эталона).
///
/// Вход: буфер и выражение. Выход: нет. Зависимости:
/// [`super::wasm_init_expr_writer::write_initializer_expression`].
/// Побочные эффекты: дописывает байты.
pub fn emit_from_initializer_expression(
    body: &mut Vec<u8>,
    init: &super::wasm_init_expr::WasmInitExpr,
) {
    super::wasm_init_expr_writer::write_initializer_expression(body, init);
}

/// Усекает код после позиции (DeleteCodeAfter эталона).
///
/// Вход: буфер и позиция. Выход: нет. Побочные эффекты: обрезает буфер;
/// паникует, если позиция больше длины (DCHECK эталона).
pub fn delete_code_after(body: &mut Vec<u8>, position: usize) {
    assert!(
        position <= body.len(),
        "DeleteCodeAfter: позиция в пределах"
    );
    body.truncate(position);
}

#[cfg(test)]
mod tests {
    use super::super::wasm_function_builder_emit::*;
    use super::super::wasm_value_type::{NumericKind, ValueType};

    /// Однобайтовые опкоды и immediate.
    #[test]
    fn emits_opcodes_with_immediates() {
        let mut body = Vec::new();
        emit(&mut body, 0x41);
        assert_eq!(body, vec![0x41]);

        let mut body = Vec::new();
        emit_with_u8(&mut body, 0x20, 5);
        assert_eq!(body, vec![0x20, 5]);

        let mut body = Vec::new();
        emit_with_u8_u8(&mut body, 0xfc, 1, 2);
        assert_eq!(body, vec![0xfc, 1, 2]);

        let mut body = Vec::new();
        emit_with_i32v(&mut body, 0x41, -1);
        assert_eq!(body, vec![0x41, 0x7f]);

        let mut body = Vec::new();
        emit_with_u32v(&mut body, 0x23, 300);
        assert_eq!(body, vec![0x23, 0xac, 0x02]);

        let mut body = Vec::new();
        emit_byte(&mut body, 0xAA);
        assert_eq!(body, vec![0xAA]);

        let mut body = Vec::new();
        emit_i32v(&mut body, -1);
        assert_eq!(body, vec![0x7F]);

        let mut body = Vec::new();
        emit_u32v(&mut body, 300);
        assert_eq!(body, vec![0xAC, 0x02]);

        let mut body = Vec::new();
        emit_u64v(&mut body, u64::MAX);
        let mut expected = vec![0xFF; 9];
        expected.push(0x01);
        assert_eq!(body, expected);

        let mut body = Vec::new();
        emit_heap_type(
            &mut body,
            ValueType::generic(
                super::super::wasm_value_type::GenericKind::K_FUNC,
                super::super::wasm_value_type::Nullability::Nullable,
                super::super::wasm_value_type::SharedFlag::Unshared,
            ),
        );
        assert_eq!(body, vec![0x70]);
    }

    /// Префиксные опкоды GC/двухбайтовые и SIMD-большие.
    #[test]
    fn emits_prefixed_opcodes() {
        let mut body = Vec::new();
        emit_with_prefix(&mut body, 0xfb00);
        assert_eq!(body, vec![0xfb, 0x00]);

        let mut body = Vec::new();
        emit_with_prefix(&mut body, 0xfd0c);
        assert_eq!(body, vec![0xfd, 0x0c]);

        let mut body = Vec::new();
        emit_with_prefix(&mut body, 0xfd123);
        assert_eq!(body, vec![0xfd, 0xa3, 0x02]);
    }

    /// Константы и типы.
    #[test]
    fn emits_constants_and_types() {
        let mut body = Vec::new();
        emit_i32_const(&mut body, 7);
        assert_eq!(body, vec![0x41, 7]);

        let mut body = Vec::new();
        emit_i64_const(&mut body, -1);
        assert_eq!(body, vec![0x42, 0x7f]);

        let mut body = Vec::new();
        emit_f32_const(&mut body, 1.5);
        let mut expected = vec![0x43];
        expected.extend_from_slice(&1.5f32.to_le_bytes());
        assert_eq!(body, expected);

        let mut body = Vec::new();
        emit_f64_const(&mut body, 2.5);
        let mut expected = vec![0x44];
        expected.extend_from_slice(&2.5f64.to_le_bytes());
        assert_eq!(body, expected);

        let mut body = Vec::new();
        emit_value_type(&mut body, ValueType::primitive(NumericKind::K_I32));
        assert_eq!(body, vec![0x7f]);
    }

    /// local.get/set/tee кодируются опкодом и LEB-индексом.
    #[test]
    fn emits_local_accessors() {
        let mut body = Vec::new();
        emit_get_local(&mut body, 1);
        emit_set_local(&mut body, 2);
        emit_tee_local(&mut body, 3);
        assert_eq!(body, vec![0x20, 1, 0x21, 2, 0x22, 3]);
    }

    /// Код, init-выражение и усечение тела.
    #[test]
    fn emits_code_and_initializer() {
        let mut body = Vec::new();
        emit_code(&mut body, &[1, 2]);
        assert_eq!(body, vec![1, 2]);
        emit_from_initializer_expression(
            &mut body,
            &super::super::wasm_init_expr::WasmInitExpr::i32_const(1),
        );
        assert_eq!(body, vec![1, 2, 0x41, 1, 0x0b]);
        delete_code_after(&mut body, 3);
        assert_eq!(body, vec![1, 2, 0x41]);
    }

    /// Усечение за пределами тела нарушает DCHECK.
    #[test]
    #[should_panic]
    fn delete_code_after_panics() {
        let mut body = vec![1];
        delete_code_after(&mut body, 2);
    }

    /// Неверный SIMD-префикс большого опкода нарушает DCHECK.
    #[test]
    #[should_panic]
    fn simd_prefix_panics() {
        let mut body = Vec::new();
        emit_with_prefix(&mut body, 0xfe123);
    }

    /// Однобайтовый Emit отклоняет большой опкод.
    #[test]
    #[should_panic]
    fn emit_big_opcode_panics() {
        let mut body = Vec::new();
        emit(&mut body, 0x100);
    }
}
