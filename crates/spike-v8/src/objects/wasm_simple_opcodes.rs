//! Простые операции wasm (`FOREACH_SIMPLE_OPCODE` из `wasm-opcodes.h`)
//! эталона R0: extended const и non-const операции без префикса.
//!
//! Вход: номер WasmOpcode.
//! Выход: имя операции.
//! Зависимости: нет.
//! Побочные эффекты: нет.
//! Таблица сгенерирована из эталонного заголовка; 123 уникальных номера.
//! Безопасности: unsafe нет.


/// Простые операции wasm без префикса (FOREACH_SIMPLE_OPCODE: extended
/// const и non-const) как записи имени: номер и имя.
pub const SIMPLE_OPCODES: &[(u32, &str)] = &[
    (0x6a, "i32.add"),
    (0x6b, "i32.sub"),
    (0x6c, "i32.mul"),
    (0x7c, "i64.add"),
    (0x7d, "i64.sub"),
    (0x7e, "i64.mul"),
    (0x45, "i32.eqz"),
    (0x46, "i32.eq"),
    (0x47, "i32.ne"),
    (0x48, "i32.lt_s"),
    (0x49, "i32.lt_u"),
    (0x4a, "i32.gt_s"),
    (0x4b, "i32.gt_u"),
    (0x4c, "i32.le_s"),
    (0x4d, "i32.le_u"),
    (0x4e, "i32.ge_s"),
    (0x4f, "i32.ge_u"),
    (0x50, "i64.eqz"),
    (0x51, "i64.eq"),
    (0x52, "i64.ne"),
    (0x53, "i64.lt_s"),
    (0x54, "i64.lt_u"),
    (0x55, "i64.gt_s"),
    (0x56, "i64.gt_u"),
    (0x57, "i64.le_s"),
    (0x58, "i64.le_u"),
    (0x59, "i64.ge_s"),
    (0x5a, "i64.ge_u"),
    (0x5b, "f32.eq"),
    (0x5c, "f32.ne"),
    (0x5d, "f32.lt"),
    (0x5e, "f32.gt"),
    (0x5f, "f32.le"),
    (0x60, "f32.ge"),
    (0x61, "f64.eq"),
    (0x62, "f64.ne"),
    (0x63, "f64.lt"),
    (0x64, "f64.gt"),
    (0x65, "f64.le"),
    (0x66, "f64.ge"),
    (0x67, "i32.clz"),
    (0x68, "i32.ctz"),
    (0x69, "i32.popcnt"),
    (0x6d, "i32.div_s"),
    (0x6e, "i32.div_u"),
    (0x6f, "i32.rem_s"),
    (0x70, "i32.rem_u"),
    (0x71, "i32.and"),
    (0x72, "i32.or"),
    (0x73, "i32.xor"),
    (0x74, "i32.shl"),
    (0x75, "i32.shr_s"),
    (0x76, "i32.shr_u"),
    (0x77, "i32.rotl"),
    (0x78, "i32.rotr"),
    (0x79, "i64.clz"),
    (0x7a, "i64.ctz"),
    (0x7b, "i64.popcnt"),
    (0x7f, "i64.div_s"),
    (0x80, "i64.div_u"),
    (0x81, "i64.rem_s"),
    (0x82, "i64.rem_u"),
    (0x83, "i64.and"),
    (0x84, "i64.or"),
    (0x85, "i64.xor"),
    (0x86, "i64.shl"),
    (0x87, "i64.shr_s"),
    (0x88, "i64.shr_u"),
    (0x89, "i64.rotl"),
    (0x8a, "i64.rotr"),
    (0x8b, "f32.abs"),
    (0x8c, "f32.neg"),
    (0x8d, "f32.ceil"),
    (0x8e, "f32.floor"),
    (0x8f, "f32.trunc"),
    (0x90, "f32.nearest"),
    (0x91, "f32.sqrt"),
    (0x92, "f32.add"),
    (0x93, "f32.sub"),
    (0x94, "f32.mul"),
    (0x95, "f32.div"),
    (0x96, "f32.min"),
    (0x97, "f32.max"),
    (0x98, "f32.copysign"),
    (0x99, "f64.abs"),
    (0x9a, "f64.neg"),
    (0x9b, "f64.ceil"),
    (0x9c, "f64.floor"),
    (0x9d, "f64.trunc"),
    (0x9e, "f64.nearest"),
    (0x9f, "f64.sqrt"),
    (0xa0, "f64.add"),
    (0xa1, "f64.sub"),
    (0xa2, "f64.mul"),
    (0xa3, "f64.div"),
    (0xa4, "f64.min"),
    (0xa5, "f64.max"),
    (0xa6, "f64.copysign"),
    (0xa7, "i32.wrap_i64"),
    (0xa8, "i32.trunc_f32_s"),
    (0xa9, "i32.trunc_f32_u"),
    (0xaa, "i32.trunc_f64_s"),
    (0xab, "i32.trunc_f64_u"),
    (0xac, "i64.extend_i32_s"),
    (0xad, "i64.extend_i32_u"),
    (0xae, "i64.trunc_f32_s"),
    (0xaf, "i64.trunc_f32_u"),
    (0xb0, "i64.trunc_f64_s"),
    (0xb1, "i64.trunc_f64_u"),
    (0xb2, "f32.convert_i32_s"),
    (0xb3, "f32.convert_i32_u"),
    (0xb4, "f32.convert_i64_s"),
    (0xb5, "f32.convert_i64_u"),
    (0xb6, "f32.demote_f64"),
    (0xb7, "f64.convert_i32_s"),
    (0xb8, "f64.convert_i32_u"),
    (0xb9, "f64.convert_i64_s"),
    (0xba, "f64.convert_i64_u"),
    (0xbb, "f64.promote_f32"),
    (0xbc, "i32.reinterpret_f32"),
    (0xbd, "i64.reinterpret_f64"),
    (0xbe, "f32.reinterpret_i32"),
    (0xbf, "f64.reinterpret_i64"),
];

/// Имя простой операции по номеру.
pub fn simple_opcode_name_of(opcode: u32) -> Option<&'static str> {
    SIMPLE_OPCODES
        .iter()
        .find(|(candidate, _)| *candidate == opcode)
        .map(|(_, name)| *name)
}

#[cfg(test)]
mod tests {
    use super::super::wasm_simple_opcodes::*;

    /// Проверяет, что каждая простая операция находится по номеру.
    #[test]
    fn simple_table_lookup() {
        assert_eq!(SIMPLE_OPCODES.len(), 123);
        for (opcode, name) in SIMPLE_OPCODES {
            assert_eq!(simple_opcode_name_of(*opcode), Some(*name), "{opcode:#x}");
        }
        assert_eq!(simple_opcode_name_of(0x6a), Some("i32.add"));
        assert_eq!(simple_opcode_name_of(0xbd), Some("i64.reinterpret_f64"));
        assert_eq!(simple_opcode_name_of(0x00), None);
    }
}
