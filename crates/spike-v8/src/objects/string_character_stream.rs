use super::cons_string_iterator::ConsStringIterator;
use crate::base::unicode::{utf8_encode_at, utf8_length_of, K_UTF16_NO_PREVIOUS_CHARACTER};
use super::string_visit_flat::{visit_flat_of, VisitFlatOutcome};
use super::tagged::{ConsString, String, Tagged};

/// Буфер символов потока (union buffer8_/buffer16_ эталона).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum CharacterBuffer {
    /// Однобайтные символы.
    OneByte(&'static [u8]),
    /// Двухбайтные символы.
    TwoByte(&'static [u16]),
    /// Внешняя строка: данные у вызывающего слоя.
    External {
        /// Однобайтная ли кодировка.
        one_byte: bool,
        /// Длина буфера.
        length: u32,
    },
}

/// Поток символов строки (StringCharacterStream эталона).
#[derive(Clone, Copy)]
pub struct StringCharacterStream {
    iter: ConsStringIterator,
    buffer: Option<CharacterBuffer>,
    position: usize,
}

impl Default for StringCharacterStream {
    /// Конструктор по умолчанию: пустой поток.
    fn default() -> Self {
        Self::new()
    }
}

impl StringCharacterStream {
    /// Пустой поток (буфер не задан).
    pub const fn new() -> Self {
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

    /// Посещает плоскую часть строки; при cons возвращает её для итератора.
    ///
    /// Вход: `string`; `offset`. Выход: cons для продолжения или None.
    /// Зависимости: [`visit_flat_of`].
    /// Побочные эффекты: заполняет буфер.
    ///
    /// # Safety
    /// Строка и части обязаны быть валидными String; требование безопасности.
    unsafe fn visit_flat(
        &mut self,
        string: Tagged<String>,
        offset: u32,
    ) -> Option<Tagged<ConsString>> {
        // SAFETY: контракт функции.
        match unsafe { visit_flat_of(string, offset) } {
            VisitFlatOutcome::OneByte { start, length } => {
                // SAFETY: VisitFlat гарантирует валидный диапазон символов.
                self.visit_one_byte_string(unsafe {
                    std::slice::from_raw_parts(start as *const u8, length as usize)
                });
                None
            }
            VisitFlatOutcome::TwoByte { start, length } => {
                // SAFETY: VisitFlat гарантирует валидный диапазон символов.
                self.visit_two_byte_string(unsafe {
                    std::slice::from_raw_parts(start as *const u16, length as usize)
                });
                None
            }
            VisitFlatOutcome::ExternalOneByte { length } => {
                self.buffer = Some(CharacterBuffer::External {
                    one_byte: true,
                    length,
                });
                self.position = 0;
                None
            }
            VisitFlatOutcome::ExternalTwoByte { length } => {
                self.buffer = Some(CharacterBuffer::External {
                    one_byte: false,
                    length,
                });
                self.position = 0;
                None
            }
            VisitFlatOutcome::Cons(cons) => Some(cons),
        }
    }

    /// Устанавливает однобайтный буфер (VisitOneByteString).
    fn visit_one_byte_string(&mut self, chars: &'static [u8]) {
        self.buffer = Some(CharacterBuffer::OneByte(chars));
        self.position = 0;
    }

    /// Устанавливает двухбайтный буфер (VisitTwoByteString).
    fn visit_two_byte_string(&mut self, chars: &'static [u16]) {
        self.buffer = Some(CharacterBuffer::TwoByte(chars));
        self.position = 0;
    }

    /// Сброс на строку и смещение (Reset): посещение плоской части,
    /// настройка итератора на cons и чтение первого листа.
    ///
    /// Вход: `string`; `offset`. Выход: нет.
    /// Зависимости: [`Self::visit_flat`], [`ConsStringIterator`].
    /// Побочные эффекты: состояние потока.
    ///
    /// # Safety
    /// Строка и части обязаны быть валидными String; требование безопасности.
    pub unsafe fn reset(&mut self, string: Tagged<String>, offset: u32) {
        self.buffer = None;
        self.position = 0;
        let mut leaf_offset = offset;
        // SAFETY: контракт функции.
        let cons = unsafe { self.visit_flat(string, offset) };
        // SAFETY: контракт функции.
        unsafe { self.iter.reset(cons, offset) };
        if cons.is_some() {
            // SAFETY: контракт функции.
            if let Some(leaf) = unsafe { self.iter.next(&mut leaf_offset) } {
                // SAFETY: контракт функции.
                unsafe { self.visit_flat(leaf, leaf_offset) };
            }
        }
    }

    /// Есть ли ещё символы (HasMore): при исчерпании буфера берёт следующий
    /// лист у итератора.
    ///
    /// Вход: поток. Выход: есть ли символы.
    /// Зависимости: [`ConsStringIterator::next`], [`Self::visit_flat`].
    /// Побочные эффекты: состояние потока.
    ///
    /// # Safety
    /// Поток обязан держать валидную строку; требование безопасности.
    pub unsafe fn has_more(&mut self) -> bool {
        if self.position != self.buffer_length() {
            return true;
        }
        let mut offset = 0;
        // SAFETY: контракт функции.
        let Some(leaf) = (unsafe { self.iter.next(&mut offset) }) else {
            return false;
        };
        assert_eq!(offset, 0, "HasMore: offset_out ноль");
        // SAFETY: контракт функции.
        unsafe { self.visit_flat(leaf, 0) };
        assert!(
            self.position != self.buffer_length(),
            "HasMore: буфер не пуст"
        );
        true
    }

    /// Следующий символ (GetNext): при исчерпании буфера вызывает HasMore;
    /// для внешнего буфера данные читает вызывающий слой.
    ///
    /// Вход: поток. Выход: код символа.
    /// Зависимости: [`Self::has_more`].
    /// Побочные эффекты: сдвигает позицию.
    ///
    /// # Safety
    /// Поток обязан держать валидную строку; требование безопасности.
    pub unsafe fn get_next(&mut self) -> u16 {
        assert!(self.buffer.is_some(), "GetNext: буфер задан");
        if self.position == self.buffer_length() {
            // SAFETY: контракт функции.
            let has_more = unsafe { self.has_more() };
            assert!(has_more, "GetNext: символы закончились");
        }
        assert!(
            self.position < self.buffer_length(),
            "GetNext: позиция в буфере"
        );
        let value = match self.buffer.expect("буфер задан") {
            CharacterBuffer::OneByte(chars) => u16::from(chars[self.position]),
            CharacterBuffer::TwoByte(chars) => chars[self.position],
            CharacterBuffer::External { .. } => {
                panic!("GetNext: данные внешней строки у вызывающего слоя")
            }
        };
        self.position += 1;
        value
    }

    /// Число UTF-8 байт для `n_chars` символов (CountUtf8Bytes): поток
    /// продвигается, одиночные суррогаты считаются по Utf8::Length.
    ///
    /// Вход: `n_chars`. Выход: число байт.
    /// Зависимости: [`Self::has_more`], [`Self::get_next`],
    /// [`utf8_length_of`]. Побочные эффекты: сдвигает поток.
    ///
    /// # Safety
    /// Поток обязан держать валидную строку; требование безопасности.
    pub unsafe fn count_utf8_bytes(&mut self, n_chars: u32) -> usize {
        let mut utf8_bytes = 0usize;
        let mut remaining_chars = n_chars;
        let mut last = K_UTF16_NO_PREVIOUS_CHARACTER;
        // SAFETY: контракт функции.
        while unsafe { self.has_more() } && remaining_chars != 0 {
            remaining_chars -= 1;
            // SAFETY: контракт функции.
            let character = unsafe { self.get_next() };
            utf8_bytes += utf8_length_of(character as u32, last) as usize;
            last = character as i32;
        }
        utf8_bytes
    }

    /// Запись UTF-8 для `n_chars` символов (WriteUtf8Bytes): нулевой символ
    /// заменяется пробелом, вместимость выхода проверяется как SBXCHECK.
    ///
    /// Вход: `n_chars`; `output`. Выход: число записанных байт.
    /// Зависимости: [`Self::has_more`], [`Self::get_next`],
    /// [`utf8_length_of`], [`utf8_encode_at`].
    /// Побочные эффекты: пишет в `output`, сдвигает поток; паника при
    /// недостатке места.
    ///
    /// # Safety
    /// Поток обязан держать валидную строку; требование безопасности.
    pub unsafe fn write_utf8_bytes(&mut self, n_chars: u32, output: &mut [u8]) -> usize {
        let mut pos = 0usize;
        let mut remaining_chars = n_chars;
        let mut last = K_UTF16_NO_PREVIOUS_CHARACTER;
        // SAFETY: контракт функции.
        while unsafe { self.has_more() } && remaining_chars != 0 {
            remaining_chars -= 1;
            // SAFETY: контракт функции.
            let mut character = unsafe { self.get_next() };
            if character == 0 {
                character = b' ' as u16;
            }
            let needed = utf8_length_of(character as u32, last) as usize;
            assert!(
                needed <= output.len() - pos,
                "WriteUtf8Bytes: места в выходе достаточно"
            );
            pos += utf8_encode_at(output, pos, character as u32, last, false) as usize;
            last = character as i32;
        }
        pos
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
    use super::super::string_character_stream::*;
    use super::super::tagged::{Map, String, Tagged};

    /// Выровненный буфер строки на 48 байт.
    #[repr(align(8))]
    struct StringBuffer([u8; 48]);

    /// Выровненный буфер карты на 72 байта.
    #[repr(align(8))]
    struct MapBytes([u8; 72]);

    /// Карты cons и двух видов листьев.
    struct Maps {
        cons: Tagged<Map>,
        one_byte: Tagged<Map>,
        two_byte: Tagged<Map>,
    }

    /// Создаёт карты и отдаёт замыканию.
    fn with_maps<R>(f: impl FnOnce(Maps) -> R) -> R {
        let mut cons_buf = MapBytes([0u8; 72]);
        let mut one_buf = MapBytes([0u8; 72]);
        let mut two_buf = MapBytes([0u8; 72]);
        let cons = Tagged::<Map>::from_heap_address(std::ptr::addr_of_mut!(cons_buf.0) as usize);
        let one_byte = Tagged::<Map>::from_heap_address(std::ptr::addr_of_mut!(one_buf.0) as usize);
        let two_byte = Tagged::<Map>::from_heap_address(std::ptr::addr_of_mut!(two_buf.0) as usize);
        // SAFETY: карты внутри валидных выровненных буферов.
        unsafe {
            set_instance_type(cons, CONS_TWO_BYTE_STRING_TYPE);
            set_instance_type(one_byte, SEQ_ONE_BYTE_STRING_TYPE);
            set_instance_type(two_byte, SEQ_TWO_BYTE_STRING_TYPE);
        }
        f(Maps { cons, one_byte, two_byte })
    }

    /// Создаёт строку в буфере и отдаёт замыканию её и адрес буфера.
    fn with_string<R>(f: impl FnOnce(Tagged<String>, usize) -> R) -> R {
        let mut buf = StringBuffer([0u8; 48]);
        let base = std::ptr::addr_of_mut!(buf.0) as usize;
        let string = Tagged::<String>::from_heap_address(base);
        f(string, base)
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

    /// Заполняет лист.
    ///
    /// # Safety
    /// Буфер листа обязан быть валидным. Требование безопасности.
    unsafe fn init_leaf(leaf: Tagged<String>, base: usize, map: Tagged<Map>, length: u32) {
        // SAFETY: буфер листа валиден.
        unsafe {
            std::ptr::write(base as *mut usize, MapWord::from_map(map).ptr());
            set_length(leaf, length);
        }
    }

    /// Проверяет последовательное чтение вложенного дерева и переход между
    /// листьями через HasMore.
    #[test]
    fn stream_reads_tree() {
        with_maps(|maps| {
            with_string(|ab, ab_base| {
                with_string(|cd, cd_base| {
                    with_string(|empty, empty_base| {
                        with_string(|inner, inner_base| {
                            with_string(|root, root_base| {
                                // SAFETY: все узлы в валидных буферах.
                                unsafe {
                                    init_leaf(ab, ab_base, maps.one_byte, 2);
                                    seq_set_chars(ab.unchecked_cast(), 0, b"ab");
                                    init_leaf(cd, cd_base, maps.two_byte, 2);
                                    seq_set(cd.unchecked_cast(), 0, b'c' as u16);
                                    seq_set(cd.unchecked_cast(), 1, b'd' as u16);
                                    init_leaf(empty, empty_base, maps.one_byte, 0);
                                    init_cons(inner, inner_base, maps.cons, 2, cd, empty);
                                    init_cons(root, root_base, maps.cons, 4, ab, inner);
                                    let mut stream = StringCharacterStream::new();
                                    stream.reset(root, 0);
                                    assert_eq!(stream.get_next(), u16::from(b'a'));
                                    assert_eq!(stream.get_next(), u16::from(b'b'));
                                    assert!(stream.has_more());
                                    assert_eq!(stream.get_next(), b'c' as u16);
                                    assert_eq!(stream.get_next(), b'd' as u16);
                                    assert!(!stream.has_more());
                                }
                            })
                        })
                    })
                })
            })
        });
    }

    /// Проверяет ненулевое начальное смещение: первый лист читается с него.
    #[test]
    fn stream_respects_offset() {
        with_maps(|maps| {
            with_string(|ab, ab_base| {
                with_string(|empty, empty_base| {
                    with_string(|root, root_base| {
                        // SAFETY: все узлы в валидных буферах.
                        unsafe {
                            init_leaf(ab, ab_base, maps.one_byte, 2);
                            seq_set_chars(ab.unchecked_cast(), 0, b"ab");
                            init_leaf(empty, empty_base, maps.one_byte, 0);
                            init_cons(root, root_base, maps.cons, 2, ab, empty);
                            let mut stream = StringCharacterStream::new();
                            stream.reset(root, 1);
                            assert_eq!(stream.get_next(), u16::from(b'b'));
                            assert!(!stream.has_more());
                        }
                    })
                })
            })
        });
    }

    /// Проверяет подсчёт UTF-8 байт: ASCII, трёхбайтный символ и пара
    /// суррогатов, а также исчерпанный поток.
    #[test]
    fn stream_counts_utf8_bytes() {
        with_maps(|maps| {
            with_string(|ascii, ascii_base| {
                with_string(|wide, wide_base| {
                    // SAFETY: строки в валидных буферах.
                    unsafe {
                        init_leaf(ascii, ascii_base, maps.one_byte, 2);
                        seq_set_chars(ascii.unchecked_cast(), 0, b"ab");
                        let mut stream = StringCharacterStream::new();
                        stream.reset(ascii, 0);
                        assert_eq!(stream.count_utf8_bytes(2), 2);
                        assert_eq!(stream.count_utf8_bytes(1), 0);
                        init_leaf(wide, wide_base, maps.two_byte, 3);
                        seq_set(wide.unchecked_cast(), 0, 0x4F60);
                        seq_set(wide.unchecked_cast(), 1, 0xD83D);
                        seq_set(wide.unchecked_cast(), 2, 0xDE00);
                        stream.reset(wide, 0);
                        assert_eq!(stream.count_utf8_bytes(3), 3 + 3 + 1);
                    }
                })
            })
        });
    }

    /// Проверяет запись UTF-8: трёхбайтный символ, нулевой символ как
    /// пробел и возвращаемую длину.
    #[test]
    fn stream_writes_utf8_bytes() {
        with_maps(|maps| {
            with_string(|wide, wide_base| {
                // SAFETY: строка в валидном буфере.
                unsafe {
                    init_leaf(wide, wide_base, maps.two_byte, 2);
                    seq_set(wide.unchecked_cast(), 0, 0x4F60);
                    seq_set(wide.unchecked_cast(), 1, 0);
                    let mut stream = StringCharacterStream::new();
                    stream.reset(wide, 0);
                    let mut output = [0u8; 8];
                    assert_eq!(stream.write_utf8_bytes(2, &mut output), 4);
                    assert_eq!(&output[..4], &[0xE4, 0xBD, 0xA0, b' ']);
                }
            })
        });
    }

    /// Проверяет SBXCHECK вместимости выхода.
    #[test]
    #[should_panic]
    fn stream_write_utf8_bytes_small_output_panics() {
        with_maps(|maps| {
            with_string(|ascii, ascii_base| {
                // SAFETY: строка в валидном буфере.
                unsafe {
                    init_leaf(ascii, ascii_base, maps.one_byte, 2);
                    seq_set_chars(ascii.unchecked_cast(), 0, b"ab");
                    let mut stream = StringCharacterStream::new();
                    stream.reset(ascii, 0);
                    let mut output = [0u8; 1];
                    let _ = stream.write_utf8_bytes(2, &mut output);
                }
            })
        });
    }

    /// Проверяет внешнюю строку: HasMore истинно, но данные читает
    /// вызывающий слой.
    #[test]
    fn stream_external_marks_buffer() {
        let mut map_buf = MapBytes([0u8; 72]);
        let map = Tagged::<Map>::from_heap_address(std::ptr::addr_of_mut!(map_buf.0) as usize);
        with_string(|external, external_base| {
            // SAFETY: карта и строка в валидных буферах.
            unsafe {
                set_instance_type(map, EXTERNAL_ONE_BYTE_STRING_TYPE);
                std::ptr::write(external_base as *mut usize, MapWord::from_map(map).ptr());
                set_length(external, 4);
                let mut stream = StringCharacterStream::new();
                stream.reset(external, 0);
                assert!(stream.has_more());
            }
        });
    }

    /// Проверяет панику чтения из внешней строки.
    #[test]
    #[should_panic]
    fn stream_external_get_next_panics() {
        let mut map_buf = MapBytes([0u8; 72]);
        let map = Tagged::<Map>::from_heap_address(std::ptr::addr_of_mut!(map_buf.0) as usize);
        with_string(|external, external_base| {
            // SAFETY: карта и строка в валидных буферах.
            unsafe {
                set_instance_type(map, EXTERNAL_ONE_BYTE_STRING_TYPE);
                std::ptr::write(external_base as *mut usize, MapWord::from_map(map).ptr());
                set_length(external, 4);
                let mut stream = StringCharacterStream::new();
                stream.reset(external, 0);
                let _ = stream.get_next();
            }
        });
    }
}
