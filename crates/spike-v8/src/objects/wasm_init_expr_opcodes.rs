//! Коды опкодов init-выражений и `FromInitExprOperator`
//! (`wasm-opcodes.h`, `wasm-module-builder.cc`) эталона R0.
//!
//! Вход: оператор WasmInitExpr.
//! Выход: полный wasm-опкод (с префиксом для SIMD/GC).
//! Зависимости: [`super::wasm_init_expr`].
//! Побочные эффекты: нет.
//! Числа взяты из FOREACH_OPCODE/FOREACH_SIMD_CONST_OPCODE/FOREACH_GC_OPCODE.
//! Безопасности: unsafe нет.

use super::wasm_init_expr::InitExprOperator;

/// global.get.
pub const K_EXPR_GLOBAL_GET: u32 = 0x23;
/// i32.const.
pub const K_EXPR_I32_CONST: u32 = 0x41;
/// i64.const.
pub const K_EXPR_I64_CONST: u32 = 0x42;
/// f32.const.
pub const K_EXPR_F32_CONST: u32 = 0x43;
/// f64.const.
pub const K_EXPR_F64_CONST: u32 = 0x44;
/// v128.const (SIMD-префикс).
pub const K_EXPR_S128_CONST: u32 = 0xfd0c;
/// i32.add.
pub const K_EXPR_I32_ADD: u32 = 0x6a;
/// i32.sub.
pub const K_EXPR_I32_SUB: u32 = 0x6b;
/// i32.mul.
pub const K_EXPR_I32_MUL: u32 = 0x6c;
/// i64.add.
pub const K_EXPR_I64_ADD: u32 = 0x7c;
/// i64.sub.
pub const K_EXPR_I64_SUB: u32 = 0x7d;
/// i64.mul.
pub const K_EXPR_I64_MUL: u32 = 0x7e;
/// ref.null.
pub const K_EXPR_REF_NULL: u32 = 0xd0;
/// ref.func.
pub const K_EXPR_REF_FUNC: u32 = 0xd2;
/// struct.new (GC-префикс).
pub const K_EXPR_STRUCT_NEW: u32 = 0xfb00;
/// struct.new_default.
pub const K_EXPR_STRUCT_NEW_DEFAULT: u32 = 0xfb01;
/// struct.new_desc.
pub const K_EXPR_STRUCT_NEW_DESC: u32 = 0xfb20;
/// struct.new_default_desc.
pub const K_EXPR_STRUCT_NEW_DEFAULT_DESC: u32 = 0xfb21;
/// array.new.
pub const K_EXPR_ARRAY_NEW: u32 = 0xfb06;
/// array.new_default.
pub const K_EXPR_ARRAY_NEW_DEFAULT: u32 = 0xfb07;
/// array.new_fixed.
pub const K_EXPR_ARRAY_NEW_FIXED: u32 = 0xfb08;
/// ref.i31.
pub const K_EXPR_REF_I31: u32 = 0xfb1c;
/// string.const.
pub const K_EXPR_STRING_CONST: u32 = 0xfb82;
/// any.convert_extern.
pub const K_EXPR_ANY_CONVERT_EXTERN: u32 = 0xfb1a;
/// extern.convert_any.
pub const K_EXPR_EXTERN_CONVERT_ANY: u32 = 0xfb1b;
/// end.
pub const K_EXPR_END: u32 = 0x0b;

/// Оператор init-выражения → полный опкод (FromInitExprOperator эталона).
///
/// Вход: оператор. Выход: wasm-опкод. Зависимости: константы модуля.
/// Побочных эффектов нет (перечисление исчерпывающее).
pub fn from_init_expr_operator(operator: InitExprOperator) -> u32 {
    match operator {
        InitExprOperator::GlobalGet => K_EXPR_GLOBAL_GET,
        InitExprOperator::I32Const => K_EXPR_I32_CONST,
        InitExprOperator::I64Const => K_EXPR_I64_CONST,
        InitExprOperator::F32Const => K_EXPR_F32_CONST,
        InitExprOperator::F64Const => K_EXPR_F64_CONST,
        InitExprOperator::S128Const => K_EXPR_S128_CONST,
        InitExprOperator::I32Add => K_EXPR_I32_ADD,
        InitExprOperator::I32Sub => K_EXPR_I32_SUB,
        InitExprOperator::I32Mul => K_EXPR_I32_MUL,
        InitExprOperator::I64Add => K_EXPR_I64_ADD,
        InitExprOperator::I64Sub => K_EXPR_I64_SUB,
        InitExprOperator::I64Mul => K_EXPR_I64_MUL,
        InitExprOperator::RefNullConst => K_EXPR_REF_NULL,
        InitExprOperator::RefFuncConst => K_EXPR_REF_FUNC,
        InitExprOperator::StructNew => K_EXPR_STRUCT_NEW,
        InitExprOperator::StructNewDefault => K_EXPR_STRUCT_NEW_DEFAULT,
        InitExprOperator::StructNewDesc => K_EXPR_STRUCT_NEW_DESC,
        InitExprOperator::StructNewDefaultDesc => K_EXPR_STRUCT_NEW_DEFAULT_DESC,
        InitExprOperator::ArrayNew => K_EXPR_ARRAY_NEW,
        InitExprOperator::ArrayNewDefault => K_EXPR_ARRAY_NEW_DEFAULT,
        InitExprOperator::ArrayNewFixed => K_EXPR_ARRAY_NEW_FIXED,
        InitExprOperator::RefI31 => K_EXPR_REF_I31,
        InitExprOperator::StringConst => K_EXPR_STRING_CONST,
        InitExprOperator::AnyConvertExtern => K_EXPR_ANY_CONVERT_EXTERN,
        InitExprOperator::ExternConvertAny => K_EXPR_EXTERN_CONVERT_ANY,
    }
}

#[cfg(test)]
mod tests {
    use super::super::wasm_init_expr::InitExprOperator;
    use super::*;

    /// Каждый оператор даёт ожидаемый полный опкод.
    #[test]
    fn operator_codes() {
        let cases = [
            (InitExprOperator::GlobalGet, 0x23),
            (InitExprOperator::I32Const, 0x41),
            (InitExprOperator::I64Const, 0x42),
            (InitExprOperator::F32Const, 0x43),
            (InitExprOperator::F64Const, 0x44),
            (InitExprOperator::S128Const, 0xfd0c),
            (InitExprOperator::I32Add, 0x6a),
            (InitExprOperator::I32Sub, 0x6b),
            (InitExprOperator::I32Mul, 0x6c),
            (InitExprOperator::I64Add, 0x7c),
            (InitExprOperator::I64Sub, 0x7d),
            (InitExprOperator::I64Mul, 0x7e),
            (InitExprOperator::RefNullConst, 0xd0),
            (InitExprOperator::RefFuncConst, 0xd2),
            (InitExprOperator::StructNew, 0xfb00),
            (InitExprOperator::StructNewDefault, 0xfb01),
            (InitExprOperator::StructNewDesc, 0xfb20),
            (InitExprOperator::StructNewDefaultDesc, 0xfb21),
            (InitExprOperator::ArrayNew, 0xfb06),
            (InitExprOperator::ArrayNewDefault, 0xfb07),
            (InitExprOperator::ArrayNewFixed, 0xfb08),
            (InitExprOperator::RefI31, 0xfb1c),
            (InitExprOperator::StringConst, 0xfb82),
            (InitExprOperator::AnyConvertExtern, 0xfb1a),
            (InitExprOperator::ExternConvertAny, 0xfb1b),
        ];
        for (operator, code) in cases {
            assert_eq!(from_init_expr_operator(operator), code, "{operator:?}");
        }
        assert_eq!(K_EXPR_END, 0x0b);
    }
}
