//! Кэш `next_nonempty_category` FreeListManyCached и быстрый выбор
//! категории FreeListManyCachedFastPathBase (free-list.h) эталона R0
//! поверх выбора категории раунда 242.
//!
//! Вход: кэш (24 категории плюс after-last), непустоты категорий и
//! размеры блоков вызывающего слоя.
//! Выход: обновлённый кэш, проверка целостности, быстрая категория и
//! минимальный размер блока.
//! Зависимости: [`super::free_list_select`] (categories_min).
//! Побочные эффекты: записывает предоставленный кэш.
//! Безопасности: unsafe нет.


use super::free_list_select::{K_CATEGORIES_MIN, K_MIN_BLOCK_SIZE};

/// kFirstCategory FreeList.
pub const K_FIRST_CATEGORY: i32 = 0;
/// kFastPathFirstCategory (18-я категория от 2048 байт).
pub const K_FAST_PATH_FIRST_CATEGORY: i32 = 18;
/// kFastPathStart.
pub const K_FAST_PATH_START: u32 = 2048;
/// kTinyObjectMaxSize.
pub const K_TINY_OBJECT_MAX_SIZE: u32 = 128;
/// kFastPathOffset = start − tiny max.
pub const K_FAST_PATH_OFFSET: u32 = K_FAST_PATH_START - K_TINY_OBJECT_MAX_SIZE;
/// kFastPathFallBackTiny (15-я категория от 256 байт).
pub const K_FAST_PATH_FALL_BACK_TINY: i32 = 15;

/// ResetCache эталона: все элементы, включая after-last, равны числу категорий.
pub fn reset_cache_of(cache: &mut [i32], number_of_categories: i32) {
    for value in cache.iter_mut() {
        *value = number_of_categories;
    }
}

/// UpdateCacheAfterAddition: вниз от cat, пока кэш больше cat, записать cat.
pub fn update_cache_after_addition_of(cache: &mut [i32], cat: i32) {
    let mut i = cat;
    while i >= K_FIRST_CATEGORY && cache[i as usize] > cat {
        cache[i as usize] = cat;
        i -= 1;
    }
}

/// UpdateCacheAfterRemoval: вниз от cat, пока кэш равен cat, взять значение cat+1.
pub fn update_cache_after_removal_of(cache: &mut [i32], cat: i32) {
    let mut i = cat;
    while i >= K_FIRST_CATEGORY && cache[i as usize] == cat {
        cache[i as usize] = cache[(cat + 1) as usize];
        i -= 1;
    }
}

/// CheckCacheIntegrity эталона: значение after-last или непустая категория;
/// все категории между i и кэшем пусты.
pub fn check_cache_integrity_of(cache: &[i32], category_nonempty: &[bool], last_category: i32) -> bool {
    for (i, next) in cache.iter().enumerate().take(last_category as usize + 1) {
        assert!(
            *next == last_category + 1 || category_nonempty[*next as usize],
            "FreeListManyCached: кэш указывает на непустую категорию или after-last"
        );
        if category_nonempty[i..*next as usize].iter().any(|value| *value) {
            return false;
        }
    }
    true
}

/// SelectFastAllocationFreeListCategoryType эталона: размер не меньше
/// последнего минимума даёт последнюю категорию; иначе сдвиг на
/// kFastPathOffset и первый минимум не меньше сдвинутого размера.
pub fn select_fast_allocation_category_of(size_in_bytes: u32, last_category: i32) -> i32 {
    assert!(
        (size_in_bytes as usize) < super::allocator_slow::K_REGULAR_PAGE_SIZE as usize,
        "FastPath: размер меньше обычной страницы"
    );
    if size_in_bytes >= K_CATEGORIES_MIN[last_category as usize] {
        return last_category;
    }
    let shifted = size_in_bytes + K_FAST_PATH_OFFSET;
    let mut cat = K_FAST_PATH_FIRST_CATEGORY;
    while cat < last_category {
        if shifted <= K_CATEGORIES_MIN[cat as usize] {
            return cat;
        }
        cat += 1;
    }
    last_category
}

/// Минимальный размер блока быстрого пути: при запрете малых блоков
/// размер minor MS LAB (если включён) или kFastPathStart, иначе обычный
/// минимум FreeListMany.
pub fn min_block_size_for_fast_path_of(small_blocks_prohibited: bool, minor_ms: bool, minor_ms_min_lab_size_kb: i32) -> u32 {
    if small_blocks_prohibited {
        if minor_ms && minor_ms_min_lab_size_kb > 0 {
            (minor_ms_min_lab_size_kb * 1024) as u32
        } else {
            K_FAST_PATH_START
        }
    } else {
        K_MIN_BLOCK_SIZE
    }
}

#[cfg(test)]
mod tests {
    use super::super::free_list_cache::*;

    /// Проверяет сброс кэша включая after-last элемент.
    #[test]
    fn reset_cache() {
        let mut cache = vec![0i32; 25];
        reset_cache_of(&mut cache, 24);
        assert!(cache.iter().all(|value| *value == 24));
    }

    /// Проверяет обновление после добавления: заполнение вниз до первой не большей.
    #[test]
    fn update_after_addition() {
        let mut cache = vec![24i32; 25];
        update_cache_after_addition_of(&mut cache, 5);
        assert!(cache[0..=5].iter().all(|value| *value == 5));
        assert_eq!(cache[6], 24);
        // Категория 20 при уже установленных нижних: заполняется только 20.
        update_cache_after_addition_of(&mut cache, 20);
        assert_eq!(cache[20], 20);
        assert_eq!(cache[19], 20);
        assert_eq!(cache[5], 5);
        assert_eq!(cache[4], 5);
    }

    /// Проверяет обновление после опустошения: значения равные категории уходят в cat+1.
    #[test]
    fn update_after_removal() {
        let mut cache = vec![24i32; 25];
        for value in cache.iter_mut().take(6) {
            *value = 5;
        }
        update_cache_after_removal_of(&mut cache, 5);
        assert!(cache[0..=5].iter().all(|value| *value == 24));
    }

    /// Проверяет целостность кэша.
    #[test]
    fn cache_integrity() {
        let last = 23;
        let mut nonempty = vec![false; 24];
        nonempty[3] = true;
        let mut cache = vec![3i32; 25];
        cache[24] = 24;
        for value in cache.iter_mut().take(24).skip(4) {
            *value = 24;
        }
        assert!(check_cache_integrity_of(&cache, &nonempty, last));
        // Непустая категория между i и кэшем нарушает целостность.
        nonempty[1] = true;
        assert!(!check_cache_integrity_of(&cache, &nonempty, last));
    }

    /// Проверяет быстрый выбор категории.
    #[test]
    fn fast_select_category() {
        assert_eq!(select_fast_allocation_category_of(100, 23), 18);
        assert_eq!(select_fast_allocation_category_of(2048, 23), 19);
        assert_eq!(select_fast_allocation_category_of(65536, 23), 23);
        assert_eq!(K_FAST_PATH_FIRST_CATEGORY, 18);
        assert_eq!(K_FAST_PATH_OFFSET, 1920);
        assert_eq!(K_FAST_PATH_FALL_BACK_TINY, 15);
    }

    /// Проверяет выбор минимального блока быстрого пути.
    #[test]
    fn min_block_size_for_fast_path() {
        assert_eq!(min_block_size_for_fast_path_of(true, true, 100), 102400);
        assert_eq!(min_block_size_for_fast_path_of(true, false, 0), 2048);
        assert_eq!(min_block_size_for_fast_path_of(false, true, 100), 24);
    }
}
