//! Порт `v8/src/objects/fixed-array-base.h` и `fixed-array-base-inl.h`
//! эталона R0: длина фиксированных массивов и предельные размеры.
//!
//! Соответствие имён: `FixedArrayBase` → функции над
//! `Tagged<FixedArrayBase>`, `length()`/`ulength()` → [`length`]/
//! [`ulength`], теговые варианты → [`length_relaxed`]/[`length_acquire`],
//! `set_length` → [`set_length`]/[`set_length_release`],
//! `GetMaxLengthForNewSpaceAllocation` →
//! [`get_max_length_for_new_space_allocation`]. Раскладка на 64-битной
//! цели (TAGGED_SIZE_8_BYTES): map-слово @0, length u32 @8, padding @12,
//! данные с @16. TrustedFixedArrayBase-зеркало требует слоя trusted/
//! песочницы и здесь не переносится; IsCowArray требует корней кучи.

use super::elements_kind::{elements_kind_to_shift_size, ElementsKind};
use super::heap_object::SafeHeapObjectSize;
use super::tagged::{FixedArrayBase, Tagged, K_HEAP_OBJECT_TAG};
use std::sync::atomic::{AtomicU32, Ordering};

/// Смещение length_ в фиксированном массиве (sizeof(HeapObject)).
pub const K_FIXED_ARRAY_LENGTH_OFFSET: usize = 8;
/// Смещение optional_padding_ после length_.
pub const K_FIXED_ARRAY_PADDING_OFFSET: usize = 12;
/// Размер заголовка фиксированного массива на 64-битной цели.
pub const K_FIXED_ARRAY_HEADER_SIZE: usize = 16;
/// Максимальная ёмкость фиксированных массивов (128M без lower-limits режима).
pub const K_MAX_FIXED_ARRAY_CAPACITY: u32 = 128 * 1024 * 1024;
/// Биты страницы V8 на целевой x64-платформе (build_config.h, ветка по умолчанию).
pub const K_PAGE_SIZE_BITS: u32 = 18;
/// Максимальный размер обычного объекта кучи (1 << (kPageSizeBits - 1)).
pub const K_MAX_REGULAR_HEAP_OBJECT_SIZE: i32 = 1 << (K_PAGE_SIZE_BITS - 1);
/// Максимальная длина базы в обычном размере (kMaxRegularLength).
pub const K_MAX_REGULAR_LENGTH: i32 =
    (K_MAX_REGULAR_HEAP_OBJECT_SIZE - K_FIXED_ARRAY_HEADER_SIZE as i32) / 8;

/// Адрес объекта массива без тега.
///
/// Вход: `arr`. Выход: адрес в куче. Зависимости: нет. Побочные эффекты: нет.
const fn array_address(arr: Tagged<FixedArrayBase>) -> usize {
    arr.ptr().wrapping_sub(K_HEAP_OBJECT_TAG)
}

/// Сырой указатель на поле length_.
///
/// Вход: `arr`. Выход: указатель на u32 длины.
/// Зависимости: [`array_address`]. Побочные эффекты: нет.
///
/// # Safety
/// Массив обязан быть валидным объектом на не менее 16 байтов; требование безопасности.
unsafe fn length_ptr(arr: Tagged<FixedArrayBase>) -> *mut u32 {
    (array_address(arr) + K_FIXED_ARRAY_LENGTH_OFFSET) as *mut u32
}

/// Атомарное представление поля length_.
///
/// Вход: `arr`. Выход: ссылка на AtomicU32 длины.
/// Зависимости: [`length_ptr`]. Побочные эффекты: нет.
///
/// # Safety
/// Массив обязан быть валидным объектом с выровненным полем длины; требование безопасности.
unsafe fn length_atomic<'a>(arr: Tagged<FixedArrayBase>) -> &'a AtomicU32 {
    // SAFETY: контракт помощника — валидное выровненное поле длины.
    unsafe {
        &*(length_ptr(arr) as *const AtomicU32)
    }
}

/// Обычная загрузка длины (length() без тега в эталоне).
///
/// Вход: `arr`. Выход: SafeHeapObjectSize длины.
/// Зависимости: [`length_ptr`]. Побочные эффекты: нет.
///
/// # Safety
/// Массив обязан быть валидным объектом; требование безопасности.
pub unsafe fn length(arr: Tagged<FixedArrayBase>) -> SafeHeapObjectSize {
    // SAFETY: контракт функции — валидный массив.
    unsafe {
        SafeHeapObjectSize::new(std::ptr::read(length_ptr(arr)))
    }
}

/// Беззнаковая длина (ulength() в эталоне тождественна length()).
///
/// Вход: `arr`. Выход: SafeHeapObjectSize длины.
/// Зависимости: [`length`]. Побочные эффекты: нет.
///
/// # Safety
/// Массив обязан быть валидным объектом; требование безопасности.
pub unsafe fn ulength(arr: Tagged<FixedArrayBase>) -> SafeHeapObjectSize {
    // SAFETY: контракт функции — валидный массив.
    unsafe {
        length(arr)
    }
}

/// Расслабленная загрузка длины (RelaxedLoadTag в эталоне).
///
/// Вход: `arr`. Выход: SafeHeapObjectSize длины.
/// Зависимости: [`length_atomic`]. Побочные эффекты: нет.
///
/// # Safety
/// Массив обязан быть валидным объектом; требование безопасности.
pub unsafe fn length_relaxed(arr: Tagged<FixedArrayBase>) -> SafeHeapObjectSize {
    // SAFETY: контракт функции — валидный массив.
    unsafe {
        SafeHeapObjectSize::new(length_atomic(arr).load(Ordering::Relaxed))
    }
}

/// Загрузка длины с acquire (AcquireLoadTag в эталоне).
///
/// Вход: `arr`. Выход: SafeHeapObjectSize длины.
/// Зависимости: [`length_atomic`]. Побочные эффекты: нет.
///
/// # Safety
/// Массив обязан быть валидным объектом; требование безопасности.
pub unsafe fn length_acquire(arr: Tagged<FixedArrayBase>) -> SafeHeapObjectSize {
    // SAFETY: контракт функции — валидный массив.
    unsafe {
        SafeHeapObjectSize::new(length_atomic(arr).load(Ordering::Acquire))
    }
}

/// Обычная запись длины.
///
/// Вход: `arr`; `value`. Выход: нет.
/// Зависимости: [`length_ptr`]. Побочные эффекты: записывает поле длины.
///
/// # Safety
/// Массив обязан быть валидным объектом; требование безопасности.
pub unsafe fn set_length(arr: Tagged<FixedArrayBase>, value: u32) {
    // SAFETY: контракт функции — валидный массив.
    unsafe {
        std::ptr::write(length_ptr(arr), value);
    }
}

/// Запись длины с release (ReleaseStoreTag в эталоне).
///
/// Вход: `arr`; `value`. Выход: нет.
/// Зависимости: [`length_atomic`]. Побочные эффекты: записывает поле длины.
///
/// # Safety
/// Массив обязан быть валидным объектом; требование безопасности.
pub unsafe fn set_length_release(arr: Tagged<FixedArrayBase>, value: u32) {
    // SAFETY: контракт функции — валидный массив.
    unsafe {
        length_atomic(arr).store(value, Ordering::Release);
    }
}

/// Максимальная длина для аллокации в new space по виду элементов.
///
/// Вход: `kind`. Выход: (max_regular - header) >> shift(kind); для
/// WasmArray/NoElements сдвиг недостижим паникой, как в эталоне.
/// Зависимости: [`elements_kind_to_shift_size`]. Побочные эффекты: нет.
pub fn get_max_length_for_new_space_allocation(kind: ElementsKind) -> i32 {
    (K_MAX_REGULAR_HEAP_OBJECT_SIZE - K_FIXED_ARRAY_HEADER_SIZE as i32)
        >> elements_kind_to_shift_size(kind)
}

#[cfg(test)]
mod tests {
    use super::super::elements_kind::ElementsKind;
    use super::super::fixed_array_base::*;
    use super::super::heap_object::SafeHeapObjectSize;
    use super::super::tagged::{FixedArrayBase, Tagged};

    /// Выровненный буфер фиксированного массива на 48 байтов.
    #[repr(align(8))]
    struct ArrayBuffer([u8; 48]);

    /// Проверяет константы раскладки базы и доступы к длине всеми порядками.
    #[test]
    fn base_layout_and_length_orders() {
        assert_eq!(K_FIXED_ARRAY_LENGTH_OFFSET, 8);
        assert_eq!(K_FIXED_ARRAY_PADDING_OFFSET, 12);
        assert_eq!(K_FIXED_ARRAY_HEADER_SIZE, 16);
        assert_eq!(K_MAX_FIXED_ARRAY_CAPACITY, 128 * 1024 * 1024);
        assert_eq!(K_MAX_REGULAR_HEAP_OBJECT_SIZE, 131_072);
        assert_eq!(K_MAX_REGULAR_LENGTH, 16_382);
        let mut buf = ArrayBuffer([0u8; 48]);
        let arr = Tagged::<FixedArrayBase>::from_heap_address(std::ptr::addr_of_mut!(buf.0) as usize);
        // SAFETY: массив внутри валидного выровненного буфера.
        unsafe {
            set_length(arr, 3);
            assert_eq!(length(arr), SafeHeapObjectSize::new(3));
            assert_eq!(ulength(arr), SafeHeapObjectSize::new(3));
            assert_eq!(length_relaxed(arr), SafeHeapObjectSize::new(3));
            assert_eq!(length_acquire(arr), SafeHeapObjectSize::new(3));
            set_length_release(arr, 4);
            assert_eq!(length(arr), SafeHeapObjectSize::new(4));
            assert_eq!(get_max_length_for_new_space_allocation(ElementsKind::PackedElements), 16_382);
            assert_eq!(get_max_length_for_new_space_allocation(ElementsKind::Uint8Elements), 131_056);
            assert_eq!(get_max_length_for_new_space_allocation(ElementsKind::Uint32Elements), 32_764);
        }
    }
}
