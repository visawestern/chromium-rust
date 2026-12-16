//! Representation-предикаты `String` (`IsOneByteRepresentation`,
//! `IsTwoByteRepresentation`, `IsOneByteRepresentationUnderneath`) из
//! `string-inl.h` эталона R0.
//!
//! Вход: строка вызывающего слоя.
//! Выход: предикаты кодировки и развёртки до подлежащей строки.
//! Зависимости: [`super::string`] (плоскость и GetUnderlying),
//! [`super::map`], [`super::heap_object`], [`super::instance_type`].
//! Побочные эффекты: нет; паника для не-плоской строки в развёртке.
//! Безопасности: функции unsafe требуют валидную строку.

use super::string::{get_underlying, is_flat};
use super::tagged::{String, Tagged};

/// Однобайтное представление строки (String::IsOneByteRepresentation):
/// тип карты однобайтный.
///
/// Вход: `string`. Выход: однобайтное ли представление.
/// Зависимости: [`super::map::instance_type`], предикат однобайтности.
/// Побочные эффекты: нет.
///
/// # Safety
/// Строка обязана быть валидным объектом String; требование безопасности.
pub unsafe fn is_one_byte_representation(string: Tagged<String>) -> bool {
    // SAFETY: контракт функции — валидная строка.
    unsafe {
        let map = super::heap_object::map_word_relaxed(string.unchecked_cast()).to_map();
        super::instance_type::is_one_byte_string(super::map::instance_type(map))
    }
}

/// Двухбайтное представление строки (String::IsTwoByteRepresentation):
/// тип карты двухбайтный.
///
/// Вход: `string`. Выход: двухбайтное ли представление.
/// Зависимости: [`super::map::instance_type`], предикат двухбайтности.
/// Побочные эффекты: нет.
///
/// # Safety
/// Строка обязана быть валидным объектом String; требование безопасности.
pub unsafe fn is_two_byte_representation(string: Tagged<String>) -> bool {
    // SAFETY: контракт функции — валидная строка.
    unsafe {
        let map = super::heap_object::map_word_relaxed(string.unchecked_cast()).to_map();
        super::instance_type::is_two_byte_string(super::map::instance_type(map))
    }
}

/// Однобайтно ли представление подлежащей строки
/// (String::IsOneByteRepresentationUnderneath): идём через GetUnderlying,
/// пока тип косвенный, по маске косвенности и кодировки.
///
/// Вход: `string`. Выход: кодировка подлежащей строки.
/// Зависимости: [`is_flat`], [`get_underlying`], [`super::map::instance_type`],
/// константы instance_type. Побочные эффекты: нет; паника для не-плоской.
///
/// # Safety
/// Строка и достижимые подлежащие обязаны быть валидными String;
/// требование безопасности.
pub unsafe fn is_one_byte_representation_underneath(mut string: Tagged<String>) -> bool {
    // SAFETY: контракт функции — валидная строка и подлежащие.
    unsafe {
        loop {
            assert!(
                is_flat(string),
                "IsOneByteRepresentationUnderneath: строка обязана быть плоской"
            );
            let map = super::heap_object::map_word_relaxed(string.unchecked_cast()).to_map();
            let instance_type = super::map::instance_type(map);
            match instance_type as u32
                & (super::instance_type::K_IS_INDIRECT_STRING_MASK
                    | super::instance_type::K_STRING_ENCODING_MASK)
            {
                super::instance_type::K_ONE_BYTE_STRING_TAG => return true,
                super::instance_type::K_TWO_BYTE_STRING_TAG => return false,
                _ => string = get_underlying(string),
            }
        }
    }
}


#[cfg(test)]
mod tests {
    use super::super::cons_string::{K_CONS_STRING_FIRST_OFFSET, K_CONS_STRING_SECOND_OFFSET};
    use super::super::instance_type::{
        CONS_TWO_BYTE_STRING_TYPE, SEQ_ONE_BYTE_STRING_TYPE, SEQ_TWO_BYTE_STRING_TYPE,
    };
    use super::super::map::set_instance_type;
    use super::super::map_word::MapWord;
    use super::super::string::set_length;
    use super::super::string_representation::*;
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

    /// Проверяет representation-предикаты по типу строки.
    #[test]
    fn string_representation() {
        with_map(SEQ_ONE_BYTE_STRING_TYPE, |map| {
            with_string(|string, base| {
                // SAFETY: карта и строка внутри валидных выровненных буферов.
                unsafe {
                    std::ptr::write(base as *mut usize, MapWord::from_map(map).ptr());
                    assert!(is_one_byte_representation(string));
                    assert!(!is_two_byte_representation(string));
                    set_instance_type(map, SEQ_TWO_BYTE_STRING_TYPE);
                    assert!(!is_one_byte_representation(string));
                    assert!(is_two_byte_representation(string));
                }
            })
        });
    }

    /// Проверяет IsOneByteRepresentationUnderneath: прямой тип сразу,
    /// cons углубляется через GetUnderlying до подлежащей строки.
    #[test]
    fn string_one_byte_representation_underneath() {
        assert_ne!(super::super::instance_type::K_IS_INDIRECT_STRING_TAG, 0);
        assert_eq!(
            super::super::instance_type::K_IS_INDIRECT_STRING_MASK
                & super::super::instance_type::K_STRING_ENCODING_MASK,
            0
        );
        with_map(SEQ_ONE_BYTE_STRING_TYPE, |map| {
            with_map(SEQ_TWO_BYTE_STRING_TYPE, |underlying_map| {
                with_string(|string, base| {
                    with_string(|underlying, underlying_base| {
                        with_string(|right, _right_base| {
                            // SAFETY: карты и строки внутри валидных выровненных буферов.
                            unsafe {
                                std::ptr::write(base as *mut usize, MapWord::from_map(map).ptr());
                                assert!(is_one_byte_representation_underneath(string));
                                set_instance_type(map, SEQ_TWO_BYTE_STRING_TYPE);
                                assert!(!is_one_byte_representation_underneath(string));
                                set_instance_type(map, CONS_TWO_BYTE_STRING_TYPE);
                                std::ptr::write(
                                    (base + K_CONS_STRING_FIRST_OFFSET) as *mut usize,
                                    underlying.ptr(),
                                );
                                std::ptr::write(
                                    (base + K_CONS_STRING_SECOND_OFFSET) as *mut usize,
                                    right.ptr(),
                                );
                                set_length(right, 0);
                                std::ptr::write(
                                    underlying_base as *mut usize,
                                    MapWord::from_map(underlying_map).ptr(),
                                );
                                assert!(!is_one_byte_representation_underneath(string));
                                set_instance_type(underlying_map, SEQ_ONE_BYTE_STRING_TYPE);
                                assert!(is_one_byte_representation_underneath(string));
                            }
                        })
                    })
                })
            })
        });
    }
}
