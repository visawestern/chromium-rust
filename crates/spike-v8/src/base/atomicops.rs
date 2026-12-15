//! Порт `v8/src/base/atomicops.h` эталона R0: атомарные операции над
//! тривиальными целыми через `std::atomic_ref`-эквиваленты Rust.
//!
//! Соответствие имён: `Atomic8/16/32/64`, `AtomicWord` → алиасы типов;
//! `Relaxed_Load`/`Acquire_Load`/`SeqCst_Load`, `Relaxed_Store`/
//! `Release_Store`/`SeqCst_Store`, `*_CompareAndSwap`, `*_AtomicExchange`,
//! `Relaxed_FetchOr`, `Relaxed_AtomicIncrement`, `SeqCst_MemoryFence`,
//! `Relaxed_Memcpy`/`Relaxed_Memmove`/`Relaxed_Memcmp` → свободные функции
//! ниже с теми же порядками памяти. Концепт
//! `AtomicTypeForTrivialOperations` выражен трейтом [`AtomicTrivial`]
//! (только i8/i16/i32/isize, как в эталоне на 64-битной цели).

use std::sync::atomic::Ordering;

/// Атомарный байт (char в эталоне; на целевых платформах знаковый).
pub type Atomic8 = i8;
/// Атомарное 16-битное целое.
pub type Atomic16 = i16;
/// Атомарное 32-битное целое.
pub type Atomic32 = i32;
/// Атомарное машинное слово со знаком (intptr_t на 64-битной цели).
pub type Atomic64 = isize;
/// Атомарное слово размера указателя.
pub type AtomicWord = Atomic64;

const _: () = assert!(std::mem::size_of::<AtomicWord>() == std::mem::size_of::<usize>());

/// Тривиальное целое с атомарными операциями (`AtomicTypeForTrivialOperations`).
pub trait AtomicTrivial: Copy {
    /// Атомарно загружает значение по указателю с заданным порядком.
    ///
    /// # Safety
    /// Указатель валиден и выровнен для Self; требование безопасности.
    unsafe fn load_with(ptr: *const Self, order: Ordering) -> Self;
    /// Атомарно сохраняет значение по указателю с заданным порядком.
    ///
    /// # Safety
    /// Указатель валиден и выровнен для Self; требование безопасности.
    unsafe fn store_with(ptr: *mut Self, value: Self, order: Ordering);
    /// Сильное сравнение; возвращает прежнее; требование безопасности — валидный указатель.
    ///
    /// # Safety
    /// Указатель валиден и выровнен для Self; порядки допустимы для compare_exchange; требование безопасности.
    unsafe fn compare_exchange_with(
        ptr: *mut Self,
        current: Self,
        new: Self,
        success: Ordering,
        failure: Ordering,
    ) -> Self;
    /// Атомарный обмен; возвращает прежнее; требование безопасности — валидный указатель.
    ///
    /// # Safety
    /// Указатель валиден и выровнен для Self; требование безопасности.
    unsafe fn exchange_with(ptr: *mut Self, new: Self, order: Ordering) -> Self;
    /// Атомарное ИЛИ; возвращает прежнее; требование безопасности — валидный указатель.
    ///
    /// # Safety
    /// Указатель валиден и выровнен для Self; требование безопасности.
    unsafe fn fetch_or_with(ptr: *mut Self, bits: Self, order: Ordering) -> Self;
    /// Атомарное сложение; возвращает прежнее; требование безопасности — валидный указатель.
    ///
    /// # Safety
    /// Указатель валиден и выровнен для Self; требование безопасности.
    unsafe fn fetch_add_with(ptr: *mut Self, inc: Self, order: Ordering) -> Self;
}

macro_rules! impl_atomic_trivial {
    ($($t:ty => $a:ty),+) => {
        $(
            impl AtomicTrivial for $t {
                /// Атомарно загружает значение; требование безопасности — валидный указатель.
                unsafe fn load_with(ptr: *const Self, order: Ordering) -> Self {
                    // SAFETY: контракт трейта — валидный выровненный указатель.
                    unsafe { &*(ptr as *const $a) }.load(order)
                }

                /// Атомарно сохраняет значение; требование безопасности — валидный указатель.
                unsafe fn store_with(ptr: *mut Self, value: Self, order: Ordering) {
                    // SAFETY: контракт трейта — валидный выровненный указатель.
                    unsafe { &*(ptr as *const $a) }.store(value, order);
                }

                /// Сильное сравнение; возвращает прежнее; требование безопасности — валидный указатель.
                unsafe fn compare_exchange_with(
                    ptr: *mut Self,
                    current: Self,
                    new: Self,
                    success: Ordering,
                    failure: Ordering,
                ) -> Self {
                    let expected = current;
                    // SAFETY: контракт трейта — валидный выровненный указатель.
                    let result = unsafe { &*(ptr as *const $a) }
                        .compare_exchange(expected, new, success, failure);
                    match result {
                        Ok(prev) => prev,
                        Err(actual) => actual,
                    }
                }

                /// Атомарный обмен; возвращает прежнее; требование безопасности — валидный указатель.
                unsafe fn exchange_with(ptr: *mut Self, new: Self, order: Ordering) -> Self {
                    // SAFETY: контракт трейта — валидный выровненный указатель.
                    unsafe { &*(ptr as *const $a) }.swap(new, order)
                }

                /// Атомарное ИЛИ; возвращает прежнее; требование безопасности — валидный указатель.
                unsafe fn fetch_or_with(ptr: *mut Self, bits: Self, order: Ordering) -> Self {
                    // SAFETY: контракт трейта — валидный выровненный указатель.
                    unsafe { &*(ptr as *const $a) }.fetch_or(bits, order)
                }

                /// Атомарное сложение; возвращает прежнее; требование безопасности — валидный указатель.
                unsafe fn fetch_add_with(ptr: *mut Self, inc: Self, order: Ordering) -> Self {
                    // SAFETY: контракт трейта — валидный выровненный указатель.
                    unsafe { &*(ptr as *const $a) }.fetch_add(inc, order)
                }
            }
        )*
    };
}

impl_atomic_trivial!(
    i8 => std::sync::atomic::AtomicI8,
    i16 => std::sync::atomic::AtomicI16,
    i32 => std::sync::atomic::AtomicI32,
    isize => std::sync::atomic::AtomicIsize
);

/// Барьер seq_cst (`SeqCst_MemoryFence` в эталоне).
///
/// Вход: нет.
/// Выход: нет.
/// Зависимости: нет. Побочные эффекты: барьер памяти в потоке.
pub fn seq_cst_fence() {
    std::sync::atomic::fence(Ordering::SeqCst);
}

/// Расслабленная атомарная загрузка (`Relaxed_Load` в эталоне).
///
/// Вход: `ptr` — валидный выровненный указатель.
/// Выход: загруженное значение.
/// Зависимости: [`AtomicTrivial::load_with`]. Побочные эффекты: нет.
///
/// # Safety
/// Указатель обязан быть валиден и выровнен; требование безопасности.
pub unsafe fn relaxed_load<T: AtomicTrivial>(ptr: *const T) -> T {
    // SAFETY: контракт функции — валидный выровненный указатель.
    unsafe {
        T::load_with(ptr, Ordering::Relaxed)
    }
}

/// Атомарная загрузка с acquire (`Acquire_Load` в эталоне).
///
/// Вход: `ptr` — валидный выровненный указатель.
/// Выход: загруженное значение.
/// Зависимости: [`AtomicTrivial::load_with`]. Побочные эффекты: нет.
///
/// # Safety
/// Указатель обязан быть валиден и выровнен; требование безопасности.
pub unsafe fn acquire_load<T: AtomicTrivial>(ptr: *const T) -> T {
    // SAFETY: контракт функции — валидный выровненный указатель.
    unsafe {
        T::load_with(ptr, Ordering::Acquire)
    }
}

/// Атомарная загрузка seq_cst (`SeqCst_Load` в эталоне).
///
/// Вход: `ptr` — валидный выровненный указатель.
/// Выход: загруженное значение.
/// Зависимости: [`AtomicTrivial::load_with`]. Побочные эффекты: нет.
///
/// # Safety
/// Указатель обязан быть валиден и выровнен; требование безопасности.
pub unsafe fn seq_cst_load<T: AtomicTrivial>(ptr: *const T) -> T {
    // SAFETY: контракт функции — валидный выровненный указатель.
    unsafe {
        T::load_with(ptr, Ordering::SeqCst)
    }
}

/// Расслабленная атомарная запись (`Relaxed_Store` в эталоне).
///
/// Вход: `ptr`; `value`.
/// Выход: нет.
/// Зависимости: [`AtomicTrivial::store_with`]. Побочные эффекты: записывает значение.
///
/// # Safety
/// Указатель обязан быть валиден и выровнен; требование безопасности.
pub unsafe fn relaxed_store<T: AtomicTrivial>(ptr: *mut T, value: T) {
    // SAFETY: контракт функции — валидный выровненный указатель.
    unsafe {
        T::store_with(ptr, value, Ordering::Relaxed);
    }
}

/// Атомарная запись с release (`Release_Store` в эталоне).
///
/// Вход: `ptr`; `value`.
/// Выход: нет.
/// Зависимости: [`AtomicTrivial::store_with`]. Побочные эффекты: записывает значение.
///
/// # Safety
/// Указатель обязан быть валиден и выровнен; требование безопасности.
pub unsafe fn release_store<T: AtomicTrivial>(ptr: *mut T, value: T) {
    // SAFETY: контракт функции — валидный выровненный указатель.
    unsafe {
        T::store_with(ptr, value, Ordering::Release);
    }
}

/// Атомарная запись seq_cst (`SeqCst_Store` в эталоне).
///
/// Вход: `ptr`; `value`.
/// Выход: нет.
/// Зависимости: [`AtomicTrivial::store_with`]. Побочные эффекты: записывает значение.
///
/// # Safety
/// Указатель обязан быть валиден и выровнен; требование безопасности.
pub unsafe fn seq_cst_store<T: AtomicTrivial>(ptr: *mut T, value: T) {
    // SAFETY: контракт функции — валидный выровненный указатель.
    unsafe {
        T::store_with(ptr, value, Ordering::SeqCst);
    }
}

/// Расслабленное сравнение с обменом; возвращает прежнее значение.
///
/// Вход: `ptr`; `old_value`; `new_value`.
/// Выход: значение по указателю до операции (как в эталоне).
/// Зависимости: [`AtomicTrivial::compare_exchange_with`]. Побочные эффекты: возможная запись.
///
/// # Safety
/// Указатель обязан быть валиден и выровнен; требование безопасности.
pub unsafe fn relaxed_compare_and_swap<T: AtomicTrivial>(ptr: *mut T, old_value: T, new_value: T) -> T {
    // SAFETY: контракт функции — валидный выровненный указатель.
    unsafe {
        T::compare_exchange_with(ptr, old_value, new_value, Ordering::Relaxed, Ordering::Relaxed)
    }
}

/// Сравнение с обменом acquire-release; возвращает прежнее значение.
///
/// Вход: `ptr`; `old_value`; `new_value`.
/// Выход: значение по указателю до операции.
/// Зависимости: [`AtomicTrivial::compare_exchange_with`]. Побочные эффекты: возможная запись.
///
/// # Safety
/// Указатель обязан быть валиден и выровнен; требование безопасности.
pub unsafe fn acquire_release_compare_and_swap<T: AtomicTrivial>(
    ptr: *mut T,
    old_value: T,
    new_value: T,
) -> T {
    // SAFETY: контракт функции — валидный выровненный указатель.
    unsafe {
        T::compare_exchange_with(ptr, old_value, new_value, Ordering::AcqRel, Ordering::Acquire)
    }
}

/// Сравнение с обменом release; возвращает прежнее значение.
///
/// Вход: `ptr`; `old_value`; `new_value`.
/// Выход: значение по указателю до операции.
/// Зависимости: [`AtomicTrivial::compare_exchange_with`]. Побочные эффекты: возможная запись.
///
/// # Safety
/// Указатель обязан быть валиден и выровнен; требование безопасности.
pub unsafe fn release_compare_and_swap<T: AtomicTrivial>(ptr: *mut T, old_value: T, new_value: T) -> T {
    // SAFETY: контракт функции — валидный выровненный указатель.
    unsafe {
        T::compare_exchange_with(ptr, old_value, new_value, Ordering::Release, Ordering::Relaxed)
    }
}

/// Сравнение с обменом seq_cst; возвращает прежнее значение.
///
/// Вход: `ptr`; `old_value`; `new_value`.
/// Выход: значение по указателю до операции.
/// Зависимости: [`AtomicTrivial::compare_exchange_with`]. Побочные эффекты: возможная запись.
///
/// # Safety
/// Указатель обязан быть валиден и выровнен; требование безопасности.
pub unsafe fn seq_cst_compare_and_swap<T: AtomicTrivial>(ptr: *mut T, old_value: T, new_value: T) -> T {
    // SAFETY: контракт функции — валидный выровненный указатель.
    unsafe {
        T::compare_exchange_with(ptr, old_value, new_value, Ordering::SeqCst, Ordering::SeqCst)
    }
}

/// Расслабленный атомарный обмен; возвращает прежнее значение.
///
/// Вход: `ptr`; `new_value`.
/// Выход: прежнее значение.
/// Зависимости: [`AtomicTrivial::exchange_with`]. Побочные эффекты: записывает значение.
///
/// # Safety
/// Указатель обязан быть валиден и выровнен; требование безопасности.
pub unsafe fn relaxed_atomic_exchange<T: AtomicTrivial>(ptr: *mut T, new_value: T) -> T {
    // SAFETY: контракт функции — валидный выровненный указатель.
    unsafe {
        T::exchange_with(ptr, new_value, Ordering::Relaxed)
    }
}

/// Атомарный обмен seq_cst; возвращает прежнее значение.
///
/// Вход: `ptr`; `new_value`.
/// Выход: прежнее значение.
/// Зависимости: [`AtomicTrivial::exchange_with`]. Побочные эффекты: записывает значение.
///
/// # Safety
/// Указатель обязан быть валиден и выровнен; требование безопасности.
pub unsafe fn seq_cst_atomic_exchange<T: AtomicTrivial>(ptr: *mut T, new_value: T) -> T {
    // SAFETY: контракт функции — валидный выровненный указатель.
    unsafe {
        T::exchange_with(ptr, new_value, Ordering::SeqCst)
    }
}

/// Расслабленное атомарное ИЛИ; возвращает прежнее значение.
///
/// Вход: `ptr`; `bits`.
/// Выход: прежнее значение.
/// Зависимости: [`AtomicTrivial::fetch_or_with`]. Побочные эффекты: записывает результат.
///
/// # Safety
/// Указатель обязан быть валиден и выровнен; требование безопасности.
pub unsafe fn relaxed_fetch_or<T: AtomicTrivial>(ptr: *mut T, bits: T) -> T {
    // SAFETY: контракт функции — валидный выровненный указатель.
    unsafe {
        T::fetch_or_with(ptr, bits, Ordering::Relaxed)
    }
}

/// Расслабленное сложение; возвращает НОВОЕ значение, как в эталоне.
///
/// Вход: `ptr`; `increment`.
/// Выход: прежнее значение плюс increment (по модулю ширины).
/// Зависимости: [`AtomicTrivial::fetch_add_with`]. Побочные эффекты: записывает сумму.
///
/// # Safety
/// Указатель обязан быть валиден и выровнен; требование безопасности.
pub unsafe fn relaxed_increment<T: AtomicTrivial + std::ops::Add<Output = T>>(ptr: *mut T, increment: T) -> T {
    // SAFETY: контракт функции — валидный выровненный указатель.
    unsafe {
        increment + T::fetch_add_with(ptr, increment, Ordering::Relaxed)
    }
}

/// Реэкспорт relaxed memory-операций из atomicops_mem (предел строк файла).
pub use super::atomicops_mem::{
    memcmp_not_equal_atomic8, memcmp_not_equal_atomic_word, relaxed_memcpy, relaxed_memcmp, relaxed_memmove,
};

#[cfg(test)]
mod tests {
    use super::super::atomicops::{
        acquire_load, memcmp_not_equal_atomic8, memcmp_not_equal_atomic_word, relaxed_atomic_exchange,
        relaxed_compare_and_swap, relaxed_fetch_or, relaxed_increment, relaxed_load, relaxed_memcpy,
        relaxed_memcmp, relaxed_memmove, relaxed_store, release_store, seq_cst_compare_and_swap,
        seq_cst_fence, seq_cst_load, seq_cst_store,
    };

    /// Проверяет загрузки, записи и fence на одном потоке.
    #[test]
    fn load_store_orders() {
        let mut v = 0i32;
        // SAFETY: указатель на живую локальную переменную.
        unsafe {
            relaxed_store(&raw mut v, 41);
            assert_eq!(relaxed_load(&raw const v), 41);
            release_store(&raw mut v, 42);
            assert_eq!(acquire_load(&raw const v), 42);
            seq_cst_store(&raw mut v, 43);
            assert_eq!(seq_cst_load(&raw const v), 43);
        }
        seq_cst_fence();
        assert_eq!(memcmp_not_equal_atomic8(1, 2), -1);
        assert_eq!(memcmp_not_equal_atomic8(2, 1), 1);
    }

    /// Проверяет CAS, обмен и fetch-операции с возвратом предыдущего значения.
    #[test]
    fn cas_and_fetch() {
        let mut v = 10i32;
        // SAFETY: указатель на живую локальную переменную.
        unsafe {
            assert_eq!(relaxed_compare_and_swap(&raw mut v, 10, 20), 10);
            assert_eq!(v, 20);
            assert_eq!(relaxed_compare_and_swap(&raw mut v, 10, 30), 20);
            assert_eq!(v, 20);
            assert_eq!(seq_cst_compare_and_swap(&raw mut v, 20, 25), 20);
            assert_eq!(relaxed_atomic_exchange(&raw mut v, 7), 25);
            assert_eq!(relaxed_fetch_or(&raw mut v, 8), 7);
            assert_eq!(relaxed_increment(&raw mut v, 3), 18);
            assert_eq!(v, 18);
        }
    }

    /// Выровненный буфер для word-путей memcmp/memcpy.
    #[repr(align(8))]
    struct Aligned([u8; 24]);

    impl Aligned {
        /// Нулевой выровненный буфер.
        fn zeroed() -> Self {
            Aligned([0u8; 24])
        }
    }

    /// Проверяет relaxed memcpy/memmove/memcmp на выровненных и сдвинутых буферах.
    #[test]
    fn relaxed_memory_ops() {
        let src = Aligned([1, 2, 3, 4, 5, 6, 7, 8, 9, 10, 11, 12, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0]);
        let mut dst = Aligned::zeroed();
        // SAFETY: обе области валидны на 12 байтов и не пересекаются.
        unsafe {
            relaxed_memcpy(dst.0.as_mut_ptr() as *mut i8, src.0.as_ptr() as *const i8, 12);
        }
        assert_eq!(&dst.0[..12], &src.0[..12]);
        let mut buf = Aligned([1, 2, 3, 4, 5, 6, 7, 8, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0]);
        // SAFETY: перенос внутри одного валидного буфера со сдвигом назад.
        unsafe {
            relaxed_memmove(buf.0.as_mut_ptr().add(2) as *mut i8, buf.0.as_ptr() as *const i8, 6);
        }
        assert_eq!(&buf.0[..8], &[1, 2, 1, 2, 3, 4, 5, 6]);
        // SAFETY: сравнение областей внутри валидных буферов.
        unsafe {
            assert_eq!(relaxed_memcmp(src.0.as_ptr() as *const i8, dst.0.as_ptr() as *const i8, 12), 0);
            assert_eq!(relaxed_memcmp(dst.0.as_ptr() as *const i8, src.0.as_ptr() as *const i8, 12), 0);
            let smaller = Aligned([1, 2, 3, 4, 5, 6, 7, 9, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0]);
            assert_eq!(relaxed_memcmp(src.0.as_ptr() as *const i8, smaller.0.as_ptr() as *const i8, 8), -1);
            assert_eq!(relaxed_memcmp(smaller.0.as_ptr() as *const i8, src.0.as_ptr() as *const i8, 8), 1);
        }
        assert_eq!(memcmp_not_equal_atomic_word(1, 2), -1);
        // По порядку памяти LE сначала младший байт: 256=[0,1..] раньше 1=[1,0..].
        assert_eq!(memcmp_not_equal_atomic_word(256, 1), -1);
        assert_eq!(memcmp_not_equal_atomic_word(257, 256), 1);
    }
}
