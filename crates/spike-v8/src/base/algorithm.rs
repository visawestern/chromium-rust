//! Порт `v8/src/base/algorithm.h` эталона R0: `Copy`, делегирующий в
//! memcpy для непрерывных тривиально копируемых диапазонов.
//!
//! Соответствие имён: условие `can_use_memcpy_v` → трейт [`MemcpyElement`]
//! (граница типа в компиляции), memcpy-ветка → [`copy`], поэлементная ветка
//! `std::copy` → [`copy_converting`]. Возвращаемый в эталоне итератор за
//! последним записанным элементом выражен числом записанных элементов:
//! непересекающиеся диапазоны оригинала здесь — непересекающиеся срезы,
//! что исключает перекрытие заимствованиями Rust.

use super::memcopy::mem_copy_slice;

/// Тривиально копируемый элемент непрерывного диапазона (`can_use_memcpy_v`).
pub trait MemcpyElement: Copy {}

macro_rules! impl_memcpy_element {
    ($($t:ty),+) => {
        $(impl MemcpyElement for $t {})*
    };
}

impl_memcpy_element!(u8, u16, u32, u64, u128, usize, i8, i16, i32, i64, i128, isize, f32, f64, bool, char);

/// Копирует диапазон memcpy-веткой (`Copy` при can_use_memcpy в эталоне).
///
/// Вход: `src`; `dest` — dest не короче src (излишек не трогается).
/// Выход: число записанных элементов (позиция за последним в эталоне).
/// Зависимости: [`super::memcopy::mem_copy_slice`]. Побочные эффекты: перезаписывает начало dest.
pub fn copy<T: MemcpyElement>(src: &[T], dest: &mut [T]) -> usize {
    assert!(dest.len() >= src.len(), "Copy: dest короче src");
    if src.is_empty() {
        return 0;
    }
    // SAFETY: оба среза живы на время вызова и валидны на src.len() элементов
    // типа T; побайтовые области непересекаются из-за заимствований.
    let (src_bytes, dest_bytes) = unsafe {
        (
            std::slice::from_raw_parts(src.as_ptr() as *const u8, std::mem::size_of_val(src)),
            std::slice::from_raw_parts_mut(dest.as_mut_ptr() as *mut u8, std::mem::size_of_val(src)),
        )
    };
    mem_copy_slice(dest_bytes, src_bytes);
    src.len()
}

/// Копирует диапазон поэлементно с преобразованием (`std::copy` в эталоне).
///
/// Вход: `src`; `dest` не короче src; `convert` — преобразование элемента.
/// Выход: число записанных элементов.
/// Зависимости: нет. Побочные эффекты: перезаписывает начало dest.
pub fn copy_converting<S, T, F>(src: &[S], dest: &mut [T], convert: F) -> usize
where
    S: Copy,
    F: Fn(S) -> T,
{
    assert!(dest.len() >= src.len(), "Copy: dest короче src");
    for (d, s) in dest.iter_mut().zip(src.iter()) {
        *d = convert(*s);
    }
    src.len()
}

#[cfg(test)]
mod tests {
    use super::super::algorithm::{copy, copy_converting, MemcpyElement};

    /// POD-структура с ручной реализацией признака тривиальной копируемости.
    #[derive(Debug, Clone, Copy, PartialEq, Eq)]
    struct Pod {
        /// Первое поле.
        a: u32,
        /// Второе поле.
        b: u16,
    }

    impl MemcpyElement for Pod {}

    /// Проверяет memcpy-ветку копирования для тривиально копируемых типов.
    #[test]
    fn copy_memcpy_branch() {
        let mut dest = [0u32; 4];
        let written = copy(&[10u32, 20, 30], &mut dest);
        assert_eq!(written, 3);
        assert_eq!(&dest[..3], &[10, 20, 30]);
        let mut pods = [Pod { a: 0, b: 0 }; 2];
        assert_eq!(copy(&[Pod { a: 1, b: 2 }, Pod { a: 3, b: 4 }], &mut pods), 2);
        assert_eq!(pods[1], Pod { a: 3, b: 4 });
        assert_eq!(copy::<u8>(&[], &mut []), 0);
    }

    /// Проверяет поэлементную ветку с преобразованием типов.
    #[test]
    fn copy_converting_branch() {
        let mut dest = [0u16; 3];
        let written = copy_converting(&[1u8, 2, 3], &mut dest, u16::from);
        assert_eq!(written, 3);
        assert_eq!(dest, [1, 2, 3]);
        let mut text = ['x'; 2];
        copy_converting(b"ab", &mut text, |v| v as char);
        assert_eq!(text, ['a', 'b']);
    }
}
