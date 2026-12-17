//! `wasm::ModuleWireBytes` (`wasm-module.h`) эталона R0: интерфейс к
//! хранилищу wire-байтов модуля.
//!
//! Вход: байты модуля или их диапазон.
//! Выход: срез байтов, длина, проверка границ, имена и байты функции.
//! Зависимости: [`super::wasm_module_primitives`],
//! [`super::wasm_module_entities`], [`super::wasm_module`].
//! Побочные эффекты: GetNameOrNull(int, module) при первом вызове разбирает
//! секцию имён и меняет ленивые имена модуля.
//! start()/end() эталона моделируются границами среза module_bytes; WasmName
//! моделируется байтовым срезом.
//! Безопасности: unsafe нет.

use super::wasm_module_entities::WasmFunction;
use super::wasm_module_primitives::WireBytesRef;

/// Обёртка над wire-байтами модуля (ModuleWireBytes эталона).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct ModuleWireBytes<'a> {
    module_bytes: &'a [u8],
}

impl<'a> ModuleWireBytes<'a> {
    /// Из байтов модуля.
    pub const fn new(module_bytes: &'a [u8]) -> Self {
        Self { module_bytes }
    }

    /// Из диапазона байтов [start, end) с DCHECK границ как assert.
    pub fn from_bounds(bytes: &'a [u8], start: usize, end: usize) -> Self {
        assert!(start <= end, "ModuleWireBytes: start не больше end");
        assert!(end <= bytes.len(), "ModuleWireBytes: конец в пределах");
        assert!(
            end - start <= i32::MAX as usize,
            "ModuleWireBytes: диапазон помещается в int"
        );
        Self {
            module_bytes: &bytes[start..end],
        }
    }

    /// Содержится ли ссылка в байтах модуля (BoundsCheck).
    pub fn bounds_check(&self, reference: WireBytesRef) -> bool {
        let size = self.module_bytes.len();
        let offset = reference.offset() as usize;
        let length = reference.length() as usize;
        offset <= size && length <= size - offset
    }

    /// Имя по ссылке: None для пустой ссылки (WasmName nullptr), иначе
    /// срез с DCHECK границ.
    pub fn get_name_or_null(&self, reference: WireBytesRef) -> Option<&'a [u8]> {
        if !reference.is_set() {
            return None;
        }
        assert!(
            self.bounds_check(reference),
            "ModuleWireBytes: ссылка в пределах"
        );
        Some(&self.module_bytes[reference.offset() as usize..reference.end_offset() as usize])
    }

    /// Имя функции по индексу (GetNameOrNull(int, module) эталона).
    ///
    /// Вход: индекс функции и модуль с ленивыми именами. Выход: срез имени
    /// или None. Зависимости: [`super::wasm_module::WasmModule`],
    /// [`super::wasm_lazily_generated_names::LazilyGeneratedNames`].
    /// Побочные эффекты: при первом вызове разбирает секцию имён, поэтому
    /// модуль принимается по `&mut` (в эталоне поле mutable под мьютексом).
    pub fn get_name_or_null_for_function(
        &self,
        func_index: u32,
        module: &mut super::wasm_module::WasmModule,
    ) -> Option<&'a [u8]> {
        let reference = module
            .lazily_generated_names
            .lookup_function_name(*self, func_index);
        self.get_name_or_null(reference)
    }

    /// Байты кода функции (GetFunctionBytes).
    pub fn get_function_bytes(&self, function: &WasmFunction) -> &'a [u8] {
        let code = function.code;
        assert!(
            (code.end_offset() as usize) <= self.module_bytes.len(),
            "ModuleWireBytes: код в пределах"
        );
        &self.module_bytes[code.offset() as usize..code.end_offset() as usize]
    }

    /// Байты модуля.
    pub const fn module_bytes(&self) -> &'a [u8] {
        self.module_bytes
    }

    /// Длина байтов модуля.
    pub const fn length(&self) -> usize {
        self.module_bytes.len()
    }
}

#[cfg(test)]
mod tests {
    use super::super::wasm_module_entities::WasmFunction;
    use super::super::wasm_module_primitives::WireBytesRef;
    use super::super::wasm_module_wire_bytes::*;

    /// Байты модуля для тестов.
    fn bytes() -> Vec<u8> {
        (0u8..20).collect()
    }

    /// Имя функции по индексу через ленивые имена модуля.
    #[test]
    fn function_name_from_module() {
        use super::super::wasm_module::WasmModule;
        let data = vec![0u8, 0x61, 0x73, 0x6d, 1, 0, 0, 0];
        let wire = ModuleWireBytes::new(&data);
        let mut module = WasmModule::new();
        // Первый поиск разбирает отсутствующую секцию имён.
        assert!(
            !module
                .lazily_generated_names
                .lookup_function_name(wire, 0)
                .is_set()
        );
        module
            .lazily_generated_names
            .add_for_testing(3, WireBytesRef::new(1, 3));
        assert_eq!(
            wire.get_name_or_null_for_function(3, &mut module),
            Some(&data[1..4])
        );
        assert_eq!(wire.get_name_or_null_for_function(4, &mut module), None);
    }

    /// Длина, границы и равенство по содержимому.
    #[test]
    fn length_and_equality() {
        let data = bytes();
        let wire = ModuleWireBytes::new(&data);
        assert_eq!(wire.length(), 20);
        assert_eq!(wire.module_bytes(), data.as_slice());
        assert_eq!(wire, ModuleWireBytes::new(&data));
        let other = [0u8; 20];
        assert_ne!(wire, ModuleWireBytes::new(&other));
        // Поддиапазон [4, 10).
        let sub = ModuleWireBytes::from_bounds(&data, 4, 10);
        assert_eq!(sub.module_bytes(), &data[4..10]);
        assert_eq!(sub.length(), 6);
    }

    /// Проверяет BoundsCheck.
    #[test]
    fn bounds_check() {
        let data = bytes();
        let wire = ModuleWireBytes::new(&data);
        assert!(wire.bounds_check(WireBytesRef::empty()));
        assert!(wire.bounds_check(WireBytesRef::new(5, 15)));
        assert!(!wire.bounds_check(WireBytesRef::new(5, 16)));
        assert!(!wire.bounds_check(WireBytesRef::new(21, 0)));
    }

    /// Проверяет GetNameOrNull: пустая ссылка, валидная и нарушение границ.
    #[test]
    fn names() {
        let data = bytes();
        let wire = ModuleWireBytes::new(&data);
        assert_eq!(wire.get_name_or_null(WireBytesRef::empty()), None);
        assert_eq!(
            wire.get_name_or_null(WireBytesRef::new(2, 3)),
            Some(&data[2..5])
        );
        let bad = std::panic::catch_unwind(|| {
            wire.get_name_or_null(WireBytesRef::new(19, 2))
        });
        assert!(bad.is_err());
    }

    /// Проверяет GetFunctionBytes по коду функции.
    #[test]
    fn function_bytes() {
        let data = bytes();
        let wire = ModuleWireBytes::new(&data);
        let function = WasmFunction {
            code: WireBytesRef::new(6, 4),
            ..WasmFunction::default_fields()
        };
        assert_eq!(wire.get_function_bytes(&function), &data[6..10]);
    }

    /// Проверяет DCHECK диапазона конструктора.
    #[test]
    #[should_panic]
    fn bad_bounds_panic() {
        let data = bytes();
        let _ = ModuleWireBytes::from_bounds(&data, 10, 4);
    }
}
