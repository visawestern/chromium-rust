//! Выбор узлов FreeListCategory из `PickNodeFromList`,
//! `SearchForNodeInList`, `Free` и `UpdateCountersAfterAllocation`
//! (free-list.cc, free-list-inl.h) эталона R0.
//!
//! Вход: связный список узлов FreeSpace (размер и следующий) вызывающего
//! слоя, минимальный размер и доступные байты категории.
//! Выход: извлечённый узел, сдвиг вершины, новые счётчики и перевязанный
//! предыдущий узел.
//! Зависимости: нет.
//! Побочные эффекты: нет (план записей для вызывающего).
//! Безопасности: unsafe нет.


/// Узел связного списка FreeSpace: размер и следующий.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct FreeListNode {
    /// Размер блока в байтах.
    pub size: u32,
    /// Следующий узел или None.
    pub next: Option<u32>,
}

/// Исход PickNodeFromList.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct PickResult {
    /// Извлечённый узел.
    pub picked: Option<u32>,
    /// Размер извлечённого (0 при отказе).
    pub node_size: u32,
    /// Новая вершина.
    pub new_top: Option<u32>,
    /// Новые доступные байты.
    pub new_available: u32,
}

/// PickNodeFromList эталона: top меньше минимума оставляет всё как есть,
/// иначе вершина сдвигается на следующий и счётчик уменьшается.
pub fn pick_node_from_list_of(top: Option<u32>, minimum_size: u32, nodes: &[FreeListNode], available: u32) -> PickResult {
    let index = top.expect("PickNodeFromList: top не null");
    let node = nodes[index as usize];
    if node.size < minimum_size {
        return PickResult {
            picked: None,
            node_size: 0,
            new_top: top,
            new_available: available,
        };
    }
    PickResult {
        picked: Some(index),
        node_size: node.size,
        new_top: node.next,
        new_available: update_counters_after_allocation_of(available, node.size),
    }
}

/// Исход SearchForNodeInList.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct SearchResult {
    /// Найденный узел.
    pub found: Option<u32>,
    /// Размер найденного (0 при отсутствии).
    pub node_size: u32,
    /// Новая вершина.
    pub new_top: Option<u32>,
    /// Новые доступные байты.
    pub new_available: u32,
    /// Предыдущий узел, чей next перевязывается на next найденного.
    pub relinked_prev: Option<u32>,
}

/// SearchForNodeInList эталона: первый узел размера не меньше минимума;
/// сдвиг вершины при найденном top и перевязка предыдущего на следующий.
pub fn search_for_node_in_list_of(top: Option<u32>, minimum_size: u32, nodes: &[FreeListNode], available: u32) -> SearchResult {
    let mut prev: Option<u32> = None;
    let mut current = top;
    while let Some(index) = current {
        let node = nodes[index as usize];
        if node.size >= minimum_size {
            let new_available = update_counters_after_allocation_of(available, node.size);
            let new_top = if Some(index) == top { node.next } else { top };
            let relinked_prev = if prev.is_some() { prev } else { None };
            return SearchResult {
                found: Some(index),
                node_size: node.size,
                new_top,
                new_available,
                relinked_prev,
            };
        }
        prev = Some(index);
        current = node.next;
    }
    SearchResult {
        found: None,
        node_size: 0,
        new_top: top,
        new_available: available,
        relinked_prev: None,
    }
}

/// Исход Free.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct FreeResult {
    /// Новая вершина (освобождённый блок).
    pub new_top: u32,
    /// Новые доступные байты.
    pub new_available: u32,
}

/// Free эталона: освобождённый блок становится вершиной, счётчик растёт.
pub fn free_node_of(freed_index: u32, size: u32, _old_top: Option<u32>, available: u32) -> FreeResult {
    FreeResult {
        new_top: freed_index,
        new_available: available + size,
    }
}

/// UpdateCountersAfterAllocation: доступные байты минус размер с DCHECK_GE как assert.
pub fn update_counters_after_allocation_of(available: u32, allocation_size: u32) -> u32 {
    assert!(available >= allocation_size, "FreeListCategory: доступных байт не меньше размера");
    available - allocation_size
}

/// is_linked эталона: есть prev, next или категория является вершиной владельца.
pub const fn is_linked_of(has_prev: bool, has_next: bool, owner_top_is_this: bool) -> bool {
    has_prev || has_next || owner_top_is_this
}

#[cfg(test)]
mod tests {
    use super::super::free_list_nodes::*;

    /// Узел списка.
    fn node(size: u32, next: Option<u32>) -> FreeListNode {
        FreeListNode { size, next }
    }

    /// Проверяет PickNodeFromList: отказ малого top и извлечение достаточного.
    #[test]
    fn pick_node() {
        let nodes = [node(40, Some(1)), node(24, None)];
        // Top меньше минимума: ничего не извлекается.
        let result = pick_node_from_list_of(Some(0), 50, &nodes, 64);
        assert_eq!(result.picked, None);
        assert_eq!(result.node_size, 0);
        assert_eq!(result.new_top, Some(0));
        assert_eq!(result.new_available, 64);
        // Достаточный top извлекается, вершина сдвигается.
        let result = pick_node_from_list_of(Some(0), 40, &nodes, 64);
        assert_eq!(result.picked, Some(0));
        assert_eq!(result.node_size, 40);
        assert_eq!(result.new_top, Some(1));
        assert_eq!(result.new_available, 24);
    }

    /// Проверяет панику пустого top (DCHECK оригинала).
    #[test]
    #[should_panic]
    fn pick_empty_panics() {
        let nodes = [node(40, None)];
        let _ = pick_node_from_list_of(None, 40, &nodes, 40);
    }

    /// Проверяет SearchForNodeInList: первый подходящий, сдвиг top и перевязку.
    #[test]
    fn search_node() {
        let nodes = [node(16, Some(1)), node(32, Some(2)), node(64, None)];
        // Первый подходящий не top: перевязка предыдущего.
        let result = search_for_node_in_list_of(Some(0), 32, &nodes, 112);
        assert_eq!(result.found, Some(1));
        assert_eq!(result.node_size, 32);
        assert_eq!(result.new_top, Some(0));
        assert_eq!(result.new_available, 80);
        assert_eq!(result.relinked_prev, Some(0));
        // Top подходит: вершина сдвигается.
        let result = search_for_node_in_list_of(Some(0), 16, &nodes, 112);
        assert_eq!(result.found, Some(0));
        assert_eq!(result.new_top, Some(1));
        assert_eq!(result.relinked_prev, None);
        // Ничего не найдено.
        let result = search_for_node_in_list_of(Some(0), 100, &nodes, 112);
        assert_eq!(result.found, None);
        assert_eq!(result.new_top, Some(0));
        assert_eq!(result.new_available, 112);
    }

    /// Проверяет добавление освобождённого блока в голову.
    #[test]
    fn free_node() {
        let result = free_node_of(7, 24, Some(5), 100);
        assert_eq!(result.new_top, 7);
        assert_eq!(result.new_available, 124);
        let result = free_node_of(7, 24, None, 0);
        assert_eq!(result.new_top, 7);
        assert_eq!(result.new_available, 24);
    }

    /// Проверяет счётчики и связность категории.
    #[test]
    fn counters_and_linkage() {
        assert_eq!(update_counters_after_allocation_of(100, 40), 60);
        assert!(is_linked_of(true, false, false));
        assert!(is_linked_of(false, true, false));
        assert!(is_linked_of(false, false, true));
        assert!(!is_linked_of(false, false, false));
    }

    /// Проверяет панику счётчика при недостатке доступного (DCHECK_GE).
    #[test]
    #[should_panic]
    fn counters_underflow_panics() {
        let _ = update_counters_after_allocation_of(10, 40);
    }
}
