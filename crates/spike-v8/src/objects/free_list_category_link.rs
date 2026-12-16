//! `FreeList::AddCategory`/`RemoveCategory` и обновления кэша
//! `FreeListManyCached` (free-list.cc) эталона R0 поверх кэша раунда 244.
//!
//! Вход: индекс категории, её пустота/связность/размер, текущая голова и
//! соседи списка вызывающего слоя.
//! Выход: план вставки/удаления (перевязки и дельта доступных байт) и
//! вид обновления кэша.
//! Зависимости: нет.
//! Побочные эффекты: нет (планы записей для вызывающего).
//! Безопасности: unsafe нет.


/// План FreeList::AddCategory.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct AddCategoryPlan {
    /// Категория добавлена (непустая).
    pub added: bool,
    /// Верхняя категория получает prev на добавляемую.
    pub link_top_prev_to_category: bool,
    /// next добавляемой категории (старая голова).
    pub category_next: Option<i32>,
    /// Новая голова списка.
    pub new_top: i32,
    /// Прирост доступных байт.
    pub available_delta: u32,
}

/// AddCategory эталона: пустая категория не добавляется; иначе вставка
/// в голову двусвязного списка и прирост доступных байт. DCHECK типа
/// меньше числа категорий и DCHECK_NE(top, category) как assert.
pub fn add_category_plan_of(category_index: i32, category_is_empty: bool, top: Option<i32>, category_available: u32) -> AddCategoryPlan {
    if category_is_empty {
        return AddCategoryPlan {
            added: false,
            link_top_prev_to_category: false,
            category_next: top,
            new_top: top.unwrap_or(category_index),
            available_delta: 0,
        };
    }
    assert_ne!(top, Some(category_index), "AddCategory: категория не равна текущей голове");
    AddCategoryPlan {
        added: true,
        link_top_prev_to_category: top.is_some(),
        category_next: top,
        new_top: category_index,
        available_delta: category_available,
    }
}

/// План FreeList::RemoveCategory.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct RemoveCategoryPlan {
    /// Уменьшение доступных байт при связанной категории.
    pub decrease_available_by: Option<u32>,
    /// Новая голова списка.
    pub new_top: Option<i32>,
    /// Перевязка prev.next на next.
    pub prev_new_next: Option<(i32, Option<i32>)>,
    /// Перевязка next.prev на prev.
    pub next_new_prev: Option<(i32, Option<i32>)>,
}

/// RemoveCategory эталона: связанная категория уменьшает счётчик,
/// голова сдвигается на next, соседи перевязываются; поля категории
/// очищаются вызывающим.
pub fn remove_category_plan_of(category_index: i32, category_available: u32, is_linked: bool, top: Option<i32>, prev: Option<i32>, next: Option<i32>) -> RemoveCategoryPlan {
    RemoveCategoryPlan {
        decrease_available_by: if is_linked { Some(category_available) } else { None },
        new_top: if top == Some(category_index) { next } else { top },
        prev_new_next: prev.map(|p| (p, next)),
        next_new_prev: next.map(|n| (n, prev)),
    }
}

/// Обновление кэша FreeListManyCached после операции.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum CachedCategoryUpdate {
    /// Кэш не меняется.
    None,
    /// UpdateCacheAfterAddition для категории.
    AfterAddition {
        /// Категория.
        category: i32,
    },
    /// UpdateCacheAfterRemoval для категории.
    AfterRemoval {
        /// Категория.
        category: i32,
    },
}

/// Обновление после AddCategory: только при успешном добавлении.
pub const fn cached_add_category_update_of(was_added: bool, category_type: i32) -> CachedCategoryUpdate {
    if was_added {
        CachedCategoryUpdate::AfterAddition { category: category_type }
    } else {
        CachedCategoryUpdate::None
    }
}

/// Обновление после RemoveCategory: только если категория стала пустой
/// (categories_[type] == nullptr).
pub const fn cached_remove_category_update_of(category_type: i32, category_at_type_is_null: bool) -> CachedCategoryUpdate {
    if category_at_type_is_null {
        CachedCategoryUpdate::AfterRemoval { category: category_type }
    } else {
        CachedCategoryUpdate::None
    }
}

#[cfg(test)]
mod tests {
    use super::super::free_list_category_link::*;

    /// Проверяет план вставки категории в голову списка.
    #[test]
    fn add_category_plans() {
        let empty = add_category_plan_of(3, true, Some(5), 40);
        assert!(!empty.added);
        let with_top = add_category_plan_of(3, false, Some(5), 40);
        assert!(with_top.added);
        assert!(with_top.link_top_prev_to_category);
        assert_eq!(with_top.category_next, Some(5));
        assert_eq!(with_top.new_top, 3);
        assert_eq!(with_top.available_delta, 40);
        let without_top = add_category_plan_of(3, false, None, 16);
        assert!(without_top.added);
        assert!(!without_top.link_top_prev_to_category);
        assert_eq!(without_top.category_next, None);
    }

    /// Проверяет панику DCHECK_NE(top, category).
    #[test]
    #[should_panic]
    fn add_same_as_top_panics() {
        let _ = add_category_plan_of(3, false, Some(3), 40);
    }

    /// Проверяет план удаления категории из двусвязного списка.
    #[test]
    fn remove_category_plans() {
        let plan = remove_category_plan_of(3, 40, true, Some(3), Some(1), Some(7));
        assert_eq!(plan.decrease_available_by, Some(40));
        assert_eq!(plan.new_top, Some(7));
        assert_eq!(plan.prev_new_next, Some((1, Some(7))));
        assert_eq!(plan.next_new_prev, Some((7, Some(1))));
        // Не связана: счётчик не уменьшается; не top.
        let plan = remove_category_plan_of(3, 40, false, Some(5), None, None);
        assert_eq!(plan.decrease_available_by, None);
        assert_eq!(plan.new_top, Some(5));
        assert_eq!(plan.prev_new_next, None);
        assert_eq!(plan.next_new_prev, None);
    }

    /// Проверяет обновления кэша после Add/Remove в Cached-варианте.
    #[test]
    fn cached_updates() {
        assert_eq!(cached_add_category_update_of(false, 3), CachedCategoryUpdate::None);
        assert_eq!(
            cached_add_category_update_of(true, 3),
            CachedCategoryUpdate::AfterAddition { category: 3 }
        );
        assert_eq!(
            cached_remove_category_update_of(3, true),
            CachedCategoryUpdate::AfterRemoval { category: 3 }
        );
        assert_eq!(cached_remove_category_update_of(3, false), CachedCategoryUpdate::None);
    }
}
