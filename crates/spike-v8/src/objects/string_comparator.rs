//! `StringComparator` (string-comparator.h/-cc) эталона R0:
//! почанковое сравнение строк через ConsStringIterator и VisitFlat.
//!
//! Вход: две строки вызывающего слоя.
//! Выход: равны ли строки.
//! Зависимости: [`super::cons_string_iterator`], [`super::string_visit_flat`],
//! [`super::string_character_stream`], [`super::string`].
//! Побочные эффекты: паника для внешних строк (данные у вызывающего слоя).
//! Безопасности: функция equals unsafe требует валидные строки и части.


use super::cons_string_iterator::ConsStringIterator;
use super::string_character_stream::CharacterBuffer;
use super::string_visit_flat::{visit_flat_of, VisitFlatOutcome};
use super::tagged::{ConsString, String, Tagged};

/// Состояние одной стороны сравнения (StringComparator::State):
/// итератор cons-дерева, текущий буфер и позиция в нём.
#[derive(Clone, Copy)]
struct ComparatorState {
    iter: ConsStringIterator,
    buffer: Option<CharacterBuffer>,
    position: usize,
}

impl ComparatorState {
    /// Пустое состояние (is_one_byte_ = true, длина 0).
    const fn new() -> Self {
        Self {
            iter: ConsStringIterator::new(),
            buffer: None,
            position: 0,
        }
    }

    /// Длина текущего буфера.
    const fn buffer_length(&self) -> usize {
        match self.buffer {
            None => 0,
            Some(CharacterBuffer::OneByte(chars)) => chars.len(),
            Some(CharacterBuffer::TwoByte(chars)) => chars.len(),
            Some(CharacterBuffer::External { length, .. }) => length as usize,
        }
    }

    /// Инициализация на строке (State::Init): VisitFlat, настройка
    /// итератора и чтение первого листа.
    ///
    /// # Safety
    /// Строка и части обязаны быть валидными String; требование безопасности.
    unsafe fn init(&mut self, string: Tagged<String>) {
        // SAFETY: контракт функции.
        let cons = unsafe { visit_flat(self, string, 0) };
        // SAFETY: контракт функции.
        unsafe { self.iter.reset(cons, 0) };
        if cons.is_some() {
            let mut offset = 0;
            // SAFETY: контракт функции.
            let next = unsafe { self.iter.next(&mut offset) };
            assert_eq!(offset, 0, "StringComparator: offset_out ноль");
            let next = next.expect("StringComparator: следующий лист есть");
            // SAFETY: контракт функции.
            unsafe { visit_flat(self, next, 0) };
        }
    }

    /// Продвижение на consumed символов (State::Advance): сдвиг в буфере
    /// или переход к следующему листу.
    ///
    /// # Safety
    /// Состояние обязано держать валидную строку; требование безопасности.
    unsafe fn advance(&mut self, consumed: usize) {
        assert!(
            consumed <= self.buffer_length(),
            "StringComparator: consumed не больше буфера"
        );
        if self.buffer_length() != consumed {
            self.position += consumed;
            return;
        }
        let mut offset = 0;
        // SAFETY: контракт функции.
        let next = unsafe { self.iter.next(&mut offset) };
        assert_eq!(offset, 0, "StringComparator: offset_out ноль");
        let next = next.expect("StringComparator: следующий лист есть");
        // SAFETY: контракт функции.
        unsafe { visit_flat(self, next, 0) };
    }
}

/// Посещает плоскую часть строки и заполняет буфер состояния; при cons
/// возвращает его итератору.
///
/// # Safety
/// Строка и части обязаны быть валидными String; требование безопасности.
unsafe fn visit_flat(
    state: &mut ComparatorState,
    string: Tagged<String>,
    offset: u32,
) -> Option<Tagged<ConsString>> {
    // SAFETY: контракт функции.
    match unsafe { visit_flat_of(string, offset) } {
        VisitFlatOutcome::OneByte { start, length } => {
            // SAFETY: VisitFlat гарантирует валидный диапазон символов.
            state.buffer = Some(CharacterBuffer::OneByte(unsafe {
                std::slice::from_raw_parts(start as *const u8, length as usize)
            }));
            state.position = 0;
            None
        }
        VisitFlatOutcome::TwoByte { start, length } => {
            // SAFETY: VisitFlat гарантирует валидный диапазон символов.
            state.buffer = Some(CharacterBuffer::TwoByte(unsafe {
                std::slice::from_raw_parts(start as *const u16, length as usize)
            }));
            state.position = 0;
            None
        }
        VisitFlatOutcome::ExternalOneByte { length } => {
            state.buffer = Some(CharacterBuffer::External {
                one_byte: true,
                length,
            });
            state.position = 0;
            None
        }
        VisitFlatOutcome::ExternalTwoByte { length } => {
            state.buffer = Some(CharacterBuffer::External {
                one_byte: false,
                length,
            });
            state.position = 0;
            None
        }
        VisitFlatOutcome::Cons(cons) => Some(cons),
    }
}

/// Символ буфера по индексу; внешний буфер паникует (данные у
/// вызывающего слоя).
fn char_at(state: &ComparatorState, index: usize) -> u16 {
    match state.buffer.expect("StringComparator: буфер задан") {
        CharacterBuffer::OneByte(chars) => u16::from(chars[index]),
        CharacterBuffer::TwoByte(chars) => chars[index],
        CharacterBuffer::External { .. } => {
            panic!("StringComparator: данные внешней строки у вызывающего слоя")
        }
    }
}

/// Сравнение строк (StringComparator эталона): по чанкам текущих буферов
/// двумя состояниями с продвижением.
#[derive(Clone, Copy)]
pub struct StringComparator {
    state_1: ComparatorState,
    state_2: ComparatorState,
}

impl Default for StringComparator {
    /// Конструктор по умолчанию.
    fn default() -> Self {
        Self::new()
    }
}

impl StringComparator {
    /// Пустой компаратор.
    pub const fn new() -> Self {
        Self {
            state_1: ComparatorState::new(),
            state_2: ComparatorState::new(),
        }
    }

    /// Equals эталона: инициализация обоих состояний и почанковое
    /// сравнение до исчерпания длины первой строки.
    ///
    /// Вход: `string_1`; `string_2`. Выход: равны ли.
    /// Зависимости: [`ComparatorState::init`], [`ComparatorState::advance`],
    /// [`char_at`]. Побочные эффекты: паника для внешних строк.
    ///
    /// # Safety
    /// Обе строки и достижимые части обязаны быть валидными String;
    /// требование безопасности.
    pub unsafe fn equals(&mut self, string_1: Tagged<String>, string_2: Tagged<String>) -> bool {
        // SAFETY: контракт функции.
        unsafe {
            let mut length = super::string::length(string_1) as usize;
            self.state_1.init(string_1);
            self.state_2.init(string_2);
            loop {
                let to_check = self
                    .state_1
                    .buffer_length()
                    .min(self.state_2.buffer_length());
                assert!(
                    to_check > 0 && to_check <= length,
                    "StringComparator: to_check в пределах длины"
                );
                for index in 0..to_check {
                    if char_at(&self.state_1, self.state_1.position + index)
                        != char_at(&self.state_2, self.state_2.position + index)
                    {
                        return false;
                    }
                }
                length -= to_check;
                if length == 0 {
                    return true;
                }
                self.state_1.advance(to_check);
                self.state_2.advance(to_check);
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::super::cons_string::{K_CONS_STRING_FIRST_OFFSET, K_CONS_STRING_SECOND_OFFSET};
    use super::super::instance_type::{
        CONS_TWO_BYTE_STRING_TYPE, EXTERNAL_ONE_BYTE_STRING_TYPE, SEQ_ONE_BYTE_STRING_TYPE,
        SEQ_TWO_BYTE_STRING_TYPE,
    };
    use super::super::map::set_instance_type;
    use super::super::map_word::MapWord;
    use super::super::seq_one_byte_string::seq_set_chars;
    use super::super::seq_two_byte_string::seq_set;
    use super::super::string::set_length;
    use super::super::string_comparator::*;
    use super::super::tagged::{Map, String, Tagged};

    /// Выровненный буфер строки на 48 байт.
    #[repr(align(8))]
    struct StringBuffer([u8; 48]);

    /// Выровненный буфер карты на 72 байта.
    #[repr(align(8))]
    struct MapBytes([u8; 72]);

    /// Создаёт карту заданного типа и отдаёт замыканию.
    fn with_map<R>(instance_type: u16, f: impl FnOnce(Tagged<Map>) -> R) -> R {
        let mut buf = MapBytes([0u8; 72]);
        let map = Tagged::<Map>::from_heap_address(std::ptr::addr_of_mut!(buf.0) as usize);
        // SAFETY: карта внутри валидного выровненного буфера.
        unsafe { set_instance_type(map, instance_type) };
        f(map)
    }

    /// Создаёт строку в буфере и отдаёт замыканию её и адрес буфера.
    fn with_string<R>(f: impl FnOnce(Tagged<String>, usize) -> R) -> R {
        let mut buf = StringBuffer([0u8; 48]);
        let base = std::ptr::addr_of_mut!(buf.0) as usize;
        let string = Tagged::<String>::from_heap_address(base);
        f(string, base)
    }

    /// Заполняет однобайтный лист.
    ///
    /// # Safety
    /// Буфер листа обязан быть валидным. Требование безопасности.
    unsafe fn init_one_byte_leaf(leaf: Tagged<String>, base: usize, map: Tagged<Map>, chars: &[u8]) {
        // SAFETY: буфер листа валиден.
        unsafe {
            std::ptr::write(base as *mut usize, MapWord::from_map(map).ptr());
            set_length(leaf, chars.len() as u32);
            seq_set_chars(leaf.unchecked_cast(), 0, chars);
        }
    }

    /// Проверяет сравнение последовательных строк разных кодировок с
    /// одинаковыми и разными символами.
    #[test]
    fn equals_sequential() {
        with_map(SEQ_ONE_BYTE_STRING_TYPE, |one_map| {
            with_map(SEQ_TWO_BYTE_STRING_TYPE, |two_map| {
                with_string(|one, one_base| {
                    with_string(|two, two_base| {
                        // SAFETY: карты и строки в валидных буферах.
                        unsafe {
                            init_one_byte_leaf(one, one_base, one_map, b"AB");
                            std::ptr::write(two_base as *mut usize, MapWord::from_map(two_map).ptr());
                            set_length(two, 2);
                            seq_set(two.unchecked_cast(), 0, 0x41);
                            seq_set(two.unchecked_cast(), 1, 0x42);
                            let mut comparator = StringComparator::new();
                            assert!(comparator.equals(one, two));
                            seq_set(two.unchecked_cast(), 1, 0x43);
                            assert!(!comparator.equals(one, two));
                        }
                    })
                })
            })
        });
    }

    /// Проверяет сравнение cons-дерева с плоской строкой через несколько
    /// листьев.
    #[test]
    fn equals_cons() {
        with_map(CONS_TWO_BYTE_STRING_TYPE, |cons_map| {
            with_map(SEQ_ONE_BYTE_STRING_TYPE, |leaf_map| {
                with_string(|left, left_base| {
                    with_string(|right, right_base| {
                        with_string(|cons, cons_base| {
                            with_string(|flat, flat_base| {
                                // SAFETY: карты и строки в валидных буферах.
                                unsafe {
                                    init_one_byte_leaf(left, left_base, leaf_map, b"ab");
                                    init_one_byte_leaf(right, right_base, leaf_map, b"cd");
                                    std::ptr::write(cons_base as *mut usize, MapWord::from_map(cons_map).ptr());
                                    set_length(cons, 4);
                                    std::ptr::write(
                                        (cons_base + K_CONS_STRING_FIRST_OFFSET) as *mut usize,
                                        left.ptr(),
                                    );
                                    std::ptr::write(
                                        (cons_base + K_CONS_STRING_SECOND_OFFSET) as *mut usize,
                                        right.ptr(),
                                    );
                                    init_one_byte_leaf(flat, flat_base, leaf_map, b"abcd");
                                    let mut comparator = StringComparator::new();
                                    assert!(comparator.equals(cons, flat));
                                    init_one_byte_leaf(flat, flat_base, leaf_map, b"abce");
                                    assert!(!comparator.equals(cons, flat));
                                }
                            })
                        })
                    })
                })
            })
        });
    }

    /// Проверяет внешнюю строку: чтение данных остаётся вызывающему слою.
    #[test]
    #[should_panic]
    fn equals_external_panics() {
        with_map(EXTERNAL_ONE_BYTE_STRING_TYPE, |external_map| {
            with_map(SEQ_ONE_BYTE_STRING_TYPE, |leaf_map| {
                with_string(|external, external_base| {
                    with_string(|flat, flat_base| {
                        // SAFETY: карты и строки в валидных буферах.
                        unsafe {
                            std::ptr::write(external_base as *mut usize, MapWord::from_map(external_map).ptr());
                            set_length(external, 2);
                            init_one_byte_leaf(flat, flat_base, leaf_map, b"ab");
                            let mut comparator = StringComparator::new();
                            let _ = comparator.equals(external, flat);
                        }
                    })
                })
            })
        });
    }
}
