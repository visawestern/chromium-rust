//! Поиск в `FreeListManyCached::Allocate` и
//! `FreeListManyCachedFastPathBase::Allocate` (free-list.cc) эталона R0
//! поверх кэша раунда 244.
//!
//! Вход: кэш next_nonempty_category, последняя категория, стартовая
//! категория или размер, доступность малых блоков и предикаты попытки
//! извлечения/опустошения категории вызывающего слоя.
//! Выход: порядок попыток, найденная категория и необходимость
//! обновления кэша после удаления.
//! Зависимости: [`super::free_list_cache`].
//! Побочные эффекты: нет.
//! Безопасности: unsafe нет.


use super::free_list_cache::{
    select_fast_allocation_category_of, K_FAST_PATH_FALL_BACK_TINY, K_FAST_PATH_FIRST_CATEGORY, K_TINY_OBJECT_MAX_SIZE,
};

/// Итог поиска по категориям.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SearchExecution {
    /// Категории в порядке попыток.
    pub attempts: Vec<i32>,
    /// Найденная категория.
    pub found_category: Option<i32>,
    /// Категория опустела после извлечения: нужен UpdateCacheAfterRemoval.
    pub cache_update_needed: bool,
}

/// FreeListManyCached::Allocate: от стартовой категории по кэшу до последней,
/// затем поиск по элементам последней; обновление кэша при опустевшей категории.
pub fn cached_origin_allocate_of<N: FnMut(i32) -> bool, E: Fn(i32) -> bool>(
    next_nonempty_category: &[i32],
    last_category: i32,
    start_type: i32,
    try_find: &mut N,
    category_is_empty_after: &E,
) -> SearchExecution {
    let mut attempts = Vec::new();
    let mut found = None;
    let mut type_index = next_nonempty_category[start_type as usize];
    while type_index < last_category {
        attempts.push(type_index);
        if try_find(type_index) {
            found = Some(type_index);
            break;
        }
        type_index = next_nonempty_category[(type_index + 1) as usize];
    }
    if found.is_none() {
        attempts.push(last_category);
        if try_find(last_category) {
            found = Some(last_category);
        }
    }
    let cache_update_needed = match found {
        Some(category) => category_is_empty_after(category),
        None => false,
    };
    SearchExecution {
        attempts,
        found_category: found,
        cache_update_needed,
    }
}

/// FreeListManyCachedFastPathBase::Allocate: быстрый поиск от категории
/// размера, tiny fallback для малых объектов при разрешённых малых блоках,
/// последняя категория и точный поиск ниже первой быстрой категории.
pub fn fast_path_allocate_of<N: FnMut(i32) -> bool, E: Fn(i32) -> bool>(
    next_nonempty_category: &[i32],
    last_category: i32,
    size_in_bytes: u32,
    small_blocks_allowed: bool,
    try_find: &mut N,
    category_is_empty_after: &E,
) -> SearchExecution {
    let mut attempts = Vec::new();
    let mut found = None;
    let mut first_category = select_fast_allocation_category_of(size_in_bytes, last_category);
    // Часть 1: последние категории.
    let mut type_index = next_nonempty_category[first_category as usize];
    while type_index <= last_category {
        attempts.push(type_index);
        if try_find(type_index) {
            found = Some(type_index);
            break;
        }
        type_index = next_nonempty_category[(type_index + 1) as usize];
    }
    // Часть 2: средние категории для маленьких объектов.
    if small_blocks_allowed && found.is_none() && size_in_bytes <= K_TINY_OBJECT_MAX_SIZE {
        assert_eq!(first_category, K_FAST_PATH_FIRST_CATEGORY, "FastPath: tiny объект стартует с первой быстрой категории");
        let mut fallback = next_nonempty_category[K_FAST_PATH_FALL_BACK_TINY as usize];
        while fallback < K_FAST_PATH_FIRST_CATEGORY {
            attempts.push(fallback);
            if try_find(fallback) {
                found = Some(fallback);
                break;
            }
            fallback = next_nonempty_category[(fallback + 1) as usize];
        }
        first_category = K_FAST_PATH_FALL_BACK_TINY;
    }
    // Последняя категория.
    if found.is_none() {
        attempts.push(last_category);
        if try_find(last_category) {
            found = Some(last_category);
        }
    }
    // Точный поиск.
    if found.is_none() {
        let start = super::free_list_select::select_free_list_category_type_of(size_in_bytes, last_category);
        let mut precise = next_nonempty_category[start as usize];
        while precise < first_category {
            attempts.push(precise);
            if try_find(precise) {
                found = Some(precise);
                break;
            }
            precise = next_nonempty_category[(precise + 1) as usize];
        }
    }
    let cache_update_needed = match found {
        Some(category) => category_is_empty_after(category),
        None => false,
    };
    SearchExecution {
        attempts,
        found_category: found,
        cache_update_needed,
    }
}

#[cfg(test)]
mod tests {
    use super::super::free_list_fast_path::*;

    /// Идентификационный кэш: категория i указывает на i.
    fn identity_cache() -> Vec<i32> {
        (0..25).collect()
    }

    /// Проверяет кэшированный поиск FreeListManyCached::Allocate.
    #[test]
    fn cached_origin_search() {
        let next = identity_cache();
        let mut hits = vec![7];
        let mut try_find = |type_: i32| {
            if hits.first() == Some(&type_) {
                hits.remove(0);
                true
            } else {
                false
            }
        };
        let empty = |type_: i32| type_ == 7;
        let execution = cached_origin_allocate_of(&next, 23, 5, &mut try_find, &empty);
        assert_eq!(execution.attempts, vec![5, 6, 7]);
        assert_eq!(execution.found_category, Some(7));
        assert!(execution.cache_update_needed);
    }

    /// Проверяет финальный поиск по последней категории.
    #[test]
    fn cached_origin_last_category() {
        let next = identity_cache();
        let mut try_find = |type_: i32| type_ == 23;
        let empty = |_type: i32| false;
        let execution = cached_origin_allocate_of(&next, 23, 20, &mut try_find, &empty);
        assert_eq!(execution.attempts.last(), Some(&23));
        assert_eq!(execution.found_category, Some(23));
        assert!(!execution.cache_update_needed);
    }

    /// Проверяет кэш с пропусками: прыжки через next.
    #[test]
    fn cached_origin_respects_next() {
        let mut next = identity_cache();
        next[5] = 9;
        next[10] = 10;
        let mut try_find = |type_: i32| type_ == 10;
        let empty = |_type: i32| false;
        let execution = cached_origin_allocate_of(&next, 23, 5, &mut try_find, &empty);
        assert_eq!(execution.attempts[0], 9);
        assert_eq!(execution.attempts[1], 10);
    }

    /// Проверяет fast path: первая часть от быстрой категории.
    #[test]
    fn fast_path_first_part() {
        let next = identity_cache();
        let mut try_find = |type_: i32| type_ == 20;
        let empty = |_type: i32| false;
        let execution = fast_path_allocate_of(&next, 23, 100, true, &mut try_find, &empty);
        assert_eq!(execution.attempts, vec![18, 19, 20]);
        assert_eq!(execution.found_category, Some(20));
    }

    /// Проверяет tiny fallback: пропуск в средние категории до последней.
    #[test]
    fn fast_path_tiny_fallback() {
        let next = identity_cache();
        let mut try_find = |type_: i32| type_ == 16;
        let empty = |_type: i32| false;
        let execution = fast_path_allocate_of(&next, 23, 100, true, &mut try_find, &empty);
        // Часть 1: 18..=23, затем tiny fallback 15, 16.
        assert_eq!(execution.attempts, vec![18, 19, 20, 21, 22, 23, 15, 16]);
        assert_eq!(execution.found_category, Some(16));
    }

    /// Проверяет запрет малых блоков: tiny fallback не выполняется.
    #[test]
    fn fast_path_tiny_prohibited() {
        let next = identity_cache();
        let mut try_find = |type_: i32| type_ == 16;
        let empty = |_type: i32| false;
        let execution = fast_path_allocate_of(&next, 23, 100, false, &mut try_find, &empty);
        // Часть 1: 18..=23, последняя 23, точный поиск от Select(100)=5 до first 18: 5..16 (попадание).
        assert_eq!(execution.attempts, vec![18, 19, 20, 21, 22, 23, 23, 5, 6, 7, 8, 9, 10, 11, 12, 13, 14, 15, 16]);
        assert_eq!(execution.found_category, Some(16));
    }

    /// Проверяет точный поиск после fast path для не-tiny объекта.
    #[test]
    fn fast_path_precise_search() {
        let next = identity_cache();
        let mut try_find = |type_: i32| type_ == 17;
        let empty = |_type: i32| false;
        let execution = fast_path_allocate_of(&next, 23, 300, true, &mut try_find, &empty);
        // Часть 1 от 19: 19..=23, последняя 23, точный от 15: 15,16,17.
        assert_eq!(execution.attempts, vec![19, 20, 21, 22, 23, 23, 15, 16, 17]);
        assert_eq!(execution.found_category, Some(17));
    }

    /// Проверяет обновление кэша после извлечения из опустевшей категории.
    #[test]
    fn fast_path_cache_update() {
        let next = identity_cache();
        let mut try_find = |type_: i32| type_ == 21;
        let empty = |type_: i32| type_ == 21;
        let execution = fast_path_allocate_of(&next, 23, 100, true, &mut try_find, &empty);
        assert_eq!(execution.found_category, Some(21));
        assert!(execution.cache_update_needed);
    }
}
