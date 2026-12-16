//! `wasm::CompileTimeImports` (`wasm-features.h`) эталона R0: набор
//! compile-time импортов и имя модуля строковых констант.
//!
//! Вход: элементы CompileTimeImport и имя модуля.
//! Выход: флаги, наличие, проверка модуля констант.
//! Зависимости: [`crate::base::enum_set`].
//! Побочные эффекты: Add/Remove меняют набор.
//! Сравнение эталона через spaceship оператор моделируется PartialEq.
//! Безопасности: unsafe нет.


use crate::base::enum_set::{EnumElement, EnumSet};

/// Вид compile-time импорта (CompileTimeImport эталона).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum CompileTimeImport {
    /// Импорт JS-строки.
    JsString = 0,
    /// Импорт строковых констант.
    StringConstants = 1,
    /// TextEncoder.
    TextEncoder = 2,
    /// TextDecoder.
    TextDecoder = 3,
    /// JS-прототипы.
    JsPrototypes = 4,
    /// Отключение денормальных чисел (не импорт, но та же обработка).
    DisableDenormalFloats = 5,
}

impl EnumElement<u32> for CompileTimeImport {
    /// Маска элемента: бит по номеру.
    fn enum_mask(self) -> u32 {
        1 << (self as u32)
    }

    /// Числовой индекс элемента.
    fn enum_index(self) -> u32 {
        self as u32
    }
}

/// Флаги compile-time импортов (CompileTimeImportFlags).
pub type CompileTimeImportFlags = EnumSet<CompileTimeImport, u32>;

/// Набор compile-time импортов с именем модуля констант
/// (CompileTimeImports эталона).
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct CompileTimeImports {
    bits: CompileTimeImportFlags,
    constants_module: String,
}

impl CompileTimeImports {
    /// Пустой набор.
    pub fn new() -> Self {
        Self {
            bits: EnumSet::new(),
            constants_module: String::new(),
        }
    }

    /// Пуст ли набор.
    pub fn empty(&self) -> bool {
        self.bits.to_integral() == 0
    }

    /// Совпадает ли имя модуля констант при установленном флаге
    /// StringConstants.
    pub fn has_string_constants(&self, name: &[u8]) -> bool {
        let module = self.constants_module.as_bytes();
        self.bits.contains(CompileTimeImport::StringConstants)
            && module.len() == name.len()
            && module == name
    }

    /// Есть ли импорт.
    pub fn contains(&self, import: CompileTimeImport) -> bool {
        self.bits.contains(import)
    }

    /// Добавляет импорт.
    pub fn add(&mut self, import: CompileTimeImport) {
        self.bits.add(import);
    }

    /// Удаляет импорт.
    pub fn remove(&mut self, import: CompileTimeImport) {
        self.bits.remove(import);
    }

    /// Имя модуля констант.
    pub fn constants_module(&self) -> &str {
        &self.constants_module
    }

    /// Изменяемое имя модуля констант.
    pub fn constants_module_mut(&mut self) -> &mut String {
        &mut self.constants_module
    }

    /// Текущие флаги.
    pub fn flags(&self) -> CompileTimeImportFlags {
        self.bits
    }
}

#[cfg(test)]
mod tests {
    use super::super::wasm_compile_time_imports::*;

    /// Проверяет пустоту, добавление, наличие и удаление импортов.
    #[test]
    fn add_remove_contains() {
        let mut imports = CompileTimeImports::new();
        assert!(imports.empty());
        imports.add(CompileTimeImport::JsString);
        imports.add(CompileTimeImport::JsPrototypes);
        assert!(!imports.empty());
        assert!(imports.contains(CompileTimeImport::JsString));
        assert!(!imports.contains(CompileTimeImport::TextEncoder));
        // Биты флагов: JsString = 1, JsPrototypes = 1 << 4.
        assert_eq!(imports.flags().to_integral(), 1 | (1 << 4));
        imports.remove(CompileTimeImport::JsString);
        assert!(!imports.contains(CompileTimeImport::JsString));
        imports.remove(CompileTimeImport::JsPrototypes);
        assert!(imports.empty());
    }

    /// Проверяет has_string_constants: нужен и флаг, и точное имя модуля.
    #[test]
    fn string_constants_module() {
        let mut imports = CompileTimeImports::new();
        assert!(!imports.has_string_constants(b"constants"));
        imports.add(CompileTimeImport::StringConstants);
        assert!(!imports.has_string_constants(b"constants"));
        *imports.constants_module_mut() = String::from("constants");
        assert_eq!(imports.constants_module(), "constants");
        assert!(imports.has_string_constants(b"constants"));
        assert!(!imports.has_string_constants(b"other"));
        assert!(!imports.has_string_constants(b"constant"));
    }

    /// Проверяет равенство наборов.
    #[test]
    fn equality() {
        let mut a = CompileTimeImports::new();
        a.add(CompileTimeImport::TextDecoder);
        let mut b = CompileTimeImports::new();
        b.add(CompileTimeImport::TextDecoder);
        let mut c = CompileTimeImports::new();
        c.add(CompileTimeImport::TextEncoder);
        assert_eq!(a, b);
        assert_ne!(a, c);
    }
}
