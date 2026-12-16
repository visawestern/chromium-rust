//! `String::SlowGetFlatContent` (string.cc) эталона R0: план разрешения
//! строки до прямой с окном символов.
//!
//! Вход: строка вызывающего слоя.
//! Выход: окно [`FlatWindow`] или None для неплоской cons.
//! Зависимости: [`super::string_shape`], аксессоры cons/sliced/thin,
//! [`super::string::length`].
//! Побочные эффекты: нет; паника при нарушении DCHECK.
//! Безопасности: функция unsafe требует валидную строку и части.

use super::string::length;
use super::tagged::{String, Tagged};

/// Модель `String::FlatContent` эталона: состояние (NON_FLAT, ONE_BYTE,
/// TWO_BYTE), адрес первого символа и длина. Union указателей оригинала
/// моделируется одним полем `start`, поэтому `UsesSameString` сравнивает
/// адреса независимо от кодировки (для NON_FLAT оба нулевые).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum FlatContent {
    /// NON_FLAT: содержимого нет.
    NonFlat,
    /// ONE_BYTE: адрес первого символа и длина.
    OneByte {
        /// Адрес первого байта.
        start: usize,
        /// Длина в символах.
        length: u32,
    },
    /// TWO_BYTE: адрес первого символа и длина.
    TwoByte {
        /// Адрес первого символа uc16.
        start: usize,
        /// Длина в символах.
        length: u32,
    },
}

impl FlatContent {
    /// Пустое содержимое (FlatContent(no_gc) эталона).
    pub const fn non_flat() -> Self {
        Self::NonFlat
    }

    /// Однобайтное содержимое.
    pub const fn one_byte(start: usize, length: u32) -> Self {
        Self::OneByte { start, length }
    }

    /// Двухбайтное содержимое.
    pub const fn two_byte(start: usize, length: u32) -> Self {
        Self::TwoByte { start, length }
    }

    /// Есть ли плоское содержимое (IsFlat).
    pub const fn is_flat(&self) -> bool {
        !matches!(self, Self::NonFlat)
    }

    /// Однобайтное ли содержимое (IsOneByte).
    pub const fn is_one_byte(&self) -> bool {
        matches!(self, Self::OneByte { .. })
    }

    /// Двухбайтное ли содержимое (IsTwoByte).
    pub const fn is_two_byte(&self) -> bool {
        matches!(self, Self::TwoByte { .. })
    }

    /// Адрес начала (union-поле оригинала; у NON_FLAT нулевой).
    const fn start(&self) -> usize {
        match self {
            Self::NonFlat => 0,
            Self::OneByte { start, .. } | Self::TwoByte { start, .. } => *start,
        }
    }

    /// Длина содержимого (у NON_FLAT нулевая).
    pub const fn length(&self) -> u32 {
        match self {
            Self::NonFlat => 0,
            Self::OneByte { length, .. } | Self::TwoByte { length, .. } => *length,
        }
    }

    /// Указывают ли оба содержимого на ту же строку (UsesSameString):
    /// сравнение union-указателя без учёта кодировки.
    pub const fn uses_same_string(&self, other: &Self) -> bool {
        self.start() == other.start()
    }

    /// Однобайтный вектор символов (ToOneByteVector); DCHECK состояния.
    ///
    /// Вход: содержимое. Выход: срез длины содержимого.
    /// Зависимости: нет. Побочные эффекты: паника не для ONE_BYTE.
    ///
    /// # Safety
    /// Адрес и длина обязаны указывать на валидную память, живущую не
    /// меньше среза; требование безопасности.
    pub unsafe fn to_one_byte_vector(&self) -> &'static [u8] {
        let Self::OneByte { start, length } = self else {
            panic!("FlatContent::ToOneByteVector: состояние ONE_BYTE")
        };
        // SAFETY: контракт функции — валидная память нужной длины.
        unsafe { std::slice::from_raw_parts(*start as *const u8, *length as usize) }
    }

    /// Двухбайтный вектор символов (ToUC16Vector); DCHECK состояния.
    ///
    /// Вход: содержимое. Выход: срез длины содержимого.
    /// Зависимости: нет. Побочные эффекты: паника не для TWO_BYTE.
    ///
    /// # Safety
    /// Адрес и длина обязаны указывать на валидную память, живущую не
    /// меньше среза; требование безопасности.
    pub unsafe fn to_uc16_vector(&self) -> &'static [u16] {
        let Self::TwoByte { start, length } = self else {
            panic!("FlatContent::ToUC16Vector: состояние TWO_BYTE")
        };
        // SAFETY: контракт функции — валидная память нужной длины.
        unsafe { std::slice::from_raw_parts(*start as *const u16, *length as usize) }
    }

    /// Символ по индексу (Get): DCHECK индекса и непустого содержимого,
    /// однобайтный символ расширяется до uc16.
    ///
    /// Вход: содержимое; `i`. Выход: код символа.
    /// Зависимости: нет. Побочные эффекты: паника за границами.
    ///
    /// # Safety
    /// Адрес и длина обязаны указывать на валидную память; требование
    /// безопасности.
    pub unsafe fn get(&self, i: u32) -> u16 {
        assert!(i < self.length(), "FlatContent::Get: индекс в пределах длины");
        match self {
            Self::NonFlat => panic!("FlatContent::Get: содержимого нет"),
            // SAFETY: контракт функции и проверенный индекс.
            Self::OneByte { start, .. } => {
                // SAFETY: контракт функции и проверенный индекс.
                (unsafe { *(*start as *const u8).add(i as usize) }) as u16
            }
            // SAFETY: контракт функции и проверенный индекс.
            Self::TwoByte { start, .. } => unsafe { *(*start as *const u16).add(i as usize) },
        }
    }
}

/// Содержимое прямой строки (FlatContent эталона): окно символов
/// последовательной строки или пометка внешней строки без чтения данных.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum DirectFlatContent {
    /// Однобайтные символы окна.
    OneByte(&'static [u8]),
    /// Двухбайтные символы окна.
    TwoByte(&'static [u16]),
    /// Внешняя однобайтная строка: указатель данных остаётся слою кучи.
    ExternalOneByte,
    /// Внешняя двухбайтная строка: указатель данных остаётся слою кучи.
    ExternalTwoByte,
}

/// TryGetFlatContentFromDirectString эталона: DCHECK границ окна как
/// assert, затем диспетчеризация конкретного типа; последовательные
/// строки дают срез символов окна, внешние только помечаются, косвенные
/// дают None (std::nullopt).
///
/// Вход: `string` (прямая строка); `offset`; `length`.
/// Выход: [`DirectFlatContent`] или None.
/// Зависимости: [`super::string_shape::StringShape`],
/// [`super::seq_one_byte_string::chars_slice`],
/// [`super::seq_two_byte_string::chars_slice`].
/// Побочные эффекты: нет; паника за границами строки.
///
/// # Safety
/// Строка обязана быть валидной String; требование безопасности.
pub unsafe fn try_get_flat_content_from_direct_string_of(
    string: Tagged<String>,
    offset: u32,
    length: u32,
) -> Option<DirectFlatContent> {
    // SAFETY: контракт функции — валидная строка.
    unsafe {
        assert!(
            offset as u64 + length as u64 <= super::string::length(string) as u64,
            "TryGetFlatContentFromDirectString: окно в пределах строки"
        );
        let shape = super::string_shape::StringShape::new_from_string(string);
        match shape.specific_type() {
            super::string_shape::SpecificStringType::SeqOneByte => {
                let chars = super::seq_one_byte_string::chars_slice(string.unchecked_cast());
                Some(DirectFlatContent::OneByte(
                    &chars[offset as usize..(offset + length) as usize],
                ))
            }
            super::string_shape::SpecificStringType::SeqTwoByte => {
                let chars = super::seq_two_byte_string::chars_slice(string.unchecked_cast());
                Some(DirectFlatContent::TwoByte(
                    &chars[offset as usize..(offset + length) as usize],
                ))
            }
            super::string_shape::SpecificStringType::ExternalOneByte => {
                Some(DirectFlatContent::ExternalOneByte)
            }
            super::string_shape::SpecificStringType::ExternalTwoByte => {
                Some(DirectFlatContent::ExternalTwoByte)
            }
            _ => None,
        }
    }
}

/// Окно плоского содержимого строки: подлежащая прямая строка, смещение
/// и длина исходной строки (FlatContent эталона без вектора символов).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct FlatWindow {
    /// Прямая строка, в которой лежат символы.
    pub string: Tagged<String>,
    /// Смещение начала окна в строке.
    pub offset: u32,
    /// Длина исходной строки.
    pub length: u32,
}

/// План SlowGetFlatContent эталона: извлечение cons (только плоской),
/// sliced (смещение и родитель) и thin (actual), затем требование прямой
/// строки. Содержимое прямой строки (TryGetFlatContentFromDirectString:
/// внешние данные и векторы символов) остаётся слою кучи.
///
/// Вход: `string`. Выход: окно [`FlatWindow`] или None для неплоской cons
/// (пустое FlatContent).
/// Зависимости: [`super::string_shape::StringShape`], аксессоры cons/
/// sliced/thin. Побочные эффекты: нет; паника при нарушении DCHECK.
///
/// # Safety
/// Строка и достижимые части обязаны быть валидными String; требование
/// безопасности.
pub unsafe fn slow_get_flat_content_plan_of(string: Tagged<String>) -> Option<FlatWindow> {
    // SAFETY: контракт функции — валидная строка и части.
    unsafe {
        let mut current = string;
        let mut shape = super::string_shape::StringShape::new_from_string(current);
        let mut offset = 0u32;
        if shape.is_cons() {
            let cons = current.unchecked_cast();
            if !super::cons_string::is_flat(cons) {
                return None;
            }
            current = super::cons_string::first(cons);
            shape = super::string_shape::StringShape::new_from_string(current);
        } else if shape.is_sliced() {
            let slice = current.unchecked_cast();
            offset = super::sliced_string::offset(slice) as u32;
            current = super::sliced_string::parent(slice);
            shape = super::string_shape::StringShape::new_from_string(current);
        }
        assert!(!shape.is_cons(), "SlowGetFlatContent: cons извлечён");
        assert!(!shape.is_sliced(), "SlowGetFlatContent: sliced извлечён");
        if shape.is_thin() {
            let thin = current.unchecked_cast();
            current = super::thin_string::actual(thin).unchecked_cast();
            shape = super::string_shape::StringShape::new_from_string(current);
        }
        assert!(shape.is_direct(), "SlowGetFlatContent: прямая строка");
        Some(FlatWindow {
            string: current,
            offset,
            length: length(string),
        })
    }
}

#[cfg(test)]
mod tests {
    use super::super::cons_string::{K_CONS_STRING_FIRST_OFFSET, K_CONS_STRING_SECOND_OFFSET};
    use super::super::instance_type::{
        CONS_TWO_BYTE_STRING_TYPE, EXTERNAL_ONE_BYTE_STRING_TYPE, EXTERNAL_TWO_BYTE_STRING_TYPE,
        INTERNALIZED_TWO_BYTE_STRING_TYPE, SEQ_ONE_BYTE_STRING_TYPE, SEQ_TWO_BYTE_STRING_TYPE,
        SLICED_ONE_BYTE_STRING_TYPE, THIN_TWO_BYTE_STRING_TYPE,
    };
    use super::super::map::set_instance_type;
    use super::super::map_word::MapWord;
    use super::super::sliced_string::{set_offset, K_SLICED_STRING_PARENT_OFFSET};
    use super::super::seq_one_byte_string::seq_set_chars;
    use super::super::seq_two_byte_string::seq_set;
    use super::super::string::{length, set_length};
    use super::super::string_flat_content::*;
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

    /// Проверяет однобайтное содержимое: состояние, длину, Get и вектор.
    #[test]
    fn flat_content_one_byte() {
        let mut buf = [0u8; 4];
        buf[..3].copy_from_slice(&[1, 2, 3]);
        let start = buf.as_ptr() as usize;
        let content = FlatContent::one_byte(start, 3);
        assert!(content.is_flat());
        assert!(content.is_one_byte());
        assert!(!content.is_two_byte());
        assert_eq!(content.length(), 3);
        // SAFETY: буфер теста жив до конца проверок, окно в его границах.
        unsafe {
            assert_eq!(content.get(0), 1);
            assert_eq!(content.get(2), 3);
            assert_eq!(content.to_one_byte_vector(), &[1, 2, 3]);
        }
        assert!(content.uses_same_string(&FlatContent::one_byte(start, 1)));
        assert!(!content.uses_same_string(&FlatContent::one_byte(start + 1, 3)));
    }

    /// Проверяет двухбайтное содержимое: Get и вектор uc16.
    #[test]
    fn flat_content_two_byte() {
        let buf = [0x4f60u16, 0x597d];
        let content = FlatContent::two_byte(buf.as_ptr() as usize, 2);
        assert!(content.is_two_byte());
        assert!(!content.is_one_byte());
        // SAFETY: буфер теста жив до конца проверок.
        unsafe {
            assert_eq!(content.get(1), 0x597d);
            assert_eq!(content.to_uc16_vector(), &[0x4f60, 0x597d]);
        }
    }

    /// Проверяет NON_FLAT: длина нулевая, Get паникует, а UsesSameString
    /// сравнивает нулевые указатели union-а (оба пусты).
    #[test]
    fn flat_content_non_flat() {
        let content = FlatContent::non_flat();
        assert!(!content.is_flat());
        assert!(!content.is_one_byte());
        assert!(!content.is_two_byte());
        assert_eq!(content.length(), 0);
        assert!(content.uses_same_string(&FlatContent::non_flat()));
    }

    /// Проверяет DCHECK(i < length) в Get.
    #[test]
    #[should_panic]
    fn flat_content_get_out_of_bounds_panics() {
        let buf = [1u8, 2, 3];
        let content = FlatContent::one_byte(buf.as_ptr() as usize, 3);
        // SAFETY: буфер теста жив; индекс проверяется assert-ом.
        unsafe {
            let _ = content.get(3);
        }
    }

    /// Проверяет DCHECK состояния в ToUC16Vector.
    #[test]
    #[should_panic]
    fn flat_content_wrong_vector_panics() {
        let buf = [1u8, 2, 3];
        let content = FlatContent::one_byte(buf.as_ptr() as usize, 3);
        // SAFETY: буфер теста жив; состояние проверяется assert-ом.
        unsafe {
            let _ = content.to_uc16_vector();
        }
    }

    /// Проверяет кодировку и окно символов последовательных строк.
    #[test]
    fn direct_flat_content_seq() {
        with_map(SEQ_ONE_BYTE_STRING_TYPE, |map| {
            with_string(|string, base| {
                // SAFETY: карта и строка внутри валидных буферов.
                unsafe {
                    std::ptr::write(base as *mut usize, MapWord::from_map(map).ptr());
                    set_length(string, 6);
                    seq_set_chars(string.unchecked_cast(), 0, b"abcdef");
                    assert_eq!(
                        try_get_flat_content_from_direct_string_of(string, 2, 3),
                        Some(DirectFlatContent::OneByte(b"cde"))
                    );
                    assert_eq!(length(string), 6);
                }
            })
        });
        with_map(SEQ_TWO_BYTE_STRING_TYPE, |map| {
            with_string(|string, base| {
                // SAFETY: карта и строка внутри валидных буферов.
                unsafe {
                    std::ptr::write(base as *mut usize, MapWord::from_map(map).ptr());
                    set_length(string, 3);
                    seq_set(string.unchecked_cast(), 0, 0x4f60);
                    seq_set(string.unchecked_cast(), 1, 0x597d);
                    seq_set(string.unchecked_cast(), 2, 0x0041);
                    assert_eq!(
                        try_get_flat_content_from_direct_string_of(string, 1, 2),
                        Some(DirectFlatContent::TwoByte(&[0x597d, 0x0041]))
                    );
                }
            })
        });
    }

    /// Проверяет, что внешние строки помечаются без чтения данных, а
    /// косвенные дают отсутствие содержимого.
    #[test]
    fn direct_flat_content_external_and_indirect() {
        with_map(EXTERNAL_ONE_BYTE_STRING_TYPE, |map| {
            with_string(|string, base| {
                // SAFETY: карта и строка внутри валидных буферов.
                unsafe {
                    std::ptr::write(base as *mut usize, MapWord::from_map(map).ptr());
                    assert_eq!(
                        try_get_flat_content_from_direct_string_of(string, 0, 0),
                        Some(DirectFlatContent::ExternalOneByte)
                    );
                }
            })
        });
        with_map(EXTERNAL_TWO_BYTE_STRING_TYPE, |map| {
            with_string(|string, base| {
                // SAFETY: карта и строка внутри валидных буферов.
                unsafe {
                    std::ptr::write(base as *mut usize, MapWord::from_map(map).ptr());
                    assert_eq!(
                        try_get_flat_content_from_direct_string_of(string, 0, 0),
                        Some(DirectFlatContent::ExternalTwoByte)
                    );
                }
            })
        });
        with_map(CONS_TWO_BYTE_STRING_TYPE, |map| {
            with_string(|string, base| {
                // SAFETY: карта и строка внутри валидных буферов.
                unsafe {
                    std::ptr::write(base as *mut usize, MapWord::from_map(map).ptr());
                    assert_eq!(try_get_flat_content_from_direct_string_of(string, 0, 0), None);
                }
            })
        });
    }

    /// Проверяет DCHECK границ окна.
    #[test]
    #[should_panic]
    fn direct_flat_content_out_of_bounds_panics() {
        with_map(SEQ_ONE_BYTE_STRING_TYPE, |map| {
            with_string(|string, base| {
                // SAFETY: карта и строка внутри валидных буферов.
                unsafe {
                    std::ptr::write(base as *mut usize, MapWord::from_map(map).ptr());
                    set_length(string, 3);
                    let _ = try_get_flat_content_from_direct_string_of(string, 2, 2);
                }
            })
        });
    }

    /// Проверяет SlowGetFlatContent для прямой строки.
    #[test]
    fn flat_content_direct() {
        with_map(SEQ_ONE_BYTE_STRING_TYPE, |map| {
            with_string(|string, base| {
                // SAFETY: карта и строка внутри валидных буферов.
                unsafe {
                    std::ptr::write(base as *mut usize, MapWord::from_map(map).ptr());
                    set_length(string, 5);
                    assert_eq!(
                        slow_get_flat_content_plan_of(string),
                        Some(FlatWindow { string, offset: 0, length: 5 })
                    );
                }
            })
        });
    }

    /// Проверяет SlowGetFlatContent для нарезанной строки: окно родителя
    /// со смещением и длиной исходной строки.
    #[test]
    fn flat_content_sliced() {
        with_map(SLICED_ONE_BYTE_STRING_TYPE, |slice_map| {
            with_map(SEQ_ONE_BYTE_STRING_TYPE, |parent_map| {
                with_string(|parent, parent_base| {
                    with_string(|slice, slice_base| {
                        // SAFETY: карты и строки внутри валидных буферов.
                        unsafe {
                            std::ptr::write(parent_base as *mut usize, MapWord::from_map(parent_map).ptr());
                            set_length(parent, 7);
                            std::ptr::write(slice_base as *mut usize, MapWord::from_map(slice_map).ptr());
                            std::ptr::write(
                                (slice_base + K_SLICED_STRING_PARENT_OFFSET) as *mut usize,
                                parent.ptr(),
                            );
                            set_offset(slice.unchecked_cast(), 3);
                            set_length(slice, 4);
                            assert_eq!(
                                slow_get_flat_content_plan_of(slice),
                                Some(FlatWindow { string: parent, offset: 3, length: 4 })
                            );
                        }
                    })
                })
            })
        });
    }

    /// Проверяет SlowGetFlatContent для тонкой строки: переход к actual.
    #[test]
    fn flat_content_thin() {
        with_map(THIN_TWO_BYTE_STRING_TYPE, |thin_map| {
            with_map(INTERNALIZED_TWO_BYTE_STRING_TYPE, |actual_map| {
                with_string(|actual, actual_base| {
                    with_string(|thin, thin_base| {
                        // SAFETY: карты и строки внутри валидных буферов.
                        unsafe {
                            std::ptr::write(actual_base as *mut usize, MapWord::from_map(actual_map).ptr());
                            set_length(actual, 3);
                            std::ptr::write(thin_base as *mut usize, MapWord::from_map(thin_map).ptr());
                            std::ptr::write(
                                (thin_base + K_THIN_STRING_ACTUAL_OFFSET) as *mut usize,
                                actual.ptr(),
                            );
                            set_length(thin, 3);
                            assert_eq!(
                                slow_get_flat_content_plan_of(thin),
                                Some(FlatWindow { string: actual, offset: 0, length: 3 })
                            );
                        }
                    })
                })
            })
        });
    }

    /// Проверяет SlowGetFlatContent для cons: плоская даёт первую часть,
    /// неплоская — пустое содержимое.
    #[test]
    fn flat_content_cons() {
        with_map(CONS_TWO_BYTE_STRING_TYPE, |cons_map| {
            with_map(SEQ_ONE_BYTE_STRING_TYPE, |left_map| {
                with_string(|left, left_base| {
                    with_string(|right, _right_base| {
                        with_string(|cons, cons_base| {
                            // SAFETY: карты и строки внутри валидных буферов.
                            unsafe {
                                std::ptr::write(left_base as *mut usize, MapWord::from_map(left_map).ptr());
                                set_length(left, 2);
                                std::ptr::write(cons_base as *mut usize, MapWord::from_map(cons_map).ptr());
                                std::ptr::write(
                                    (cons_base + K_CONS_STRING_FIRST_OFFSET) as *mut usize,
                                    left.ptr(),
                                );
                                std::ptr::write(
                                    (cons_base + K_CONS_STRING_SECOND_OFFSET) as *mut usize,
                                    right.ptr(),
                                );
                                set_length(cons, 2);
                                set_length(right, 0);
                                assert_eq!(
                                    slow_get_flat_content_plan_of(cons),
                                    Some(FlatWindow { string: left, offset: 0, length: 2 })
                                );
                                set_length(right, 1);
                                assert_eq!(slow_get_flat_content_plan_of(cons), None);
                            }
                        })
                    })
                })
            })
        });
    }
}
