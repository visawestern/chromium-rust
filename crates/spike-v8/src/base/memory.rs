//! Порт `v8/src/base/memory.h` эталона R0: сырой доступ по адресам,
//! невыровненные чтение/запись и little-endian преобразования.
//!
//! Соответствие имён: `Memory<T>` → [`memory`] / [`memory_at`],
//! `ReadUnalignedValue` → [`read_unaligned_value`] /
//! [`read_unaligned_value_at`], `WriteUnalignedValue` →
//! [`write_unaligned_value`] / [`write_unaligned_value_at`],
//! `ReadLittleEndianValue`/`WriteLittleEndianValue` →
//! [`read_little_endian_value`] / [`write_little_endian_value`].
//! Перегрузка для `char*`/`uint8_t*` оригинала слита в байтовые указатели;
//! тривиальная копируемость выражена границами `Copy` и трейтом
//! [`LittleEndianValue`] с побайтовой реализацией по умолчанию (цикл
//! оригинала для больших порядков байтов).

/// Адрес машинного слова (`using Address = uintptr_t` в эталоне).
pub type Address = usize;

/// Выровнен ли адрес под границу (`IsAligned` в macros.h эталона).
///
/// Вход: `addr`; `alignment` — степень двойки по контракту вызывающего.
/// Выход: true при кратности адреса границе.
/// Зависимости: нет. Побочные эффекты: нет.
pub const fn is_aligned(addr: Address, alignment: usize) -> bool {
    addr.is_multiple_of(alignment)
}

/// Значение с little-endian представлением (`ReadLittleEndianValue` в эталоне).
pub trait LittleEndianValue: Copy {
    /// Читает значение из little-endian байтов по указателю.
    ///
    /// # Safety
    /// Указатель валиден на size_of::<Self>() байтов; требование безопасности.
    unsafe fn read_le_at(ptr: *const u8) -> Self {
        let size = std::mem::size_of::<Self>();
        let mut buf = vec![0u8; size];
        // SAFETY: контракт функции — валидные входные байты на size.
        unsafe {
            std::ptr::copy_nonoverlapping(ptr, buf.as_mut_ptr(), size);
        }
        #[cfg(target_endian = "big")]
        buf.reverse();
        // SAFETY: buf только что заполнен и жив до конца возврата значения.
        unsafe {
            std::ptr::read_unaligned(buf.as_ptr() as *const Self)
        }
    }

    /// Записывает значение в little-endian байты по указателю.
    ///
    /// # Safety
    /// Указатель валиден на size_of::<Self>() байтов; требование безопасности.
    unsafe fn write_le_at(ptr: *mut u8, value: Self) {
        let size = std::mem::size_of::<Self>();
        let mut buf = vec![0u8; size];
        // SAFETY: buf выделен на size байтов и жив до конца записи.
        unsafe {
            std::ptr::write_unaligned(buf.as_mut_ptr() as *mut Self, value);
        }
        #[cfg(target_endian = "big")]
        buf.reverse();
        // SAFETY: контракт функции — валидные выходные байты на size.
        unsafe {
            std::ptr::copy_nonoverlapping(buf.as_ptr(), ptr, size);
        }
    }
}

macro_rules! impl_little_endian_value {
    ($($t:ty),+) => {
        $(impl LittleEndianValue for $t {})*
    };
}

impl_little_endian_value!(u8, u16, u32, u64, u128, usize, i8, i16, i32, i64, i128, isize, f32, f64);

/// Ссылка на значение по выровненному адресу (`Memory<T>(Address)` в эталоне).
///
/// Вход: `addr` — выровненный адрес (DCHECK выравнивания в эталоне).
/// Выход: мутабельная ссылка на T по адресу.
/// Зависимости: [`is_aligned`]. Побочные эффекты: нет.
///
/// # Safety
/// Адрес обязан быть валиден, выровнен для T и не алиаситься; требование безопасности.
pub unsafe fn memory<'a, T>(addr: Address) -> &'a mut T {
    debug_assert!(is_aligned(addr, std::mem::align_of::<T>()));
    // SAFETY: контракт функции — валидный выровненный адрес без алиасинга.
    unsafe {
        &mut *(addr as *mut T)
    }
}

/// Ссылка на значение по байтовому указателю (`Memory<T>(uint8_t*)` в эталоне).
///
/// Вход: `ptr` — указатель с выравниванием T.
/// Выход: мутабельная ссылка на T.
/// Зависимости: [`memory`]. Побочные эффекты: нет.
///
/// # Safety
/// Указатель обязан быть валиден, выровнен для T и не алиаситься; требование безопасности.
pub unsafe fn memory_at<'a, T>(ptr: *mut u8) -> &'a mut T {
    // SAFETY: контракт функции — валидный выровненный указатель без алиасинга.
    unsafe {
        memory::<T>(ptr as Address)
    }
}

/// Читает невыровненное значение по адресу (`ReadUnalignedValue` в эталоне).
///
/// Вход: `p` — адрес, валидный на size_of::<T>() байтов.
/// Выход: прочитанное значение.
/// Зависимости: нет. Побочные эффекты: нет.
///
/// # Safety
/// Адрес обязан быть валиден на size_of::<T>() байтов; требование безопасности.
pub unsafe fn read_unaligned_value<T: Copy>(p: Address) -> T {
    // SAFETY: контракт функции — валидные входные байты по адресу.
    unsafe {
        std::ptr::read_unaligned(p as *const T)
    }
}

/// Читает невыровненное значение по байтовому указателю (перегрузки char*/uint8_t*).
///
/// Вход: `p` — указатель, валидный на size_of::<T>() байтов.
/// Выход: прочитанное значение.
/// Зависимости: [`read_unaligned_value`]. Побочные эффекты: нет.
///
/// # Safety
/// Указатель обязан быть валиден на size_of::<T>() байтов; требование безопасности.
pub unsafe fn read_unaligned_value_at<T: Copy>(p: *const u8) -> T {
    // SAFETY: контракт функции — валидные входные байты по указателю.
    unsafe {
        read_unaligned_value::<T>(p as Address)
    }
}

/// Записывает невыровненное значение по адресу (`WriteUnalignedValue` в эталоне).
///
/// Вход: `p` — адрес, валидный на size_of::<T>() байтов; `value`.
/// Выход: нет.
/// Зависимости: нет. Побочные эффекты: записывает байты значения.
///
/// # Safety
/// Адрес обязан быть валиден на size_of::<T>() байтов; требование безопасности.
pub unsafe fn write_unaligned_value<T: Copy>(p: Address, value: T) {
    // SAFETY: контракт функции — валидные выходные байты по адресу.
    unsafe {
        std::ptr::write_unaligned(p as *mut T, value);
    }
}

/// Записывает невыровненное значение по байтовому указателю (перегрузка char*).
///
/// Вход: `p` — указатель, валидный на size_of::<T>() байтов; `value`.
/// Выход: нет.
/// Зависимости: [`write_unaligned_value`]. Побочные эффекты: записывает байты значения.
///
/// # Safety
/// Указатель обязан быть валиден на size_of::<T>() байтов; требование безопасности.
pub unsafe fn write_unaligned_value_at<T: Copy>(p: *mut u8, value: T) {
    // SAFETY: контракт функции — валидные выходные байты по указателю.
    unsafe {
        write_unaligned_value::<T>(p as Address, value);
    }
}

/// Читает little-endian значение по адресу (`ReadLittleEndianValue` в эталоне).
///
/// Вход: `p` — адрес входных байтов в little-endian порядке.
/// Выход: значение в нативном порядке цели.
/// Зависимости: [`LittleEndianValue::read_le_at`]. Побочные эффекты: нет.
///
/// # Safety
/// Адрес обязан быть валиден на size_of::<T>() байтов; требование безопасности.
pub unsafe fn read_little_endian_value<T: LittleEndianValue>(p: Address) -> T {
    // SAFETY: контракт функции — валидные входные байты по адресу.
    unsafe {
        T::read_le_at(p as *const u8)
    }
}

/// Записывает little-endian значение по адресу (`WriteLittleEndianValue` в эталоне).
///
/// Вход: `p` — адрес выходных байтов; `value`.
/// Выход: нет.
/// Зависимости: [`LittleEndianValue::write_le_at`]. Побочные эффекты: записывает байты.
///
/// # Safety
/// Адрес обязан быть валиден на size_of::<T>() байтов; требование безопасности.
pub unsafe fn write_little_endian_value<T: LittleEndianValue>(p: Address, value: T) {
    // SAFETY: контракт функции — валидные выходные байты по адресу.
    unsafe {
        T::write_le_at(p as *mut u8, value);
    }
}

#[cfg(test)]
mod tests {
    use super::super::memory::{
        memory, memory_at, read_little_endian_value, read_unaligned_value, read_unaligned_value_at,
        write_little_endian_value, write_unaligned_value, write_unaligned_value_at, LittleEndianValue,
    };

    /// POD-пара полей для проверки LE-записи структуры.
    #[derive(Debug, Clone, Copy, PartialEq, Eq)]
    #[repr(C)]
    struct Pair {
        /// Первое поле.
        a: u16,
        /// Второе поле.
        b: u16,
    }

    impl LittleEndianValue for Pair {}

    /// Проверяет доступ по адресу с выравниванием и без выравнивания.
    #[test]
    fn aligned_and_unaligned_access() {
        let mut value = 0u32;
        // SAFETY: адрес локальной переменной выровнен и жив на время вызова.
        unsafe {
            *memory::<u32>(std::ptr::addr_of_mut!(value) as usize) = 0x11223344;
            assert_eq!(*memory_at::<u32>(std::ptr::addr_of_mut!(value) as *mut u8), 0x11223344);
        }
        assert_eq!(value, 0x11223344);
        let mut buf = [0u8, 0, 0, 0, 0];
        // SAFETY: запись u32 со смещением 1 внутри буфера из 5 байтов.
        unsafe {
            write_unaligned_value(buf.as_mut_ptr().add(1) as usize, 0xdead_beefu32);
            assert_eq!(read_unaligned_value::<u32>(buf.as_ptr().add(1) as usize), 0xdead_beef);
            assert_eq!(read_unaligned_value_at::<u32>(buf.as_ptr().add(1)), 0xdead_beef);
            write_unaligned_value_at(buf.as_mut_ptr().add(1), 0xdead_beefu32);
        }
    }

    /// Проверяет little-endian чтение и запись независимо от порядка байтов цели.
    #[test]
    fn little_endian_values() {
        let bytes32 = [0x78u8, 0x56, 0x34, 0x12];
        // SAFETY: чтение 4 байтов внутри массива.
        unsafe {
            assert_eq!(read_little_endian_value::<u32>(bytes32.as_ptr() as usize), 0x1234_5678);
        }
        let mut out = [0u8; 8];
        // SAFETY: запись 8 байтов внутри массива.
        unsafe {
            write_little_endian_value(out.as_mut_ptr() as usize, 0x0102_0304_0506_0708u64);
        }
        assert_eq!(out, [0x08, 0x07, 0x06, 0x05, 0x04, 0x03, 0x02, 0x01]);
        let mut pair_bytes = [0u8; 4];
        // SAFETY: запись структуры из 4 байтов внутри массива.
        unsafe {
            write_little_endian_value(pair_bytes.as_mut_ptr() as usize, Pair { a: 0x1122, b: 0x3344 });
            assert_eq!(read_little_endian_value::<Pair>(pair_bytes.as_ptr() as usize), Pair { a: 0x1122, b: 0x3344 });
        }
        assert_eq!(pair_bytes, [0x22, 0x11, 0x44, 0x33]);
    }
}
