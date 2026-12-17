//! `WireBytesRef`, `ModuleTypeIndex` и `CanonicalTypeIndex`
//! (`wasm-module.h`, `value-type.h`) эталона R0.
//!
//! Вход: смещения/длины wire-байтов и значения индексов типов.
//! Выход: доступы, валидность, порядок и хеш.
//! Зависимости: нет.
//! Побочные эффекты: нет.
//! Индексы эталона наследуют TypeIndex; в Rust это отдельные newtype-ы.
//! Безопасности: unsafe нет.


/// Ссылка на байты в wire-формате модуля (WireBytesRef эталона).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct WireBytesRef {
    offset: u32,
    length: u32,
}

impl WireBytesRef {
    /// Пустая ссылка (конструктор по умолчанию эталона).
    pub const fn empty() -> Self {
        Self { offset: 0, length: 0 }
    }

    /// Ссылка с DCHECK: нулевое смещение только с нулевой длиной и без
    /// переполнения суммы.
    pub const fn new(offset: u32, length: u32) -> Self {
        assert!(
            offset != 0 || length == 0,
            "WireBytesRef: нулевое смещение только с нулевой длиной"
        );
        assert!(
            offset as u64 + length as u64 <= u32::MAX as u64,
            "WireBytesRef: сумма без переполнения"
        );
        Self { offset, length }
    }

    /// Смещение.
    pub const fn offset(&self) -> u32 {
        self.offset
    }

    /// Длина.
    pub const fn length(&self) -> u32 {
        self.length
    }

    /// Конец ссылки.
    pub const fn end_offset(&self) -> u32 {
        self.offset + self.length
    }

    /// Пуста ли ссылка.
    pub const fn is_empty(&self) -> bool {
        self.length == 0
    }

    /// Задано ли смещение.
    pub const fn is_set(&self) -> bool {
        self.offset != 0
    }
}

/// Индекс типа модуля (ModuleTypeIndex эталона).
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct ModuleTypeIndex {
    index: u32,
}

impl ModuleTypeIndex {
    /// Недействительный индекс (TypeIndex::kInvalid = ~0u).
    pub const K_INVALID: u32 = u32::MAX;

    /// Индекс из значения.
    pub const fn from_index(index: u32) -> Self {
        Self { index }
    }

    /// Недействительный индекс.
    pub const fn invalid() -> Self {
        Self {
            index: Self::K_INVALID,
        }
    }

    /// Значение индекса.
    pub const fn index(self) -> u32 {
        self.index
    }

    /// Действителен ли индекс.
    pub const fn valid(self) -> bool {
        self.index != Self::K_INVALID
    }

    /// Хеш значения (hash_value эталона).
    pub const fn hash_value(self) -> usize {
        self.index as usize
    }
}

/// Канонический индекс типа (CanonicalTypeIndex эталона).
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct CanonicalTypeIndex {
    index: u32,
}

impl CanonicalTypeIndex {
    /// Недействительный индекс.
    pub const K_INVALID: u32 = u32::MAX;

    /// Индекс из значения.
    pub const fn from_index(index: u32) -> Self {
        Self { index }
    }

    /// Недействительный индекс.
    pub const fn invalid() -> Self {
        Self {
            index: Self::K_INVALID,
        }
    }

    /// Значение индекса.
    pub const fn index(self) -> u32 {
        self.index
    }

    /// Действителен ли индекс.
    pub const fn valid(self) -> bool {
        self.index != Self::K_INVALID
    }

    /// Хеш значения.
    pub const fn hash_value(self) -> usize {
        self.index as usize
    }
}

/// Нет супертипа (kNoSuperType).
pub const K_NO_SUPER_TYPE: ModuleTypeIndex = ModuleTypeIndex::invalid();
/// Нет типа (kNoType).
pub const K_NO_TYPE: ModuleTypeIndex = ModuleTypeIndex::invalid();

#[cfg(test)]
mod tests {
    use super::super::wasm_module_primitives::*;

    /// Проверяет доступы WireBytesRef и границы.
    #[test]
    fn wire_bytes() {
        let empty = WireBytesRef::empty();
        assert_eq!(empty.offset(), 0);
        assert_eq!(empty.length(), 0);
        assert!(empty.is_empty());
        assert!(!empty.is_set());
        let reference = WireBytesRef::new(10, 5);
        assert_eq!(reference.offset(), 10);
        assert_eq!(reference.length(), 5);
        assert_eq!(reference.end_offset(), 15);
        assert!(!reference.is_empty());
        assert!(reference.is_set());
        assert!(WireBytesRef::new(0, 0).is_empty());
    }

    /// Проверяет DCHECK нулевого смещения только при нулевой длине.
    #[test]
    #[should_panic]
    fn wire_bytes_zero_offset_nonempty_panics() {
        let _ = WireBytesRef::new(0, 4);
    }

    /// Проверяет DCHECK отсутствия переполнения.
    #[test]
    #[should_panic]
    fn wire_bytes_overflow_panics() {
        let _ = WireBytesRef::new(u32::MAX, 1);
    }

    /// Проверяет индексы типов: валидность, равенство invalid-константам и
    /// порядок.
    #[test]
    fn type_indices() {
        assert_eq!(K_NO_SUPER_TYPE, ModuleTypeIndex::invalid());
        assert_eq!(K_NO_TYPE, ModuleTypeIndex::invalid());
        assert!(!ModuleTypeIndex::invalid().valid());
        let index = ModuleTypeIndex::from_index(7);
        assert!(index.valid());
        assert_eq!(index.index(), 7);
        assert_eq!(index.hash_value(), 7);
        assert!(index < ModuleTypeIndex::from_index(8));
        assert!(!CanonicalTypeIndex::invalid().valid());
        assert_eq!(CanonicalTypeIndex::from_index(3).index(), 3);
    }
}
