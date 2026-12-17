//! `wasm::CompilationEnv` (`compilation-environment.h`) эталона R0:
//! окружение компиляции с модулем и включёнными возможностями.
//!
//! Вход: ссылка на модуль и набор возможностей.
//! Выход: окружение с доступом к полям.
//! Зависимости: [`super::wasm_module`], [`super::wasm_feature_sets`].
//! Побочные эффекты: нет.
//! fast_api_data и module_coverage_data (shared_ptr данных кучи) остаются
//! вызывающему слою; ForModule через NativeModule не моделируется.
//! Безопасности: unsafe нет.


use super::wasm_feature_sets::WasmEnabledFeatures;
use super::wasm_module::WasmModule;

/// Окружение компиляции: декодированный модуль и включённые возможности.
#[derive(Debug, Clone, Copy)]
pub struct CompilationEnv<'a> {
    /// Статическое представление модуля.
    pub module: &'a WasmModule,
    /// Возможности, включённые для компиляции.
    pub enabled_features: WasmEnabledFeatures,
}

impl<'a> CompilationEnv<'a> {
    /// Создаёт окружение для модуля (часть ForModule эталона без
    /// NativeModule и shared-данных).
    pub const fn for_module(
        module: &'a WasmModule,
        enabled_features: WasmEnabledFeatures,
    ) -> Self {
        Self {
            module,
            enabled_features,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::super::wasm_compilation_env::*;
    use super::super::wasm_feature_sets::{none_enabled_features, WasmEnabledFeature};
    use super::super::wasm_module::WasmModule;

    /// Окружение несёт ссылку на модуль и набор возможностей.
    #[test]
    fn env_fields() {
        let module = WasmModule::new();
        let mut features = none_enabled_features();
        features.add(WasmEnabledFeature::Wasmfx);
        let env = CompilationEnv::for_module(&module, features);
        assert_eq!(env.module.start_function_index, -1);
        assert!(env.enabled_features.contains(WasmEnabledFeature::Wasmfx));
        assert!(!env.enabled_features.contains(WasmEnabledFeature::LegacyEh));
        let empty = CompilationEnv::for_module(&module, none_enabled_features());
        assert_eq!(empty.enabled_features.to_integral(), 0);
    }
}
