//! Порт формул `PrimitiveArrayBase` из `fixed-primitive-array.h` и
//! `fixed-primitive-array-inl.h` эталона R0: размеры и смещения
//! примитивных массивов поверх FixedArrayBase.
//!
//! Соответствие имён: `SizeFor` → [`size_for`] (OBJECT_POINTER_ALIGN от
//! OffsetOfElementAt), `OffsetOfElementAt` → [`offset_of_element_at`] с
//! размером элемента параметром, `MaxRegularLength` →
//! [`max_regular_length_for`], `DataSize` → [`data_size_for`].
//! OFFSET_OF_DATA_START производных на целевой схеме равен заголовку
//! FixedArrayBase (16 байтов: map + length + padding).

use super::fixed_array_base::{K_FIXED_ARRAY_HEADER_SIZE, K_MAX_REGULAR_HEAP_OBJECT_SIZE};

/// Выравнивает значение вверх к границе объекта (8 байтов).
///
/// Вход: `value`. Выход: выровненное значение.
/// Зависимости: нет. Побочные эффекты: нет.
pub const fn object_pointer_align(value: i32) -> i32 {
    (value + 7) & !7
}

/// Смещение элемента от начала объекта.
///
/// Вход: `index`; `element_size`. Выход: header + index * element_size.
/// Зависимости: нет. Побочные эффекты: нет.
pub const fn offset_of_element_at(index: i32, element_size: i32) -> i32 {
    (K_FIXED_ARRAY_HEADER_SIZE as i32).wrapping_add(index.wrapping_mul(element_size))
}

/// Размер объекта для заданной длины с выравниванием заголовка данных.
///
/// Вход: `length`; `element_size`. Выход: align(offset(length)).
/// Зависимости: [`offset_of_element_at`], [`object_pointer_align`]. Побочные эффекты: нет.
pub const fn size_for(length: i32, element_size: i32) -> i32 {
    object_pointer_align(offset_of_element_at(length, element_size))
}

/// Размер данных объекта без заголовка (DataSize в эталоне).
///
/// Вход: `length`; `element_size`. Выход: SizeFor минус заголовок.
/// Зависимости: [`size_for`]. Побочные эффекты: нет.
pub const fn data_size_for(length: i32, element_size: i32) -> i32 {
    size_for(length, element_size) - K_FIXED_ARRAY_HEADER_SIZE as i32
}

/// Максимальная обычная длина для размера элемента.
///
/// Вход: `element_size`. Выход: (max_regular - header) / element_size.
/// Зависимости: нет. Побочные эффекты: нет.
pub const fn max_regular_length_for(element_size: i32) -> i32 {
    (K_MAX_REGULAR_HEAP_OBJECT_SIZE - K_FIXED_ARRAY_HEADER_SIZE as i32) / element_size
}

#[cfg(test)]
mod tests {
    use super::super::primitive_array_base::*;

    /// Проверяет формулы размеров примитивных массивов из заголовка эталона.
    #[test]
    fn primitive_size_formulas() {
        assert_eq!(offset_of_element_at(3, 8), 40);
        assert_eq!(offset_of_element_at(5, 1), 21);
        assert_eq!(size_for(3, 8), 40);
        assert_eq!(size_for(5, 1), 24);
        assert_eq!(size_for(0, 8), 16);
        assert_eq!(data_size_for(5, 1), 8);
        assert_eq!(data_size_for(3, 8), 24);
        assert_eq!(max_regular_length_for(8), 16_382);
        assert_eq!(max_regular_length_for(1), 131_056);
        assert_eq!(object_pointer_align(21), 24);
    }
}
