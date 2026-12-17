//! Сигнатурная таблица wasm (`FOREACH_SIGNATURE` из `wasm-opcodes.h`)
//! эталона R0.
//!
//! Вход: имя сигнатуры.
//! Выход: типы и `FunctionSignature` по правилу void.
//! Зависимости: [`super::wasm_value_type`],
//! [`super::wasm_function_signature`].
//! Побочные эффекты: нет.
//! Покрыты не-SIMD (48 записей) и SIMD (11 записей) подсписки. Маппинг kWasm-имён:
//! числовые примитивы, anyref/eqref/funcref как nullable unshared,
//! kWasmVoid как sentinel void.
//! Безопасности: unsafe нет.


use super::wasm_function_signature::FunctionSignature;
use super::wasm_value_type::{GenericKind, Nullability, NumericKind, SharedFlag, ValueType};

/// Запись сигнатурной таблицы: имя и типы (первый элемент — возврат,
/// включая void).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct SignatureEntry {
    /// Имя сигнатуры (например i_ii).
    pub name: &'static str,
    /// Типы: возврат первым, затем параметры.
    pub types: &'static [ValueType],
}

/// Сигнатуры без SIMD (FOREACH_SIGNATURE; SIMD-подсписок остаётся
/// следующему слою).
pub const SIGNATURES: &[SignatureEntry] = &[
    SignatureEntry { name: "d_d", types: &[ValueType::primitive(NumericKind::K_F64), ValueType::primitive(NumericKind::K_F64)] },
    SignatureEntry { name: "d_dd", types: &[ValueType::primitive(NumericKind::K_F64), ValueType::primitive(NumericKind::K_F64), ValueType::primitive(NumericKind::K_F64)] },
    SignatureEntry { name: "d_f", types: &[ValueType::primitive(NumericKind::K_F64), ValueType::primitive(NumericKind::K_F32)] },
    SignatureEntry { name: "d_i", types: &[ValueType::primitive(NumericKind::K_F64), ValueType::primitive(NumericKind::K_I32)] },
    SignatureEntry { name: "d_id", types: &[ValueType::primitive(NumericKind::K_F64), ValueType::primitive(NumericKind::K_I32), ValueType::primitive(NumericKind::K_F64)] },
    SignatureEntry { name: "d_l", types: &[ValueType::primitive(NumericKind::K_F64), ValueType::primitive(NumericKind::K_I64)] },
    SignatureEntry { name: "f_d", types: &[ValueType::primitive(NumericKind::K_F32), ValueType::primitive(NumericKind::K_F64)] },
    SignatureEntry { name: "f_f", types: &[ValueType::primitive(NumericKind::K_F32), ValueType::primitive(NumericKind::K_F32)] },
    SignatureEntry { name: "f_ff", types: &[ValueType::primitive(NumericKind::K_F32), ValueType::primitive(NumericKind::K_F32), ValueType::primitive(NumericKind::K_F32)] },
    SignatureEntry { name: "f_i", types: &[ValueType::primitive(NumericKind::K_F32), ValueType::primitive(NumericKind::K_I32)] },
    SignatureEntry { name: "f_if", types: &[ValueType::primitive(NumericKind::K_F32), ValueType::primitive(NumericKind::K_I32), ValueType::primitive(NumericKind::K_F32)] },
    SignatureEntry { name: "f_l", types: &[ValueType::primitive(NumericKind::K_F32), ValueType::primitive(NumericKind::K_I64)] },
    SignatureEntry { name: "i_a", types: &[ValueType::primitive(NumericKind::K_I32), ValueType::generic(GenericKind::K_ANY, Nullability::Nullable, SharedFlag::Unshared)] },
    SignatureEntry { name: "i_ci", types: &[ValueType::primitive(NumericKind::K_I32), ValueType::generic(GenericKind::K_FUNC, Nullability::Nullable, SharedFlag::Unshared), ValueType::primitive(NumericKind::K_I32)] },
    SignatureEntry { name: "i_d", types: &[ValueType::primitive(NumericKind::K_I32), ValueType::primitive(NumericKind::K_F64)] },
    SignatureEntry { name: "i_dd", types: &[ValueType::primitive(NumericKind::K_I32), ValueType::primitive(NumericKind::K_F64), ValueType::primitive(NumericKind::K_F64)] },
    SignatureEntry { name: "i_f", types: &[ValueType::primitive(NumericKind::K_I32), ValueType::primitive(NumericKind::K_F32)] },
    SignatureEntry { name: "i_ff", types: &[ValueType::primitive(NumericKind::K_I32), ValueType::primitive(NumericKind::K_F32), ValueType::primitive(NumericKind::K_F32)] },
    SignatureEntry { name: "i_i", types: &[ValueType::primitive(NumericKind::K_I32), ValueType::primitive(NumericKind::K_I32)] },
    SignatureEntry { name: "i_ii", types: &[ValueType::primitive(NumericKind::K_I32), ValueType::primitive(NumericKind::K_I32), ValueType::primitive(NumericKind::K_I32)] },
    SignatureEntry { name: "i_iii", types: &[ValueType::primitive(NumericKind::K_I32), ValueType::primitive(NumericKind::K_I32), ValueType::primitive(NumericKind::K_I32), ValueType::primitive(NumericKind::K_I32)] },
    SignatureEntry { name: "i_iil", types: &[ValueType::primitive(NumericKind::K_I32), ValueType::primitive(NumericKind::K_I32), ValueType::primitive(NumericKind::K_I32), ValueType::primitive(NumericKind::K_I64)] },
    SignatureEntry { name: "i_ill", types: &[ValueType::primitive(NumericKind::K_I32), ValueType::primitive(NumericKind::K_I32), ValueType::primitive(NumericKind::K_I64), ValueType::primitive(NumericKind::K_I64)] },
    SignatureEntry { name: "i_l", types: &[ValueType::primitive(NumericKind::K_I32), ValueType::primitive(NumericKind::K_I64)] },
    SignatureEntry { name: "i_li", types: &[ValueType::primitive(NumericKind::K_I32), ValueType::primitive(NumericKind::K_I64), ValueType::primitive(NumericKind::K_I32)] },
    SignatureEntry { name: "i_lii", types: &[ValueType::primitive(NumericKind::K_I32), ValueType::primitive(NumericKind::K_I64), ValueType::primitive(NumericKind::K_I32), ValueType::primitive(NumericKind::K_I32)] },
    SignatureEntry { name: "i_lil", types: &[ValueType::primitive(NumericKind::K_I32), ValueType::primitive(NumericKind::K_I64), ValueType::primitive(NumericKind::K_I32), ValueType::primitive(NumericKind::K_I64)] },
    SignatureEntry { name: "i_lll", types: &[ValueType::primitive(NumericKind::K_I32), ValueType::primitive(NumericKind::K_I64), ValueType::primitive(NumericKind::K_I64), ValueType::primitive(NumericKind::K_I64)] },
    SignatureEntry { name: "i_ll", types: &[ValueType::primitive(NumericKind::K_I32), ValueType::primitive(NumericKind::K_I64), ValueType::primitive(NumericKind::K_I64)] },
    SignatureEntry { name: "i_qq", types: &[ValueType::primitive(NumericKind::K_I32), ValueType::generic(GenericKind::K_EQ, Nullability::Nullable, SharedFlag::Unshared), ValueType::generic(GenericKind::K_EQ, Nullability::Nullable, SharedFlag::Unshared)] },
    SignatureEntry { name: "i_v", types: &[ValueType::primitive(NumericKind::K_I32)] },
    SignatureEntry { name: "l_d", types: &[ValueType::primitive(NumericKind::K_I64), ValueType::primitive(NumericKind::K_F64)] },
    SignatureEntry { name: "l_f", types: &[ValueType::primitive(NumericKind::K_I64), ValueType::primitive(NumericKind::K_F32)] },
    SignatureEntry { name: "l_i", types: &[ValueType::primitive(NumericKind::K_I64), ValueType::primitive(NumericKind::K_I32)] },
    SignatureEntry { name: "l_il", types: &[ValueType::primitive(NumericKind::K_I64), ValueType::primitive(NumericKind::K_I32), ValueType::primitive(NumericKind::K_I64)] },
    SignatureEntry { name: "l_ill", types: &[ValueType::primitive(NumericKind::K_I64), ValueType::primitive(NumericKind::K_I32), ValueType::primitive(NumericKind::K_I64), ValueType::primitive(NumericKind::K_I64)] },
    SignatureEntry { name: "l_l", types: &[ValueType::primitive(NumericKind::K_I64), ValueType::primitive(NumericKind::K_I64)] },
    SignatureEntry { name: "l_ll", types: &[ValueType::primitive(NumericKind::K_I64), ValueType::primitive(NumericKind::K_I64), ValueType::primitive(NumericKind::K_I64)] },
    SignatureEntry { name: "l_lll", types: &[ValueType::primitive(NumericKind::K_I64), ValueType::primitive(NumericKind::K_I64), ValueType::primitive(NumericKind::K_I64), ValueType::primitive(NumericKind::K_I64)] },
    SignatureEntry { name: "v_id", types: &[ValueType::from_bits(GenericKind::K_VOID.raw()), ValueType::primitive(NumericKind::K_I32), ValueType::primitive(NumericKind::K_F64)] },
    SignatureEntry { name: "v_if", types: &[ValueType::from_bits(GenericKind::K_VOID.raw()), ValueType::primitive(NumericKind::K_I32), ValueType::primitive(NumericKind::K_F32)] },
    SignatureEntry { name: "v_i", types: &[ValueType::from_bits(GenericKind::K_VOID.raw()), ValueType::primitive(NumericKind::K_I32)] },
    SignatureEntry { name: "v_ii", types: &[ValueType::from_bits(GenericKind::K_VOID.raw()), ValueType::primitive(NumericKind::K_I32), ValueType::primitive(NumericKind::K_I32)] },
    SignatureEntry { name: "v_iii", types: &[ValueType::from_bits(GenericKind::K_VOID.raw()), ValueType::primitive(NumericKind::K_I32), ValueType::primitive(NumericKind::K_I32), ValueType::primitive(NumericKind::K_I32)] },
    SignatureEntry { name: "v_il", types: &[ValueType::from_bits(GenericKind::K_VOID.raw()), ValueType::primitive(NumericKind::K_I32), ValueType::primitive(NumericKind::K_I64)] },
    SignatureEntry { name: "v_li", types: &[ValueType::from_bits(GenericKind::K_VOID.raw()), ValueType::primitive(NumericKind::K_I64), ValueType::primitive(NumericKind::K_I32)] },
    SignatureEntry { name: "v_ll", types: &[ValueType::from_bits(GenericKind::K_VOID.raw()), ValueType::primitive(NumericKind::K_I64), ValueType::primitive(NumericKind::K_I64)] },
    SignatureEntry { name: "v_v", types: &[ValueType::from_bits(GenericKind::K_VOID.raw())] },
];

/// SIMD-сигнатуры (FOREACH_SIMD_SIGNATURE): v128 как числовой примитив.
pub const SIMD_SIGNATURES: &[SignatureEntry] = &[
    SignatureEntry { name: "s_s", types: &[ValueType::primitive(NumericKind::K_S128), ValueType::primitive(NumericKind::K_S128)] },
    SignatureEntry { name: "s_f", types: &[ValueType::primitive(NumericKind::K_S128), ValueType::primitive(NumericKind::K_F32)] },
    SignatureEntry { name: "s_d", types: &[ValueType::primitive(NumericKind::K_S128), ValueType::primitive(NumericKind::K_F64)] },
    SignatureEntry { name: "s_ss", types: &[ValueType::primitive(NumericKind::K_S128), ValueType::primitive(NumericKind::K_S128), ValueType::primitive(NumericKind::K_S128)] },
    SignatureEntry { name: "s_i", types: &[ValueType::primitive(NumericKind::K_S128), ValueType::primitive(NumericKind::K_I32)] },
    SignatureEntry { name: "s_l", types: &[ValueType::primitive(NumericKind::K_S128), ValueType::primitive(NumericKind::K_I64)] },
    SignatureEntry { name: "s_si", types: &[ValueType::primitive(NumericKind::K_S128), ValueType::primitive(NumericKind::K_S128), ValueType::primitive(NumericKind::K_I32)] },
    SignatureEntry { name: "i_s", types: &[ValueType::primitive(NumericKind::K_I32), ValueType::primitive(NumericKind::K_S128)] },
    SignatureEntry { name: "v_is", types: &[ValueType::from_bits(GenericKind::K_VOID.raw()), ValueType::primitive(NumericKind::K_I32), ValueType::primitive(NumericKind::K_S128)] },
    SignatureEntry { name: "s_sss", types: &[ValueType::primitive(NumericKind::K_S128), ValueType::primitive(NumericKind::K_S128), ValueType::primitive(NumericKind::K_S128), ValueType::primitive(NumericKind::K_S128)] },
    SignatureEntry { name: "s_is", types: &[ValueType::primitive(NumericKind::K_S128), ValueType::primitive(NumericKind::K_I32), ValueType::primitive(NumericKind::K_S128)] },
];

/// Сигнатура по имени из обеих таблиц (не-SIMD и SIMD).
pub fn signature_entry_of(name: &str) -> Option<&'static SignatureEntry> {
    SIGNATURES
        .iter()
        .chain(SIMD_SIGNATURES)
        .find(|entry| entry.name == name)
}

/// Строит FunctionSignature по записи: void-возврат даёт ноль возвратов,
/// иначе первый тип — возврат; число параметров всегда len − 1.
pub fn function_signature_of(entry: &SignatureEntry) -> FunctionSignature {
    let return_count = if entry.types[0].is_void() { 0 } else { 1 };
    let parameter_count = entry.types.len() - 1;
    let reps = if return_count == 0 {
        entry.types[1..].to_vec()
    } else {
        entry.types.to_vec()
    };
    FunctionSignature::new(return_count, parameter_count, reps)
}

#[cfg(test)]
mod tests {
    use super::super::wasm_signatures::*;
    use super::super::wasm_value_type::{NumericKind, ValueType};

    /// Находит запись по имени.
    fn entry(name: &str) -> &'static SignatureEntry {
        SIGNATURES
            .iter()
            .find(|entry| entry.name == name)
            .expect("сигнатура есть")
    }

    /// Проверяет число записей и уникальность имён.
    #[test]
    fn table_shape() {
        assert_eq!(SIGNATURES.len(), 48);
        for (index, entry) in SIGNATURES.iter().enumerate() {
            assert!(!entry.types.is_empty());
            assert!(!SIGNATURES[..index].iter().any(|other| other.name == entry.name));
        }
    }

    /// Проверяет правило void: v_v не имеет возвратов, i_ii имеет один
    /// возврат и два параметра.
    #[test]
    fn function_signatures() {
        let i_ii = function_signature_of(entry("i_ii"));
        assert_eq!(i_ii.return_count(), 1);
        assert_eq!(i_ii.parameter_count(), 2);
        assert_eq!(i_ii.returns(), &[ValueType::primitive(super::super::wasm_value_type::NumericKind::K_I32)]);
        assert_eq!(i_ii.get_param(0), i_ii.get_return(0));
        let v_v = function_signature_of(entry("v_v"));
        assert_eq!(v_v.return_count(), 0);
        assert_eq!(v_v.parameter_count(), 0);
        let i_d = function_signature_of(entry("i_d"));
        assert_eq!(
            i_d.get_param(0),
            ValueType::primitive(super::super::wasm_value_type::NumericKind::K_F64)
        );
    }

    /// Проверяет SIMD-сигнатуры: число, согласованность и s_s/v_is.
    #[test]
    fn simd_signatures() {
        assert_eq!(SIMD_SIGNATURES.len(), 11);
        for entry in SIGNATURES.iter().chain(SIMD_SIGNATURES) {
            let signature = function_signature_of(entry);
            assert_eq!(signature.parameter_count(), entry.types.len() - 1);
        }
        let s_s = function_signature_of(
            SIMD_SIGNATURES.iter().find(|entry| entry.name == "s_s").expect("s_s"),
        );
        assert_eq!(s_s.get_return(0), ValueType::primitive(NumericKind::K_S128));
        let v_is = function_signature_of(
            SIMD_SIGNATURES.iter().find(|entry| entry.name == "v_is").expect("v_is"),
        );
        assert_eq!(v_is.return_count(), 0);
        assert_eq!(v_is.parameter_count(), 2);
    }

    /// Проверяет, что все записи согласованы с правилом void, и ссылочный
    /// параметр anyref nullable.
    #[test]
    fn all_entries_consistent() {
        for entry in SIGNATURES {
            let signature = function_signature_of(entry);
            assert_eq!(signature.parameter_count(), entry.types.len() - 1);
            if entry.types[0].is_void() {
                assert_eq!(signature.return_count(), 0);
                assert_eq!(signature.all().len(), entry.types.len() - 1);
            } else {
                assert_eq!(signature.return_count(), 1);
                assert_eq!(signature.get_return(0), entry.types[0]);
                assert_eq!(signature.all().len(), entry.types.len());
            }
        }
        let i_a = function_signature_of(entry("i_a"));
        assert!(i_a.get_param(0).is_nullable());
    }
}
