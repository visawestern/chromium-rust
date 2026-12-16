//! `FactoryBase::NewRawStringWithMap` (factory-base.cc) эталона R0
//! поверх строкового слоя порта: длина/размер, заголовок новой строки.
//!
//! Вход: длина, максимум длины строки, SizeFor подтипа и максимальный
//! размер; предоставленный объект строки.
//! Выход: исход по длине (ошибка, требуется пустая строка, размер) и
//! инициализированный заголовок.
//! Зависимости: [`super::string`], [`super::name`].
//! Побочные эффекты: записывает заголовок строки; паника при DCHECK.
//! Безопасности: unsafe функция инициализации требует валидную строку.


use super::name::{set_raw_hash_field, K_EMPTY_HASH_FIELD};
use super::string::set_length;
use super::tagged::String;
use super::tagged::Tagged;

/// Исход проверки длины NewRawStringWithMap.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum RawStringLengthOutcome {
    /// Отрицательная или сверх максимума длина: TypeError
    /// InvalidStringLength оригинала.
    ThrowInvalidStringLength,
    /// Аллокация под размер.
    Ok {
        /// Размер в байтах.
        size: i32,
    },
}

/// Решение по длине: отрицательная/сверх максимума ошибка, ноль запрещён
/// DCHECK, иначе размер подтипа не больше максимального (DCHECK_GE как assert).
pub fn raw_string_length_outcome_of(
    length: i32,
    max_length: u32,
    size_for: &impl Fn(i32) -> i32,
    max_size: i32,
) -> RawStringLengthOutcome {
    if length < 0 || (length as u32) > max_length {
        return RawStringLengthOutcome::ThrowInvalidStringLength;
    }
    assert!(length > 0, "NewRawStringWithMap: нулевая длина требует пустую строку");
    let size = size_for(length);
    assert!(max_size >= size, "NewRawStringWithMap: размер не больше kMaxSize");
    RawStringLengthOutcome::Ok { size }
}

/// Инициализирует заголовок новой строки: длина и пустое поле хеша
/// (padding очищается отдельной функцией подтипа).
///
/// Вход: `string`; `length`. Выход: нет.
/// Зависимости: [`set_length`], [`set_raw_hash_field`].
/// Побочные эффекты: записывает поля заголовка.
///
/// # Safety
/// Объект обязан быть валидной изменяемой строкой; требование безопасности.
pub unsafe fn initialize_raw_string_header_of(string: Tagged<String>, length: u32) {
    // SAFETY: контракт функции — валидная строка.
    unsafe {
        set_length(string, length);
        set_raw_hash_field(string.unchecked_cast(), K_EMPTY_HASH_FIELD);
    }
}

/// DCHECK_EQ размера по карте и вычисленного размера.
pub fn assert_size_equals_object_size_of(size: i32, object_size: i32) {
    assert_eq!(size, object_size, "NewRawStringWithMap: размер обязан совпасть с Size() объекта");
}

#[cfg(test)]
mod tests {
    use super::super::name::{raw_hash_field, K_EMPTY_HASH_FIELD};
    use super::super::raw_string_new::*;
    use super::super::string::{length, set_length, K_STRING_MAX_LENGTH};
    use super::super::tagged::{String, Tagged};

    /// Буфер строки на 16 байт (заголовок).
    #[repr(align(8))]
    struct StringBuffer([u8; 16]);

    /// Проверяет решение по длине сырой строки.
    #[test]
    fn length_outcomes() {
        let size_for = |length: i32| 16 + length;
        assert_eq!(
            raw_string_length_outcome_of(-1, K_STRING_MAX_LENGTH, &size_for, 1024),
            RawStringLengthOutcome::ThrowInvalidStringLength
        );
        assert_eq!(
            raw_string_length_outcome_of((K_STRING_MAX_LENGTH + 1) as i32, K_STRING_MAX_LENGTH, &size_for, 1024),
            RawStringLengthOutcome::ThrowInvalidStringLength
        );
        assert_eq!(
            raw_string_length_outcome_of(3, K_STRING_MAX_LENGTH, &size_for, 1024),
            RawStringLengthOutcome::Ok { size: 19 }
        );
    }

    /// Нулевая длина падает по DCHECK_GT оригинала (нужна пустая строка).
    #[test]
    #[should_panic]
    fn zero_length_panics() {
        let size_for = |length: i32| 16 + length;
        let _ = raw_string_length_outcome_of(0, K_STRING_MAX_LENGTH, &size_for, 1024);
    }

    /// Проверяет панику превышения максимального размера (DCHECK_GE).
    #[test]
    #[should_panic]
    fn max_size_check_panics() {
        let size_for = |length: i32| 16 + length;
        let _ = raw_string_length_outcome_of(3, K_STRING_MAX_LENGTH, &size_for, 8);
    }

    /// Проверяет инициализацию заголовка: длина и пустое поле хеша.
    #[test]
    fn initialize_header() {
        let mut buf = StringBuffer([0u8; 16]);
        // SAFETY: строка внутри валидного буфера теста.
        unsafe {
            let string = Tagged::<String>::from_heap_address(std::ptr::addr_of_mut!(buf.0) as usize);
            initialize_raw_string_header_of(string, 3);
            assert_eq!(length(string), 3);
            assert_eq!(raw_hash_field(string.unchecked_cast()), K_EMPTY_HASH_FIELD);
            // Сеттер длины доступен для проверки кругового чтения.
            set_length(string, 5);
            assert_eq!(length(string), 5);
        }
    }

    /// Проверяет равенство размера по карте и вычисленного (DCHECK_EQ).
    #[test]
    fn size_check() {
        assert_size_equals_object_size_of(24, 24);
    }

    /// Проверяет панику расхождения размеров.
    #[test]
    #[should_panic]
    fn size_mismatch_panics() {
        assert_size_equals_object_size_of(24, 25);
    }
}
