//! Порт `base::RingBuffer` (`src/base/ring-buffer.h`) эталона R0:
//! кольцевой буфер фиксированной ёмкости с редукцией.
//!
//! Вход: значения T вызывающего слоя.
//! Выход: размер, пустота, редукция от новых к старым.
//! Зависимости: нет.
//! Побочные эффекты: Push/Clear меняют буфер.
//! T ограничен Copy + Default (в C++ элементы создаются по умолчанию).
//! Безопасности: unsafe нет.


/// Кольцевой буфер фиксированной ёмкости (RingBuffer эталона).
#[derive(Debug, Clone)]
pub struct RingBuffer<T, const N: usize> {
    elements: [T; N],
    pos: usize,
    is_full: bool,
}

impl<T: Copy + Default, const N: usize> RingBuffer<T, N> {
    /// Ёмкость буфера (kSize эталона).
    pub const K_SIZE: usize = N;

    /// Пустой буфер.
    pub fn new() -> Self {
        Self {
            elements: [T::default(); N],
            pos: 0,
            is_full: false,
        }
    }

    /// Добавляет значение; при переполнении затирает старейшее.
    pub fn push(&mut self, value: T) {
        self.elements[self.pos] = value;
        self.pos += 1;
        if self.pos == N {
            self.pos = 0;
            self.is_full = true;
        }
    }

    /// Текущий размер (Size эталона).
    pub fn size(&self) -> usize {
        if self.is_full {
            N
        } else {
            self.pos
        }
    }

    /// Пуст ли буфер (Empty эталона).
    pub fn empty(&self) -> bool {
        self.size() == 0
    }

    /// Очищает буфер (Clear эталона).
    pub fn clear(&mut self) {
        self.pos = 0;
        self.is_full = false;
    }

    /// Редукция от новых элементов к старым (Reduce эталона): сначала
    /// элементы до позиции в обратном порядке, затем при полном кольце
    /// остальные.
    pub fn reduce(&self, callback: impl Fn(T, T) -> T, initial: T) -> T {
        let mut result = initial;
        let mut i = self.pos;
        while i > 0 {
            result = callback(result, self.elements[i - 1]);
            i -= 1;
        }
        if !self.is_full {
            return result;
        }
        let mut i = N;
        while i > self.pos {
            result = callback(result, self.elements[i - 1]);
            i -= 1;
        }
        result
    }
}

impl<T: Copy + Default, const N: usize> Default for RingBuffer<T, N> {
    /// Пустой буфер.
    fn default() -> Self {
        Self::new()
    }
}

#[cfg(test)]
mod tests {
    use super::super::ring_buffer::*;

    /// Проверяет размер, пустоту, очистку и переполнение.
    #[test]
    fn size_and_clear() {
        let mut ring = RingBuffer::<u8, 4>::new();
        assert_eq!(RingBuffer::<u8, 4>::K_SIZE, 4);
        assert!(ring.empty());
        assert_eq!(ring.size(), 0);
        ring.push(1);
        ring.push(2);
        assert_eq!(ring.size(), 2);
        assert!(!ring.empty());
        ring.push(3);
        ring.push(4);
        ring.push(5);
        // После переполнения размер равен ёмкости.
        assert_eq!(ring.size(), 4);
        ring.clear();
        assert!(ring.empty());
        assert_eq!(ring.size(), 0);
    }

    /// Проверяет Reduce: обход от новых к старым с кольцевым обёртыванием.
    #[test]
    fn reduce_order() {
        let mut ring = RingBuffer::<u32, 4>::new();
        ring.push(1);
        ring.push(2);
        assert_eq!(ring.reduce(|acc, value| acc * 10 + value, 0), 21);
        ring.push(3);
        ring.push(4);
        // Полное кольцо: 4, 3, 2, 1 в порядке от новых к старым.
        assert_eq!(ring.reduce(|acc, value| acc * 10 + value, 0), 4321);
        ring.push(5);
        // Позиция обёрнута: 5, 4, 3, 2.
        assert_eq!(ring.reduce(|acc, value| acc * 10 + value, 0), 5432);
    }

    /// Проверяет, что Reduce не меняет содержимое.
    #[test]
    fn reduce_is_pure() {
        let mut ring = RingBuffer::<u8, 2>::new();
        ring.push(7);
        let _ = ring.reduce(|acc, value| acc + value, 0);
        assert_eq!(ring.size(), 1);
        assert_eq!(ring.reduce(|acc, value| acc + value, 0), 7);
    }
}
