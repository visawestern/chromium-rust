//! Atomic-операции wasm (`FOREACH_ATOMIC_OPCODE` и
//! `FOREACH_ATOMIC_0_OPERAND_OPCODE` из `wasm-opcodes.h`) эталона R0.
//!
//! Вход: номер WasmOpcode.
//! Выход: имя atomic-операции.
//! Зависимости: нет.
//! Побочные эффекты: нет.
//! Таблица сгенерирована из эталонного заголовка; 95 уникальных номеров
//! 0xfeXX, включая операции atomic-GC (FOREACH_ATOMIC_GC_OPCODE).
//! Безопасности: unsafe нет.


/// Atomic-операции wasm с префиксом 0xfe (FOREACH_ATOMIC_OPCODE и
/// FOREACH_ATOMIC_0_OPERAND_OPCODE) как записи имени: номер и имя.
pub const ATOMIC_OPCODES: &[(u32, &str)] = &[
    (0xfe00, "memory.atomic.notify"),
    (0xfe01, "memory.atomic.wait32"),
    (0xfe02, "memory.atomic.wait64"),
    (0xfe10, "i32.atomic.load"),
    (0xfe11, "i64.atomic.load"),
    (0xfe12, "i32.atomic.load8_u"),
    (0xfe13, "i32.atomic.load16_u"),
    (0xfe14, "i64.atomic.load8_u"),
    (0xfe15, "i64.atomic.load16_u"),
    (0xfe16, "i64.atomic.load32_u"),
    (0xfe17, "i32.atomic.store"),
    (0xfe18, "i64.atomic.store"),
    (0xfe19, "i32.atomic.store8"),
    (0xfe1a, "i32.atomic.store16"),
    (0xfe1b, "i64.atomic.store8"),
    (0xfe1c, "i64.atomic.store16"),
    (0xfe1d, "i64.atomic.store32"),
    (0xfe1e, "i32.atomic.rmw.add"),
    (0xfe1f, "i64.atomic.rmw.add"),
    (0xfe20, "i32.atomic.rmw8.add_u"),
    (0xfe21, "i32.atomic.rmw16.add_u"),
    (0xfe22, "i64.atomic.rmw8.add_u"),
    (0xfe23, "i64.atomic.rmw16.add_u"),
    (0xfe24, "i64.atomic.rmw32.add_u"),
    (0xfe25, "i32.atomic.rmw.sub"),
    (0xfe26, "i64.atomic.rmw.sub"),
    (0xfe27, "i32.atomic.rmw8.sub_u"),
    (0xfe28, "i32.atomic.rmw16.sub_u"),
    (0xfe29, "i64.atomic.rmw8.sub_u"),
    (0xfe2a, "i64.atomic.rmw16.sub_u"),
    (0xfe2b, "i64.atomic.rmw32.sub_u"),
    (0xfe2c, "i32.atomic.rmw.and"),
    (0xfe2d, "i64.atomic.rmw.and"),
    (0xfe2e, "i32.atomic.rmw8.and_u"),
    (0xfe2f, "i32.atomic.rmw16.and_u"),
    (0xfe30, "i64.atomic.rmw8.and_u"),
    (0xfe31, "i64.atomic.rmw16.and_u"),
    (0xfe32, "i64.atomic.rmw32.and_u"),
    (0xfe33, "i32.atomic.rmw.or"),
    (0xfe34, "i64.atomic.rmw.or"),
    (0xfe35, "i32.atomic.rmw8.or_u"),
    (0xfe36, "i32.atomic.rmw16.or_u"),
    (0xfe37, "i64.atomic.rmw8.or_u"),
    (0xfe38, "i64.atomic.rmw16.or_u"),
    (0xfe39, "i64.atomic.rmw32.or_u"),
    (0xfe3a, "i32.atomic.rmw.xor"),
    (0xfe3b, "i64.atomic.rmw.xor"),
    (0xfe3c, "i32.atomic.rmw8.xor_u"),
    (0xfe3d, "i32.atomic.rmw16.xor_u"),
    (0xfe3e, "i64.atomic.rmw8.xor_u"),
    (0xfe3f, "i64.atomic.rmw16.xor_u"),
    (0xfe40, "i64.atomic.rmw32.xor_u"),
    (0xfe41, "i32.atomic.rmw.xchg"),
    (0xfe42, "i64.atomic.rmw.xchg"),
    (0xfe43, "i32.atomic.rmw8.xchg_u"),
    (0xfe44, "i32.atomic.rmw16.xchg_u"),
    (0xfe45, "i64.atomic.rmw8.xchg_u"),
    (0xfe46, "i64.atomic.rmw16.xchg_u"),
    (0xfe47, "i64.atomic.rmw32.xchg_u"),
    (0xfe48, "i32.atomic.rmw.cmpxchg"),
    (0xfe49, "i64.atomic.rmw.cmpxchg"),
    (0xfe4a, "i32.atomic.rmw8.cmpxchg_u"),
    (0xfe4b, "i32.atomic.rmw16.cmpxchg_u"),
    (0xfe4c, "i64.atomic.rmw8.cmpxchg_u"),
    (0xfe4d, "i64.atomic.rmw16.cmpxchg_u"),
    (0xfe4e, "i64.atomic.rmw32.cmpxchg_u"),
    (0xfe03, "atomic.fence"),
    (0xfe04, "pause"),
    (0xfe05, "struct.wait"),
    (0xfe06, "waitqueue.notify"),
    (0xfe07, "waitqueue.new"),
    (0xfe08, "array.wait"),
    (0xfe0f, "publish"),
    (0xfe5c, "struct.atomic.get"),
    (0xfe5d, "struct.atomic.get_s"),
    (0xfe5e, "struct.atomic.get_u"),
    (0xfe5f, "struct.atomic.set"),
    (0xfe60, "struct.atomic.rmw.add"),
    (0xfe61, "struct.atomic.rmw.sub"),
    (0xfe62, "struct.atomic.rmw.and"),
    (0xfe63, "struct.atomic.rmw.or"),
    (0xfe64, "struct.atomic.rmw.xor"),
    (0xfe65, "struct.atomic.rmw.xchg"),
    (0xfe66, "struct.atomic.rmw.cmpxchg"),
    (0xfe67, "array.atomic.get"),
    (0xfe68, "array.atomic.get_s"),
    (0xfe69, "array.atomic.get_u"),
    (0xfe6a, "array.atomic.set"),
    (0xfe6b, "array.atomic.rmw.add"),
    (0xfe6c, "array.atomic.rmw.sub"),
    (0xfe6d, "array.atomic.rmw.and"),
    (0xfe6e, "array.atomic.rmw.or"),
    (0xfe6f, "array.atomic.rmw.xor"),
    (0xfe70, "array.atomic.rmw.xchg"),
    (0xfe71, "array.atomic.rmw.cmpxchg"),
];

/// Имя atomic-операции по номеру.
pub fn atomic_opcode_name_of(opcode: u32) -> Option<&'static str> {
    ATOMIC_OPCODES
        .iter()
        .find(|(candidate, _)| *candidate == opcode)
        .map(|(_, name)| *name)
}

#[cfg(test)]
mod tests {
    use super::super::wasm_atomic_opcodes::*;

    /// Проверяет, что каждая atomic-операция находится по номеру.
    #[test]
    fn atomic_table_lookup() {
        assert_eq!(ATOMIC_OPCODES.len(), 95);
        for (opcode, name) in ATOMIC_OPCODES {
            assert_eq!(atomic_opcode_name_of(*opcode), Some(*name), "{opcode:#x}");
        }
        assert_eq!(atomic_opcode_name_of(0xfe00), Some("memory.atomic.notify"));
        assert_eq!(atomic_opcode_name_of(0xfe10), Some("i32.atomic.load"));
        // Atomic-GC операции входят в тот же префикс 0xfe.
        assert_eq!(atomic_opcode_name_of(0xfe04), Some("pause"));
        assert_eq!(atomic_opcode_name_of(0xfe5c), Some("struct.atomic.get"));
        assert_eq!(atomic_opcode_name_of(0xfd00), None);
        assert_eq!(atomic_opcode_name_of(0x00), None);
    }
}
