//! Эмиссия байткода `WasmFunctionBuilder` (`wasm-module-builder.cc/.h`)
//! эталона R0: байты, LEB, опкоды с префиксами и immediate.
//!
//! Вход: буфер тела функции, опкод и immediate.
//! Выход: байты в буфере.
//! Зависимости: [`super::wasm_leb_helper`], [`super::wasm_opcodes`],
//! [`super::wasm_init_expr_opcodes`], [`super::wasm_module_builder_types`].
//! Побочные эффекты: дописывает байты в буфер.
//! ZoneBuffer моделируется `Vec<u8>`.
//! Безопасности: unsafe нет.

use super::wasm_init_expr_opcodes::{
    K_EXPR_F32_CONST, K_EXPR_F64_CONST, K_EXPR_I32_CONST, K_EXPR_I64_CONST,
};
use super::wasm_leb_helper::{write_i32v, write_i64v, write_u32v, write_u64v};
use super::wasm_module_builder_types::{write_heap_type, write_value_type};
use super::wasm_opcodes::K_SIMD_PREFIX;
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

    /// Однобайтовый Emit отклоняет большой опкод.
    #[test]
    #[should_panic]
    fn emit_big_opcode_panics() {
        let mut body = Vec::new();
        emit(&mut body, 0x100);
    }
}
