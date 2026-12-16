//! `wasm::WasmMemory` и `AddressType` (`wasm-module.h`) эталона R0:
//! статическое представление памяти модуля.
//!
//! Вход: параметры памяти из декодера.
//! Выход: предикаты 64-битности, возможности роста и перемещения.
//! Зависимости: [`super::wasm_value_type`] (SharedFlag).
//! Побочные эффекты: нет.
//! UpdateComputedInformation и лимиты движка остаются вызывающему слою.
//! Безопасности: unsafe нет.


use super::wasm_value_type::SharedFlag;

/// Тип адреса памяти (AddressType эталона).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
#[repr(u8)]
pub enum AddressType {
    /// 32-битный адрес.
    #[default]
    I32 = 0,
    /// 64-битный адрес.
    I64 = 1,
}

/// Строковое имя типа адреса (AddressTypeToStr).
pub const fn address_type_to_str(address_type: AddressType) -> &'static str {
    match address_type {
        AddressType::I32 => "i32",
        AddressType::I64 => "i64",
    }
}

/// Стратегия проверки границ памяти (BoundsCheckStrategy эталона).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
#[repr(i8)]
pub enum BoundsCheckStrategy {
    /// Инструкции с ловушкой и обработчиком.
    TrapHandler = 0,
    /// Явные проверки границ.
    #[default]
    ExplicitBoundsChecks = 1,
    /// Без проверок (только для тестов).
    NoBoundsChecks = 2,
}

/// Статическое представление памяти модуля (WasmMemory эталона).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct WasmMemory {
    /// Индекс в таблице памятей.
    pub index: u32,
    /// Начальный размер в страницах по 64k.
    pub initial_pages: u32,
    /// Объявленный максимальный размер в страницах.
    pub maximum_pages: u64,
    /// Разделяемая ли память.
    pub is_shared: SharedFlag,
    /// Объявлен ли максимум.
    pub has_maximum_pages: bool,
    /// Тип адреса.
    pub address_type: AddressType,
    /// Импортирована ли память.
    pub imported: bool,
    /// Экспортирована ли память.
    pub exported: bool,
    /// Минимальный размер в байтах (вычисляется).
    pub min_memory_size: usize,
    /// Максимальный размер в байтах (вычисляется).
    pub max_memory_size: usize,
    /// Стратегия проверки границ.
    pub bounds_checks: BoundsCheckStrategy,
}

impl WasmMemory {
    /// Значения по умолчанию полей эталона.
    pub fn default_fields() -> Self {
        Self {
            index: 0,
            initial_pages: 0,
            maximum_pages: 0,
            is_shared: SharedFlag::Unshared,
            has_maximum_pages: false,
            address_type: AddressType::I32,
            imported: false,
            exported: false,
            min_memory_size: 0,
            max_memory_size: 0,
            bounds_checks: BoundsCheckStrategy::ExplicitBoundsChecks,
        }
    }

    /// 64-битная ли адресация памяти (is_memory64).
    pub const fn is_memory64(&self) -> bool {
        matches!(self.address_type, AddressType::I64)
    }

    /// Может ли память расти (can_grow): начальный и максимальный размеры
    /// различаются.
    pub const fn can_grow(&self) -> bool {
        self.initial_pages as u64 != self.maximum_pages
    }

    /// Может ли память перемещаться (can_move): растёт, не trap handler и
    /// не разделяемая.
    pub const fn can_move(&self) -> bool {
        self.can_grow()
            && !matches!(self.bounds_checks, BoundsCheckStrategy::TrapHandler)
            && matches!(self.is_shared, SharedFlag::Unshared)
    }
}

impl Default for WasmMemory {
    /// Значения по умолчанию.
    fn default() -> Self {
        Self::default_fields()
    }
}

#[cfg(test)]
mod tests {
    use super::super::wasm_memory::*;
    use super::super::wasm_value_type::SharedFlag;

    /// Память с заданными параметрами.
    fn memory(initial: u32, maximum: u64, shared: bool, bounds: BoundsCheckStrategy, address: AddressType) -> WasmMemory {
        WasmMemory {
            index: 0,
            initial_pages: initial,
            maximum_pages: maximum,
            is_shared: if shared { SharedFlag::Shared } else { SharedFlag::Unshared },
            has_maximum_pages: true,
            address_type: address,
            imported: false,
            exported: false,
            min_memory_size: 0,
            max_memory_size: 0,
            bounds_checks: bounds,
        }
    }

    /// Проверяет значения по умолчанию и строковое имя типа адреса.
    #[test]
    fn defaults_and_address_type() {
        let default_memory = WasmMemory::default_fields();
        assert_eq!(default_memory.initial_pages, 0);
        assert_eq!(default_memory.maximum_pages, 0);
        assert_eq!(default_memory.address_type, AddressType::I32);
        assert_eq!(default_memory.bounds_checks, BoundsCheckStrategy::ExplicitBoundsChecks);
        assert!(!default_memory.is_memory64());
        assert_eq!(address_type_to_str(AddressType::I32), "i32");
        assert_eq!(address_type_to_str(AddressType::I64), "i64");
    }

    /// Проверяет is_memory64 по типу адреса.
    #[test]
    fn memory64() {
        assert!(memory(1, 1, false, BoundsCheckStrategy::TrapHandler, AddressType::I64).is_memory64());
        assert!(!memory(1, 1, false, BoundsCheckStrategy::TrapHandler, AddressType::I32).is_memory64());
    }

    /// Проверяет can_grow и can_move: рост только при разных пределах,
    /// перемещение только для растущей не-shared памяти без trap handler.
    #[test]
    fn grow_and_move() {
        let fixed = memory(2, 2, false, BoundsCheckStrategy::ExplicitBoundsChecks, AddressType::I32);
        assert!(!fixed.can_grow());
        assert!(!fixed.can_move());
        let growable = memory(2, 4, false, BoundsCheckStrategy::ExplicitBoundsChecks, AddressType::I32);
        assert!(growable.can_grow());
        assert!(growable.can_move());
        let trap = memory(2, 4, false, BoundsCheckStrategy::TrapHandler, AddressType::I32);
        assert!(!trap.can_move());
        let shared = memory(2, 4, true, BoundsCheckStrategy::ExplicitBoundsChecks, AddressType::I32);
        assert!(shared.can_grow());
        assert!(!shared.can_move());
    }
}
