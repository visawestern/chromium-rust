//! Обход `InvalidatePrototypeChainsInternal` и решение деоптимизации
//! `InvalidateOnePrototypeValidityCellInternal` (js-objects.cc) эталона R0
//! поверх отмены регистрации раунда 227.
//!
//! Вход: арена узлов дерева прототипов вызывающего слоя (наличие
//! PrototypeInfo, WeakArrayList пользователей, weak map-дети) и корень.
//! Выход: порядок посещения карт и признак деоптимизации.
//! Зависимости: нет.
//! Побочные эффекты: нет.
//! Безопасности: unsafe нет.


/// Узел дерева прототипов: карта с её PrototypeInfo и пользователями.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PrototypeTreeNode {
    /// У карты есть PrototypeInfo (TryGetPrototypeInfo).
    pub has_prototype_info: bool,
    /// prototype_users является WeakArrayList.
    pub users_is_weak_array: bool,
    /// Пользователи: Some(индекс) для weak map-пользователя, None иначе.
    pub users: Vec<Option<usize>>,
}

/// Порядок посещения карт InvalidatePrototypeChainsInternal: линейная цепочка
/// обходится циклом, первый weak map-ребёнок продолжает цепочку, каждый
/// следующий рекурсируется сразу, при отсутствии PrototypeInfo или
/// WeakArrayList обход ветки завершается.
pub fn invalidate_prototype_chains_order_of(nodes: &[PrototypeTreeNode], root: usize) -> Vec<usize> {
    let mut order = Vec::new();
    invoke(nodes, root, &mut order);
    order
}

/// Рекурсивный шаг обхода, повторяющий структуру эталона.
fn invoke(nodes: &[PrototypeTreeNode], root: usize, order: &mut Vec<usize>) {
    let mut map = Some(root);
    while let Some(current) = map {
        order.push(current);
        let node = &nodes[current];
        if !node.has_prototype_info || !node.users_is_weak_array {
            return;
        }
        let mut next_map: Option<usize> = None;
        for child in node.users.iter().flatten() {
            if next_map.is_none() {
                next_map = Some(*child);
            } else {
                invoke(nodes, *child, order);
            }
        }
        map = next_map;
    }
}

/// Деоптимизация PrototypeCheck-группы для словарной карты при трекинге
/// constness словарных свойств (хвост InvalidateOnePrototypeValidityCellInternal).
pub const fn prototype_check_deopt_needed_of(dict_const_tracking: bool, is_dictionary_map: bool) -> bool {
    dict_const_tracking && is_dictionary_map
}

#[cfg(test)]
mod tests {
    use super::super::invalidate_prototype_chains::*;

    /// Узел с пользователями-weak-map детьми.
    fn node(children: &[usize]) -> PrototypeTreeNode {
        PrototypeTreeNode {
            has_prototype_info: true,
            users_is_weak_array: true,
            users: children.iter().map(|child| Some(*child)).collect(),
        }
    }

    /// Узел без PrototypeInfo.
    fn leaf_without_info() -> PrototypeTreeNode {
        PrototypeTreeNode { has_prototype_info: false, users_is_weak_array: false, users: Vec::new() }
    }

    /// Проверяет порядок обхода дерева: первый ребёнок продолжает цикл,
    /// остальные рекурсируются сразу.
    #[test]
    fn traversal_order() {
        // 0 → [1, 2, 3], 2 → [4], 3 → [5], 1 → [].
        let nodes = vec![
            node(&[1, 2, 3]),
            node(&[]),
            node(&[4]),
            node(&[5]),
            node(&[]),
            node(&[]),
        ];
        assert_eq!(invalidate_prototype_chains_order_of(&nodes, 0), vec![0, 2, 4, 3, 5, 1]);
    }

    /// Проверяет остановку при отсутствии PrototypeInfo.
    #[test]
    fn stops_without_prototype_info() {
        let nodes = vec![PrototypeTreeNode { has_prototype_info: true, users_is_weak_array: true, users: vec![Some(1)] }, leaf_without_info()];
        assert_eq!(invalidate_prototype_chains_order_of(&nodes, 0), vec![0, 1]);
    }

    /// Проверяет остановку при пользователях не WeakArrayList.
    #[test]
    fn stops_without_weak_users() {
        let nodes = vec![
            PrototypeTreeNode { has_prototype_info: true, users_is_weak_array: false, users: vec![Some(1)] },
            node(&[]),
        ];
        assert_eq!(invalidate_prototype_chains_order_of(&nodes, 0), vec![0]);
    }

    /// Проверяет, что не-map и не-weak пользователи пропускаются.
    #[test]
    fn skips_non_map_users() {
        let nodes = vec![
            PrototypeTreeNode { has_prototype_info: true, users_is_weak_array: true, users: vec![None, Some(1)] },
            node(&[]),
        ];
        assert_eq!(invalidate_prototype_chains_order_of(&nodes, 0), vec![0, 1]);
    }

    /// Проверяет решение деоптимизации группы PrototypeCheck.
    #[test]
    fn prototype_check_deopt() {
        assert!(prototype_check_deopt_needed_of(true, true));
        assert!(!prototype_check_deopt_needed_of(true, false));
        assert!(!prototype_check_deopt_needed_of(false, true));
    }
}
