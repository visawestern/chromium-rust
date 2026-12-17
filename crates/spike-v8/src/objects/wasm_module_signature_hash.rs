//! `WasmModule::signature_hash` (`wasm-module.cc`) эталона R0: хеш сигнатуры
//! функции по каноническому индексу.
//!
//! Вход: модуль, шов канонизатора и индекс функции.
//! Выход: хеш сигнатуры или недействительный хеш для отсутствующей функции.
//! Зависимости: [`super::wasm_module`], [`super::wasm_module_primitives`].
//! Побочные эффекты: нет.
//! TypeCanonicalizer моделируется трейтом-швом: его реализация остаётся
//! слою канонизации типов, а не агрегату модуля.
//! Безопасности: unsafe нет.

use super::wasm_module::WasmModule;
use super::wasm_module_primitives::CanonicalTypeIndex;

/// Недействительный хеш сигнатуры (kInvalidWasmSignatureHash эталона).
pub const K_INVALID_WASM_SIGNATURE_HASH: u64 = u64::MAX;

/// Шов к `TypeCanonicalizer::LookupFunctionSignature` эталона: реализация
/// живёт в слое канонизации типов, здесь нужен только хеш по каноническому
/// индексу.
pub trait FunctionSignatureHashLookup {
    /// Хеш канонической сигнатуры по её индексу.
    fn lookup_function_signature_hash(&self, index: CanonicalTypeIndex) -> u64;
}

impl WasmModule {
    /// Хеш сигнатуры функции (signature_hash эталона).
    ///
    /// Вход: шов канонизатора и индекс функции. Выход: хеш или
    /// [`K_INVALID_WASM_SIGNATURE_HASH`] для отсутствующей функции.
    /// Зависимости: [`WasmModule::canonical_sig_id`],
    /// [`FunctionSignatureHashLookup`]. Побочных эффектов нет.
    pub fn signature_hash_of(
        &self,
        canonicalizer: &impl FunctionSignatureHashLookup,
        function_index: u32,
    ) -> u64 {
        if function_index as usize >= self.functions.len() {
            return K_INVALID_WASM_SIGNATURE_HASH;
        }
        let canonical_type_id =
            self.canonical_sig_id(self.functions[function_index as usize].sig_index);
        canonicalizer.lookup_function_signature_hash(canonical_type_id)
    }
}

#[cfg(test)]
mod tests {
    use super::super::wasm_function_signature::FunctionSignature;
    use super::super::wasm_module::WasmModule;
    use super::super::wasm_module_entities::WasmFunction;
    use super::super::wasm_module_primitives::{
        CanonicalTypeIndex, ModuleTypeIndex, K_NO_SUPER_TYPE,
    };
    use super::super::wasm_module_signature_hash::*;
    use super::super::wasm_type_definition::TypeDefinition;
    use super::super::wasm_value_type::SharedFlag;

    /// Шов канонизатора: проверяет индекс и возвращает фиксированный хеш.
    struct FixedHash {
        expected: CanonicalTypeIndex,
        hash: u64,
    }

    impl FunctionSignatureHashLookup for FixedHash {
        /// Сверяет канонический индекс и возвращает хеш.
        fn lookup_function_signature_hash(&self, index: CanonicalTypeIndex) -> u64 {
            assert_eq!(index, self.expected);
            self.hash
        }
    }

    /// signature_hash: хеш существующей функции и недействительный иначе.
    #[test]
    fn signature_hash_of_function() {
        let mut module = WasmModule::new();
        module.add_type_for_testing(TypeDefinition::function(
            FunctionSignature::build(&[], &[]),
            K_NO_SUPER_TYPE,
            false,
            SharedFlag::Unshared,
        ));
        module.isorecursive_canonical_type_ids[0] = CanonicalTypeIndex::from_index(7);
        module.functions.push(WasmFunction {
            sig_index: ModuleTypeIndex::from_index(0),
            ..WasmFunction::default_fields()
        });
        let lookup = FixedHash {
            expected: CanonicalTypeIndex::from_index(7),
            hash: 42,
        };
        assert_eq!(module.signature_hash_of(&lookup, 0), 42);
        assert_eq!(
            module.signature_hash_of(&lookup, 1),
            K_INVALID_WASM_SIGNATURE_HASH
        );
    }
}
