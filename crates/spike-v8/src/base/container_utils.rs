//! Порт `base/container-utils.h` эталона R0: обобщённые помощники
//! контейнеров над срезами и `Vec`.
//!
//! Вход: срезы/векторы вызывающего слоя.
//! Выход: предикаты, индексы, число удалённых.
//! Зависимости: нет.
//! Побочные эффекты: erase_at/erase_if/sort/vector_append меняют контейнер.
//! Перегрузки без предиката для all_of/any_of ограничены срезом bool
//! (модель static_cast<bool> в Rust); has_find-специализация contains для
//! множеств остаётся вызывающему.
//! Безопасности: unsafe нет.


/// Есть ли элемент в срезе (contains).
pub fn contains<T: PartialEq>(container: &[T], element: &T) -> bool {
    container.iter().any(|value| value == element)
}

/// Индекс первого элемента (index_of).
pub fn index_of<T: PartialEq>(container: &[T], element: &T) -> Option<usize> {
    container.iter().position(|value| value == element)
}

/// Индекс первого подходящего (index_of_if).
pub fn index_of_if<T>(container: &[T], predicate: &impl Fn(&T) -> bool) -> Option<usize> {
    container.iter().position(predicate)
}

/// Удаляет `count` элементов с `index`; возвращает число удалённых
/// (erase_at; хвост короче count удаляется целиком).
pub fn erase_at<T>(container: &mut Vec<T>, index: usize, count: usize) -> usize {
    if container.len() <= index {
        return 0;
    }
    let removed = count.min(container.len() - index);
    container.drain(index..index + removed);
    removed
}

/// Удаляет подходящие элементы; возвращает число удалённых (erase_if).
pub fn erase_if<T>(container: &mut Vec<T>, predicate: &impl Fn(&T) -> bool) -> usize {
    let before = container.len();
    container.retain(|value| !predicate(value));
    before - container.len()
}

/// Число подходящих (count_if).
pub fn count_if<T>(container: &[T], predicate: &impl Fn(&T) -> bool) -> usize {
    container
        .iter()
        .filter(|value| predicate(*value))
        .count()
}

/// Все подходят (all_of с предикатом).
pub fn all_of<T>(container: &[T], predicate: &impl Fn(&T) -> bool) -> bool {
    container.iter().all(predicate)
}

/// Все булевы истинны (all_of без предиката).
pub fn all_of_bool(container: &[bool]) -> bool {
    container.iter().all(|value| *value)
}

/// Есть подходящий (any_of с предикатом).
pub fn any_of<T>(container: &[T], predicate: &impl Fn(&T) -> bool) -> bool {
    container.iter().any(predicate)
}

/// Есть истинный (any_of без предиката).
pub fn any_of_bool(container: &[bool]) -> bool {
    container.iter().any(|value| *value)
}

/// Ни один не подходит (none_of).
pub fn none_of<T>(container: &[T], predicate: &impl Fn(&T) -> bool) -> bool {
    !container.iter().any(predicate)
}

/// Сортировка (sort).
pub fn sort<T: Ord>(container: &mut [T]) {
    container.sort();
}

/// Сортировка компаратором (sort с Comp).
pub fn sort_by<T>(
    container: &mut [T],
    compare: impl FnMut(&T, &T) -> std::cmp::Ordering,
) {
    container.sort_by(compare);
}

/// Все элементы равны между собой (all_equal).
pub fn all_equal<T: PartialEq>(container: &[T]) -> bool {
    match container.first() {
        None => true,
        Some(first) => container[1..].iter().all(|value| value == first),
    }
}

/// Все элементы равны значению (all_equal с value).
pub fn all_equal_value<T: PartialEq>(container: &[T], value: &T) -> bool {
    container.iter().all(|element| element == value)
}

/// Добавляет все элементы в конец (vector_append).
pub fn vector_append<T: Clone>(vector: &mut Vec<T>, container: &[T]) {
    vector.extend_from_slice(container);
}

#[cfg(test)]
mod tests {
    use super::super::container_utils::*;

    /// Проверяет contains и index_of по срезу.
    #[test]
    fn contains_and_index_of() {
        let data = [3, 5, 7];
        assert!(contains(&data, &5));
        assert!(!contains(&data, &4));
        assert_eq!(index_of(&data, &7), Some(2));
        assert_eq!(index_of(&data, &4), None);
        assert_eq!(index_of_if(&data, &|v| v % 2 == 0), None);
        assert_eq!(index_of_if(&data, &|v| *v > 4), Some(1));
    }

    /// Проверяет erase_at и erase_if с возвратом числа удалённых.
    #[test]
    fn erase_helpers() {
        let mut vector = vec![1, 2, 3, 4, 5];
        assert_eq!(erase_at(&mut vector, 1, 2), 2);
        assert_eq!(vector, vec![1, 4, 5]);
        // Хвост короче count: удаляется всё после индекса.
        assert_eq!(erase_at(&mut vector, 1, 9), 2);
        assert_eq!(vector, vec![1]);
        assert_eq!(erase_at(&mut vector, 5, 1), 0);
        let mut vector = vec![1, 2, 3, 4, 5, 6];
        assert_eq!(erase_if(&mut vector, &|v| v % 2 == 0), 3);
        assert_eq!(vector, vec![1, 3, 5]);
    }

    /// Проверяет предикаты count_if/all_of/any_of/none_of и булевы
    /// перегрузки.
    #[test]
    fn predicates() {
        let data = [1, 2, 3, 4];
        assert_eq!(count_if(&data, &|v| v % 2 == 0), 2);
        assert!(all_of(&data, &|v| *v > 0));
        assert!(!all_of(&data, &|v| *v > 1));
        assert!(any_of(&data, &|v| *v == 3));
        assert!(!any_of(&data, &|v| *v == 9));
        assert!(none_of(&data, &|v| *v > 4));
        let flags = [true, true];
        assert!(all_of_bool(&flags));
        assert!(any_of_bool(&flags));
        assert!(!all_of_bool(&[true, false]));
        assert!(any_of_bool(&[false, true]));
    }

    /// Проверяет сортировку (естественную и компаратором), all_equal и
    /// vector_append.
    #[test]
    fn sort_equal_append() {
        let mut data = vec![3, 1, 2];
        sort(&mut data);
        assert_eq!(data, vec![1, 2, 3]);
        sort_by(&mut data, |a, b| b.cmp(a));
        assert_eq!(data, vec![3, 2, 1]);
        assert!(all_equal(&[7, 7, 7]));
        assert!(all_equal(&[7]));
        let empty: [i32; 0] = [];
        assert!(all_equal(&empty));
        assert!(!all_equal(&[7, 8, 7]));
        assert!(all_equal_value(&[4, 4], &4));
        assert!(!all_equal_value(&[4, 5], &4));
        let mut target = vec![1];
        vector_append(&mut target, &[2, 3]);
        assert_eq!(target, vec![1, 2, 3]);
    }
}
