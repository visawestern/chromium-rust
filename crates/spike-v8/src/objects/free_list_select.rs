//! Выбор категории свободного списка из `FreeListMany::SelectFreeListCategoryType`
//! и `FreeList::Free`/`FreeListMany::Allocate` (free-list.h, free-list.cc)
//! эталона R0.
//!
//! Вход: размер блока в байтах вызывающего слоя.
//! Выход: категория списка, маршрут освобождения и план поиска.
//! Зависимости: нет.
//! Побочные эффекты: нет.
//! Безопасности: unsafe нет.


/// kNumberOfCategories FreeListMany.
pub const K_NUMBER_OF_CATEGORIES: usize = 24;
/// categories_min FreeListMany.
pub const K_CATEGORIES_MIN: [u32; K_NUMBER_OF_CATEGORIES] = [
    24, 32, 48, 64, 80, 96, 112, 128, 144, 160, 176, 192, 208, 224, 240, 256, 512, 1024, 2048, 4096, 8192, 16384,
    32768, 65536,
];
/// kPreciseCategoryMaxSize FreeListMany.
pub const K_PRECISE_CATEGORY_MAX_SIZE: u32 = 256;
/// kMinBlockSize FreeList (3 * kTaggedSize).
pub const K_MIN_BLOCK_SIZE: u32 = 24;
/// last_category_ для FreeListMany (number_of_categories − 1).
pub const K_LAST_CATEGORY: i32 = (K_NUMBER_OF_CATEGORIES - 1) as i32;

/// SelectFreeListCategoryType эталона: точные категории до 256 (всё ниже
/// второго минимума в 0, иначе size >> 4 − 1), затем первый минимум
/// строго больше размера, иначе последняя категория.
pub fn select_free_list_category_type_of(size_in_bytes: u32, last_category: i32) -> i32 {
    if size_in_bytes <= K_PRECISE_CATEGORY_MAX_SIZE {
        if size_in_bytes < K_CATEGORIES_MIN[1] {
            return 0;
        }
        return ((size_in_bytes >> 4) as i32) - 1;
    }
    let mut cat = ((K_PRECISE_CATEGORY_MAX_SIZE >> 4) as i32) - 1;
    while cat < last_category {
        if size_in_bytes < K_CATEGORIES_MIN[(cat + 1) as usize] {
            return cat;
        }
        cat += 1;
    }
    last_category
}

/// Маршрут освобождения блока.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum FreeRoute {
    /// Блок меньше минимального: байты уходят в потраченное место.
    Wasted {
        /// Потраченные байты.
        bytes: u32,
    },
    /// Добавить блок в категорию списка.
    AddToCategory {
        /// Категория.
        category: i32,
    },
}

/// Free эталона: слишком малый блок не держит заголовок списка.
pub fn free_route_of(size_in_bytes: u32) -> FreeRoute {
    if size_in_bytes < K_MIN_BLOCK_SIZE {
        FreeRoute::Wasted { bytes: size_in_bytes }
    } else {
        FreeRoute::AddToCategory {
            category: select_free_list_category_type_of(size_in_bytes, K_LAST_CATEGORY),
        }
    }
}

/// План поиска Allocate: перебор категорий от выбранной (исключая её)
/// до последней, затем поиск по элементам последней.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct AllocateSearchPlan {
    /// Стартовая категория выбора.
    pub start_category: i32,
    /// Последняя категория с финальным поиском.
    pub last_category: i32,
}

/// План поиска Allocate эталона.
pub fn allocate_search_plan_of(size_in_bytes: u32) -> AllocateSearchPlan {
    AllocateSearchPlan {
        start_category: select_free_list_category_type_of(size_in_bytes, K_LAST_CATEGORY),
        last_category: K_LAST_CATEGORY,
    }
}

#[cfg(test)]
mod tests {
    use super::super::free_list_select::*;

    /// Проверяет константы категорий.
    #[test]
    fn category_constants() {
        assert_eq!(K_NUMBER_OF_CATEGORIES, 24);
        assert_eq!(K_CATEGORIES_MIN.len(), 24);
        assert_eq!(K_CATEGORIES_MIN[0], 24);
        assert_eq!(K_CATEGORIES_MIN[16], 512);
        assert_eq!(K_CATEGORIES_MIN[23], 65536);
        assert_eq!(K_PRECISE_CATEGORY_MAX_SIZE, 256);
        assert_eq!(K_MIN_BLOCK_SIZE, 24);
        assert_eq!(K_LAST_CATEGORY, 23);
    }

    /// Проверяет SelectFreeListCategoryType по точным и грубым категориям.
    #[test]
    fn select_category() {
        // Точные: всё ниже второго минимума в категорию 0, иначе size >> 4 − 1.
        assert_eq!(select_free_list_category_type_of(24, K_LAST_CATEGORY), 0);
        assert_eq!(select_free_list_category_type_of(31, K_LAST_CATEGORY), 0);
        assert_eq!(select_free_list_category_type_of(32, K_LAST_CATEGORY), 1);
        assert_eq!(select_free_list_category_type_of(48, K_LAST_CATEGORY), 2);
        assert_eq!(select_free_list_category_type_of(256, K_LAST_CATEGORY), 15);
        // Грубые: первый минимум строго больше.
        assert_eq!(select_free_list_category_type_of(257, K_LAST_CATEGORY), 15);
        assert_eq!(select_free_list_category_type_of(512, K_LAST_CATEGORY), 16);
        assert_eq!(select_free_list_category_type_of(1024, K_LAST_CATEGORY), 17);
        assert_eq!(select_free_list_category_type_of(65536, K_LAST_CATEGORY), 23);
        assert_eq!(select_free_list_category_type_of(100000, K_LAST_CATEGORY), 23);
    }

    /// Проверяет маршрут Free: слишком малый блок уходит в wasted.
    #[test]
    fn free_route() {
        assert_eq!(free_route_of(16), FreeRoute::Wasted { bytes: 16 });
        assert_eq!(free_route_of(24), FreeRoute::AddToCategory { category: 0 });
        assert_eq!(free_route_of(1024), FreeRoute::AddToCategory { category: 17 });
    }

    /// Проверяет план поиска Allocate: от выбранной категории до последней
    /// с финальным поиском по последней.
    #[test]
    fn allocate_search_plan() {
        assert_eq!(allocate_search_plan_of(48), AllocateSearchPlan { start_category: 2, last_category: 23 });
        assert_eq!(allocate_search_plan_of(100000), AllocateSearchPlan { start_category: 23, last_category: 23 });
    }
}
