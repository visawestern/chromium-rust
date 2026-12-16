//! `Factory::CopyArrayAndGrow` (factory.cc) эталона R0: план новой
//! длины, копирование старых элементов и заполнение хвоста undefined.
//!
//! Вход: старые слова массива вызывающего, целевые слова, прирост и
//! слово undefined; колбэк копирования элемента.
//! Выход: план (старая/новая длина) и заполненные целевые слова.
//! Зависимости: нет.
//! Побочные эффекты: записывает целевые слова; паника при DCHECK.
//! Безопасности: unsafe нет (границы проверяются паникой).


/// kMaxInt: максимум длины массива.
pub const K_MAX_INT: u32 = i32::MAX as u32;

/// План роста: длины до и после.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct GrowPlan {
    /// Длина исходного массива.
    pub old_len: u32,
    /// Длина результата.
    pub new_len: u32,
}

/// CopyArrayAndGrow план эталона: прирост положителен, сумма не больше kMaxInt.
pub fn grow_plan_of(old_len: u32, grow_by: u32) -> GrowPlan {
    assert!(grow_by > 0, "CopyArrayAndGrow: grow_by обязан быть положительным");
    let new_len = old_len as u64 + grow_by as u64;
    assert!(new_len <= K_MAX_INT as u64, "CopyArrayAndGrow: длина не больше kMaxInt");
    GrowPlan {
        old_len,
        new_len: new_len as u32,
    }
}

/// Копирует старые слова в целевые с колбэком на элемент (барьерная
/// политика вызывающего), затем заполняет хвост до новой длины undefined.
pub fn copy_and_grow_words_of<W: FnMut(usize, usize)>(
    src_words: &[usize],
    dst_words: &mut [usize],
    grow_by: u32,
    undefined_word: usize,
    copy_element: &mut W,
) -> GrowPlan {
    let plan = grow_plan_of(src_words.len() as u32, grow_by);
    assert!(
        dst_words.len() as u32 >= plan.new_len,
        "CopyArrayAndGrow: целевой буфер обязан вмещать новую длину"
    );
    for i in 0..plan.old_len as usize {
        copy_element(i, i);
        dst_words[i] = src_words[i];
    }
    for word in dst_words.iter_mut().take(plan.new_len as usize).skip(plan.old_len as usize) {
        *word = undefined_word;
    }
    plan
}

#[cfg(test)]
mod tests {
    use super::super::array_grow::*;
    use std::cell::RefCell;

    /// Проверяет план роста и границы kMaxInt.
    #[test]
    fn grow_plan() {
        assert_eq!(grow_plan_of(3, 2), GrowPlan { old_len: 3, new_len: 5 });
        assert_eq!(grow_plan_of(0, 1), GrowPlan { old_len: 0, new_len: 1 });
        assert_eq!(K_MAX_INT, i32::MAX as u32);
    }

    /// Проверяет панику нулевого прироста (DCHECK_LT(0, grow_by)).
    #[test]
    #[should_panic]
    fn zero_grow_panics() {
        let _ = grow_plan_of(3, 0);
    }

    /// Проверяет панику превышения kMaxInt (DCHECK_LE).
    #[test]
    #[should_panic]
    fn too_big_grow_panics() {
        let _ = grow_plan_of(K_MAX_INT, 1);
    }

    /// Проверяет копирование старых элементов и заполнение хвоста undefined.
    #[test]
    fn copy_and_fill_tail() {
        let src = [10usize, 20, 30];
        let mut dst = [0xFFusize; 5];
        let log: RefCell<Vec<(usize, usize)>> = RefCell::new(Vec::new());
        let mut copy = |dst_index: usize, src_index: usize| log.borrow_mut().push((dst_index, src_index));
        let plan = copy_and_grow_words_of(&src, &mut dst, 2, 0x4D01, &mut copy);
        assert_eq!(plan, GrowPlan { old_len: 3, new_len: 5 });
        assert_eq!(dst, [10, 20, 30, 0x4D01, 0x4D01]);
        assert_eq!(*log.borrow(), vec![(0, 0), (1, 1), (2, 2)]);
    }

    /// Проверяет панику недостаточного целевого буфера (граница порта).
    #[test]
    #[should_panic]
    fn short_destination_panics() {
        let src = [10usize, 20, 30];
        let mut dst = [0usize; 4];
        let mut copy = |_d: usize, _s: usize| {};
        let _ = copy_and_grow_words_of(&src, &mut dst, 2, 0, &mut copy);
    }
}
