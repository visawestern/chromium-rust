//! Порт `v8/src/base/memcopy.h` эталона R0: MemCopy, MemMove, его вариант
//! со сменой порядка байтов и Relaxed_Memset.
//!
//! Соответствие имён: `MemCopy` → [`mem_copy`], `MemMove` → [`mem_move`],
//! `SimdMemCopy` → [`simd_mem_copy`], `MemCopyAndSwitchEndianness` →
//! [`mem_copy_and_switch_endianness`], `Relaxed_Memset` →
//! [`RelaxedStore::relaxed_memset`], `ReplicateValueWord` →
//! [`replicate_value_word`]. Ветка NEON в эталоне — оптимизация с тем же
//! наблюдаемым результатом; в порте она представлена тем же копированием
//! и помощником [`overlapping_writes`]. Вариант со сменой порядка байтов
//! в эталоне определён только для больших порядков байтов (BE); здесь его
//! семантику заголовка порт несёт как явную функцию на любой цели.

/// Целое значение, реплицируемое по всем байтам слова (`ReplicateValueWord`).
pub trait ReplicateWord: Copy {
    /// Реплицирует значение по всем байтам машинного слова.
    fn replicate_word(self) -> usize;
}

macro_rules! impl_replicate_word_small {
    ($($t:ty => $u:ty),+) => {
        $(
            impl ReplicateWord for $t {
                /// Реплицирует младшее значение по всем байтам слова множителем.
                fn replicate_word(self) -> usize {
                    (self as $u) as usize * (usize::MAX / <$u>::MAX as usize)
                }
            }
        )*
    };
}

macro_rules! impl_replicate_word_big {
    ($($t:ty),+) => {
        $(
            impl ReplicateWord for $t {
                /// Значение не уже слова: репликация тождественна приведению.
                fn replicate_word(self) -> usize {
                    self as usize
                }
            }
        )*
    };
}

impl_replicate_word_small!(u8 => u8, u16 => u16, u32 => u32, i8 => u8, i16 => u16, i32 => u32);
impl_replicate_word_big!(u64, i64, usize, isize, u128, i128);

/// Реплицирует интегральное значение по всем байтам слова (`ReplicateValueWord`).
///
/// Вход: `value` — реплицируемое значение.
/// Выход: слово с повторённым значением во всех байтах.
/// Зависимости: [`ReplicateWord`]. Побочные эффекты: нет.
pub fn replicate_value_word<T: ReplicateWord>(value: T) -> usize {
    value.replicate_word()
}

/// Целое с расслабленной атомарной записью (`Relaxed_Memset` в эталоне).
pub trait RelaxedStore: Copy {
    /// Записывает значение по указателю с расслабленным порядком.
    ///
    /// # Safety
    /// Указатель обязан быть валидным и выровненным для Self; это требование безопасности.
    unsafe fn relaxed_store_at(ptr: *mut Self, value: Self);
    /// Заполняет `count` элементов значением с расслабленным порядком.
    ///
    /// # Safety
    /// Указатель обязан быть валиден на count элементов Self; требование безопасности.
    unsafe fn relaxed_memset(destination: *mut Self, value: Self, count: usize) {
        for i in 0..count {
            // SAFETY: вызывающий гарантирует count валидных элементов от destination.
            unsafe {
                Self::relaxed_store_at(destination.add(i), value);
            }
        }
    }
}

macro_rules! impl_relaxed_store {
    ($($t:ty => $a:ty),+) => {
        $(
            impl RelaxedStore for $t {
                /// Записывает значение; требование безопасности — валидный указатель.
                unsafe fn relaxed_store_at(ptr: *mut Self, value: Self) {
                    // SAFETY: контракт вызывающего — валидный выровненный указатель на Self.
                    unsafe { &*(ptr as *const $a) }.store(value, std::sync::atomic::Ordering::Relaxed);
                }
            }
        )*
    };
}

impl_relaxed_store!(
    u8 => std::sync::atomic::AtomicU8,
    u16 => std::sync::atomic::AtomicU16,
    u32 => std::sync::atomic::AtomicU32,
    u64 => std::sync::atomic::AtomicU64,
    usize => std::sync::atomic::AtomicUsize,
    i8 => std::sync::atomic::AtomicI8,
    i16 => std::sync::atomic::AtomicI16,
    i32 => std::sync::atomic::AtomicI32,
    i64 => std::sync::atomic::AtomicI64,
    isize => std::sync::atomic::AtomicIsize
);

/// Перекрывающиеся записи младшего и старшего элементов (NEON-помощник эталона).
///
/// Вход: `dst`; `src`; `count` — не меньше размера `T`.
/// Выход: первые count байтов источника записаны в приёмник.
/// Зависимости: нет. Побочные эффекты: записывает в области dst.
///
/// # Safety
/// Области валидны на count байтов; записи могут перекрываться внутри
/// каждого элемента, но не выходить за границы; требование безопасности.
pub unsafe fn overlapping_writes<T: Copy>(dst: *mut u8, src: *const u8, count: usize) {
    // SAFETY: контракт функции — count >= size_of::<T>() и области валидны.
    unsafe {
        let first = std::ptr::read_unaligned(src as *const T);
        std::ptr::write_unaligned(dst as *mut T, first);
        let offset = count - std::mem::size_of::<T>();
        let last = std::ptr::read_unaligned(src.add(offset) as *const T);
        std::ptr::write_unaligned(dst.add(offset) as *mut T, last);
    }
}

/// Копирует память в непересекающуюся область (`MemCopy` в эталоне).
///
/// Вход: `dest`; `src`; `size` — размер в байтах.
/// Выход: нет.
/// Зависимости: нет. Побочные эффекты: записывает size байтов источника в dest.
///
/// # Safety
/// Области dest и src валидны на size байтов и не пересекаются (DCHECK оригинала
/// переделн в debug_assert включенной проверяемой сборки); требование безопасности.
pub unsafe fn mem_copy(dest: *mut u8, src: *const u8, size: usize) {
    debug_assert!(
        (dest as u128) + size as u128 <= src as u128 || (src as u128) + size as u128 <= dest as u128,
        "MemCopy: области пересекаются"
    );
    if size == 0 {
        return;
    }
    // SAFETY: контракт функции — валидные непересекающиеся области.
    unsafe {
        std::ptr::copy_nonoverlapping(src, dest, size);
    }
}

/// Копирует память как SIMD-вариант (`SimdMemCopy` NEON-ветки эталона).
///
/// Вход: `dst`; `src`; `count` — число байтов.
/// Выход: нет.
/// Зависимости: нет. Побочные эффекты: записывает count байтов источника в dst.
///
/// # Safety
/// Области валидны на count байтов и не пересекаются; требование безопасности.
pub unsafe fn simd_mem_copy(dst: *mut u8, src: *const u8, count: usize) {
    if count == 0 {
        return;
    }
    // SAFETY: контракт функции — валидные непересекающиеся области.
    unsafe {
        std::ptr::copy_nonoverlapping(src, dst, count);
    }
}

/// Переносит память с возможным пересечением областей (`MemMove` в эталоне).
///
/// Вход: `dest`; `src`; `size` — размер в байтах.
/// Выход: нет.
/// Зависимости: нет. Побочные эффекты: записывает size байтов как std::copy.
///
/// # Safety
/// Области валидны на size байтов; пересечение допустимо; требование безопасности.
pub unsafe fn mem_move(dest: *mut u8, src: *const u8, size: usize) {
    if size == 0 {
        return;
    }
    // SAFETY: контракт функции — валидные области, copy обрабатывает пересечение.
    unsafe {
        std::ptr::copy(src, dest, size);
    }
}

/// Копирует элементы с reversed порядком байтов внутри элемента
/// (`MemCopyAndSwitchEndianness` BE-ветки эталона).
///
/// Вход: `dst`; `src`; `num_elements`; `element_size` — 1, 2, 4, 8 или 16;
/// иной размер вызывает панику (UNREACHABLE в эталоне).
/// Выход: нет.
/// Зависимости: [`mem_copy`]. Побочные эффекты: записывает элементы в dst.
///
/// # Safety
/// Области валидны на num_elements * element_size байтов и не пересекаются; требование безопасности.
pub unsafe fn mem_copy_and_switch_endianness(
    dst: *mut u8,
    src: *const u8,
    num_elements: usize,
    element_size: usize,
) {
    // SAFETY: контракт функции — валидные непересекающиеся области.
    unsafe {
        match element_size {
            1 => mem_copy(dst, src, num_elements),
            2 => {
                for i in 0..num_elements {
                    let v = std::ptr::read_unaligned(src.add(i * 2) as *const u16);
                    std::ptr::write_unaligned(dst.add(i * 2) as *mut u16, v.swap_bytes());
                }
            }
            4 => {
                for i in 0..num_elements {
                    let v = std::ptr::read_unaligned(src.add(i * 4) as *const u32);
                    std::ptr::write_unaligned(dst.add(i * 4) as *mut u32, v.swap_bytes());
                }
            }
            8 => {
                for i in 0..num_elements {
                    let v = std::ptr::read_unaligned(src.add(i * 8) as *const u64);
                    std::ptr::write_unaligned(dst.add(i * 8) as *mut u64, v.swap_bytes());
                }
            }
            16 => {
                for i in 0..num_elements {
                    for j in 0..16 {
                        let b = std::ptr::read(src.add(i * 16 + (15 - j)));
                        std::ptr::write(dst.add(i * 16 + j), b);
                    }
                }
            }
            _ => unreachable!("MemCopyAndSwitchEndianness: недопустимый размер элемента"),
        }
    }
}

/// Срезовая форма [`mem_copy`]: длины обязаны совпадать.
///
/// Вход: `dest`; `src` — срезы равной длины.
/// Выход: нет.
/// Зависимости: [`mem_copy`]. Побочные эффекты: перезаписывает dest.
pub fn mem_copy_slice(dest: &mut [u8], src: &[u8]) {
    assert_eq!(dest.len(), src.len());
    // SAFETY: срезы равной длины; заимствования исключают пересечение областей.
    unsafe {
        mem_copy(dest.as_mut_ptr(), src.as_ptr(), dest.len());
    }
}

/// Срезовая форма [`mem_move`]: длины обязаны совпадать.
///
/// Вход: `dest`; `src` — срезы равной длины.
/// Выход: нет.
/// Зависимости: [`mem_move`]. Побочные эффекты: перезаписывает dest.
pub fn mem_move_slice(dest: &mut [u8], src: &[u8]) {
    assert_eq!(dest.len(), src.len());
    // SAFETY: срезы равной длины и валидны на время вызова.
    unsafe {
        mem_move(dest.as_mut_ptr(), src.as_ptr(), dest.len());
    }
}

/// Срезовая форма [`mem_copy_and_switch_endianness`].
///
/// Вход: `dest`; `src` равной длины, кратная element_size.
/// Выход: нет.
/// Зависимости: [`mem_copy_and_switch_endianness`]. Побочные эффекты: перезаписывает dest.
pub fn mem_copy_and_switch_endianness_slice(dest: &mut [u8], src: &[u8], element_size: usize) {
    assert_eq!(dest.len(), src.len());
    assert!(element_size > 0 && dest.len().is_multiple_of(element_size));
    // SAFETY: срезы равной длины; заимствования исключают пересечение областей.
    unsafe {
        mem_copy_and_switch_endianness(
            dest.as_mut_ptr(),
            src.as_ptr(),
            dest.len() / element_size,
            element_size,
        );
    }
}

/// Срезовая форма `Relaxed_Memset`: заполняет все элементы значением.
///
/// Вход: `dest`; `value`.
/// Выход: нет.
/// Зависимости: [`RelaxedStore::relaxed_memset`]. Побочные эффекты: записывает все элементы.
pub fn relaxed_memset_slice<T: RelaxedStore>(dest: &mut [T], value: T) {
    // SAFETY: срез валиден на всю длину dest при его живом заимствовании.
    unsafe {
        T::relaxed_memset(dest.as_mut_ptr(), value, dest.len());
    }
}

#[cfg(test)]
mod tests {
    use super::super::memcopy::{
        mem_copy_and_switch_endianness_slice, mem_copy_slice, mem_move, mem_move_slice, overlapping_writes,
        relaxed_memset_slice, replicate_value_word, simd_mem_copy, RelaxedStore,
    };

    /// Проверяет копирование непересекающихся областей и пустой перенос.
    #[test]
    fn copy_slice_cases() {
        let src = [1u8, 2, 3, 4, 5, 6];
        let mut out = [0u8; 6];
        mem_copy_slice(&mut out, &src);
        assert_eq!(out, [1, 2, 3, 4, 5, 6]);
        let mut empty_dst: [u8; 0] = [];
        mem_move_slice(&mut empty_dst, &[]);
    }

    /// Проверяет перенос с пересечением областей внутри одного буфера.
    #[test]
    fn move_overlap_case() {
        let mut buf = [1u8, 2, 3, 4, 5, 6, 7, 8];
        // SAFETY: области внутри одного валидного буфера, size=4.
        unsafe {
            mem_move(buf.as_mut_ptr().add(2), buf.as_ptr(), 4);
        }
        assert_eq!(buf, [1, 2, 1, 2, 3, 4, 7, 8]);
    }

    /// Проверяет семантику размеров SIMD-ветки NEON оригинала (0..33).
    #[test]
    fn simd_copy_sizes() {
        for size in [0usize, 1, 2, 3, 4, 5, 8, 9, 16, 17, 32, 33, 48] {
            let src: Vec<u8> = (0..size as u32).map(|i| (i * 7 + 3) as u8).collect();
            let mut dst = vec![0u8; size];
            // SAFETY: dst и src — непересекающиеся буферы длиной size.
            unsafe {
                simd_mem_copy(dst.as_mut_ptr(), src.as_ptr(), size);
            }
            assert_eq!(dst, src, "size={size}");
        }
    }

    /// Проверяет перекрывающиеся записи helper-а NEON-ветки.
    #[test]
    fn overlapping_write_case() {
        let src = [10u8, 20, 30];
        let mut dst = [0u8, 0, 0];
        // SAFETY: count=3 не меньше размера u16, буферы валидны.
        unsafe {
            overlapping_writes::<u16>(dst.as_mut_ptr(), src.as_ptr(), 3);
        }
        assert_eq!(dst, [10, 20, 30]);
    }

    /// Проверяет разворот байтов элементов и репликацию слова.
    #[test]
    fn endian_and_replicate() {
        let mut dst16 = [0u8; 4];
        mem_copy_and_switch_endianness_slice(&mut dst16, &[0x00, 0x01, 0xff, 0x02], 2);
        assert_eq!(dst16, [0x01, 0x00, 0x02, 0xff]);
        let mut dst4 = [0u8; 4];
        mem_copy_and_switch_endianness_slice(&mut dst4, &[1, 2, 3, 4], 4);
        assert_eq!(dst4, [4, 3, 2, 1]);
        let mut dst16b = [0u8; 16];
        let src16: Vec<u8> = (0..16).collect();
        mem_copy_and_switch_endianness_slice(&mut dst16b, &src16, 16);
        assert_eq!(dst16b[0], 15);
        assert_eq!(dst16b[15], 0);
        assert_eq!(replicate_value_word(0xab_u8), 0xabab_abab_abab_ababusize);
        assert_eq!(replicate_value_word(0x1234u16), 0x1234_1234_1234_1234usize);
        assert_eq!(replicate_value_word(0xdead_beefu32), 0xdead_beef_dead_beefusize);
        assert_eq!(replicate_value_word(0x1122_3344_5566_7788u64), 0x1122_3344_5566_7788usize);
        assert_eq!(replicate_value_word(-1i8), usize::MAX);
    }

    /// Проверяет расслабленную запись значением по срезу и по сырому указателю.
    #[test]
    fn relaxed_set_cases() {
        let mut buf = [0u16; 5];
        relaxed_memset_slice(&mut buf, 0x1234);
        assert_eq!(buf, [0x1234; 5]);
        let mut raw = [0u8; 4];
        // SAFETY: буфер из 4 байтов валиден для записи 4 значений u8.
        unsafe {
            u8::relaxed_memset(raw.as_mut_ptr(), 0x5a, 4);
        }
        assert_eq!(raw, [0x5a; 4]);
    }
}
