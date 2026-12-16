//! `String::WriteToFlat` (string.cc) эталона R0: копирование окна строки
//! в sink с разворотом cons/sliced/thin.
//!
//! Вход: строка, sink вызывающего слоя, start и length.
//! Выход: заполненный sink.
//! Зависимости: [`super::string_shape`], [`super::string`], аксессоры
//! cons/sliced/thin, [`super::seq_one_byte_string`],
//! [`super::seq_two_byte_string`], [`super::instance_type`], [`super::map`].
//! Побочные эффекты: пишет в sink; паника при неверном окне и для внешних
//! строк (данные у вызывающего слоя, как и в get_char_at).
//! Безопасности: функция unsafe требует валидную строку и части.


use super::cons_string::{first as cons_first, second as cons_second};
use super::heap_object::map_word_relaxed;
use super::instance_type::is_seq_one_byte_string;
use super::map::instance_type;
use super::seq_one_byte_string::chars_slice as one_byte_chars_slice;
use super::seq_two_byte_string::chars_slice as two_byte_chars_slice;
use super::sliced_string::{offset as sliced_offset, parent as sliced_parent};
use super::string::{get_char_at, length as string_length};
use super::string_shape::{SpecificStringType, StringShape};
use super::tagged::{String, Tagged};
use super::thin_string::actual as thin_actual;

/// Элемент sink для WriteToFlat (SinkCharT эталона).
pub trait SinkChar: Copy {
    /// static_cast из однобайтного символа.
    fn from_u8(c: u8) -> Self;

    /// static_cast из uc16.
    fn from_uc16(c: u16) -> Self;
}

impl SinkChar for u8 {
    /// Однобайтный sink: без изменений.
    fn from_u8(c: u8) -> Self {
        c
    }

    /// Однобайтный sink: усечение как static_cast.
    fn from_uc16(c: u16) -> Self {
        c as u8
    }
}

impl SinkChar for u16 {
    /// Двухбайтный sink: расширение.
    fn from_u8(c: u8) -> Self {
        u16::from(c)
    }

    /// Двухбайтный sink: без изменений.
    fn from_uc16(c: u16) -> Self {
        c
    }
}

/// CopyChars для однобайтного источника.
fn copy_chars_from_u8<S: SinkChar>(sink: &mut [S], chars: &[u8]) {
    assert!(sink.len() >= chars.len(), "CopyChars: sink вмещает символы");
    for (dst, src) in sink.iter_mut().zip(chars) {
        *dst = S::from_u8(*src);
    }
}

/// CopyChars для двухбайтного источника.
fn copy_chars_from_u16<S: SinkChar>(sink: &mut [S], chars: &[u16]) {
    assert!(sink.len() >= chars.len(), "CopyChars: sink вмещает символы");
    for (dst, src) in sink.iter_mut().zip(chars) {
        *dst = S::from_uc16(*src);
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

/// WriteToFlat эталона: копирует окно строки в sink, разворачивая
/// cons/sliced/thin. Рекурсия по cons повторяет эталон (включая частный
/// случай first == second).
///
/// Вход: `source`; `sink`; `start`; `length`.
/// Выход: нет (пишет в sink).
/// Зависимости: [`StringShape`], [`string_length`], аксессоры cons/
/// sliced/thin, [`one_byte_chars_slice`], [`two_byte_chars_slice`],
/// [`get_char_at`], [`is_seq_one_byte_string`].
/// Побочные эффекты: пишет в sink; паника при неверном окне и для
/// внешних строк (данные у вызывающего слоя).
///
/// # Safety
/// Строка и достижимые части обязаны быть валидными String, а sink
/// вмещать окно; требование безопасности.
pub unsafe fn write_to_flat_of<S: SinkChar>(
    mut source: Tagged<String>,
    sink: &mut [S],
    mut start: u32,
    mut length: u32,
) {
    // SAFETY: контракт функции.
    unsafe {
        if length == 0 {
            return;
        }
        let mut sink_offset = 0usize;
        loop {
            assert!(length > 0, "WriteToFlat: длина больше нуля");
            let source_length = string_length(source);
            assert!(length <= source_length, "WriteToFlat: длина не больше строки");
            assert!(start < source_length, "WriteToFlat: start меньше длины");
            assert!(
                start + length <= source_length,
                "WriteToFlat: окно в пределах строки"
            );
            match StringShape::new_from_string(source).specific_type() {
                SpecificStringType::SeqOneByte => {
                    let chars = one_byte_chars_slice(source.unchecked_cast());
                    copy_chars_from_u8(
                        &mut sink[sink_offset..],
                        &chars[start as usize..(start + length) as usize],
                    );
                    return;
                }
                SpecificStringType::SeqTwoByte => {
                    let chars = two_byte_chars_slice(source.unchecked_cast());
                    copy_chars_from_u16(
                        &mut sink[sink_offset..],
                        &chars[start as usize..(start + length) as usize],
                    );
                    return;
                }
                SpecificStringType::ExternalOneByte | SpecificStringType::ExternalTwoByte => {
                    panic!("WriteToFlat: данные внешней строки у вызывающего слоя")
                }
                SpecificStringType::Cons => {
                    let cons = source.unchecked_cast();
                    let first = cons_first(cons);
                    let boundary = string_length(first);
                    let first_length = boundary as i32 - start as i32;
                    let second_length = length as i32 - first_length;
                    assert_eq!(
                        first_length.wrapping_add(second_length) as u32,
                        length,
                        "WriteToFlat: сумма частей равна длине"
                    );
                    if second_length >= first_length {
                        assert!(second_length > 0, "WriteToFlat: правая часть не пуста");
                        if first_length > 0 {
                            assert!(first_length < length as i32, "WriteToFlat: левая короче");
                            assert!(second_length < length as i32, "WriteToFlat: правая короче");
                            write_to_flat_of(
                                first,
                                &mut sink[sink_offset..sink_offset + first_length as usize],
                                start,
                                first_length as u32,
                            );
                            if start == 0 && cons_second(cons).ptr() == first.ptr() {
                                assert!(
                                    boundary as usize * 2 <= length as usize,
                                    "WriteToFlat: повторная часть вмещается"
                                );
                                let boundary = boundary as usize;
                                sink.copy_within(0..boundary, boundary);
                                return;
                            }
                            sink_offset += first_length as usize;
                            start = 0;
                            length -= first_length as u32;
                        } else {
                            start -= boundary;
                        }
                        source = cons_second(cons);
                    } else {
                        assert!(first_length > 0, "WriteToFlat: левая часть не пуста");
                        if second_length > 0 {
                            assert!(first_length < length as i32, "WriteToFlat: левая короче");
                            assert!(second_length < length as i32, "WriteToFlat: правая короче");
                            let second_start = first_length as u32;
                            assert_eq!(
                                second_start + second_length as u32,
                                length,
                                "WriteToFlat: окно правой части"
                            );
                            let second = cons_second(cons);
                            if second_length == 1 {
                                sink[sink_offset + second_start as usize] =
                                    S::from_uc16(get_char_at(second, 0));
                            } else if is_seq_one_byte_string(instance_type_of(second)) {
                                let chars = one_byte_chars_slice(second.unchecked_cast());
                                copy_chars_from_u8(
                                    &mut sink[sink_offset + second_start as usize..],
                                    chars,
                                );
                            } else {
                                write_to_flat_of(
                                    second,
                                    &mut sink[sink_offset + second_start as usize..],
                                    0,
                                    second_length as u32,
                                );
                            }
                            length -= second_length as u32;
                        }
                        source = first;
                    }
                    if length == 0 {
                        return;
                    }
                }
                SpecificStringType::Sliced => {
                    let slice = source.unchecked_cast();
                    let offset = sliced_offset(slice) as u32;
                    source = sliced_parent(slice);
                    start += offset;
                }
                SpecificStringType::Thin => {
                    source = thin_actual(source.unchecked_cast()).unchecked_cast();
                }
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::super::cons_string::{K_CONS_STRING_FIRST_OFFSET, K_CONS_STRING_SECOND_OFFSET};
    use super::super::instance_type::{
        CONS_TWO_BYTE_STRING_TYPE, EXTERNAL_ONE_BYTE_STRING_TYPE, SEQ_ONE_BYTE_STRING_TYPE,
        SEQ_TWO_BYTE_STRING_TYPE, SLICED_ONE_BYTE_STRING_TYPE, THIN_TWO_BYTE_STRING_TYPE,
    };
    use super::super::map::set_instance_type;
    use super::super::map_word::MapWord;
    use super::super::seq_one_byte_string::seq_set_chars;
    use super::super::seq_two_byte_string::seq_set;
    use super::super::sliced_string::{set_offset, K_SLICED_STRING_PARENT_OFFSET};
    use super::super::string::set_length;
    use super::super::string_write_to_flat::*;
    use super::super::tagged::{Map, String, Tagged};
    use super::super::thin_string::K_THIN_STRING_ACTUAL_OFFSET;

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

    /// Заполняет лист: карта, длина, однобайтные символы.
    ///
    /// # Safety
    /// Буфер листа обязан быть валидным. Требование безопасности.
    unsafe fn init_one_byte_leaf(
        leaf: Tagged<String>,
        base: usize,
        map: Tagged<Map>,
        chars: &[u8],
    ) {
        // SAFETY: буфер листа валиден.
        unsafe {
            std::ptr::write(base as *mut usize, MapWord::from_map(map).ptr());
            set_length(leaf, chars.len() as u32);
            seq_set_chars(leaf.unchecked_cast(), 0, chars);
        }
    }

    /// Заполняет двухбайтный лист.
    ///
    /// # Safety
    /// Буфер листа обязан быть валидным. Требование безопасности.
    unsafe fn init_two_byte_leaf(
        leaf: Tagged<String>,
        base: usize,
        map: Tagged<Map>,
        chars: &[u16],
    ) {
        // SAFETY: буфер листа валиден.
        unsafe {
            std::ptr::write(base as *mut usize, MapWord::from_map(map).ptr());
            set_length(leaf, chars.len() as u32);
            for (index, c) in chars.iter().enumerate() {
                seq_set(leaf.unchecked_cast(), index as u32, *c);
            }
        }
    }

    /// Заполняет cons-узел.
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

    /// Проверяет копирование листа с окном и нулевую длину.
    #[test]
    fn writes_leaf_window() {
        with_map(SEQ_ONE_BYTE_STRING_TYPE, |map| {
            with_string(|string, base| {
                // SAFETY: карта и строка в валидных буферах.
                unsafe {
                    init_one_byte_leaf(string, base, map, b"abcdef");
                    let mut sink = [0u16; 6];
                    write_to_flat_of(string, &mut sink, 2, 3);
                    assert_eq!(sink, [b'c' as u16, b'd' as u16, b'e' as u16, 0, 0, 0]);
                    let mut untouched = [7u16; 3];
                    write_to_flat_of(string, &mut untouched, 0, 0);
                    assert_eq!(untouched, [7, 7, 7]);
                }
            })
        });
    }

    /// Проверяет обобщённый sink: двухбайтные коды усекаются в u8 как
    /// static_cast эталона.
    #[test]
    fn writes_into_byte_sink() {
        with_map(SEQ_TWO_BYTE_STRING_TYPE, |map| {
            with_string(|string, base| {
                // SAFETY: карта и строка в валидных буферах.
                unsafe {
                    init_two_byte_leaf(string, base, map, &[0x4F60, 0x0141]);
                    let mut sink = [0u8; 2];
                    write_to_flat_of(string, &mut sink, 0, 2);
                    assert_eq!(sink, [0x60, 0x41]);
                }
            })
        });
    }

    /// Проверяет нарезку и тонкую строку: смещение и actual.
    #[test]
    fn writes_sliced_and_thin() {
        with_map(SLICED_ONE_BYTE_STRING_TYPE, |slice_map| {
            with_map(SEQ_ONE_BYTE_STRING_TYPE, |parent_map| {
                with_string(|parent, parent_base| {
                    with_string(|slice, slice_base| {
                        // SAFETY: карты и строки в валидных буферах.
                        unsafe {
                            init_one_byte_leaf(parent, parent_base, parent_map, b"abcde");
                            std::ptr::write(slice_base as *mut usize, MapWord::from_map(slice_map).ptr());
                            set_length(slice, 4);
                            std::ptr::write(
                                (slice_base + K_SLICED_STRING_PARENT_OFFSET) as *mut usize,
                                parent.ptr(),
                            );
                            set_offset(slice.unchecked_cast(), 1);
                            let mut sink = [0u16; 3];
                            write_to_flat_of(slice, &mut sink, 0, 3);
                            assert_eq!(sink, [b'b' as u16, b'c' as u16, b'd' as u16]);
                        }
                    })
                })
            })
        });
        with_map(THIN_TWO_BYTE_STRING_TYPE, |thin_map| {
            with_map(SEQ_TWO_BYTE_STRING_TYPE, |actual_map| {
                with_string(|actual, actual_base| {
                    with_string(|thin, thin_base| {
                        // SAFETY: карты и строки в валидных буферах.
                        unsafe {
                            init_two_byte_leaf(actual, actual_base, actual_map, &[0x4F60, 0x597D]);
                            std::ptr::write(thin_base as *mut usize, MapWord::from_map(thin_map).ptr());
                            set_length(thin, 2);
                            std::ptr::write(
                                (thin_base + K_THIN_STRING_ACTUAL_OFFSET) as *mut usize,
                                actual.ptr(),
                            );
                            let mut sink = [0u16; 2];
                            write_to_flat_of(thin, &mut sink, 0, 2);
                            assert_eq!(sink, [0x4F60, 0x597D]);
                        }
                    })
                })
            })
        });
    }

    /// Проверяет cons: полный обход, окно со смещением и правую часть
    /// длиннее левой.
    #[test]
    fn writes_cons() {
        with_map(CONS_TWO_BYTE_STRING_TYPE, |cons_map| {
            with_map(SEQ_ONE_BYTE_STRING_TYPE, |leaf_map| {
                with_string(|left, left_base| {
                    with_string(|right, right_base| {
                        with_string(|cons, cons_base| {
                            // SAFETY: карты и строки в валидных буферах.
                            unsafe {
                                init_one_byte_leaf(left, left_base, leaf_map, b"ab");
                                init_one_byte_leaf(right, right_base, leaf_map, b"cd");
                                init_cons(cons, cons_base, cons_map, 4, left, right);
                                let mut sink = [0u16; 4];
                                write_to_flat_of(cons, &mut sink, 0, 4);
                                assert_eq!(sink, [97, 98, 99, 100]);
                                let mut window = [0u16; 2];
                                write_to_flat_of(cons, &mut window, 1, 2);
                                assert_eq!(window, [98, 99]);
                            }
                        })
                    })
                })
            })
        });
    }

    /// Проверяет левую часть длиннее правой с одиночным символом справа.
    #[test]
    fn writes_cons_left_longer() {
        with_map(CONS_TWO_BYTE_STRING_TYPE, |cons_map| {
            with_map(SEQ_ONE_BYTE_STRING_TYPE, |leaf_map| {
                with_string(|left, left_base| {
                    with_string(|right, right_base| {
                        with_string(|cons, cons_base| {
                            // SAFETY: карты и строки в валидных буферах.
                            unsafe {
                                init_one_byte_leaf(left, left_base, leaf_map, b"abc");
                                init_one_byte_leaf(right, right_base, leaf_map, b"d");
                                init_cons(cons, cons_base, cons_map, 4, left, right);
                                let mut sink = [0u16; 4];
                                write_to_flat_of(cons, &mut sink, 0, 4);
                                assert_eq!(sink, [97, 98, 99, 100]);
                            }
                        })
                    })
                })
            })
        });
    }

    /// Проверяет частный случай first == second: после записи левой части
    /// она копируется в правую.
    #[test]
    fn writes_cons_same_second() {
        with_map(CONS_TWO_BYTE_STRING_TYPE, |cons_map| {
            with_map(SEQ_ONE_BYTE_STRING_TYPE, |leaf_map| {
                with_string(|left, left_base| {
                    with_string(|cons, cons_base| {
                        // SAFETY: карты и строки в валидных буферах.
                        unsafe {
                            init_one_byte_leaf(left, left_base, leaf_map, b"ab");
                            init_cons(cons, cons_base, cons_map, 4, left, left);
                            let mut sink = [0u16; 4];
                            write_to_flat_of(cons, &mut sink, 0, 4);
                            assert_eq!(sink, [97, 98, 97, 98]);
                        }
                    })
                })
            })
        });
    }

    /// Проверяет внешнюю строку: данные у вызывающего слоя.
    #[test]
    #[should_panic]
    fn writes_external_panics() {
        with_map(EXTERNAL_ONE_BYTE_STRING_TYPE, |map| {
            with_string(|string, base| {
                // SAFETY: карта и строка в валидных буферах.
                unsafe {
                    std::ptr::write(base as *mut usize, MapWord::from_map(map).ptr());
                    set_length(string, 2);
                    let mut sink = [0u16; 2];
                    write_to_flat_of(string, &mut sink, 0, 2);
                }
            })
        });
    }
}
