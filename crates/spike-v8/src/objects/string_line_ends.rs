//! `CalculateLineEndsImpl`/`CalculateLineEndsVector` и
//! `IsLineTerminatorSequence` (string.cc, char-predicates-inl.h) эталона R0.
//!
//! Вход: плоская строка или срез символов и флаг включающей строки.
//! Выход: позиции концов строк.
//! Зависимости: [`super::string_get_flat_content`].
//! Побочные эффекты: паника для внешних строк (данные у вызывающего слоя).
//! SIMD-путь однобайтной ветки эталона не моделируется: реализован
//! эквивалентный скалярный проход.
//! Безопасности: функция calculate_line_ends_of unsafe требует валидную
//! плоскую строку.

use super::string_get_flat_content::{get_flat_content_of, FlatContentOutcome};
use super::tagged::{FixedArray, String, Tagged};


/// IsLineTerminatorSequence эталона: \n; \r только если следующий не \n;
/// для двухбайтных также U+2028/U+2029.
pub fn is_line_terminator_sequence_of(c: u16, next: u16, one_byte: bool) -> bool {
    if c == b'\n' as u16 {
        return true;
    }
    if c == b'\r' as u16 {
        return next != b'\n' as u16;
    }
    if one_byte {
        return false;
    }
    (0x2028..=0x2029).contains(&c)
}

/// CalculateLineEndsImpl эталона для среза символов: пары подряд до
/// последнего символа, затем последний с нулём, затем при флаге позиция
/// за концом строки.
fn calculate_line_ends_impl_of(
    chars: &[u16],
    one_byte: bool,
    include_ending_line: bool,
) -> Vec<i32> {
    let src_len = chars.len() as i32;
    let mut line_ends = Vec::new();
    if src_len == 0 {
        if include_ending_line {
            line_ends.push(0);
        }
        return line_ends;
    }
    for i in 0..src_len - 1 {
        if is_line_terminator_sequence_of(chars[i as usize], chars[i as usize + 1], one_byte) {
            line_ends.push(i);
        }
    }
    if is_line_terminator_sequence_of(chars[(src_len - 1) as usize], 0, one_byte) {
        line_ends.push(src_len - 1);
    }
    if include_ending_line {
        line_ends.push(src_len);
    }
    line_ends
}

/// Однобайтная ветка: скалярный эквивалент SIMD-прохода эталона.
pub fn calculate_line_ends_one_byte_of(src: &[u8], include_ending_line: bool) -> Vec<i32> {
    let chars: Vec<u16> = src.iter().map(|b| u16::from(*b)).collect();
    calculate_line_ends_impl_of(&chars, true, include_ending_line)
}

/// Двухбайтная ветка CalculateLineEndsImpl.
pub fn calculate_line_ends_two_byte_of(src: &[u16], include_ending_line: bool) -> Vec<i32> {
    calculate_line_ends_impl_of(src, false, include_ending_line)
}

/// CalculateLineEnds эталона: концы строк раскладываются в FixedArray
/// как Smi (барьер записи остаётся слою кучи).
///
/// Вход: `array` (достаточной длины); `line_ends`.
/// Выход: нет.
/// Зависимости: [`super::fixed_array::set`], [`super::smi::from_int`].
/// Побочные эффекты: записывает элементы массива.
///
/// # Safety
/// Массив обязан быть валидным изменяемым FixedArray не короче
/// `line_ends`; требование безопасности.
pub unsafe fn fill_line_ends_array_of(array: Tagged<FixedArray>, line_ends: &[i32]) {
    // SAFETY: контракт функции.
    unsafe {
        for (index, end) in line_ends.iter().enumerate() {
            super::fixed_array::set(
                array,
                index as u32,
                super::smi::from_int(*end).unchecked_cast(),
            );
        }
    }
}

/// CalculateLineEndsVector эталона по плоской строке: диспетчеризация по
/// кодировке содержимого.
///
/// Вход: `string` (плоская); `include_ending_line`.
/// Выход: позиции концов строк.
/// Зависимости: [`get_flat_content_of`], [`calculate_line_ends_one_byte_of`],
/// [`calculate_line_ends_two_byte_of`].
/// Побочные эффекты: паника для внешних строк.
///
/// # Safety
/// Строка и достижимые части обязаны быть валидными плоскими String;
/// требование безопасности.
pub unsafe fn calculate_line_ends_of(string: Tagged<String>, include_ending_line: bool) -> Vec<i32> {
    // SAFETY: контракт функции.
    unsafe {
        match get_flat_content_of(string) {
            FlatContentOutcome::Content(content) => {
                if content.is_one_byte() {
                    calculate_line_ends_one_byte_of(
                        content.to_one_byte_vector(),
                        include_ending_line,
                    )
                } else {
                    calculate_line_ends_two_byte_of(
                        content.to_uc16_vector(),
                        include_ending_line,
                    )
                }
            }
            FlatContentOutcome::External { .. } => {
                panic!("CalculateLineEnds: данные внешней строки у вызывающего слоя")
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::super::fixed_array::get;
    use super::super::smi::from_int;
    use super::super::tagged::FixedArray;
    use super::super::instance_type::{
        EXTERNAL_ONE_BYTE_STRING_TYPE, SEQ_ONE_BYTE_STRING_TYPE, SEQ_TWO_BYTE_STRING_TYPE,
    };
    use super::super::map::set_instance_type;
    use super::super::map_word::MapWord;
    use super::super::seq_one_byte_string::seq_set_chars;
    use super::super::seq_two_byte_string::seq_set;
    use super::super::string::set_length;
    use super::super::string_line_ends::*;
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

    /// Проверяет последовательность терминаторов: \n, одиночный \r, \r\n
    /// считается по \n, и U+2028/U+2029 только для двухбайтных.
    #[test]
    fn line_terminator_sequence() {
        assert!(is_line_terminator_sequence_of(0x0A, 0x41, true));
        assert!(is_line_terminator_sequence_of(0x0D, 0x41, true));
        assert!(!is_line_terminator_sequence_of(0x0D, 0x0A, true));
        assert!(!is_line_terminator_sequence_of(0x41, 0x0A, true));
        assert!(is_line_terminator_sequence_of(0x2028, 0x41, false));
        assert!(is_line_terminator_sequence_of(0x2029, 0x41, false));
        assert!(!is_line_terminator_sequence_of(0x2028, 0x41, true));
    }

    /// Проверяет однобайтный расчёт: пустая строка, концы строк, \r\n,
    /// последний символ и включающая строка.
    #[test]
    fn line_ends_one_byte() {
        assert_eq!(calculate_line_ends_one_byte_of(b"", false), Vec::<i32>::new());
        assert_eq!(calculate_line_ends_one_byte_of(b"", true), vec![0]);
        assert_eq!(calculate_line_ends_one_byte_of(b"abc", false), Vec::<i32>::new());
        assert_eq!(calculate_line_ends_one_byte_of(b"a\nb", true), vec![1, 3]);
        // \r\n: терминатором считается только \n (позиция 2).
        assert_eq!(calculate_line_ends_one_byte_of(b"a\r\nb", false), vec![2]);
        assert_eq!(calculate_line_ends_one_byte_of(b"a\rb", false), vec![1]);
        // Последний символ обрабатывается отдельно.
        assert_eq!(calculate_line_ends_one_byte_of(b"ab\n", false), vec![2]);
        assert_eq!(calculate_line_ends_one_byte_of(b"\r", false), vec![0]);
    }

    /// Проверяет двухбайтный расчёт с U+2028.
    #[test]
    fn line_ends_two_byte() {
        let source = [0x41u16, 0x2028, 0x42];
        assert_eq!(calculate_line_ends_two_byte_of(&source, false), vec![1]);
        let source = [0x41u16, 0x0A, 0x42];
        assert_eq!(calculate_line_ends_two_byte_of(&source, true), vec![1, 3]);
    }

    /// Проверяет диспетчеризацию по кодировке содержимого строки.
    #[test]
    fn line_ends_of_string() {
        with_map(SEQ_ONE_BYTE_STRING_TYPE, |map| {
            with_string(|string, base| {
                // SAFETY: карта и строка в валидных буферах.
                unsafe {
                    std::ptr::write(base as *mut usize, MapWord::from_map(map).ptr());
                    set_length(string, 3);
                    seq_set_chars(string.unchecked_cast(), 0, b"a\nb");
                    assert_eq!(calculate_line_ends_of(string, false), vec![1]);
                }
            })
        });
        with_map(SEQ_TWO_BYTE_STRING_TYPE, |map| {
            with_string(|string, base| {
                // SAFETY: карта и строка в валидных буферах.
                unsafe {
                    std::ptr::write(base as *mut usize, MapWord::from_map(map).ptr());
                    set_length(string, 2);
                    seq_set(string.unchecked_cast(), 0, 0x41);
                    seq_set(string.unchecked_cast(), 1, 0x2029);
                    assert_eq!(calculate_line_ends_of(string, false), vec![1]);
                }
            })
        });
    }

    /// Выровненный буфер FixedArray на 4 элемента.
    #[repr(align(8))]
    struct ArrayBuffer([u8; 48]);

    /// Проверяет раскладку концов строк в FixedArray как Smi и счётчик.
    #[test]
    fn line_ends_into_array() {
        let mut buf = ArrayBuffer([0u8; 48]);
        let array = Tagged::<FixedArray>::from_heap_address(std::ptr::addr_of_mut!(buf.0) as usize);
        // SAFETY: массив в валидном выровненном буфере на 4 элемента.
        unsafe {
            super::super::fixed_array::set_length(array.unchecked_cast(), 4);
            fill_line_ends_array_of(array, &[4, 7, -1]);
            assert_eq!(get(array, 0).ptr(), from_int(4).ptr());
            assert_eq!(get(array, 1).ptr(), from_int(7).ptr());
            assert_eq!(get(array, 2).ptr(), from_int(-1).ptr());
        }
    }

    /// Проверяет внешнюю строку: данные у вызывающего слоя.
    #[test]
    #[should_panic]
    fn line_ends_external_panics() {
        with_map(EXTERNAL_ONE_BYTE_STRING_TYPE, |map| {
            with_string(|string, base| {
                // SAFETY: карта и строка в валидных буферах.
                unsafe {
                    std::ptr::write(base as *mut usize, MapWord::from_map(map).ptr());
                    set_length(string, 2);
                    let _ = calculate_line_ends_of(string, false);
                }
            })
        });
    }
}
