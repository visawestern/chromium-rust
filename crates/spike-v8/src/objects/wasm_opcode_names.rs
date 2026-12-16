//! Имена операций wasm (`FOREACH_CONTROL_OPCODE`, `FOREACH_MISC_OPCODE` из
//! `wasm-opcodes.h`) эталона R0.
//!
//! Вход: номер WasmOpcode.
//! Выход: имя операции, «unknown» для префиксов или «invalid opcode».
//! Зависимости: [`super::wasm_opcodes`].
//! Побочные эффекты: нет.
//! Покрыты управляющие и прочие операции; остальные подсписки операций
//! добавляются следующими слоями.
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

/// Имя операции по покрытым таблицам: «unknown» для префиксов,
/// «invalid opcode» для прочих неизвестных (как OpcodeName эталона).
pub fn opcode_name_of(opcode: u32) -> &'static str {
    if is_prefix_opcode(opcode) {
        return "unknown";
    }
    for table in [CONTROL_OPCODES, MISC_OPCODES] {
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
        for table in [CONTROL_OPCODES, MISC_OPCODES] {
            for entry in table {
                assert_eq!(opcode_name_of(entry.opcode), entry.name, "{:#x}", entry.opcode);
            }
        }
        assert_eq!(opcode_name_of(0x02), "block");
        assert_eq!(opcode_name_of(0x10), "call");
        assert_eq!(opcode_name_of(0x1b), "select");
    }

    /// Проверяет неизвестные и префиксные значения.
    #[test]
    fn unknown_and_prefix() {
        assert_eq!(opcode_name_of(0xFFFF), "invalid opcode");
        assert_eq!(opcode_name_of(0xfb), "unknown");
        assert_eq!(opcode_name_of(0xfd), "unknown");
    }
}
