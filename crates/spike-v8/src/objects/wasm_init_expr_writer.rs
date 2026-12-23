//! `WriteInitializerExpressionWithoutEnd`/`WriteInitializerExpression`
//! (`wasm-module-builder.cc`) эталона R0: сериализация init-выражения.
//!
//! Вход: буфер и WasmInitExpr.
//! Выход: байты wasm-кодировки в буфере.
//! Зависимости: [`super::wasm_init_expr`], [`super::wasm_init_expr_opcodes`],
//! [`super::wasm_leb_helper`], [`super::wasm_heap_type`],
//! [`super::wasm_value_type_encoding`].
//! Побочные эффекты: дописывает байты в буфер.
//! ZoneBuffer моделируется `Vec<u8>`; f32/f64 пишутся little-endian как в wasm
//! binary (эталон пишет сырые биты памяти).
//! Безопасности: unsafe нет.

use super::wasm_heap_type::heap_type_code_of;
use super::wasm_init_expr::{InitExprOperator, WasmInitExpr};
use super::wasm_init_expr_opcodes::{
    from_init_expr_operator, K_EXPR_ARRAY_NEW_FIXED, K_EXPR_END, K_EXPR_F32_CONST,
    K_EXPR_F64_CONST, K_EXPR_GLOBAL_GET, K_EXPR_I32_CONST, K_EXPR_I64_CONST, K_EXPR_REF_FUNC,
    K_EXPR_REF_NULL, K_EXPR_S128_CONST, K_EXPR_STRING_CONST,
};
use super::wasm_leb_helper::{write_i32v, write_i64v, write_u32v};
use super::wasm_opcodes::{K_GC_PREFIX, K_SIMD_PREFIX};
use super::wasm_value_type::ValueType;
use super::wasm_value_type_encoding::encoding_needs_exact_of;

/// Пишет init-выражение без завершающего end
/// (WriteInitializerExpressionWithoutEnd эталона).
///
/// Вход: буфер и выражение. Выход: нет. Зависимости:
/// [`from_init_expr_operator`], LEB-писатели, декодер heap-типа.
/// Побочные эффекты: дописывает байты; паникует на нарушении DCHECK
/// префиксов эталона.
pub fn write_initializer_expression_without_end(buffer: &mut Vec<u8>, init: &WasmInitExpr) {
    match init.kind() {
        InitExprOperator::I32Const => {
            buffer.push(K_EXPR_I32_CONST as u8);
            write_i32v(buffer, init.immediate().i32_const());
        }
        InitExprOperator::I64Const => {
            buffer.push(K_EXPR_I64_CONST as u8);
            write_i64v(buffer, init.immediate().i64_const());
        }
        InitExprOperator::F32Const => {
            buffer.push(K_EXPR_F32_CONST as u8);
            buffer.extend_from_slice(&init.immediate().f32_const().to_le_bytes());
        }
        InitExprOperator::F64Const => {
            buffer.push(K_EXPR_F64_CONST as u8);
            buffer.extend_from_slice(&init.immediate().f64_const().to_le_bytes());
        }
        InitExprOperator::S128Const => {
            buffer.push(K_SIMD_PREFIX);
            buffer.push(K_EXPR_S128_CONST as u8);
            buffer.extend_from_slice(&init.immediate().s128_const());
        }
        InitExprOperator::I32Add
        | InitExprOperator::I32Sub
        | InitExprOperator::I32Mul
        | InitExprOperator::I64Add
        | InitExprOperator::I64Sub
        | InitExprOperator::I64Mul => {
            let operands = init.operands();
            write_initializer_expression_without_end(buffer, &operands[0]);
            write_initializer_expression_without_end(buffer, &operands[1]);
            buffer.push(from_init_expr_operator(init.kind()) as u8);
        }
        InitExprOperator::GlobalGet => {
            buffer.push(K_EXPR_GLOBAL_GET as u8);
            write_u32v(buffer, init.immediate().index());
        }
        InitExprOperator::RefNullConst => {
            buffer.push(K_EXPR_REF_NULL as u8);
            let heap = ValueType::from_bits(init.heap_type());
            if encoding_needs_exact_of(heap) {
                buffer.push(super::wasm_constants::K_EXACT_CODE);
            }
            write_i32v(buffer, heap_type_code_of(heap));
        }
        InitExprOperator::RefFuncConst => {
            buffer.push(K_EXPR_REF_FUNC as u8);
            write_u32v(buffer, init.immediate().index());
        }
        InitExprOperator::StructNew
        | InitExprOperator::StructNewDefault
        | InitExprOperator::StructNewDesc
        | InitExprOperator::StructNewDefaultDesc
        | InitExprOperator::ArrayNew
        | InitExprOperator::ArrayNewDefault => {
            for operand in init.operands() {
                write_initializer_expression_without_end(buffer, operand);
            }
            let opcode = from_init_expr_operator(init.kind());
            assert_eq!(
                opcode >> 8,
                u32::from(K_GC_PREFIX),
                "WriteInitializerExpression: GC-префикс"
            );
            assert_eq!(opcode & 0x80, 0, "WriteInitializerExpression: младший байт");
            buffer.push(K_GC_PREFIX);
            buffer.push(opcode as u8);
            write_u32v(buffer, init.immediate().index());
        }
        InitExprOperator::ArrayNewFixed => {
            assert_eq!(
                K_EXPR_ARRAY_NEW_FIXED >> 8,
                u32::from(K_GC_PREFIX),
                "ArrayNewFixed: GC-префикс"
            );
            assert_eq!(
                K_EXPR_ARRAY_NEW_FIXED & 0x80,
                0,
                "ArrayNewFixed: младший байт"
            );
            for operand in init.operands() {
                write_initializer_expression_without_end(buffer, operand);
            }
            buffer.push(K_GC_PREFIX);
            buffer.push(K_EXPR_ARRAY_NEW_FIXED as u8);
            write_u32v(buffer, init.immediate().index());
            write_u32v(buffer, init.operands().len() as u32);
        }
        InitExprOperator::RefI31
        | InitExprOperator::AnyConvertExtern
        | InitExprOperator::ExternConvertAny => {
            write_initializer_expression_without_end(buffer, &init.operands()[0]);
            let opcode = from_init_expr_operator(init.kind());
            assert_eq!(
                opcode >> 8,
                u32::from(K_GC_PREFIX),
                "WriteInitializerExpression: GC-префикс"
            );
            assert_eq!(opcode & 0x80, 0, "WriteInitializerExpression: младший байт");
            buffer.push(K_GC_PREFIX);
            buffer.push(opcode as u8);
        }
        InitExprOperator::StringConst => {
            buffer.push(K_GC_PREFIX);
            write_u32v(buffer, K_EXPR_STRING_CONST & 0xFF);
            write_u32v(buffer, init.immediate().index());
        }
    }
}

/// Пишет init-выражение с завершающим end (WriteInitializerExpression
/// эталона).
///
/// Вход: буфер и выражение. Выход: нет. Зависимости:
/// [`write_initializer_expression_without_end`].
/// Побочные эффекты: дописывает байты и end.
pub fn write_initializer_expression(buffer: &mut Vec<u8>, init: &WasmInitExpr) {
    write_initializer_expression_without_end(buffer, init);
    buffer.push(K_EXPR_END as u8);
}

#[cfg(test)]
mod tests {
    use super::super::wasm_canonical_value_type::CanonicalValueType;
    use super::super::wasm_init_expr::{InitExprOperator, WasmInitExpr};
    use super::super::wasm_module_primitives::CanonicalTypeIndex;
    use super::super::wasm_value_type::{Exactness, GenericKind, RefTypeKind, SharedFlag};
    use super::*;

    /// Числовые константы кодируются опкодом и immediate.
    #[test]
    fn numeric_constants() {
        let mut buffer = Vec::new();
        write_initializer_expression_without_end(&mut buffer, &WasmInitExpr::i32_const(7));
        assert_eq!(buffer, vec![0x41, 7]);

        let mut buffer = Vec::new();
        write_initializer_expression_without_end(&mut buffer, &WasmInitExpr::i64_const(-1));
        assert_eq!(buffer, vec![0x42, 0x7f]);

        let mut buffer = Vec::new();
        write_initializer_expression_without_end(&mut buffer, &WasmInitExpr::f32_const(1.5));
        let mut expected = vec![0x43];
        expected.extend_from_slice(&1.5f32.to_le_bytes());
        assert_eq!(buffer, expected);

        let mut buffer = Vec::new();
        write_initializer_expression_without_end(&mut buffer, &WasmInitExpr::f64_const(2.5));
        let mut expected = vec![0x44];
        expected.extend_from_slice(&2.5f64.to_le_bytes());
        assert_eq!(buffer, expected);

        let mut buffer = Vec::new();
        write_initializer_expression_without_end(&mut buffer, &WasmInitExpr::s128_const([1; 16]));
        assert_eq!(buffer, [vec![0xfd, 0x0c], vec![1; 16]].concat());
    }

    /// Бинарная операция пишет операнды и опкод, global.get — индекс.
    #[test]
    fn binops_and_global() {
        let sum = WasmInitExpr::binop(
            InitExprOperator::I32Add,
            WasmInitExpr::i32_const(1),
            WasmInitExpr::i32_const(2),
        );
        let mut buffer = Vec::new();
        write_initializer_expression_without_end(&mut buffer, &sum);
        assert_eq!(buffer, vec![0x41, 1, 0x41, 2, 0x6a]);

        let mut buffer = Vec::new();
        write_initializer_expression_without_end(&mut buffer, &WasmInitExpr::global_get(5));
        assert_eq!(buffer, vec![0x23, 5]);
    }

    /// Ref-константы: generic heap-тип и exact-индекс.
    #[test]
    fn reference_constants() {
        let mut buffer = Vec::new();
        write_initializer_expression_without_end(
            &mut buffer,
            &WasmInitExpr::ref_null_const(GenericKind::K_FUNC.raw()),
        );
        assert_eq!(buffer, vec![0xd0, 0x70]);

        let exact = CanonicalValueType::ref_(
            CanonicalTypeIndex::from_index(3),
            SharedFlag::Unshared,
            RefTypeKind::Struct,
        )
        .as_exact(Exactness::Exact)
        .value_type();
        let mut buffer = Vec::new();
        write_initializer_expression_without_end(
            &mut buffer,
            &WasmInitExpr::ref_null_const(exact.bits()),
        );
        assert_eq!(buffer, vec![0xd0, 0x62, 3]);

        let mut buffer = Vec::new();
        write_initializer_expression_without_end(&mut buffer, &WasmInitExpr::ref_func_const(9));
        assert_eq!(buffer, vec![0xd2, 9]);
    }

    /// GC-операции: struct.new, array.new_fixed, ref.i31 и string.const.
    #[test]
    fn gc_expressions() {
        let mut buffer = Vec::new();
        write_initializer_expression_without_end(
            &mut buffer,
            &WasmInitExpr::struct_new(5, vec![WasmInitExpr::i32_const(1)]),
        );
        assert_eq!(buffer, vec![0x41, 1, 0xfb, 0x00, 5]);

        let mut buffer = Vec::new();
        write_initializer_expression_without_end(
            &mut buffer,
            &WasmInitExpr::array_new_fixed(7, vec![WasmInitExpr::i32_const(1)]),
        );
        assert_eq!(buffer, vec![0x41, 1, 0xfb, 0x08, 7, 1]);

        let mut buffer = Vec::new();
        write_initializer_expression_without_end(
            &mut buffer,
            &WasmInitExpr::ref_i31(WasmInitExpr::i32_const(1)),
        );
        assert_eq!(buffer, vec![0x41, 1, 0xfb, 0x1c]);

        let mut buffer = Vec::new();
        write_initializer_expression_without_end(&mut buffer, &WasmInitExpr::string_const(11));
        assert_eq!(buffer, vec![0xfb, 0x82, 0x01, 11]);
    }

    /// Полная форма добавляет end.
    #[test]
    fn adds_end() {
        let mut buffer = Vec::new();
        write_initializer_expression(&mut buffer, &WasmInitExpr::i32_const(1));
        assert_eq!(buffer, vec![0x41, 1, 0x0b]);
    }
}
