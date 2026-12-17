//! `ContentSize`-хелперы оценки памяти стандартных контейнеров вне
//! управляемой кучи (`std-object-sizes.h`) эталона R0.
//!
//! Вход: ссылки на контейнеры.
//! Выход: оценка байтов содержимого (размер самого контейнера не входит).
//! Зависимости: нет.
//! Побочные эффекты: нет.
//! Хеш-контейнеры оцениваются снизу с предполагаемым заполнением 75%.
//! Безопасности: unsafe нет.


use std::collections::{BTreeMap, HashMap, HashSet};

/// Вклад содержимого вектора: ёмкость × размер элемента (ContentSize
/// эталона).
pub fn vector_content_size_of<T>(vector: &Vec<T>) -> usize {
    vector.capacity() * std::mem::size_of::<T>()
}

/// Нижняя оценка содержимого упорядоченной карты: записи × (ключ +
/// значение + 2 указателя).
pub fn map_content_size_of<K, T>(map: &BTreeMap<K, T>) -> usize {
    map.len() * (std::mem::size_of::<K>() + std::mem::size_of::<T>() + 2 * std::mem::size_of::<usize>())
}

/// Нижняя оценка содержимого хеш-карты с предполагаемым заполнением 75%.
pub fn hash_map_content_size_of<K, T>(map: &HashMap<K, T>) -> usize {
    let raw = map.len()
        * (std::mem::size_of::<K>() + std::mem::size_of::<T>() + 2 * std::mem::size_of::<usize>());
    raw * 4 / 3
}

/// Нижняя оценка содержимого хеш-множества с предполагаемым заполнением
/// 75%.
pub fn hash_set_content_size_of<T>(set: &HashSet<T>) -> usize {
    let raw = set.len() * (std::mem::size_of::<T>() + 2 * std::mem::size_of::<usize>());
    raw * 4 / 3
}

#[cfg(test)]
mod tests {
    use super::super::wasm_std_object_sizes::*;
    use std::collections::{BTreeMap, HashMap, HashSet};

    /// Вектор считается по ёмкости, а не по размеру.
    #[test]
    fn vector_size() {
        let mut vector: Vec<u32> = Vec::with_capacity(4);
        vector.extend([1, 2, 3]);
        assert_eq!(
            vector_content_size_of(&vector),
            4 * std::mem::size_of::<u32>()
        );
        let empty: Vec<u64> = Vec::new();
        assert_eq!(vector_content_size_of(&empty), 0);
    }

    /// Map: записи × (ключ + значение + 2 указателя).
    #[test]
    fn map_size() {
        let mut map: BTreeMap<u32, u64> = BTreeMap::new();
        map.insert(1, 2);
        map.insert(3, 4);
        assert_eq!(
            map_content_size_of(&map),
            2 * (4 + 8 + 2 * std::mem::size_of::<usize>())
        );
    }

    /// Hash map и set: нижняя оценка с заполнением 75%.
    #[test]
    fn hash_sizes() {
        let mut map: HashMap<u32, u32> = HashMap::new();
        map.insert(1, 2);
        map.insert(3, 4);
        let raw = 2 * (4 + 4 + 2 * std::mem::size_of::<usize>());
        assert_eq!(hash_map_content_size_of(&map), raw * 4 / 3);
        let mut set: HashSet<u32> = HashSet::new();
        set.insert(1);
        set.insert(2);
        let raw = 2 * (4 + 2 * std::mem::size_of::<usize>());
        assert_eq!(hash_set_content_size_of(&set), raw * 4 / 3);
    }
}
