//! `TruncatedUserString` и `declared_function_index`
//! (`wasm-module.h`) эталона R0.
//!
//! Вход: байты имени или индексы функций модуля.
//! Выход: усечённое имя с многоточием либо индекс объявленной функции.
//! Зависимости: [`super::hash_seed`], [`super::string_hasher`].
//! Побочные эффекты: нет.
//! Фиксированный буфер эталона моделируется вариантом перечисления.
//! Безопасности: unsafe нет.

use super::hash_seed::HashSeed;
use super::string_hasher::hash_sequential_u8;

/// Имя, усечённое до лимита с многоточием (TruncatedUserString эталона).
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum TruncatedUserString<'a, const K_MAX_LEN: usize = 50> {
    /// Короткое имя: исходный срез.
    Full(&'a [u8]),
    /// Длинное имя: буфер и длина.
    Truncated {
        /// Буфер с первыми символами и многоточием.
        buffer: [u8; K_MAX_LEN],
        /// Длина результата.
        length: usize,
    },
}

impl<'a, const K_MAX_LEN: usize> TruncatedUserString<'a, K_MAX_LEN> {
    /// Усекает имя до K_MAX_LEN (статический assert лимита не меньше 4
    /// как активная проверка).
    pub fn new(name: &'a [u8]) -> Self {
        assert!(K_MAX_LEN >= 4, "TruncatedUserString: лимит не меньше 4");
        if name.len() > K_MAX_LEN {
            let mut buffer = [0u8; K_MAX_LEN];
            buffer[..K_MAX_LEN - 3].copy_from_slice(&name[..K_MAX_LEN - 3]);
            buffer[K_MAX_LEN - 3..].fill(b'.');
            Self::Truncated {
                buffer,
                length: K_MAX_LEN,
            }
        } else {
            Self::Full(name)
        }
    }

    /// Начало имени.
    pub fn start(&self) -> &[u8] {
        match self {
            Self::Full(name) => name,
            Self::Truncated { buffer, length } => &buffer[..*length],
        }
    }

    /// Длина имени.
    pub fn length(&self) -> usize {
        self.start().len()
    }
}

/// declared_function_index эталона: индекс функции относительно первой
/// объявленной (не импортированной).
pub fn declared_function_index_of(
    num_imported_functions: u32,
    num_declared_functions: u32,
    func_index: u32,
) -> u32 {
    assert!(
        num_imported_functions <= func_index,
        "declared_function_index: индекс не меньше импортированных"
    );
    let declared_index = func_index - num_imported_functions;
    assert!(
        num_declared_functions > declared_index,
        "declared_function_index: индекс меньше объявленных"
    );
    declared_index
}

/// Хеш wire-байтов модуля (GetWireBytesHash эталона).
///
/// Вход: байты модуля. Выход: 32-битный хеш Name::raw_hash_field.
/// Зависимости: [`hash_sequential_u8`], [`HashSeed::default`].
/// Побочных эффектов нет.
pub fn get_wire_bytes_hash(wire_bytes: &[u8]) -> u32 {
    hash_sequential_u8(wire_bytes, &HashSeed::default(), None)
}

#[cfg(test)]
mod tests {
    use super::super::wasm_module_utils::*;

    /// Хеш wire-байтов: делегирование стандартному сиду и различие данных.
    #[test]
    fn wire_bytes_hash() {
        use super::super::hash_seed::HashSeed;
        use super::super::string_hasher::hash_sequential_u8;
        let seed = HashSeed::default();
        assert_eq!(
            get_wire_bytes_hash(b"hello"),
            hash_sequential_u8(b"hello", &seed, None)
        );
        assert_eq!(
            get_wire_bytes_hash(b""),
            hash_sequential_u8(b"", &seed, None)
        );
        assert_ne!(
            get_wire_bytes_hash(b"hello"),
            get_wire_bytes_hash(b"hellp")
        );
    }

    /// Короткое имя не усекается.
    #[test]
    fn short_name() {
        let name = TruncatedUserString::<50>::new(b"foo");
        assert_eq!(name.start(), b"foo");
        assert_eq!(name.length(), 3);
    }

    /// Имя ровно в лимит не усекается.
    #[test]
    fn exact_limit() {
        let data = vec![b'a'; 50];
        let name = TruncatedUserString::<50>::new(&data);
        assert_eq!(name.length(), 50);
        assert_eq!(name.start(), data.as_slice());
    }

    /// Длинное имя усекается до лимита: первые 47 байт и три точки.
    #[test]
    fn long_name() {
        let data = vec![b'x'; 60];
        let name = TruncatedUserString::<50>::new(&data);
        assert_eq!(name.length(), 50);
        assert_eq!(&name.start()[..47], &data[..47]);
        assert_eq!(&name.start()[47..], b"...");
        // Свой лимит 4: один символ и три точки.
        let name = TruncatedUserString::<4>::new(b"abcde");
        assert_eq!(name.length(), 4);
        assert_eq!(name.start(), b"a...");
    }

    /// Пустое имя.
    #[test]
    fn empty_name() {
        let name = TruncatedUserString::<50>::new(b"");
        assert_eq!(name.length(), 0);
        assert_eq!(name.start(), b"");
    }

    /// Пересчёт индекса функции в индекс объявленной.
    #[test]
    fn declared_index() {
        assert_eq!(declared_function_index_of(2, 3, 2), 0);
        assert_eq!(declared_function_index_of(2, 3, 4), 2);
        assert_eq!(declared_function_index_of(0, 1, 0), 0);
    }

    /// Индекс функции меньше числа импортированных недопустим.
    #[test]
    #[should_panic]
    fn declared_index_below_imported_panics() {
        let _ = declared_function_index_of(2, 3, 1);
    }

    /// Индекс объявленной функции сверх числа объявленных недопустим.
    #[test]
    #[should_panic]
    fn declared_index_above_declared_panics() {
        let _ = declared_function_index_of(2, 3, 5);
    }
}
