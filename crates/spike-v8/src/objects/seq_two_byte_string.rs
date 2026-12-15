//! Порт ядра `SeqTwoByteString` из `v8/src/objects/string.h` и
//! `string-inl.h` эталона R0 для 64-битной цели.
//!
//! Соответствие имён: `DataSizeFor` → [`data_size_for`], `SizeFor` →
//! [`size_for`], `Get` → [`get`], `SeqTwoByteStringSet` → [`seq_set`],
//! `GetCharsAddress` → [`chars_address`], `GetChars` → [`chars_slice`],
//! `AllocatedSize` → [`allocated_size`],
//! `clear_padding_destructively` → [`clear_padding_destructively`].
//! Символы uc16 могут быть невыровнены на 32-битных целях (баг v8:8875);
//! чтение/запись здесь невыровненные, срез требует выровненного объекта
//! кучи как в целевой сборке. Проверки границ всегда активны (строже DCHECK).

use super::primitive_array_base::object_pointer_align;
use super::string::{data_and_padding_sizes_for, length, length_acquire, DataAndPaddingSizes, K_STRING_HEADER_SIZE};
use super::tagged::{String, SeqTwoByteString, Tagged, K_HEAP_OBJECT_TAG};

/// Заголовок последовательной двухбайтной строки (sizeof на целевой схеме).
pub const K_SEQ_TWO_BYTE_HEADER_SIZE: usize = K_STRING_HEADER_SIZE;
/// Размер символа uc16 в байтах.
pub const K_TWO_BYTE_CHAR_SIZE: i32 = 2;

/// Адрес объекта строки без тега.
///
/// Вход: `string`. Выход: адрес в куче. Зависимости: нет. Побочные эффекты: нет.
const fn string_address(string: Tagged<SeqTwoByteString>) -> usize {
    string.ptr().wrapping_sub(K_HEAP_OBJECT_TAG)
}

/// Размер данных для длины (DataSizeFor в эталоне).
///
/// Вход: `len`. Выход: header + len * 2 с wrap-арифметикой.
/// Зависимости: нет. Побочные эффекты: нет.
pub const fn data_size_for(len: i32) -> i32 {
    (K_SEQ_TWO_BYTE_HEADER_SIZE as i32).wrapping_add(len.wrapping_mul(K_TWO_BYTE_CHAR_SIZE))
}

/// Полный размер объекта для длины (SizeFor с OBJECT_POINTER_ALIGN).
///
/// Вход: `len`. Выход: align8(data_size_for).
/// Зависимости: [`data_size_for`], [`object_pointer_align`]. Побочные эффекты: нет.
pub const fn size_for(len: i32) -> i32 {
    object_pointer_align(data_size_for(len))
}

/// Проверяет индекс по длине строки.
///
/// Вход: `string`; `index`. Выход: нет; паника при выходе за длину.
/// Зависимости: [`length`]. Побочные эффекты: паника при нарушении.
///
/// # Safety
/// Строка обязана быть валидным объектом String; требование безопасности.
unsafe fn assert_in_bounds(string: Tagged<SeqTwoByteString>, index: u32) {
    // SAFETY: контракт помощника — валидная строка.
    unsafe {
        assert!(index < length(string.unchecked_cast::<String>()), "индекс за пределами строки");
    }
}

/// Выделенный размер по длине с acquire (AllocatedSize эталона).
///
/// Вход: `string`. Выход: size_for(length_acquire).
/// Зависимости: [`length_acquire`], [`size_for`]. Побочные эффекты: нет.
///
/// # Safety
/// Строка обязана быть валидным объектом String; требование безопасности.
pub unsafe fn allocated_size(string: Tagged<SeqTwoByteString>) -> i32 {
    // SAFETY: контракт функции — валидная строка.
    unsafe {
        size_for(length_acquire(string.unchecked_cast::<String>()) as i32)
    }
}

/// Размеры данных и padding текущей строки.
///
/// Вход: `string`. Выход: DataAndPaddingSizes по длине.
/// Зависимости: [`length`], [`data_and_padding_sizes_for`]. Побочные эффекты: нет.
///
/// # Safety
/// Строка обязана быть валидным объектом String; требование безопасности.
pub unsafe fn data_and_padding_sizes(string: Tagged<SeqTwoByteString>) -> DataAndPaddingSizes {
    // SAFETY: контракт функции — валидная строка.
    unsafe {
        data_and_padding_sizes_for(length(string.unchecked_cast::<String>()) as i32, K_TWO_BYTE_CHAR_SIZE)
    }
}

/// Адрес первого символа (GetCharsAddress в эталоне).
///
/// Вход: `string`. Выход: адрес данных. Зависимости: [`string_address`]. Побочные эффекты: нет.
pub const fn chars_address(string: Tagged<SeqTwoByteString>) -> usize {
    string_address(string) + K_SEQ_TWO_BYTE_HEADER_SIZE
}

/// Срез символов uc16 (GetChars в эталоне как указатель).
///
/// Вход: `string`. Выход: слайс кодов длины строки.
/// Зависимости: [`length`], [`chars_address`]. Побочные эффекты: нет.
///
/// # Safety
/// Строка обязана быть валидным выровненным объектом String; требование безопасности.
pub unsafe fn chars_slice(string: Tagged<SeqTwoByteString>) -> &'static [u16] {
    // SAFETY: контракт функции — валидная выровненная строка; 'static здесь —
    // вызывающий гарантирует время жизни объекта кучи вне заимствований Rust.
    unsafe {
        std::slice::from_raw_parts(
            chars_address(string) as *const u16,
            length(string.unchecked_cast::<String>()) as usize,
        )
    }
}

/// Читает символ uc16 по индексу невыровненным чтением (Get в эталоне).
///
/// Вход: `string`; `index`. Выход: код символа.
/// Зависимости: [`assert_in_bounds`]. Побочные эффекты: нет.
///
/// # Safety
/// Строка обязана быть валидным объектом String; требование безопасности.
pub unsafe fn get(string: Tagged<SeqTwoByteString>, index: u32) -> u16 {
    // SAFETY: контракт функции — валидная строка.
    unsafe {
        assert_in_bounds(string, index);
        crate::base::memory::read_unaligned_value_at::<u16>(
            (chars_address(string) + (index as usize) * 2) as *const u8,
        )
    }
}

/// Записывает символ uc16 невыровненной записью (SeqTwoByteStringSet).
///
/// Вход: `string`; `index`; `value`. Выход: нет.
/// Зависимости: [`assert_in_bounds`]. Побочные эффекты: записывает код.
///
/// # Safety
/// Строка обязана быть валидным изменяемым объектом String; требование безопасности.
pub unsafe fn seq_set(string: Tagged<SeqTwoByteString>, index: u32, value: u16) {
    // SAFETY: контракт функции — валидная изменяемая строка.
    unsafe {
        assert_in_bounds(string, index);
        crate::base::memory::write_unaligned_value_at::<u16>(
            (chars_address(string) + (index as usize) * 2) as *mut u8,
            value,
        );
    }
}

/// Обнуляет последние 8 байтов объекта для длины (clear_padding_destructively).
///
/// Вход: `string`; `len` — длина, для которой чистится хвост. Выход: нет.
/// Зависимости: [`size_for`]. Побочные эффекты: записывает нули в хвост объекта.
///
/// # Safety
/// Строка обязана быть валидным объектом; хвост в пределах выделенного размера; требование безопасности.
pub unsafe fn clear_padding_destructively(string: Tagged<SeqTwoByteString>, len: i32) {
    let end = size_for(len);
    assert!(end >= 16, "clear_padding_destructively: размер меньше заголовка и слова");
    // SAFETY: контракт функции — валидный объект заданного размера.
    unsafe {
        std::ptr::write_bytes((string_address(string) + (end - 8) as usize) as *mut u8, 0, 8);
    }
}

#[cfg(test)]
mod tests {
    use super::super::seq_two_byte_string::*;
    use super::super::string::set_length;
    use super::super::tagged::{SeqTwoByteString, Tagged};

    /// Выровненный буфер двухбайтной строки на 32 байта.
    #[repr(align(8))]
    struct StringBuffer([u8; 32]);

    /// Проверяет двухбайтные символы uc16, размеры и очистку хвоста.
    #[test]
    fn seq_two_byte_access() {
        assert_eq!(data_size_for(3), 22);
        assert_eq!(size_for(3), 24);
        assert_eq!(size_for(0), 16);
        let mut buf = StringBuffer([0u8; 32]);
        let base = std::ptr::addr_of_mut!(buf.0) as usize;
        let string = Tagged::<SeqTwoByteString>::from_heap_address(base);
        // SAFETY: строка внутри валидного выровненного буфера.
        unsafe {
            set_length(string.unchecked_cast(), 3);
            seq_set(string, 0, 0x4f60);
            seq_set(string, 1, 0x597d);
            seq_set(string, 2, 0x0041);
            assert_eq!(get(string, 0), 0x4f60);
            assert_eq!(get(string, 2), 0x0041);
            assert_eq!(chars_address(string), base + 16);
            assert_eq!(chars_slice(string), &[0x4f60u16, 0x597d, 0x0041]);
            assert_eq!(allocated_size(string), 24);
            assert_eq!(data_and_padding_sizes(string).padding_size, 2);
            clear_padding_destructively(string, 3);
            assert!(buf.0[16..24].iter().all(|b| *b == 0));
        }
    }
}
