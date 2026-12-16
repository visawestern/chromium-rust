//! Имена операций wasm (`FOREACH_CONTROL_OPCODE`, `FOREACH_MISC_OPCODE` из
//! `wasm-opcodes.h`) эталона R0.
//!
//! Вход: номер WasmOpcode.
//! Выход: имя операции, «unknown» для префиксов или «invalid opcode».
//! Зависимости: [`super::wasm_opcodes`].
//! Побочные эффекты: нет.
//! Покрыты управляющие, прочие и операции памяти; остальные подсписки
//! операций добавляются следующими слоями.
//! Безопасности: unsafe нет.


use super::wasm_opcodes::is_prefix_opcode;

/// Запись таблицы имён операций: номер WasmOpcode и имя.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct OpcodeName {
    /// Номер WasmOpcode.
    pub opcode: u32,
    /// Имя операции.
    pub name: &'static str,
}

/// Управляющие операции (FOREACH_CONTROL_OPCODE).
pub const CONTROL_OPCODES: &[OpcodeName] = &[
    OpcodeName { opcode: 0x00, name: "unreachable" },
    OpcodeName { opcode: 0x01, name: "nop" },
    OpcodeName { opcode: 0x02, name: "block" },
    OpcodeName { opcode: 0x03, name: "loop" },
    OpcodeName { opcode: 0x04, name: "if" },
    OpcodeName { opcode: 0x05, name: "else" },
    OpcodeName { opcode: 0x06, name: "try" },
    OpcodeName { opcode: 0x07, name: "catch" },
    OpcodeName { opcode: 0x08, name: "throw" },
    OpcodeName { opcode: 0x09, name: "rethrow" },
    OpcodeName { opcode: 0x1f, name: "try_table" },
    OpcodeName { opcode: 0x0a, name: "throw_ref" },
    OpcodeName { opcode: 0x0b, name: "end" },
    OpcodeName { opcode: 0x0c, name: "br" },
    OpcodeName { opcode: 0x0d, name: "br_if" },
    OpcodeName { opcode: 0x0e, name: "br_table" },
    OpcodeName { opcode: 0x0f, name: "return" },
    OpcodeName { opcode: 0x18, name: "delegate" },
    OpcodeName { opcode: 0x19, name: "catch_all" },
    OpcodeName { opcode: 0xd5, name: "br_on_null" },
    OpcodeName { opcode: 0xd6, name: "br_on_non_null" },
    OpcodeName { opcode: 0x16, name: "nop_for_testing" },
];

/// Прочие операции: константы, локальные, глобальные, вызовы
/// (FOREACH_MISC_OPCODE).
pub const MISC_OPCODES: &[OpcodeName] = &[
    OpcodeName { opcode: 0x10, name: "call" },
    OpcodeName { opcode: 0x11, name: "call_indirect" },
    OpcodeName { opcode: 0x12, name: "return_call" },
    OpcodeName { opcode: 0x13, name: "return_call_indirect" },
    OpcodeName { opcode: 0x14, name: "call_ref" },
    OpcodeName { opcode: 0x15, name: "return_call_ref" },
    OpcodeName { opcode: 0x1a, name: "drop" },
    OpcodeName { opcode: 0x1b, name: "select" },
    OpcodeName { opcode: 0x1c, name: "select" },
    OpcodeName { opcode: 0x20, name: "local.get" },
    OpcodeName { opcode: 0x21, name: "local.set" },
    OpcodeName { opcode: 0x22, name: "local.tee" },
    OpcodeName { opcode: 0x23, name: "global.get" },
    OpcodeName { opcode: 0x24, name: "global.set" },
    OpcodeName { opcode: 0x25, name: "table.get" },
    OpcodeName { opcode: 0x26, name: "table.set" },
    OpcodeName { opcode: 0x41, name: "i32.const" },
    OpcodeName { opcode: 0x42, name: "i64.const" },
    OpcodeName { opcode: 0x43, name: "f32.const" },
    OpcodeName { opcode: 0x44, name: "f64.const" },
    OpcodeName { opcode: 0xd0, name: "ref.null" },
    OpcodeName { opcode: 0xd1, name: "ref.is_null" },
    OpcodeName { opcode: 0xd2, name: "ref.func" },
    OpcodeName { opcode: 0xd4, name: "ref.as_non_null" },
    OpcodeName { opcode: 0xd3, name: "ref.eq" },
];

/// Операции загрузки из памяти (FOREACH_LOAD_MEM_OPCODE).
pub const LOAD_MEM_OPCODES: &[OpcodeName] = &[
    OpcodeName { opcode: 0x28, name: "i32.load" },
    OpcodeName { opcode: 0x29, name: "i64.load" },
    OpcodeName { opcode: 0x2a, name: "f32.load" },
    OpcodeName { opcode: 0x2b, name: "f64.load" },
    OpcodeName { opcode: 0x2c, name: "i32.load8_s" },
    OpcodeName { opcode: 0x2d, name: "i32.load8_u" },
    OpcodeName { opcode: 0x2e, name: "i32.load16_s" },
    OpcodeName { opcode: 0x2f, name: "i32.load16_u" },
    OpcodeName { opcode: 0x30, name: "i64.load8_s" },
    OpcodeName { opcode: 0x31, name: "i64.load8_u" },
    OpcodeName { opcode: 0x32, name: "i64.load16_s" },
    OpcodeName { opcode: 0x33, name: "i64.load16_u" },
    OpcodeName { opcode: 0x34, name: "i64.load32_s" },
    OpcodeName { opcode: 0x35, name: "i64.load32_u" },
    OpcodeName { opcode: 0xfc30, name: "f32.load_f16" },
];

/// Операции записи в память (FOREACH_STORE_MEM_OPCODE).
pub const STORE_MEM_OPCODES: &[OpcodeName] = &[
    OpcodeName { opcode: 0x36, name: "i32.store" },
    OpcodeName { opcode: 0x37, name: "i64.store" },
    OpcodeName { opcode: 0x38, name: "f32.store" },
    OpcodeName { opcode: 0x39, name: "f64.store" },
    OpcodeName { opcode: 0x3a, name: "i32.store8" },
    OpcodeName { opcode: 0x3b, name: "i32.store16" },
    OpcodeName { opcode: 0x3c, name: "i64.store8" },
    OpcodeName { opcode: 0x3d, name: "i64.store16" },
    OpcodeName { opcode: 0x3e, name: "i64.store32" },
    OpcodeName { opcode: 0xfc31, name: "f32.store_f16" },
];

/// Прочие операции памяти (FOREACH_MISC_MEM_OPCODE).
pub const MISC_MEM_OPCODES: &[OpcodeName] = &[
    OpcodeName { opcode: 0x3f, name: "memory.size" },
    OpcodeName { opcode: 0x40, name: "memory.grow" },
];

/// Числовые и табличные операции с префиксом 0xfc (FOREACH_NUMERIC_OPCODE:
/// with-sig, wide, variadic).
pub const NUMERIC_OPCODES: &[OpcodeName] = &[
    OpcodeName { opcode: 0xfc00, name: "i32.trunc_sat_f32_s" },
    OpcodeName { opcode: 0xfc01, name: "i32.trunc_sat_f32_u" },
    OpcodeName { opcode: 0xfc02, name: "i32.trunc_sat_f64_s" },
    OpcodeName { opcode: 0xfc03, name: "i32.trunc_sat_f64_u" },
    OpcodeName { opcode: 0xfc04, name: "i64.trunc_sat_f32_s" },
    OpcodeName { opcode: 0xfc05, name: "i64.trunc_sat_f32_u" },
    OpcodeName { opcode: 0xfc06, name: "i64.trunc_sat_f64_s" },
    OpcodeName { opcode: 0xfc07, name: "i64.trunc_sat_f64_u" },
    OpcodeName { opcode: 0xfc09, name: "data.drop" },
    OpcodeName { opcode: 0xfc0c, name: "table.init" },
    OpcodeName { opcode: 0xfc0d, name: "elem.drop" },
    OpcodeName { opcode: 0xfc0e, name: "table.copy" },
    OpcodeName { opcode: 0xfc10, name: "table.size" },
    OpcodeName { opcode: 0xfc13, name: "i64.add128" },
    OpcodeName { opcode: 0xfc14, name: "i64.sub128" },
    OpcodeName { opcode: 0xfc15, name: "i64.mul_wide_s" },
    OpcodeName { opcode: 0xfc16, name: "i64.mul_wide_u" },
    OpcodeName { opcode: 0xfc08, name: "memory.init" },
    OpcodeName { opcode: 0xfc0a, name: "memory.copy" },
    OpcodeName { opcode: 0xfc0b, name: "memory.fill" },
    OpcodeName { opcode: 0xfc0f, name: "table.grow" },
    OpcodeName { opcode: 0xfc11, name: "table.fill" },
];

/// Операции расширения знака (FOREACH_SIGN_EXTENSION_OPCODE).
pub const SIGN_EXTENSION_OPCODES: &[OpcodeName] = &[
    OpcodeName { opcode: 0xc0, name: "i32.extend8_s" },
    OpcodeName { opcode: 0xc1, name: "i32.extend16_s" },
    OpcodeName { opcode: 0xc2, name: "i64.extend8_s" },
    OpcodeName { opcode: 0xc3, name: "i64.extend16_s" },
    OpcodeName { opcode: 0xc4, name: "i64.extend32_s" },
];

/// Имя операции по покрытым таблицам: «unknown» для префиксов,
/// «invalid opcode» для прочих неизвестных (как OpcodeName эталона).
pub fn opcode_name_of(opcode: u32) -> &'static str {
    if is_prefix_opcode(opcode) {
        return "unknown";
    }
    for table in [
        CONTROL_OPCODES,
        MISC_OPCODES,
        LOAD_MEM_OPCODES,
        STORE_MEM_OPCODES,
        MISC_MEM_OPCODES,
        NUMERIC_OPCODES,
        SIGN_EXTENSION_OPCODES,
    ] {
        for entry in table {
            if entry.opcode == opcode {
                return entry.name;
            }
        }
    }
    "invalid opcode"
}

#[cfg(test)]
mod tests {
    use super::super::wasm_opcode_names::*;

    /// Проверяет, что каждая запись таблиц находится по номеру.
    #[test]
    fn tables_lookup() {
        assert!(!CONTROL_OPCODES.is_empty());
        assert!(!MISC_OPCODES.is_empty());
        for table in [
            CONTROL_OPCODES,
            MISC_OPCODES,
            LOAD_MEM_OPCODES,
            STORE_MEM_OPCODES,
            MISC_MEM_OPCODES,
            NUMERIC_OPCODES,
            SIGN_EXTENSION_OPCODES,
        ] {
            for entry in table {
                assert_eq!(opcode_name_of(entry.opcode), entry.name, "{:#x}", entry.opcode);
            }
        }
        assert_eq!(opcode_name_of(0x02), "block");
        assert_eq!(opcode_name_of(0x10), "call");
        assert_eq!(opcode_name_of(0x1b), "select");
        assert_eq!(opcode_name_of(0x28), "i32.load");
        assert_eq!(opcode_name_of(0x36), "i32.store");
        assert_eq!(opcode_name_of(0xfc30), "f32.load_f16");
        assert_eq!(opcode_name_of(0x3f), "memory.size");
        assert_eq!(opcode_name_of(0x40), "memory.grow");
        assert_eq!(opcode_name_of(0xfc00), "i32.trunc_sat_f32_s");
        assert_eq!(opcode_name_of(0xfc08), "memory.init");
        assert_eq!(opcode_name_of(0xfc16), "i64.mul_wide_u");
        assert_eq!(opcode_name_of(0xc0), "i32.extend8_s");
    }

    /// Проверяет неизвестные и префиксные значения.
    #[test]
    fn unknown_and_prefix() {
        assert_eq!(opcode_name_of(0xFFFF), "invalid opcode");
        assert_eq!(opcode_name_of(0xfb), "unknown");
        assert_eq!(opcode_name_of(0xfd), "unknown");
    }
}
