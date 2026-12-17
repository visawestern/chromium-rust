//! `WasmOpcodes::Signature`/`SignatureForAtomicOp` (`wasm-opcodes-inl.h`)
//! эталона R0: сигнатура по номеру операции.
//!
//! Вход: номер WasmOpcode и (для atomic) флаг memory64.
//! Выход: имя сигнатуры или готовая FunctionSignature.
//! Зависимости: [`super::wasm_opcode_signature_table`],
//! [`super::wasm_signatures`].
//! Побочные эффекты: нет.
//! В эталоне диспетчеризация идёт по кешированным таблицам сигнатур; здесь
//! по сгенерированной таблице номер→имя.
//! Безопасности: unsafe нет.


pub use super::wasm_opcode_signature_table::{OpcodeSignatureEntry, OPCODE_SIGNATURES};
use super::wasm_function_signature::FunctionSignature;
use super::wasm_signatures::{function_signature_of, signature_entry_of};

/// Имя сигнатуры операции по номеру (Signature эталона).
pub fn signature_name_of(opcode: u32) -> Option<&'static str> {
    OPCODE_SIGNATURES
        .iter()
        .find(|entry| entry.opcode == opcode)
        .map(|entry| entry.sig)
}

/// Имя сигнатуры atomic-операции с учётом memory64
/// (SignatureForAtomicOp эталона).
pub fn signature_name_for_atomic_op_of(
    opcode: u32,
    is_memory64: bool,
) -> Option<&'static str> {
    let entry = OPCODE_SIGNATURES.iter().find(|entry| entry.opcode == opcode)?;
    if is_memory64 {
        Some(entry.sig_memory64.unwrap_or(entry.sig))
    } else {
        Some(entry.sig)
    }
}

/// Готовая сигнатура операции по номеру.
pub fn signature_of(opcode: u32) -> Option<FunctionSignature> {
    let name = signature_name_of(opcode)?;
    let entry = signature_entry_of(name)?;
    Some(function_signature_of(entry))
}

#[cfg(test)]
mod tests {
    use super::super::wasm_opcode_signatures::*;
    use super::super::wasm_signatures::signature_entry_of;
    use super::super::wasm_value_type::{NumericKind, ValueType};

    /// Все записи таблицы имеют уникальные номера и известные имена сигнатур.
    #[test]
    fn table_is_consistent() {
        assert_eq!(OPCODE_SIGNATURES.len(), 500);
        for (index, entry) in OPCODE_SIGNATURES.iter().enumerate() {
            assert!(
                !OPCODE_SIGNATURES[..index]
                    .iter()
                    .any(|other| other.opcode == entry.opcode),
                "{:#x}",
                entry.opcode
            );
            assert!(signature_entry_of(entry.sig).is_some(), "{}", entry.sig);
            if let Some(memory64) = entry.sig_memory64 {
                assert!(signature_entry_of(memory64).is_some(), "{memory64}");
            }
        }
    }

    /// Проверяет сигнатуру по номеру операции и отсутствие.
    #[test]
    fn signature_by_opcode() {
        assert_eq!(signature_name_of(0x28), Some("i_i"));
        let signature = signature_of(0x28).expect("сигнатура");
        assert_eq!(signature.return_count(), 1);
        assert_eq!(signature.get_return(0), ValueType::primitive(NumericKind::K_I32));
        assert_eq!(signature.get_param(0), ValueType::primitive(NumericKind::K_I32));
        assert_eq!(signature_name_of(0xFFFF), None);
        assert_eq!(signature_of(0xFFFF), None);
    }

    /// Atomic с memory64 выбирает mem64-вариант сигнатуры.
    #[test]
    fn atomic_memory64() {
        // memory.atomic.notify: i_ii (mem32), i_li (mem64).
        assert_eq!(signature_name_for_atomic_op_of(0xfe00, false), Some("i_ii"));
        assert_eq!(signature_name_for_atomic_op_of(0xfe00, true), Some("i_li"));
        assert_eq!(signature_name_for_atomic_op_of(0xFFFF, false), None);
    }
}
