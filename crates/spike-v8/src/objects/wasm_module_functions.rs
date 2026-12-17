//! Функции поиска по модулю wasm (`wasm-module.cc`) эталона R0:
//! смещение функции, ближайшая и содержащая функция, глубина подтипизации.
//!
//! Вход: модуль и индекс функции/байтовое смещение/индекс типа.
//! Выход: индекс функции или смещение, −1 при отсутствии; глубина типа;
//! позиция исходника по функции и смещению.
//! Зависимости: [`super::wasm_module`],
//! [`super::wasm_module_primitives`].
//! Побочные эффекты: нет.
//! Бинарный поиск требует функций, упорядоченных по смещению кода (как в
//! декодированном модуле эталона).
//! Безопасности: unsafe нет.

use super::wasm_function_signature::FunctionSignature;
use super::wasm_module::WasmModule;
use super::wasm_module_primitives::ModuleTypeIndex;

/// Максимальная глубина подтипизации (kV8MaxRttSubtypingDepth).
pub const K_V8_MAX_RTT_SUBTYPING_DEPTH: u32 = 63;

/// Смещение кода функции или −1 (GetWasmFunctionOffset).
pub fn get_wasm_function_offset(module: &WasmModule, func_index: u32) -> i32 {
    let functions = &module.functions;
    if func_index as usize >= functions.len() {
        return -1;
    }
    assert!(
        i32::MAX as u32 >= functions[func_index as usize].code.offset(),
        "GetWasmFunctionOffset: смещение помещается в int"
    );
    functions[func_index as usize].code.offset() as i32
}

/// Позиция в исходнике (GetSourcePosition): смещение функции плюс смещение
/// внутри неё. Вход: модуль, индекс функции, смещение от начала функции.
/// Выход: модульное смещение; для несуществующей функции складывается с −1
/// (wrapping, как преобразование int в эталоне). Зависимости:
/// [`get_wasm_function_offset`]. Побочных эффектов нет.
pub fn get_source_position(module: &WasmModule, func_index: u32, byte_offset: u32) -> i32 {
    byte_offset.wrapping_add(get_wasm_function_offset(module, func_index) as u32) as i32
}

/// Ближайшая функция (последняя с смещением не больше данного) бинарным
/// поиском или −1 (GetNearestWasmFunction).
pub fn get_nearest_wasm_function(module: &WasmModule, byte_offset: u32) -> i32 {
    let functions = &module.functions;
    let mut left = 0i32;
    let mut right = functions.len() as i32;
    if right == 0 {
        return -1;
    }
    while right - left > 1 {
        let mid = left + (right - left) / 2;
        if functions[mid as usize].code.offset() <= byte_offset {
            left = mid;
        } else {
            right = mid;
        }
    }
    left
}

/// Функция, содержащая смещение, или −1 (GetContainingWasmFunction).
pub fn get_containing_wasm_function(module: &WasmModule, byte_offset: u32) -> i32 {
    let func_index = get_nearest_wasm_function(module, byte_offset);
    if func_index >= 0 {
        let function = &module.functions[func_index as usize];
        if byte_offset < function.code.offset() || byte_offset >= function.code.end_offset() {
            return -1;
        }
    }
    func_index
}

/// Глубина подтипизации типа из определения (GetSubtypingDepth).
pub fn get_subtyping_depth(module: &WasmModule, type_index: ModuleTypeIndex) -> i32 {
    assert!(
        (type_index.index() as usize) < module.types.len(),
        "GetSubtypingDepth: индекс в пределах"
    );
    let depth = module.types[type_index.index() as usize].subtyping_depth;
    assert!(
        u32::from(depth) <= K_V8_MAX_RTT_SUBTYPING_DEPTH,
        "GetSubtypingDepth: глубина не больше kV8MaxRttSubtypingDepth"
    );
    i32::from(depth)
}

/// Неиспользуемая сигнатура для проверки единообразия таблицы типов.
const _SIGNATURE_MARKER: Option<FunctionSignature> = None;

#[cfg(test)]
mod tests {
    use super::super::wasm_module_entities::WasmFunction;
    use super::super::wasm_module::WasmModule;
    use super::super::wasm_module_functions::*;
    use super::super::wasm_module_primitives::{ModuleTypeIndex, WireBytesRef};

    /// Функция с кодом [offset, offset+length).
    fn function(offset: u32, length: u32) -> WasmFunction {
        WasmFunction {
            code: WireBytesRef::new(offset, length),
            ..WasmFunction::default_fields()
        }
    }

    /// Модуль с тремя функциями по возрастанию смещений.
    fn module() -> WasmModule {
        let mut module = WasmModule::new();
        module.functions = vec![function(1, 10), function(16, 12), function(32, 8)];
        module
    }

    /// Смещение кода функции: индекс или −1.
    #[test]
    fn function_offsets() {
        let module = module();
        assert_eq!(get_wasm_function_offset(&module, 0), 1);
        assert_eq!(get_wasm_function_offset(&module, 1), 16);
        assert_eq!(get_wasm_function_offset(&module, 2), 32);
        assert_eq!(get_wasm_function_offset(&module, 3), -1);
    }

    /// Позиция в исходнике: смещение функции плюс смещение внутри неё.
    #[test]
    fn source_position() {
        let module = module();
        assert_eq!(get_source_position(&module, 0, 5), 6);
        assert_eq!(get_source_position(&module, 2, 1), 33);
        // Несуществующая функция даёт −1 в смещении (wrapping как в int).
        assert_eq!(get_source_position(&module, 3, 5), 4);
    }

    /// Ближайшая функция бинарным поиском.
    #[test]
    fn nearest_function() {
        let module = module();
        assert_eq!(get_nearest_wasm_function(&module, 1), 0);
        assert_eq!(get_nearest_wasm_function(&module, 15), 0);
        assert_eq!(get_nearest_wasm_function(&module, 16), 1);
        assert_eq!(get_nearest_wasm_function(&module, 31), 1);
        assert_eq!(get_nearest_wasm_function(&module, 40), 2);
        let empty = WasmModule::new();
        assert_eq!(get_nearest_wasm_function(&empty, 0), -1);
    }

    /// Функция, содержащая смещение: зазоры и границы дают −1.
    #[test]
    fn containing_function() {
        let module = module();
        assert_eq!(get_containing_wasm_function(&module, 0), -1);
        assert_eq!(get_containing_wasm_function(&module, 1), 0);
        assert_eq!(get_containing_wasm_function(&module, 9), 0);
        assert_eq!(get_containing_wasm_function(&module, 10), 0);
        assert_eq!(get_containing_wasm_function(&module, 11), -1);
        assert_eq!(get_containing_wasm_function(&module, 15), -1);
        assert_eq!(get_containing_wasm_function(&module, 16), 1);
        assert_eq!(get_containing_wasm_function(&module, 27), 1);
        assert_eq!(get_containing_wasm_function(&module, 28), -1);
        assert_eq!(get_containing_wasm_function(&module, 39), 2);
        assert_eq!(get_containing_wasm_function(&module, 40), -1);
    }

    /// Глубина подтипизации из определения типа.
    #[test]
    fn subtyping_depth() {
        use super::super::wasm_function_signature::FunctionSignature;
        use super::super::wasm_type_definition::TypeDefinition;
        use super::super::wasm_value_type::SharedFlag;
        let mut module = WasmModule::new();
        module.add_type_for_testing(TypeDefinition::function(
            FunctionSignature::new(0, 0, vec![]),
            super::super::wasm_module_primitives::K_NO_SUPER_TYPE,
            false,
            SharedFlag::Unshared,
        ));
        module.add_type_for_testing(TypeDefinition::function(
            FunctionSignature::new(0, 0, vec![]),
            ModuleTypeIndex::from_index(0),
            false,
            SharedFlag::Unshared,
        ));
        assert_eq!(get_subtyping_depth(&module, ModuleTypeIndex::from_index(0)), 0);
        assert_eq!(get_subtyping_depth(&module, ModuleTypeIndex::from_index(1)), 1);
        assert_eq!(K_V8_MAX_RTT_SUBTYPING_DEPTH, 63);
    }

    /// Граница типа в GetSubtypingDepth.
    #[test]
    #[should_panic]
    fn subtyping_depth_out_of_bounds_panics() {
        let module = WasmModule::new();
        let _ = get_subtyping_depth(&module, ModuleTypeIndex::from_index(0));
    }
}
