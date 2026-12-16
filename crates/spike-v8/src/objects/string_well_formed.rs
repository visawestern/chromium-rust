//! `String::IsWellFormedUnicode` (string-inl.h) эталона R0 после
//! Flatten: однобайтные представления корректны, иначе проверка парности
//! суррогатов плоского двухбайтного содержимого.
//!
//! Вход: плоская строка вызывающего слоя.
//! Выход: корректность UTF-16.
//! Зависимости: [`super::string_representation`],
//! [`super::string_get_flat_content`], [`super::string_flat_content`],
//! [`crate::base::unicode`].
//! Побочные эффекты: паника для внешних строк (данные у вызывающего слоя).
//! Flatten (мутирующая операция кучи) остаётся вызывающему: здесь строка
//! уже должна быть плоской.
//! Безопасности: функция unsafe требует валидную плоскую строку.


use super::string_get_flat_content::{get_flat_content_of, FlatContentOutcome};
use super::string_representation::{is_one_byte_representation, is_one_byte_representation_underneath};
use super::tagged::{String, Tagged};
use crate::base::unicode::has_unpaired_surrogate_of;

/// IsWellFormedUnicode эталона после Flatten: однобайтное представление
/// сразу корректно; иначе однобайтная подлежащая часть тоже корректна;
/// иначе плоское двухбайтное содержимое проверяется на парность
/// суррогатов (HasUnpairedSurrogate).
///
/// Вход: `string` (плоская).
/// Выход: корректна ли строка как UTF-16.
/// Зависимости: [`is_one_byte_representation`],
/// [`is_one_byte_representation_underneath`], [`get_flat_content_of`],
/// `FlatContent::to_uc16_vector`, [`has_unpaired_surrogate_of`].
/// Побочные эффекты: паника для внешних строк.
///
/// # Safety
/// Строка и достижимые части обязаны быть валидными плоскими String;
/// требование безопасности.
pub unsafe fn is_well_formed_unicode_of_flat(string: Tagged<String>) -> bool {
    // SAFETY: контракт функции.
    unsafe {
        if is_one_byte_representation(string) {
            return true;
        }
        if is_one_byte_representation_underneath(string) {
            return true;
        }
        match get_flat_content_of(string) {
            FlatContentOutcome::Content(content) => {
                assert!(content.is_flat(), "IsWellFormedUnicode: плоское содержимое");
                let chars = content.to_uc16_vector();
                !has_unpaired_surrogate_of(chars)
            }
            FlatContentOutcome::External { .. } => {
                panic!("IsWellFormedUnicode: данные внешней строки у вызывающего слоя")
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::super::cons_string::{K_CONS_STRING_FIRST_OFFSET, K_CONS_STRING_SECOND_OFFSET};
    use super::super::instance_type::{CONS_TWO_BYTE_STRING_TYPE, SEQ_ONE_BYTE_STRING_TYPE, SEQ_TWO_BYTE_STRING_TYPE};
    use super::super::map::set_instance_type;
    use super::super::map_word::MapWord;
    use super::super::seq_two_byte_string::seq_set;
    use super::super::string::set_length;
    use super::super::string_well_formed::*;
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

    /// Проверяет однобайтное представление: сразу корректно.
    #[test]
    fn well_formed_one_byte() {
        with_map(SEQ_ONE_BYTE_STRING_TYPE, |map| {
            with_string(|string, base| {
                // SAFETY: карта и строка в валидных буферах.
                unsafe {
                    std::ptr::write(base as *mut usize, MapWord::from_map(map).ptr());
                    set_length(string, 1);
                    assert!(is_well_formed_unicode_of_flat(string));
                }
            })
        });
    }

    /// Проверяет двухбайтное содержимое: парные и непарные суррогаты.
    #[test]
    fn well_formed_two_byte() {
        with_map(SEQ_TWO_BYTE_STRING_TYPE, |map| {
            with_string(|string, base| {
                // SAFETY: карта и строка в валидных буферах.
                unsafe {
                    std::ptr::write(base as *mut usize, MapWord::from_map(map).ptr());
                    set_length(string, 2);
                    seq_set(string.unchecked_cast(), 0, 0xD83D);
                    seq_set(string.unchecked_cast(), 1, 0xDE00);
                    assert!(is_well_formed_unicode_of_flat(string));
                    set_length(string, 1);
                    assert!(!is_well_formed_unicode_of_flat(string));
                }
            })
        });
    }

    /// Проверяет cons с однобайтной подлежащей частью: развёртка решает
    /// до чтения содержимого.
    #[test]
    fn well_formed_cons_one_byte_underneath() {
        with_map(CONS_TWO_BYTE_STRING_TYPE, |cons_map| {
            with_map(SEQ_ONE_BYTE_STRING_TYPE, |leaf_map| {
                with_string(|left, left_base| {
                    with_string(|empty, empty_base| {
                        with_string(|cons, cons_base| {
                            // SAFETY: карты и строки в валидных буферах.
                            unsafe {
                                std::ptr::write(left_base as *mut usize, MapWord::from_map(leaf_map).ptr());
                                set_length(left, 2);
                                std::ptr::write(empty_base as *mut usize, MapWord::from_map(leaf_map).ptr());
                                set_length(empty, 0);
                                std::ptr::write(cons_base as *mut usize, MapWord::from_map(cons_map).ptr());
                                set_length(cons, 2);
                                std::ptr::write(
                                    (cons_base + K_CONS_STRING_FIRST_OFFSET) as *mut usize,
                                    left.ptr(),
                                );
                                std::ptr::write(
                                    (cons_base + K_CONS_STRING_SECOND_OFFSET) as *mut usize,
                                    empty.ptr(),
                                );
                                assert!(is_well_formed_unicode_of_flat(cons));
                            }
                        })
                    })
                })
            })
        });
    }
}
