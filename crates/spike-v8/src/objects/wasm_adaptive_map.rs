//! `wasm::AdaptiveMap` (`wasm-module.h`) эталона R0: карта, которая
//! хранит значения разреженно (map) или плотно (vector) по заполненности.
//!
//! Вход: ключи u32 и значения Value.
//! Выход: доступ к значениям после фазы инициализации.
//! Зависимости: нет.
//! Побочные эффекты: Put/FinishInitialization меняют режим и хранилище.
//! В C++ плотный вектор требует Value::is_set(); в Rust слоты выражены
//! Option<Value>. Оценка памяти (EstimateCurrentMemoryConsumption)
//! остаётся вызывающему слою.
//! Безопасности: unsafe нет.


use std::collections::BTreeMap;

/// Режим хранения (Mode эталона).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Mode {
    /// Плотный вектор по индексам.
    Dense,
    /// Разреженная карта.
    Sparse,
    /// Фаза заполнения.
    Initializing,
}

/// Кривая хранением карта (AdaptiveMap эталона).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct AdaptiveMap<Value> {
    mode: Mode,
    vector: Vec<Option<Value>>,
    map: BTreeMap<u32, Value>,
}

impl<Value> AdaptiveMap<Value> {
    /// Максимальный ключ (kMaxKey эталона): index + 1 не переполняется.
    pub const K_MAX_KEY: u32 = 10_000_000;
    /// Коэффициент загрузки для выбора плотного режима (kLoadFactor).
    const K_LOAD_FACTOR: u32 = 4;

    /// Пустая карта в фазе инициализации.
    pub fn new() -> Self {
        Self {
            mode: Mode::Initializing,
            vector: Vec::new(),
            map: BTreeMap::new(),
        }
    }

    /// Завершена ли инициализация (is_set).
    pub fn is_set(&self) -> bool {
        !matches!(self.mode, Mode::Initializing)
    }

    /// Добавляет пару в фазе инициализации (DCHECK режима и границы ключа).
    pub fn put(&mut self, key: u32, value: Value) {
        assert!(
            matches!(self.mode, Mode::Initializing),
            "AdaptiveMap: Put только в фазе инициализации"
        );
        assert!(key <= Self::K_MAX_KEY, "AdaptiveMap: ключ не больше kMaxKey");
        self.map.insert(key, value);
    }

    /// Значение по ключу.
    pub fn get(&self, key: u32) -> Option<&Value> {
        match self.mode {
            Mode::Dense => self.vector.get(key as usize)?.as_ref(),
            Mode::Sparse | Mode::Initializing => self.map.get(&key),
        }
    }

    /// Есть ли ключ.
    pub fn has(&self, key: u32) -> bool {
        match self.mode {
            Mode::Dense => self
                .vector
                .get(key as usize)
                .is_some_and(|value| value.is_some()),
            Mode::Sparse | Mode::Initializing => self.map.contains_key(&key),
        }
    }

    /// Ёмкость плотного вектора (для проверок оценки памяти).
    #[doc(hidden)]
    pub fn vector_capacity_for_testing(&self) -> usize {
        self.vector.capacity()
    }

    /// Оценка памяти содержимого (EstimateCurrentMemoryConsumption):
    /// ёмкость плотного вектора плюс разреженная карта. В эталоне Value
    /// хранится напрямую, здесь Option<Value> в слотах.
    pub fn estimate_current_memory_consumption_of(&self) -> usize {
        super::wasm_std_object_sizes::vector_content_size_of(&self.vector)
            + super::wasm_std_object_sizes::map_content_size_of(&self.map)
    }

    /// Завершает инициализацию (FinishInitialization): при достаточной
    /// заполненности (count не меньше (max+1)/kLoadFactor) переходит в
    /// плотный вектор длиной max+1, иначе остаётся разреженной картой.
    pub fn finish_initialization(&mut self) {
        assert!(
            matches!(self.mode, Mode::Initializing),
            "AdaptiveMap: FinishInitialization один раз"
        );
        let count = self.map.len() as u32;
        let max = self.map.keys().next_back().copied().unwrap_or(0);
        if count >= (max + 1) / Self::K_LOAD_FACTOR {
            self.mode = Mode::Dense;
            self.vector = std::iter::repeat_with(|| None).take((max + 1) as usize).collect();
            for (key, value) in std::mem::take(&mut self.map) {
                self.vector[key as usize] = Some(value);
            }
        } else {
            self.mode = Mode::Sparse;
        }
    }
}

impl<Value> Default for AdaptiveMap<Value> {
    /// Пустая карта.
    fn default() -> Self {
        Self::new()
    }
}

#[cfg(test)]
mod tests {
    use super::super::wasm_adaptive_map::*;

    /// Проверяет режим инициализации: Put/Get/Has через map, is_set.
    #[test]
    fn initializing_mode() {
        let mut adaptive = AdaptiveMap::<u32>::new();
        assert!(!adaptive.is_set());
        adaptive.put(5, 50);
        assert_eq!(adaptive.get(5), Some(&50));
        assert_eq!(adaptive.get(6), None);
        assert!(adaptive.has(5));
        assert!(!adaptive.has(6));
        adaptive.finish_initialization();
        assert!(adaptive.is_set());
        assert_eq!(adaptive.get(5), Some(&50));
    }

    /// Клонирование, равенство и отладочный вывод.
    #[test]
    fn clone_eq_debug() {
        let mut adaptive = AdaptiveMap::<u32>::new();
        adaptive.put(1, 2);
        adaptive.finish_initialization();
        let clone = adaptive.clone();
        assert_eq!(clone, adaptive);
        assert!(!format!("{adaptive:?}").is_empty());
        let mut other = AdaptiveMap::<u32>::new();
        other.put(1, 3);
        other.finish_initialization();
        assert_ne!(clone, other);
    }

    /// Оценка памяти: ёмкость плотного вектора и разреженная карта.
    #[test]
    fn memory_estimate() {
        let mut dense = AdaptiveMap::<u32>::new();
        assert_eq!(dense.estimate_current_memory_consumption_of(), 0);
        dense.put(3, 7);
        dense.put(4, 8);
        dense.finish_initialization();
        assert_eq!(
            dense.estimate_current_memory_consumption_of(),
            dense.vector_capacity_for_testing() * std::mem::size_of::<Option<u32>>()
        );
        let mut sparse = AdaptiveMap::<u32>::new();
        sparse.put(100, 1);
        sparse.finish_initialization();
        let expected = std::mem::size_of::<u32>()
            + std::mem::size_of::<u32>()
            + 2 * std::mem::size_of::<usize>();
        assert_eq!(sparse.estimate_current_memory_consumption_of(), expected);
    }

    /// Проверяет выбор плотного режима при достаточной заполненности и
    /// работу доступа после него.
    #[test]
    fn dense_mode() {
        let mut adaptive = AdaptiveMap::<u32>::new();
        for key in 0..=3 {
            adaptive.put(key, key * 10);
        }
        adaptive.finish_initialization();
        for key in 0..=3 {
            assert_eq!(adaptive.get(key), Some(&(key * 10)));
        }
        assert_eq!(adaptive.get(4), None);
        assert!(!adaptive.has(4));
    }

    /// Проверяет выбор разреженного режима при малом числе ключей с
    /// большим максимумом.
    #[test]
    fn sparse_mode() {
        let mut adaptive = AdaptiveMap::<u32>::new();
        adaptive.put(100, 7);
        adaptive.finish_initialization();
        assert_eq!(adaptive.get(100), Some(&7));
        assert_eq!(adaptive.get(1), None);
        assert!(!adaptive.has(1));
    }

    /// Проверяет пустую карту: решение плотное по формуле эталона.
    #[test]
    fn empty_map_is_dense() {
        let mut adaptive = AdaptiveMap::<u32>::new();
        adaptive.finish_initialization();
        assert_eq!(adaptive.get(0), None);
    }

    /// Проверяет DCHECK границы ключа и повторной инициализации/вставки.
    #[test]
    fn max_key_boundary() {
        let mut adaptive = AdaptiveMap::<u32>::new();
        adaptive.put(AdaptiveMap::<u32>::K_MAX_KEY, 1);
        assert_eq!(adaptive.get(AdaptiveMap::<u32>::K_MAX_KEY), Some(&1));
    }

    /// Проверяет панику ключа сверх границы.
    #[test]
    #[should_panic]
    fn too_large_key_panics() {
        let mut adaptive = AdaptiveMap::<u32>::new();
        adaptive.put(AdaptiveMap::<u32>::K_MAX_KEY + 1, 1);
    }

    /// Проверяет панику вставки после завершения инициализации.
    #[test]
    #[should_panic]
    fn put_after_finish_panics() {
        let mut adaptive = AdaptiveMap::<u32>::new();
        adaptive.finish_initialization();
        adaptive.put(0, 1);
    }
}
