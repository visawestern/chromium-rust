//! `wasm::LazilyGeneratedNames` (`wasm-module.h`/`.cc`) эталона R0:
//! ленивый разбор имён функций из секции имён.
//!
//! Вход: wire-байты модуля и индекс функции.
//! Выход: WireBytesRef имени (пустая ссылка при отсутствии).
//! Зависимости: [`super::wasm_function_names`],
//! [`super::wasm_adaptive_map`], [`super::wasm_module_wire_bytes`],
//! [`super::wasm_module_primitives`].
//! Побочные эффекты: первый поиск разбирает секцию имён.
//! Мьютекс эталона остаётся слою платформы; has_functions_ моделируется
//! отдельным флагом (карта может остаться в фазе инициализации, если
//! секции имён нет).
//! Безопасности: unsafe нет.


use super::wasm_adaptive_map::AdaptiveMap;
use super::wasm_function_names::decode_function_names;
use super::wasm_module_primitives::WireBytesRef;
use super::wasm_module_wire_bytes::ModuleWireBytes;

/// Лениво сгенерированные имена функций.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct LazilyGeneratedNames {
    has_functions: bool,
    function_names: AdaptiveMap<WireBytesRef>,
}

impl LazilyGeneratedNames {
    /// Пустая структура.
    pub fn new() -> Self {
        Self {
            has_functions: false,
            function_names: AdaptiveMap::new(),
        }
    }

    /// Имя функции: при первом вызове разбирает секцию имён из байтов
    /// модуля, затем берёт из карты; отсутствие даёт пустую ссылку.
    pub fn lookup_function_name(
        &mut self,
        wire_bytes: ModuleWireBytes<'_>,
        function_index: u32,
    ) -> WireBytesRef {
        if !self.has_functions {
            self.has_functions = true;
            decode_function_names(wire_bytes.module_bytes(), &mut self.function_names);
        }
        self.function_names
            .get(function_index)
            .copied()
            .unwrap_or_else(WireBytesRef::empty)
    }

    /// Есть ли имя функции (DCHECK, что имена уже разбирались).
    pub fn has(&self, function_index: u32) -> bool {
        assert!(self.has_functions, "LazilyGeneratedNames: имена разобраны");
        self.function_names.get(function_index).is_some()
    }

    /// Оценка памяти имён функций (EstimateCurrentMemoryConsumption
    /// эталона).
    pub fn estimate_current_memory_consumption_of(&self) -> usize {
        self.function_names.estimate_current_memory_consumption_of()
    }

    /// Добавляет имя для тестов (AddForTesting: Put в карту).
    pub fn add_for_testing(&mut self, function_index: u32, name: WireBytesRef) {
        self.function_names.put(function_index, name);
    }
}

#[cfg(test)]
mod tests {
    use super::super::wasm_lazily_generated_names::*;
    use super::super::wasm_module_primitives::WireBytesRef;
    use super::super::wasm_module_wire_bytes::ModuleWireBytes;

    /// Заголовок модуля.
    fn header() -> Vec<u8> {
        vec![0x00, 0x61, 0x73, 0x6d, 0x01, 0x00, 0x00, 0x00]
    }

    /// Кодирует u32 как LEB.
    fn leb32(mut value: u32) -> Vec<u8> {
        let mut out = Vec::new();
        while value >= 0x80 {
            out.push((value as u8 & 0x7f) | 0x80);
            value >>= 7;
        }
        out.push(value as u8);
        out
    }

    /// Модуль с секцией имён: имена функций [(3, "foo")].
    fn module_with_names() -> Vec<u8> {
        let mut names_payload = leb32(1);
        names_payload.extend(leb32(3));
        names_payload.extend(leb32(3));
        names_payload.extend_from_slice(b"foo");
        let mut subsection = vec![0x01];
        subsection.extend(leb32(names_payload.len() as u32));
        subsection.extend(names_payload);
        let mut section_payload = vec![0x04];
        section_payload.extend_from_slice(b"name");
        section_payload.extend(subsection);
        let mut module = header();
        module.push(0x00);
        module.extend(leb32(section_payload.len() as u32));
        module.extend(section_payload);
        module
    }

    /// Ленивый разбор: первый Lookup читает секцию имён, второй берёт из
    /// карты; отсутствующее имя даёт пустую ссылку.
    #[test]
    fn lookup_lazy() {
        let module = module_with_names();
        let wire = ModuleWireBytes::new(&module);
        let mut names = LazilyGeneratedNames::new();
        let found = names.lookup_function_name(wire, 3);
        assert_eq!(
            &module[found.offset() as usize..found.end_offset() as usize],
            b"foo"
        );
        assert!(found.is_set());
        assert!(names.lookup_function_name(wire, 3).is_set());
        assert!(!names.lookup_function_name(wire, 100).is_set());
        assert!(names.has(3));
        assert!(!names.has(100));
    }

    /// DCHECK Has до разбора имён.
    #[test]
    #[should_panic]
    fn has_before_lookup_panics() {
        let names = LazilyGeneratedNames::new();
        let _ = names.has(0);
    }

    /// Добавление имени для тестов после разбора без секции имён (карта в
    /// фазе инициализации) и его поиск.
    #[test]
    fn add_for_testing() {
        let module = header();
        let wire = ModuleWireBytes::new(&module);
        let mut names = LazilyGeneratedNames::new();
        // Модуль без секции имён: карта остаётся в фазе инициализации.
        assert!(!names.lookup_function_name(wire, 5).is_set());
        let reference = WireBytesRef::new(1, 1);
        names.add_for_testing(5, reference);
        assert!(names.has(5));
        assert_eq!(names.lookup_function_name(wire, 5), reference);
    }

    /// Оценка памяти имён: пустая карта даёт ноль, добавленная запись больше.
    #[test]
    fn memory_estimate() {
        let mut names = LazilyGeneratedNames::new();
        assert_eq!(names.estimate_current_memory_consumption_of(), 0);
        names.add_for_testing(1, WireBytesRef::new(1, 1));
        assert!(names.estimate_current_memory_consumption_of() > 0);
    }

    /// В модуле без секции имён поиск пуст, Has после него работает.
    #[test]
    fn missing_name_section() {
        let module = header();
        let wire = ModuleWireBytes::new(&module);
        let mut names = LazilyGeneratedNames::new();
        assert!(!names.lookup_function_name(wire, 0).is_set());
        assert!(!names.has(0));
    }
}
