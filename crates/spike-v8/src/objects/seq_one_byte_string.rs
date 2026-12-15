//! Порт ядра `SeqOneByteString` из `v8/src/objects/string.h` и
//! `string-inl.h` эталона R0 для 64-битной цели.
//!
//! Соответствие имён: `DataSizeFor` → [`data_size_for`], `SizeFor` →
//! [`size_for`], `Get` → [`get`], `SeqOneByteStringSet` → [`seq_set`],
//! `SeqOneByteStringSetChars` → [`seq_set_chars`], `GetCharsAddress` →
//! [`chars_address`], `GetChars` → [`chars_slice`] (срез вместо сырого
//! указателя), `AllocatedSize` → [`allocated_size`],
//! `clear_padding_destructively` → [`clear_padding_destructively`].
//! Отклонение от DCHECK оригинала: запись диапазона в SetChars проверяет
//! index+len <= length (DCHECK_LT эталона строже на единицу из-за
//! запаса, полагаемого вызывающим); проверки границ всегда активны.
//! SharedStringAccessGuard и Handle-формы — слоями кучи/хэндлов.

use super::primitive_array_base::object_pointer_align;
use super::string::{data_and_padding_sizes_for, length, length_acquire, DataAndPaddingSizes, K_STRING_HEADER_SIZE};
use super::tagged::{SeqOneByteString, String, Tagged, K_HEAP_OBJECT_TAG};

/// Заголовок последовательной однобайтной строки (sizeof на целевой схеме).
pub const K_SEQ_ONE_BYTE_HEADER_SIZE: usize = K_STRING_HEADER_SIZE;
/// Максимальный однобайтный код символа (Latin1::kMaxChar по имени из string.h).
pub const K_MAX_ONE_BYTE_CHAR_CODE: u16 = 0xff;

/// Адрес объекта строки без тега.
///
/// Вход: `string`. Выход: адрес в куче. Зависимости: нет. Побочные эффекты: нет.
const fn string_address(string: Tagged<SeqOneByteString>) -> usize {
    string.ptr().wrapping_sub(K_HEAP_OBJECT_TAG)
}

/// Размер данных для длины (DataSizeFor в эталоне).
///
/// Вход: `len`. Выход: header + len * 1 с wrap-арифметикой.
/// Зависимости: нет. Побочные эффекты: нет.
pub const fn data_size_for(len: i32) -> i32 {
    (K_SEQ_ONE_BYTE_HEADER_SIZE as i32).wrapping_add(len)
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
unsafe fn assert_in_bounds(string: Tagged<SeqOneByteString>, index: u32) {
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
pub unsafe fn allocated_size(string: Tagged<SeqOneByteString>) -> i32 {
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
pub unsafe fn data_and_padding_sizes(string: Tagged<SeqOneByteString>) -> DataAndPaddingSizes {
    // SAFETY: контракт функции — валидная строка.
    unsafe {
        data_and_padding_sizes_for(length(string.unchecked_cast::<String>()) as i32, 1)
    }
}

/// Адрес первого символа (GetCharsAddress в эталоне).
///
/// Вход: `string`. Выход: адрес данных. Зависимости: [`string_address`]. Побочные эффекты: нет.
pub const fn chars_address(string: Tagged<SeqOneByteString>) -> usize {
    string_address(string) + K_SEQ_ONE_BYTE_HEADER_SIZE
}

/// Срез символов строки (GetChars в эталоне как указатель).
///
/// Вход: `string`. Выход: слайс байтов длины строки.
/// Зависимости: [`length`], [`chars_address`]. Побочные эффекты: нет.
///
/// # Safety
/// Строка обязана быть валидным объектом String; требование безопасности.
pub unsafe fn chars_slice(string: Tagged<SeqOneByteString>) -> &'static [u8] {
    // SAFETY: контракт функции — валидная строка; 'static здесь — вызывающий
    // гарантирует время жизни объекта кучи вне модели заимствований Rust.
    unsafe {
        std::slice::from_raw_parts(
            chars_address(string) as *const u8,
            length(string.unchecked_cast::<String>()) as usize,
        )
    }
}

/// Читает байт символа по индексу (Get в эталоне).
///
/// Вход: `string`; `index`. Выход: байт символа.
/// Зависимости: [`assert_in_bounds`]. Побочные эффекты: нет.
///
/// # Safety
/// Строка обязана быть валидным объектом String; требование безопасности.
pub unsafe fn get(string: Tagged<SeqOneByteString>, index: u32) -> u8 {
    // SAFETY: контракт функции — валидная строка.
    unsafe {
        assert_in_bounds(string, index);
        std::ptr::read((chars_address(string) + index as usize) as *const u8)
    }
}

/// Записывает символ с проверкой однобайтового диапазона (SeqOneByteStringSet).
///
/// Вход: `string`; `index`; `value` не больше Latin1 max. Выход: нет.
/// Зависимости: [`assert_in_bounds`]. Побочные эффекты: записывает байт.
///
/// # Safety
/// Строка обязана быть валидным изменяемым объектом String; требование безопасности.
pub unsafe fn seq_set(string: Tagged<SeqOneByteString>, index: u32, value: u16) {
    assert!(value <= K_MAX_ONE_BYTE_CHAR_CODE, "SeqOneByteStringSet: код вне Latin1");
    // SAFETY: контракт функции — валидная изменяемая строка.
    unsafe {
        assert_in_bounds(string, index);
        std::ptr::write((chars_address(string) + index as usize) as *mut u8, value as u8);
    }
}

/// Записывает диапазон символов memcpy-семантикой (SeqOneByteStringSetChars).
///
/// Вход: `string`; `index`; `chars` с index+len в пределах длины. Выход: нет.
/// Зависимости: [`length`]. Побочные эффекты: записывает байты символов.
///
/// # Safety
/// Строка обязана быть валидным изменяемым объектом; требование безопасности.
pub unsafe fn seq_set_chars(string: Tagged<SeqOneByteString>, index: u32, chars: &[u8]) {
    // SAFETY: контракт функции — валидная изменяемая строка; диапазон в длине.
    unsafe {
        let len = length(string.unchecked_cast::<String>());
        assert!(index as usize + chars.len() <= len as usize, "SeqOneByteStringSetChars вне строки");
        std::ptr::copy_nonoverlapping(
            chars.as_ptr(),
            (chars_address(string) + index as usize) as *mut u8,
            chars.len(),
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
pub unsafe fn clear_padding_destructively(string: Tagged<SeqOneByteString>, len: i32) {
    let end = size_for(len);
    assert!(end >= 16, "clear_padding_destructively: размер меньше заголовка и слова");
    // SAFETY: контракт функции — валидный объект заданного размера.
    unsafe {
        std::ptr::write_bytes((string_address(string) + (end - 8) as usize) as *mut u8, 0, 8);
    }
}

#[cfg(test)]
mod tests {
    use super::super::seq_one_byte_string::*;
    use super::super::string::set_length;
    use super::super::tagged::{SeqOneByteString, Tagged};

    /// Выровненный буфер однобайтной строки на 32 байта.
    #[repr(align(8))]
    struct StringBuffer([u8; 32]);

    /// Проверяет однобайтные символы, размеры и очистку хвоста.
    #[test]
    fn seq_one_byte_access() {
        assert_eq!(data_size_for(5), 21);
        assert_eq!(size_for(5), 24);
        assert_eq!(size_for(0), 16);
        let mut buf = StringBuffer([0u8; 32]);
        let base = std::ptr::addr_of_mut!(buf.0) as usize;
        let string = Tagged::<SeqOneByteString>::from_heap_address(base);
        // SAFETY: строка внутри валидного выровненного буфера.
        unsafe {
            set_length(string.unchecked_cast(), 5);
            seq_set(string, 0, u16::from(b'A'));
            seq_set_chars(string, 1, b"bcde");
            assert_eq!(get(string, 0), b'A');
            assert_eq!(get(string, 4), b'e');
            assert_eq!(chars_address(string), base + 16);
            assert_eq!(chars_slice(string), b"Abcde");
            assert_eq!(allocated_size(string), 24);
            assert_eq!(data_and_padding_sizes(string).padding_size, 3);
            buf.0[21..32].fill(0xff);
            clear_padding_destructively(string, 5);
            assert!(buf.0[16..24].iter().all(|b| *b == 0));
        }
    }

    /// Проверяет панику при чтении за пределами длины.
    #[test]
    #[should_panic]
    fn seq_one_byte_out_of_bounds() {
        let mut buf = StringBuffer([0u8; 32]);
        let string = Tagged::<SeqOneByteString>::from_heap_address(std::ptr::addr_of_mut!(buf.0) as usize);
        // SAFETY: длина выставлена 2 перед чтением индекса 5.
        unsafe {
            set_length(string.unchecked_cast(), 2);
            let _ = get(string, 5);
        }
    }
}
