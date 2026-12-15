//! Часть atomicops: relaxed memcpy/memmove/memcmp эталона (вынесена из
//! atomicops.rs по пределу 600 строк файла; реэкспортируется оттуда).

use super::atomicops::{relaxed_load, relaxed_store, Atomic8, AtomicWord};
use super::memory::is_aligned;

/// Расслабленное побайтовое копирование с word-ускорением (`Relaxed_Memcpy`).
///
/// Вход: `dst`; `src`; `bytes`.
/// Выход: нет.
/// Зависимости: [`relaxed_load`], [`relaxed_store`]. Побочные эффекты: копирует байты.
///
/// # Safety
/// Области валидны на bytes байтов и не пересекаются; требование безопасности.
pub unsafe fn relaxed_memcpy(dst: *mut Atomic8, src: *const Atomic8, bytes: usize) {
    // SAFETY: контракт функции — валидные непересекающиеся области.
    unsafe {
        let mut dst = dst;
        let mut src = src;
        let mut bytes = bytes;
        while bytes > 0 && !is_aligned(dst as usize, std::mem::size_of::<AtomicWord>()) {
            let v = relaxed_load(src);
            relaxed_store(dst, v);
            dst = dst.add(1);
            src = src.add(1);
            bytes -= 1;
        }
        if is_aligned(src as usize, std::mem::size_of::<AtomicWord>())
            && is_aligned(dst as usize, std::mem::size_of::<AtomicWord>())
        {
            while bytes >= std::mem::size_of::<AtomicWord>() {
                let v = relaxed_load(src as *const AtomicWord);
                relaxed_store(dst as *mut AtomicWord, v);
                dst = dst.add(std::mem::size_of::<AtomicWord>());
                src = src.add(std::mem::size_of::<AtomicWord>());
                bytes -= std::mem::size_of::<AtomicWord>();
            }
        }
        while bytes > 0 {
            let v = relaxed_load(src);
            relaxed_store(dst, v);
            dst = dst.add(1);
            src = src.add(1);
            bytes -= 1;
        }
    }
}

/// Расслабленный перенос с возможным пересечением (`Relaxed_Memmove`).
///
/// Вход: `dst`; `src`; `bytes`.
/// Выход: нет.
/// Зависимости: [`relaxed_memcpy`], [`relaxed_load`], [`relaxed_store`].
/// Побочные эффекты: переносит байты в безопасном направлении.
///
/// # Safety
/// Области валидны на bytes байтов; требование безопасности.
pub unsafe fn relaxed_memmove(dst: *mut Atomic8, src: *const Atomic8, bytes: usize) {
    // SAFETY: контракт функции — валидные области на bytes байтов.
    unsafe {
        if (dst as usize).wrapping_sub(src as usize) >= bytes {
            relaxed_memcpy(dst, src, bytes);
            return;
        }
        let mut dst_end = dst.add(bytes);
        let mut src_end = src.add(bytes);
        let mut bytes = bytes;
        while bytes > 0 && !is_aligned(dst_end as usize, std::mem::size_of::<AtomicWord>()) {
            dst_end = dst_end.sub(1);
            src_end = src_end.sub(1);
            let v = relaxed_load(src_end);
            relaxed_store(dst_end, v);
            bytes -= 1;
        }
        if is_aligned(src_end as usize, std::mem::size_of::<AtomicWord>())
            && is_aligned(dst_end as usize, std::mem::size_of::<AtomicWord>())
        {
            while bytes >= std::mem::size_of::<AtomicWord>() {
                dst_end = dst_end.sub(std::mem::size_of::<AtomicWord>());
                src_end = src_end.sub(std::mem::size_of::<AtomicWord>());
                bytes -= std::mem::size_of::<AtomicWord>();
                let v = relaxed_load(src_end as *const AtomicWord);
                relaxed_store(dst_end as *mut AtomicWord, v);
            }
        }
        while bytes > 0 {
            dst_end = dst_end.sub(1);
            src_end = src_end.sub(1);
            let v = relaxed_load(src_end);
            relaxed_store(dst_end, v);
            bytes -= 1;
        }
    }
}

/// Сравнение неравных байтов с результатом -1/1 (`MemcmpNotEqualFundamental(u8)`).
///
/// Вход: `u1`; `u2` — различные значения по контракту (DCHECK в эталоне).
/// Выход: -1 если u1<u2, иначе 1.
/// Зависимости: нет. Побочные эффекты: нет.
pub fn memcmp_not_equal_atomic8(u1: Atomic8, u2: Atomic8) -> i32 {
    debug_assert_ne!(u1, u2);
    if u1 < u2 { -1 } else { 1 }
}

/// Сравнение неравных слов по младшему различающемуся байту на LE
/// (`MemcmpNotEqualFundamental(AtomicWord)` в эталоне).
///
/// Вход: `u1`; `u2` — различные значения по контракту.
/// Выход: -1/1 по первому различающемуся байту в порядке памяти.
/// Зависимости: нет. Побочные эффекты: нет.
pub fn memcmp_not_equal_atomic_word(u1: AtomicWord, u2: AtomicWord) -> i32 {
    debug_assert_ne!(u1, u2);
    if cfg!(target_endian = "big") {
        if u1 < u2 { -1 } else { 1 }
    } else {
        let mut a = u1 as usize as u64;
        let mut b = u2 as usize as u64;
        for _ in 0..std::mem::size_of::<AtomicWord>() {
            let byte1 = (a & 0xff) as u8;
            let byte2 = (b & 0xff) as u8;
            if byte1 != byte2 {
                return if byte1 < byte2 { -1 } else { 1 };
            }
            a >>= 8;
            b >>= 8;
        }
        unreachable!("MemcmpNotEqualFundamental: слова равны при различных входах")
    }
}

/// Расслабленное сравнение байтов по образцу memcmp (`Relaxed_Memcmp`).
///
/// Вход: `s1`; `s2`; `len`.
/// Выход: 0 при равенстве, иначе -1/1 по первому различающемуся байту.
/// Зависимости: [`relaxed_load`], [`memcmp_not_equal_atomic8`],
/// [`memcmp_not_equal_atomic_word`]. Побочные эффекты: нет.
///
/// # Safety
/// Области валидны на len байтов; требование безопасности.
pub unsafe fn relaxed_memcmp(s1: *const Atomic8, s2: *const Atomic8, len: usize) -> i32 {
    // SAFETY: контракт функции — валидные области на len байтов.
    unsafe {
        let mut s1 = s1;
        let mut s2 = s2;
        let mut len = len;
        while len > 0
            && !(is_aligned(s1 as usize, std::mem::size_of::<AtomicWord>())
                && is_aligned(s2 as usize, std::mem::size_of::<AtomicWord>()))
        {
            let u1 = relaxed_load(s1);
            let u2 = relaxed_load(s2);
            if u1 != u2 {
                return memcmp_not_equal_atomic8(u1, u2);
            }
            s1 = s1.add(1);
            s2 = s2.add(1);
            len -= 1;
        }
        if is_aligned(s1 as usize, std::mem::size_of::<AtomicWord>())
            && is_aligned(s2 as usize, std::mem::size_of::<AtomicWord>())
        {
            while len >= std::mem::size_of::<AtomicWord>() {
                let u1 = relaxed_load(s1 as *const AtomicWord);
                let u2 = relaxed_load(s2 as *const AtomicWord);
                if u1 != u2 {
                    return memcmp_not_equal_atomic_word(u1, u2);
                }
                s1 = s1.add(std::mem::size_of::<AtomicWord>());
                s2 = s2.add(std::mem::size_of::<AtomicWord>());
                len -= std::mem::size_of::<AtomicWord>();
            }
        }
        while len > 0 {
            let u1 = relaxed_load(s1);
            let u2 = relaxed_load(s2);
            if u1 != u2 {
                return memcmp_not_equal_atomic8(u1, u2);
            }
            s1 = s1.add(1);
            s2 = s2.add(1);
            len -= 1;
        }
        0
    }
}

