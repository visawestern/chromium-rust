//! `WasmEnabledFeatures`/`WasmDetectedFeatures` (`wasm-features.h`)
//! эталона R0: наборы wasm-возможностей.
//!
//! Вход: элементы возможностей.
//! Выход: битовые наборы и операции над ними.
//! Зависимости: [`crate::base::enum_set`].
//! Побочные эффекты: add/remove меняют набор.
//! Списки имён извлечены из feature-flags.h (14 WASM_FEATURE) и
//! FOREACH_WASM_NON_FLAG_FEATURE (21); хранилище обоих наборов u64
//! (в эталоне int для enabled).
//! Безопасности: unsafe нет.


use crate::base::enum_set::{EnumElement, EnumSet};

/// Объявляет перечисление wasm-возможностей с маской в u64.
macro_rules! wasm_feature_enum {
    ($name:ident { $( $variant:ident = $index:expr ),* $(,)? }) => {
        /// Возможность wasm.
        #[derive(Debug, Clone, Copy, PartialEq, Eq)]
        #[repr(u32)]
        pub enum $name {
            $(
                /// Вариант перечисления.
                $variant = $index,
            )*
        }

        impl EnumElement<u64> for $name {
            /// Маска элемента: бит по номеру.
            fn enum_mask(self) -> u64 {
                1 << (self as u32)
            }

            /// Числовой индекс элемента.
            fn enum_index(self) -> u32 {
                self as u32
            }
        }
    };
}

wasm_feature_enum!(WasmEnabledFeature {
    InstructionTracing = 0,
    Shared = 1,
    Fp16 = 2,
    MemoryControl = 3,
    Wasmfx = 4,
    CompilationHints = 5,
    GrowableStacks = 6,
    CompactImports = 7,
    Stringref = 8,
    ImportedStringsUtf8 = 9,
    AcquireRelease = 10,
    CustomDescriptors = 11,
    WideArithmetic = 12,
    LegacyEh = 13,
});

wasm_feature_enum!(WasmDetectedFeature {
    InstructionTracing = 0,
    Shared = 1,
    Fp16 = 2,
    MemoryControl = 3,
    Wasmfx = 4,
    CompilationHints = 5,
    GrowableStacks = 6,
    CompactImports = 7,
    Stringref = 8,
    ImportedStringsUtf8 = 9,
    AcquireRelease = 10,
    CustomDescriptors = 11,
    WideArithmetic = 12,
    LegacyEh = 13,
    SharedMemory = 14,
    Reftypes = 15,
    Simd = 16,
    Threads = 17,
    ReturnCall = 18,
    ExtendedConst = 19,
    RelaxedSimd = 20,
    Gc = 21,
    ImportedStrings = 22,
    TypedFuncref = 23,
    MultiMemory = 24,
    MultiValue = 25,
    Memory64 = 26,
    BulkMemory = 27,
    MutableGlobals = 28,
    NonTrappingFloatToInt = 29,
    SignExtensionOps = 30,
    Jspi = 31,
    Exnref = 32,
    BranchHinting = 33,
    GcAllocation = 34,
});

/// Набор включённых флаговых возможностей.
pub type WasmEnabledFeatures = EnumSet<WasmEnabledFeature, u64>;
/// Набор обнаруженных возможностей (флаговые и всегда включённые).
pub type WasmDetectedFeatures = EnumSet<WasmDetectedFeature, u64>;

/// Все флаговые возможности в порядке эталона.
pub const WASM_ENABLED_FEATURES: &[WasmEnabledFeature] = &[
    WasmEnabledFeature::InstructionTracing,
    WasmEnabledFeature::Shared,
    WasmEnabledFeature::Fp16,
    WasmEnabledFeature::MemoryControl,
    WasmEnabledFeature::Wasmfx,
    WasmEnabledFeature::CompilationHints,
    WasmEnabledFeature::GrowableStacks,
    WasmEnabledFeature::CompactImports,
    WasmEnabledFeature::Stringref,
    WasmEnabledFeature::ImportedStringsUtf8,
    WasmEnabledFeature::AcquireRelease,
    WasmEnabledFeature::CustomDescriptors,
    WasmEnabledFeature::WideArithmetic,
    WasmEnabledFeature::LegacyEh,
];

/// Возможности без флага (всегда включены) в порядке эталона.
pub const WASM_NON_FLAG_FEATURES: &[WasmDetectedFeature] = &[
    WasmDetectedFeature::SharedMemory,
    WasmDetectedFeature::Reftypes,
    WasmDetectedFeature::Simd,
    WasmDetectedFeature::Threads,
    WasmDetectedFeature::ReturnCall,
    WasmDetectedFeature::ExtendedConst,
    WasmDetectedFeature::RelaxedSimd,
    WasmDetectedFeature::Gc,
    WasmDetectedFeature::ImportedStrings,
    WasmDetectedFeature::TypedFuncref,
    WasmDetectedFeature::MultiMemory,
    WasmDetectedFeature::MultiValue,
    WasmDetectedFeature::Memory64,
    WasmDetectedFeature::BulkMemory,
    WasmDetectedFeature::MutableGlobals,
    WasmDetectedFeature::NonTrappingFloatToInt,
    WasmDetectedFeature::SignExtensionOps,
    WasmDetectedFeature::Jspi,
    WasmDetectedFeature::Exnref,
    WasmDetectedFeature::BranchHinting,
    WasmDetectedFeature::GcAllocation,
];

/// Имя флаговой возможности (name(WasmEnabledFeature) эталона).
pub const fn enabled_feature_name_of(feature: WasmEnabledFeature) -> &'static str {
    match feature {
        WasmEnabledFeature::InstructionTracing => "instruction_tracing",
        WasmEnabledFeature::Shared => "shared",
        WasmEnabledFeature::Fp16 => "fp16",
        WasmEnabledFeature::MemoryControl => "memory_control",
        WasmEnabledFeature::Wasmfx => "wasmfx",
        WasmEnabledFeature::CompilationHints => "compilation_hints",
        WasmEnabledFeature::GrowableStacks => "growable_stacks",
        WasmEnabledFeature::CompactImports => "compact_imports",
        WasmEnabledFeature::Stringref => "stringref",
        WasmEnabledFeature::ImportedStringsUtf8 => "imported_strings_utf8",
        WasmEnabledFeature::AcquireRelease => "acquire_release",
        WasmEnabledFeature::CustomDescriptors => "custom_descriptors",
        WasmEnabledFeature::WideArithmetic => "wide_arithmetic",
        WasmEnabledFeature::LegacyEh => "legacy_eh",
    }
}

/// Имя обнаруженной возможности (name(WasmDetectedFeature) эталона).
pub const fn detected_feature_name_of(feature: WasmDetectedFeature) -> &'static str {
    match feature {
        WasmDetectedFeature::InstructionTracing => "instruction_tracing",
        WasmDetectedFeature::Shared => "shared",
        WasmDetectedFeature::Fp16 => "fp16",
        WasmDetectedFeature::MemoryControl => "memory_control",
        WasmDetectedFeature::Wasmfx => "wasmfx",
        WasmDetectedFeature::CompilationHints => "compilation_hints",
        WasmDetectedFeature::GrowableStacks => "growable_stacks",
        WasmDetectedFeature::CompactImports => "compact_imports",
        WasmDetectedFeature::Stringref => "stringref",
        WasmDetectedFeature::ImportedStringsUtf8 => "imported_strings_utf8",
        WasmDetectedFeature::AcquireRelease => "acquire_release",
        WasmDetectedFeature::CustomDescriptors => "custom_descriptors",
        WasmDetectedFeature::WideArithmetic => "wide_arithmetic",
        WasmDetectedFeature::LegacyEh => "legacy_eh",
        WasmDetectedFeature::SharedMemory => "shared_memory",
        WasmDetectedFeature::Reftypes => "reftypes",
        WasmDetectedFeature::Simd => "simd",
        WasmDetectedFeature::Threads => "threads",
        WasmDetectedFeature::ReturnCall => "return_call",
        WasmDetectedFeature::ExtendedConst => "extended_const",
        WasmDetectedFeature::RelaxedSimd => "relaxed_simd",
        WasmDetectedFeature::Gc => "gc",
        WasmDetectedFeature::ImportedStrings => "imported_strings",
        WasmDetectedFeature::TypedFuncref => "typed_funcref",
        WasmDetectedFeature::MultiMemory => "multi_memory",
        WasmDetectedFeature::MultiValue => "multi_value",
        WasmDetectedFeature::Memory64 => "memory64",
        WasmDetectedFeature::BulkMemory => "bulk_memory",
        WasmDetectedFeature::MutableGlobals => "mutable_globals",
        WasmDetectedFeature::NonTrappingFloatToInt => "non_trapping_float_to_int",
        WasmDetectedFeature::SignExtensionOps => "sign_extension_ops",
        WasmDetectedFeature::Jspi => "jspi",
        WasmDetectedFeature::Exnref => "exnref",
        WasmDetectedFeature::BranchHinting => "branch_hinting",
        WasmDetectedFeature::GcAllocation => "gc_allocation",
    }
}

/// Все флаговые возможности (WasmEnabledFeatures::All эталона).
pub fn all_enabled_features() -> WasmEnabledFeatures {
    EnumSet::from_elements(WASM_ENABLED_FEATURES)
}

/// Пустой набор (None эталона).
pub fn none_enabled_features() -> WasmEnabledFeatures {
    EnumSet::new()
}

/// Пустой набор asm.js (ForAsmjs эталона).
pub fn for_asmjs_features() -> WasmEnabledFeatures {
    EnumSet::new()
}

#[cfg(test)]
mod tests {
    use super::super::wasm_feature_sets::*;
    use crate::base::enum_set::EnumSet;

    /// Проверяет множества включённых возможностей: All/None/ForAsmjs и
    /// операции EnumSet.
    #[test]
    fn enabled_sets() {
        assert_eq!(WASM_ENABLED_FEATURES.len(), 14);
        let all = all_enabled_features();
        for feature in WASM_ENABLED_FEATURES {
            assert!(all.contains(*feature), "{feature:?}");
        }
        assert_eq!(none_enabled_features().to_integral(), 0);
        assert_eq!(for_asmjs_features().to_integral(), 0);
        let mut set: WasmEnabledFeatures = EnumSet::new();
        set.add(WasmEnabledFeature::Wasmfx);
        assert!(set.contains(WasmEnabledFeature::Wasmfx));
        assert!(!set.contains(WasmEnabledFeature::LegacyEh));
    }

    /// Проверяет набор обнаруженных возможностей: добавление, наличие и
    /// удаление.
    #[test]
    fn detected_sets() {
        assert_eq!(WASM_NON_FLAG_FEATURES.len(), 21);
        let mut set: WasmDetectedFeatures = EnumSet::new();
        assert!(!set.contains(WasmDetectedFeature::Gc));
        set.add(WasmDetectedFeature::Gc);
        assert!(set.contains(WasmDetectedFeature::Gc));
        set.remove(WasmDetectedFeature::Gc);
        assert!(!set.contains(WasmDetectedFeature::Gc));
    }

    /// Проверяет имена возможностей: все непустые и уникальные.
    #[test]
    fn feature_names() {
        let enabled: Vec<&str> = WASM_ENABLED_FEATURES
            .iter()
            .map(|feature| enabled_feature_name_of(*feature))
            .collect();
        assert_eq!(enabled.len(), 14);
        assert_eq!(enabled[0], "instruction_tracing");
        assert_eq!(enabled[13], "legacy_eh");
        assert!(enabled.iter().all(|name| !name.is_empty()));
        let mut detected: Vec<&str> = WASM_NON_FLAG_FEATURES
            .iter()
            .map(|feature| detected_feature_name_of(*feature))
            .collect();
        assert_eq!(detected[0], "shared_memory");
        assert_eq!(detected[20], "gc_allocation");
        detected.extend(enabled);
        let unique: std::collections::BTreeSet<&str> = detected.iter().copied().collect();
        assert_eq!(unique.len(), detected.len());
        assert_eq!(detected.len(), 35);
    }

    /// Проверяет порядок индексов: 14 флаговых, затем 21 нефлаговая.
    #[test]
    fn feature_indices() {
        assert_eq!(WasmDetectedFeature::InstructionTracing as u32, 0);
        assert_eq!(WasmDetectedFeature::LegacyEh as u32, 13);
        assert_eq!(WasmDetectedFeature::SharedMemory as u32, 14);
        assert_eq!(WasmDetectedFeature::GcAllocation as u32, 34);
        assert_eq!(WasmEnabledFeature::InstructionTracing as u32, 0);
        assert_eq!(WasmEnabledFeature::LegacyEh as u32, 13);
    }
}
