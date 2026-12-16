//! `ConsStringIterator` (string.h, string-inl.h, string.cc) эталона R0:
//! итеративный перезапускаемый обход cons-дерева с кольцевым стеком кадров.
//!
//! Вход: корень cons-дерева (или None) и начальное смещение.
//! Выход: очередной лист-строка и offset_out (позиция старта в листе для
//! первого листа, как в эталоне).
//! Зависимости: [`super::cons_string`], [`super::string::length`],
//! [`super::heap_object`], [`super::map`], [`super::instance_type`].
//! Побочные эффекты: состояние итератора; паника при нарушении DCHECK.
//! Безопасности: методы unsafe требуют валидное cons-дерево из String.

use super::cons_string::{first, second};
use super::heap_object::map_word_relaxed;
use super::instance_type::is_cons_string;
use super::map::instance_type;
use super::string::length;
use super::tagged::{ConsString, String, Tagged};

/// Размер кольцевого стека кадров (kStackSize).
pub const K_STACK_SIZE: i32 = 32;
/// Маска кольцевого стека (kDepthMask).
pub const K_DEPTH_MASK: i32 = K_STACK_SIZE - 1;

/// Индекс кадра для глубины (OffsetForDepth).
pub const fn offset_for_depth(depth: i32) -> i32 {
    depth & K_DEPTH_MASK
}

/// Итератор cons-дерева (ConsStringIterator эталона).
#[derive(Clone, Copy)]
pub struct ConsStringIterator {
    root: Option<Tagged<ConsString>>,
    frames: [Option<Tagged<ConsString>>; K_STACK_SIZE as usize],
    depth: i32,
    maximum_depth: i32,
    consumed: u32,
}

impl Default for ConsStringIterator {
    /// Конструктор по умолчанию: пустой итератор.
    fn default() -> Self {
        Self::new()
    }
}

impl ConsStringIterator {
    /// Пустой итератор (конструктор по умолчанию).
    pub const fn new() -> Self {
        Self {
            root: None,
            frames: [None; K_STACK_SIZE as usize],
            depth: 0,
            maximum_depth: 0,
            consumed: 0,
        }
    }

    /// Сброс на корень и смещение (Reset): None сразу даёт пустой обход.
    ///
    /// Вход: `cons_string`; `offset`. Выход: нет.
    /// Зависимости: [`Self::initialize`]. Побочные эффекты: состояние.
    ///
    /// # Safety
    /// Дерево обязано быть валидным cons-деревом String; требование
    /// безопасности.
    pub unsafe fn reset(&mut self, cons_string: Option<Tagged<ConsString>>, offset: u32) {
        self.depth = 0;
        let Some(cons_string) = cons_string else {
            return;
        };
        // SAFETY: контракт функции.
        unsafe { self.initialize(cons_string, offset) };
    }

    /// Инициализация (Initialize): принудительно «переполненный» стек,
    /// чтобы первый Next пошёл в Search.
    ///
    /// # Safety
    /// Дерево обязано быть валидным; требование безопасности.
    unsafe fn initialize(&mut self, cons_string: Tagged<ConsString>, offset: u32) {
        self.root = Some(cons_string);
        self.consumed = offset;
        self.depth = 1;
        self.maximum_depth = K_STACK_SIZE + self.depth;
        assert!(
            self.stack_blown(),
            "ConsStringIterator: стек обязан быть переполнен для рестарта"
        );
    }

    /// Следующий лист (Next): offset_out обнуляется; при пустой глубине
    /// сразу None.
    ///
    /// Вход: `offset_out`. Выход: лист или None.
    /// Зависимости: [`Self::continue_descent`]. Побочные эффекты: состояние.
    ///
    /// # Safety
    /// Дерево итератора обязано быть валидным; требование безопасности.
    pub unsafe fn next(&mut self, offset_out: &mut u32) -> Option<Tagged<String>> {
        *offset_out = 0;
        if self.depth == 0 {
            return None;
        }
        // SAFETY: контракт функции.
        unsafe { self.continue_descent(offset_out) }
    }

    /// Продолжение обхода (Continue): сначала следующий лист со стека,
    /// при переполнении — рестарт поиском от корня.
    ///
    /// # Safety
    /// Дерево итератора обязано быть валидным; требование безопасности.
    unsafe fn continue_descent(&mut self, offset_out: &mut u32) -> Option<Tagged<String>> {
        assert_ne!(self.depth, 0, "Continue: глубина не ноль");
        assert_eq!(*offset_out, 0, "Continue: offset_out нулевой");
        let mut blew_stack = self.stack_blown();
        let mut string = None;
        if !blew_stack {
            // SAFETY: контракт функции.
            string = unsafe { self.next_leaf(&mut blew_stack) };
        }
        if blew_stack {
            assert!(string.is_none(), "Continue: при переполнении листа нет");
            // SAFETY: контракт функции.
            string = unsafe { self.search(offset_out) };
        }
        if string.is_none() {
            // SAFETY: пустой сброс безопасен.
            unsafe { self.reset(None, 0) };
        }
        string
    }

    /// Поиск листа, содержащего начальное смещение (Search): спуск от
    /// корня с восстановлением стека кадров.
    ///
    /// # Safety
    /// Дерево итератора обязано быть валидным; требование безопасности.
    unsafe fn search(&mut self, offset_out: &mut u32) -> Option<Tagged<String>> {
        let mut cons_string = self.root.expect("Search: корень задан");
        self.depth = 1;
        self.maximum_depth = 1;
        self.frames[0] = Some(cons_string);
        let consumed = self.consumed;
        let mut offset = 0u32;
        loop {
            // SAFETY: контракт функции и валидные части дерева.
            let mut string = unsafe { first(cons_string) };
            // SAFETY: валидная строка.
            let mut string_length = unsafe { length(string) };
            if consumed < offset + string_length {
                // SAFETY: валидная строка.
                let instance_type = unsafe { instance_type_of(string) };
                if is_cons_string(instance_type) {
                    cons_string = string.unchecked_cast();
                    self.push_left(cons_string);
                    continue;
                }
                self.adjust_maximum_depth();
            } else {
                offset += string_length;
                // SAFETY: валидная часть дерева.
                string = unsafe { second(cons_string) };
                // SAFETY: валидная строка.
                let instance_type = unsafe { instance_type_of(string) };
                if is_cons_string(instance_type) {
                    cons_string = string.unchecked_cast();
                    self.push_right(cons_string);
                    continue;
                }
                // SAFETY: валидная строка.
                string_length = unsafe { length(string) };
                if string_length == 0 {
                    // SAFETY: пустой сброс безопасен.
                    unsafe { self.reset(None, 0) };
                    return None;
                }
                self.adjust_maximum_depth();
                self.pop();
            }
            assert_ne!(string_length, 0, "Search: длина листа не ноль");
            self.consumed = offset + string_length;
            *offset_out = consumed.wrapping_sub(offset);
            return Some(string);
        }
    }

    /// Следующий лист со стека (NextLeaf): правые части, затем спуск по
    /// левым, пустые части пропускаются.
    ///
    /// # Safety
    /// Дерево итератора обязано быть валидным; требование безопасности.
    unsafe fn next_leaf(&mut self, blew_stack: &mut bool) -> Option<Tagged<String>> {
        loop {
            if self.depth == 0 {
                *blew_stack = false;
                return None;
            }
            if self.stack_blown() {
                *blew_stack = true;
                return None;
            }
            let cons_string = self.frames[offset_for_depth(self.depth - 1) as usize]
                .expect("NextLeaf: кадр стека задан");
            // SAFETY: валидная часть дерева.
            let mut string = unsafe { second(cons_string) };
            // SAFETY: валидная строка.
            let instance_type = unsafe { instance_type_of(string) };
            if !is_cons_string(instance_type) {
                self.pop();
                // SAFETY: валидная строка.
                let string_length = unsafe { length(string) };
                if string_length == 0 {
                    continue;
                }
                self.consumed += string_length;
                return Some(string);
            }
            let mut cons_string = string.unchecked_cast::<ConsString>();
            self.push_right(cons_string);
            loop {
                // SAFETY: валидная часть дерева.
                string = unsafe { first(cons_string) };
                // SAFETY: валидная строка.
                let instance_type = unsafe { instance_type_of(string) };
                if !is_cons_string(instance_type) {
                    self.adjust_maximum_depth();
                    // SAFETY: валидная строка.
                    let string_length = unsafe { length(string) };
                    if string_length == 0 {
                        break;
                    }
                    self.consumed += string_length;
                    return Some(string);
                }
                cons_string = string.unchecked_cast();
                self.push_left(cons_string);
            }
        }
    }

    /// Кладёт кадр на глубину и увеличивает её (PushLeft).
    fn push_left(&mut self, string: Tagged<ConsString>) {
        self.frames[offset_for_depth(self.depth) as usize] = Some(string);
        self.depth += 1;
    }

    /// Заменяет верхний кадр (PushRight).
    fn push_right(&mut self, string: Tagged<ConsString>) {
        self.frames[offset_for_depth(self.depth - 1) as usize] = Some(string);
    }

    /// Обновляет максимальную глубину (AdjustMaximumDepth).
    fn adjust_maximum_depth(&mut self) {
        if self.depth > self.maximum_depth {
            self.maximum_depth = self.depth;
        }
    }

    /// Снимает кадр (Pop).
    fn pop(&mut self) {
        assert!(self.depth > 0, "Pop: глубина больше нуля");
        assert!(
            self.depth <= self.maximum_depth,
            "Pop: глубина не больше максимальной"
        );
        self.depth -= 1;
    }

    /// Переполнен ли стек (StackBlown).
    const fn stack_blown(&self) -> bool {
        self.maximum_depth - self.depth == K_STACK_SIZE
    }
}

/// InstanceType строки через карту.
///
/// # Safety
/// Строка обязана быть валидной String; требование безопасности.
unsafe fn instance_type_of(string: Tagged<String>) -> u16 {
    // SAFETY: контракт функции.
    let map = unsafe { map_word_relaxed(string.unchecked_cast()) }.to_map();
    // SAFETY: карта валидной строки.
    unsafe { instance_type(map) }
}

#[cfg(test)]
mod tests {
    use super::super::cons_string_iterator::*;
    use super::super::cons_string::{K_CONS_STRING_FIRST_OFFSET, K_CONS_STRING_SECOND_OFFSET};
    use super::super::instance_type::{CONS_TWO_BYTE_STRING_TYPE, SEQ_ONE_BYTE_STRING_TYPE};
    use super::super::map::set_instance_type;
    use super::super::map_word::MapWord;
    use super::super::string::set_length;
    use super::super::tagged::{ConsString, Map, String, Tagged};

    /// Выровненный буфер строки на 48 байт.
    #[repr(align(8))]
    struct StringBuffer([u8; 48]);

    /// Выровненный буфер карты на 72 байта.
    #[repr(align(8))]
    struct MapBytes([u8; 72]);

    /// Карта cons и карта листа последовательной строки.
    struct Maps {
        cons: Tagged<Map>,
        leaf: Tagged<Map>,
    }

    /// Создаёт две карты и отдаёт замыканию.
    fn with_maps<R>(f: impl FnOnce(Maps) -> R) -> R {
        let mut cons_buf = MapBytes([0u8; 72]);
        let mut leaf_buf = MapBytes([0u8; 72]);
        let cons = Tagged::<Map>::from_heap_address(std::ptr::addr_of_mut!(cons_buf.0) as usize);
        let leaf = Tagged::<Map>::from_heap_address(std::ptr::addr_of_mut!(leaf_buf.0) as usize);
        // SAFETY: карты внутри валидных выровненных буферов.
        unsafe {
            set_instance_type(cons, CONS_TWO_BYTE_STRING_TYPE);
            set_instance_type(leaf, SEQ_ONE_BYTE_STRING_TYPE);
        }
        f(Maps { cons, leaf })
    }

    /// Создаёт строку в буфере и отдаёт замыканию её и адрес буфера.
    fn with_string<R>(f: impl FnOnce(Tagged<String>, usize) -> R) -> R {
        let mut buf = StringBuffer([0u8; 48]);
        let base = std::ptr::addr_of_mut!(buf.0) as usize;
        let string = Tagged::<String>::from_heap_address(base);
        f(string, base)
    }

    /// Заполняет cons-узел: карта, длина, первая и вторая части.
    ///
    /// # Safety
    /// Буфер узла обязан быть валидным; части валидными строками.
    /// Требование безопасности.
    unsafe fn init_cons(
        cons: Tagged<String>,
        base: usize,
        map: Tagged<Map>,
        length: u32,
        first: Tagged<String>,
        second: Tagged<String>,
    ) {
        // SAFETY: буфер узла валиден; карта и части валидны.
        unsafe {
            std::ptr::write(base as *mut usize, MapWord::from_map(map).ptr());
            set_length(cons, length);
            std::ptr::write((base + K_CONS_STRING_FIRST_OFFSET) as *mut usize, first.ptr());
            std::ptr::write((base + K_CONS_STRING_SECOND_OFFSET) as *mut usize, second.ptr());
        }
    }

    /// Заполняет лист: карта и длина.
    ///
    /// # Safety
    /// Буфер листа обязан быть валидным.
    /// Требование безопасности.
    unsafe fn init_leaf(leaf: Tagged<String>, base: usize, map: Tagged<Map>, length: u32) {
        // SAFETY: буфер листа валиден.
        unsafe {
            std::ptr::write(base as *mut usize, MapWord::from_map(map).ptr());
            set_length(leaf, length);
        }
    }

    /// Проверяет обход вложенного cons-дерева с нулевым и ненулевым
    /// смещением: порядок листьев и offset_out.
    #[test]
    fn iterates_nested_cons() {
        with_maps(|maps| {
            with_string(|ab, ab_base| {
                with_string(|cd, cd_base| {
                    with_string(|empty, empty_base| {
                        with_string(|inner, inner_base| {
                            with_string(|root, root_base| {
                                // SAFETY: все узлы в валидных буферах.
                                unsafe {
                                    init_leaf(ab, ab_base, maps.leaf, 2);
                                    init_leaf(cd, cd_base, maps.leaf, 2);
                                    init_leaf(empty, empty_base, maps.leaf, 0);
                                    init_cons(inner, inner_base, maps.cons, 2, cd, empty);
                                    init_cons(root, root_base, maps.cons, 4, ab, inner);
                                    let mut iter = ConsStringIterator::new();
                                    iter.reset(Some(root.unchecked_cast()), 0);
                                    let mut offset = 0;
                                    assert_eq!(iter.next(&mut offset).map(|s| s.ptr()), Some(ab.ptr()));
                                    assert_eq!(offset, 0);
                                    assert_eq!(iter.next(&mut offset).map(|s| s.ptr()), Some(cd.ptr()));
                                    assert_eq!(offset, 0);
                                    assert_eq!(iter.next(&mut offset), None);
                                    // Ненулевое смещение попадает в первый лист.
                                    iter.reset(Some(root.unchecked_cast()), 1);
                                    assert_eq!(iter.next(&mut offset).map(|s| s.ptr()), Some(ab.ptr()));
                                    assert_eq!(offset, 1);
                                    assert_eq!(iter.next(&mut offset).map(|s| s.ptr()), Some(cd.ptr()));
                                    assert_eq!(offset, 0);
                                }
                            })
                        })
                    })
                })
            })
        });
    }

    /// Проверяет плоскую cons и смещение за пределами строки: плоская
    /// отдаёт левую часть, за пределами — null.
    #[test]
    fn flat_and_out_of_range() {
        with_maps(|maps| {
            with_string(|left, left_base| {
                with_string(|empty, empty_base| {
                    with_string(|root, root_base| {
                        // SAFETY: все узлы в валидных буферах.
                        unsafe {
                            init_leaf(left, left_base, maps.leaf, 3);
                            init_leaf(empty, empty_base, maps.leaf, 0);
                            init_cons(root, root_base, maps.cons, 3, left, empty);
                            let mut iter = ConsStringIterator::new();
                            iter.reset(Some(root.unchecked_cast()), 0);
                            let mut offset = 0;
                            assert_eq!(iter.next(&mut offset).map(|s| s.ptr()), Some(left.ptr()));
                            assert_eq!(iter.next(&mut offset), None);
                            // Смещение за пределами: правый пустой лист.
                            iter.reset(Some(root.unchecked_cast()), 5);
                            assert_eq!(iter.next(&mut offset), None);
                        }
                    })
                })
            })
        });
    }

    /// Проверяет пустой корень: Next сразу null.
    #[test]
    fn null_root() {
        let mut iter = ConsStringIterator::new();
        // SAFETY: пустой корень валиден, дерево не читается.
        unsafe {
            iter.reset(None, 0);
            let mut offset = 0;
            assert_eq!(iter.next(&mut offset), None);
        }
    }

    /// Проверяет helper глубины: маска кольцевого стека.
    #[test]
    fn depth_helpers() {
        assert_eq!(K_STACK_SIZE, 32);
        assert_eq!(offset_for_depth(0), 0);
        assert_eq!(offset_for_depth(32), 0);
        assert_eq!(offset_for_depth(33), 1);
    }

    /// Проверяет DCHECK глубины в Pop.
    #[test]
    #[should_panic]
    fn pop_empty_panics() {
        let mut iter = ConsStringIterator::new();
        iter.pop();
    }

    /// Проверяет приведение типа корня: ConsString.
    fn _type_check(cons: Tagged<ConsString>) -> Tagged<String> {
        cons.unchecked_cast()
    }
}
