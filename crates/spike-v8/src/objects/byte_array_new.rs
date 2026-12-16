//! `ByteArray::New` (fixed-primitive-array-inl.h) эталона R0 поверх
//! byte_array порта: маршрут пустого/аллоцируемого массива и обнуление
//! padding-а после элементов.
//!
//! Вход: длина вызывающего слоя и байтовое представление данных.
//! Выход: маршрут с размером и число обнулённых padding-байт.
//! Зависимости: [`super::byte_array`].
//! Побочные эффекты: обнуляет padding в предоставленном срезе;
//! паника сверх kMaxLength (fatal оригинала).
//! Безопасности: unsafe нет (байтовый срез).


use super::byte_array::{offset_of_element_at, size_for, K_MAX_LENGTH};

/// Маршрут ByteArray::New.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ByteArrayRoute {
    /// Нулевая длина: канонический пустой байтовый массив корней.
    EmptyByteArray,
    /// Аллокация фабрикой с размером.
    Allocate {
        /// Размер в байтах.
        size: i32,
    },
}

/// New: длина сверх kMaxLength фатальна (assert), нулевая даёт пустой
/// массив корней, иначе аллокацию SizeFor.
pub fn byte_array_new_route_of(length: u32) -> ByteArrayRoute {
    assert!(length <= K_MAX_LENGTH, "ByteArray::New: недопустимый размер {length}");
    if length == 0 {
        ByteArrayRoute::EmptyByteArray
    } else {
        ByteArrayRoute::Allocate {
            size: size_for(length as i32),
        }
    }
}

/// Размер padding-а после элементов: SizeFor минус OffsetOfElementAt.
pub const fn byte_array_padding_size_of(length: i32) -> i32 {
    size_for(length) - offset_of_element_at(length)
}

/// Обнуляет padding после length байтов данных (memset в эталоне).
///
/// Вход: `values` (данные от первого элемента); `length`.
/// Выход: число обнулённых байт.
/// Зависимости: [`byte_array_padding_size_of`].
/// Побочные эффекты: записывает нули в хвост.
pub fn clear_padding_bytes_of(values: &mut [u8], length: u32) -> i32 {
    let padding = byte_array_padding_size_of(length as i32);
    assert!(
        values.len() as i32 >= length as i32 + padding,
        "ByteArray::New: срез обязан вмещать элементы и padding"
    );
    for byte in values.iter_mut().take((length + padding as u32) as usize).skip(length as usize) {
        *byte = 0;
    }
    padding
}

#[cfg(test)]
mod tests {
    use super::super::byte_array::{size_for, K_MAX_LENGTH};
    use super::super::byte_array_new::*;

    /// Проверяет маршрут ByteArray::New по длине.
    #[test]
    fn new_route() {
        assert_eq!(byte_array_new_route_of(0), ByteArrayRoute::EmptyByteArray);
        assert_eq!(
            byte_array_new_route_of(3),
            ByteArrayRoute::Allocate { size: size_for(3) }
        );
        assert_eq!(
            byte_array_new_route_of(K_MAX_LENGTH),
            ByteArrayRoute::Allocate { size: size_for(K_MAX_LENGTH as i32) }
        );
    }

    /// Проверяет фатальную панику длины сверх kMaxLength.
    #[test]
    #[should_panic]
    fn over_max_panics() {
        let _ = byte_array_new_route_of(K_MAX_LENGTH + 1);
    }

    /// Проверяет размер padding-а и его обнуление.
    #[test]
    fn padding_size_and_clear() {
        assert_eq!(byte_array_padding_size_of(8), 0);
        assert_eq!(byte_array_padding_size_of(4), 4);
        assert_eq!(byte_array_padding_size_of(3), 5);
        let mut values = vec![0xFFu8; 24];
        let padding = clear_padding_bytes_of(&mut values, 3);
        assert_eq!(padding, 5);
        assert_eq!(&values[..3], &[0xFF, 0xFF, 0xFF]);
        assert_eq!(&values[3..8], &[0, 0, 0, 0, 0]);
        assert_eq!(values[8], 0xFF);
    }
}
