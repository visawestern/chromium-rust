//! `BodyDescriptor` последовательных строк (string-inl.h) эталона R0:
//! DataOnly-дескриптор без тегированных указателей и SizeOf как
//! AllocatedSize подтипа.
//!
//! Вход: объект строки вызывающего слоя.
//! Выход: размер тела для GC.
//! Зависимости: [`super::seq_one_byte_string`],
//! [`super::seq_two_byte_string`].
//! Побочные эффекты: нет.
//! Безопасности: SizeOf требует валидный объект строки.


use super::seq_one_byte_string::allocated_size as one_byte_allocated_size;
use super::seq_two_byte_string::allocated_size as two_byte_allocated_size;
use super::tagged::{SeqOneByteString, SeqTwoByteString, Tagged};

/// Обходит ли DataOnlyBodyDescriptor тегированные указатели
/// (IterateBody пуст).
pub const VISITS_TAGGED_POINTERS: bool = false;

/// SizeOf SeqOneByteString::BodyDescriptor: AllocatedSize объекта.
///
/// Вход: `string`. Выход: размер тела. Зависимости:
/// [`one_byte_allocated_size`]. Побочные эффекты: нет.
///
/// # Safety
/// Объект обязан быть валидной SeqOneByteString; требование безопасности.
pub unsafe fn seq_one_byte_string_body_size_of(string: Tagged<SeqOneByteString>) -> i32 {
    // SAFETY: контракт функции — валидная строка.
    unsafe { one_byte_allocated_size(string) }
}

/// SizeOf SeqTwoByteString::BodyDescriptor: AllocatedSize объекта.
///
/// Вход: `string`. Выход: размер тела. Зависимости:
/// [`two_byte_allocated_size`]. Побочные эффекты: нет.
///
/// # Safety
/// Объект обязан быть валидной SeqTwoByteString; требование безопасности.
pub unsafe fn seq_two_byte_string_body_size_of(string: Tagged<SeqTwoByteString>) -> i32 {
    // SAFETY: контракт функции — валидная строка.
    unsafe { two_byte_allocated_size(string) }
}

#[cfg(test)]
mod tests {
    use super::super::string::set_length;
    use super::super::string_body_descriptor::*;
    use super::super::tagged::{SeqOneByteString, SeqTwoByteString, Tagged};

    /// Выровненный буфер строки на 32 байта.
    #[repr(align(8))]
    struct StringBuffer([u8; 32]);

    /// Проверяет DataOnly-дескриптор: тегированные указатели не
    /// обходятся.
    #[test]
    fn data_only() {
        const { assert!(!VISITS_TAGGED_POINTERS) };
    }

    /// Проверяет SizeOf однобайтной строки как AllocatedSize.
    #[test]
    fn one_byte_body_size() {
        let mut buf = StringBuffer([0u8; 32]);
        let base = std::ptr::addr_of_mut!(buf.0) as usize;
        let string = Tagged::<SeqOneByteString>::from_heap_address(base);
        // SAFETY: строка внутри валидного выровненного буфера.
        unsafe {
            set_length(string.unchecked_cast(), 7);
            assert_eq!(seq_one_byte_string_body_size_of(string), 24);
        }
    }

    /// Проверяет SizeOf двухбайтной строки как AllocatedSize.
    #[test]
    fn two_byte_body_size() {
        let mut buf = StringBuffer([0u8; 32]);
        let base = std::ptr::addr_of_mut!(buf.0) as usize;
        let string = Tagged::<SeqTwoByteString>::from_heap_address(base);
        // SAFETY: строка внутри валидного выровненного буфера.
        unsafe {
            set_length(string.unchecked_cast(), 7);
            assert_eq!(seq_two_byte_string_body_size_of(string), 32);
        }
    }
}
