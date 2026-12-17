//! Пределы wasm (`wasm-limits.h`) эталона R0.
//!
//! Вход: размер указателя (для архитектурно-зависимых пределов) или число
//! страниц (для байтовых пересчётов).
//! Выход: константы и функции пределов.
//! Зависимости: нет.
//! Побочные эффекты: нет.
//! Значения max_mem{32,64}_pages в эталоне берутся из флагов движка;
//! здесь байтовые пересчёты принимают число страниц.
//! Безопасности: unsafe нет.


/// Размер страницы памяти wasm (kWasmPageSize из wasm-constants.h).
pub const K_WASM_PAGE_SIZE: usize = 0x10000;
/// Спецификационный предел страниц памяти32 (4GB).
pub const K_SPEC_MAX_MEMORY32_PAGES: usize = 65_536;
/// Спецификационный предел страниц памяти64 (16GB).
pub const K_SPEC_MAX_MEMORY64_PAGES: usize = 262_144;
/// Максимум типов.
pub const K_V8_MAX_WASM_TYPES: usize = 1_000_000;
/// Максимум определённых функций.
pub const K_V8_MAX_WASM_DEFINED_FUNCTIONS: usize = 1_000_000;
/// Максимум импортов.
pub const K_V8_MAX_WASM_IMPORTS: usize = 1_000_000;
/// Максимум экспортов.
pub const K_V8_MAX_WASM_EXPORTS: usize = 1_000_000;
/// Максимум глобальных переменных.
pub const K_V8_MAX_WASM_GLOBALS: usize = 1_000_000;
/// Максимум тегов.
pub const K_V8_MAX_WASM_TAGS: usize = 1_000_000;
/// Максимум сегментов данных.
pub const K_V8_MAX_WASM_DATA_SEGMENTS: usize = 100_000;
/// Максимум размера модуля (1 GiB).
pub const K_V8_MAX_WASM_MODULE_SIZE: usize = 1024 * 1024 * 1024;
/// Максимум размера функции.
pub const K_V8_MAX_WASM_FUNCTION_SIZE: usize = 7_654_321;
/// Максимум локальных переменных функции.
pub const K_V8_MAX_WASM_FUNCTION_LOCALS: usize = 50_000;
/// Максимум параметров функции.
pub const K_V8_MAX_WASM_FUNCTION_PARAMS: usize = 1_000;
/// Максимум возвратов функции.
pub const K_V8_MAX_WASM_FUNCTION_RETURNS: usize = 1_000;
/// Максимум размера br_table.
pub const K_V8_MAX_WASM_FUNCTION_BR_TABLE_SIZE: usize = 65_520;
/// Максимум обработчиков эффектов.
pub const K_V8_MAX_WASM_EFFECT_HANDLERS: usize = 1_000;
/// Максимум размера таблицы (не использовать напрямую: флаг).
pub const K_V8_MAX_WASM_TABLE_SIZE: usize = 10_000_000;
/// Максимум записей инициализации таблиц.
pub const K_V8_MAX_WASM_TABLE_INIT_ENTRIES: usize = 10_000_000;
/// Максимум таблиц.
pub const K_V8_MAX_WASM_TABLES: usize = 100_000;
/// Максимум памятей.
pub const K_V8_MAX_WASM_MEMORIES: usize = 100_000;
/// Максимум полей структуры.
pub const K_V8_MAX_WASM_STRUCT_FIELDS: usize = 10_000;
/// Максимум глубины подтипизации RTT.
pub const K_V8_MAX_RTT_SUBTYPING_DEPTH: u32 = 63;
/// Максимум длины array.new_fixed.
pub const K_V8_MAX_WASM_ARRAY_NEW_FIXED_LENGTH: usize = 10_000;
/// Максимум статических свойств ConfigureAll.
pub const K_MAX_CONFIGURE_ALL_STATIC_PROPERTIES: usize = 100_000;
/// Максимум методов ConfigureAll.
pub const K_MAX_CONFIGURE_ALL_METHODS: usize = 100_000;
/// Максимум литералов строк.
pub const K_V8_MAX_WASM_STRING_LITERALS: usize = 1_000_000;
/// Максимум длины строки в секциях импорта/экспорта/имён.
pub const K_V8_MAX_WASM_STRING_LENGTH: usize = 100_000_000;

/// Максимальный base+index памяти (kWasmMaxHeapOffset).
pub const K_WASM_MAX_HEAP_OFFSET: u64 = u32::MAX as u64 + u32::MAX as u64;

/// Все функции модуля: определённые и импортированные
/// (kV8MaxWasmTotalFunctions).
pub const K_V8_MAX_WASM_TOTAL_FUNCTIONS: usize =
    K_V8_MAX_WASM_DEFINED_FUNCTIONS + K_V8_MAX_WASM_IMPORTS;

/// Максимум страниц памяти32 для размера указателя
/// (kV8MaxWasmMemory32Pages эталона).
pub const fn v8_max_wasm_memory32_pages(system_pointer_size: usize) -> usize {
    if system_pointer_size == 4 {
        32_767
    } else {
        K_SPEC_MAX_MEMORY32_PAGES
    }
}

/// Максимум страниц памяти64 для размера указателя.
pub const fn v8_max_wasm_memory64_pages(system_pointer_size: usize) -> usize {
    if system_pointer_size == 4 {
        32_767
    } else {
        K_SPEC_MAX_MEMORY64_PAGES
    }
}

/// Максимальный размер памяти64 в байтах (kMaxMemory64Size эталона).
pub const fn max_memory64_size(system_pointer_size: usize) -> usize {
    v8_max_wasm_memory64_pages(system_pointer_size) * K_WASM_PAGE_SIZE
}

/// Байты памяти32 по числу страниц (max_mem32_bytes эталона).
pub const fn max_memory32_bytes_of(pages: u32) -> u64 {
    pages as u64 * K_WASM_PAGE_SIZE as u64
}

/// Байты памяти64 по числу страниц (max_mem64_bytes эталона).
pub const fn max_memory64_bytes_of(pages: u32) -> u64 {
    pages as u64 * K_WASM_PAGE_SIZE as u64
}

#[cfg(test)]
mod tests {
    use super::super::wasm_limits::*;

    /// Фиксированные пределы эталона.
    #[test]
    fn fixed_limits() {
        assert_eq!(K_SPEC_MAX_MEMORY32_PAGES, 65_536);
        assert_eq!(K_SPEC_MAX_MEMORY64_PAGES, 262_144);
        assert_eq!(K_V8_MAX_WASM_TYPES, 1_000_000);
        assert_eq!(K_V8_MAX_WASM_DEFINED_FUNCTIONS, 1_000_000);
        assert_eq!(K_V8_MAX_WASM_IMPORTS, 1_000_000);
        assert_eq!(K_V8_MAX_WASM_EXPORTS, 1_000_000);
        assert_eq!(K_V8_MAX_WASM_GLOBALS, 1_000_000);
        assert_eq!(K_V8_MAX_WASM_TAGS, 1_000_000);
        assert_eq!(K_V8_MAX_WASM_DATA_SEGMENTS, 100_000);
        assert_eq!(K_V8_MAX_WASM_MODULE_SIZE, 1024 * 1024 * 1024);
        assert_eq!(K_V8_MAX_WASM_FUNCTION_LOCALS, 50_000);
        assert_eq!(K_V8_MAX_WASM_FUNCTION_PARAMS, 1_000);
        assert_eq!(K_V8_MAX_WASM_FUNCTION_RETURNS, 1_000);
        assert_eq!(K_V8_MAX_WASM_TABLE_SIZE, 10_000_000);
        assert_eq!(K_V8_MAX_WASM_TABLES, 100_000);
        assert_eq!(K_V8_MAX_WASM_MEMORIES, 100_000);
        assert_eq!(K_V8_MAX_WASM_STRUCT_FIELDS, 10_000);
        assert_eq!(K_V8_MAX_RTT_SUBTYPING_DEPTH, 63);
        assert_eq!(K_WASM_PAGE_SIZE, 0x10000);
    }

    /// Пределы, зависящие от размера указателя, и байтовые пересчёты.
    #[test]
    fn computed_limits() {
        assert_eq!(v8_max_wasm_memory32_pages(4), 32_767);
        assert_eq!(v8_max_wasm_memory32_pages(8), 65_536);
        assert_eq!(v8_max_wasm_memory64_pages(4), 32_767);
        assert_eq!(v8_max_wasm_memory64_pages(8), 262_144);
        assert_eq!(
            K_WASM_MAX_HEAP_OFFSET,
            u64::from(u32::MAX) + u64::from(u32::MAX)
        );
        assert_eq!(K_V8_MAX_WASM_TOTAL_FUNCTIONS, 2_000_000);
        assert_eq!(max_memory64_size(8), 262_144usize * 0x10000);
        assert_eq!(max_memory64_size(4), 32_767usize * 0x10000);
        assert_eq!(max_memory32_bytes_of(65_536), 65_536u64 * 0x10000);
        assert_eq!(max_memory64_bytes_of(262_144), 262_144u64 * 0x10000);
    }

    /// Согласованность пределов эталона.
    #[test]
    fn consistency() {
        assert!(K_V8_MAX_WASM_TABLE_SIZE <= u32::MAX as usize);
        const { assert!(K_V8_MAX_WASM_TABLE_INIT_ENTRIES <= K_V8_MAX_WASM_TABLE_SIZE) };
        assert!(v8_max_wasm_memory64_pages(8) <= u32::MAX as usize);
        assert_eq!(v8_max_wasm_memory32_pages(8), K_SPEC_MAX_MEMORY32_PAGES);
        assert_eq!(v8_max_wasm_memory64_pages(8), K_SPEC_MAX_MEMORY64_PAGES);
    }
}
