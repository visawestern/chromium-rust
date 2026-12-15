//! Порт `Foreign` и `TrustedForeign` из `v8/src/objects/foreign.h` и
//! `foreign-inl.h` эталона R0 для 64-битной цели.
//!
//! Соответствие имён: слот `foreign_address_` → [`foreign_address_slot_word`]/
//! [`set_foreign_address_slot_word`] и [`foreign_address_unchecked_slot_word`]
//! (сырое слово слота: разрешение через таблицу внешних указателей
//! песочницы с isolate — слой sandbox, здесь не выдумывается),
//! `GetTag()` → [`get_tag`] (ветка без песочницы оригинала возвращает
//! null-тег), TrustedForeign → [`trusted_foreign_address`]/
//! [`set_trusted_foreign_address`] plain невыровненным доступом.
//! Раскладка обоих: map-слово @0, адресное слово @8, размер 16;
//! Foreign имеет фиксированный instance_type 0xcc в заголовке эталона.

use super::tagged::{Foreign, Tagged, TrustedForeign, K_HEAP_OBJECT_TAG};

/// Смещение foreign_address_ в Foreign.
pub const K_FOREIGN_ADDRESS_OFFSET: usize = 8;
/// Размер объекта Foreign в байтах.
pub const K_FOREIGN_SIZE: usize = 16;
/// Смещение foreign_address_ в TrustedForeign.
pub const K_TRUSTED_FOREIGN_ADDRESS_OFFSET: usize = 8;
/// Размер объекта TrustedForeign в байтах.
pub const K_TRUSTED_FOREIGN_SIZE: usize = 16;
/// Фиксированный instance type Foreign (V8_IT_FIXED_VALUE(0xcc)).
pub const K_FOREIGN_TYPE: u16 = 0xcc;
/// Нулевой тег внешнего указателя (kExternalPointerNullTag в эталоне).
pub const K_EXTERNAL_POINTER_NULL_TAG: u16 = 0;

/// Адрес foreign объекта без тега.
///
/// Вход: `foreign`. Выход: адрес в куче. Зависимости: нет. Побочные эффекты: нет.
const fn foreign_address_of(foreign: Tagged<Foreign>) -> usize {
    foreign.ptr().wrapping_sub(K_HEAP_OBJECT_TAG)
}

/// Адрес trusted foreign объекта без тега.
///
/// Вход: `foreign`. Выход: адрес в куче. Зависимости: нет. Побочные эффекты: нет.
const fn trusted_address_of(foreign: Tagged<TrustedForeign>) -> usize {
    foreign.ptr().wrapping_sub(K_HEAP_OBJECT_TAG)
}

/// Читает сырое слово слота foreign_address_ без разрешения таблицей.
///
/// Вход: `foreign`. Выход: слово слота (в песочнице — закодированный хэндл).
/// Зависимости: нет. Побочные эффекты: нет.
///
/// # Safety
/// Объект обязан быть валидным Foreign; требование безопасности.
pub unsafe fn foreign_address_slot_word(foreign: Tagged<Foreign>) -> u64 {
    // SAFETY: контракт функции — валидный объект, слот на 8 байтов внутри.
    unsafe {
        std::ptr::read((foreign_address_of(foreign) + K_FOREIGN_ADDRESS_OFFSET) as *const u64)
    }
}

/// Записывает сырое слово слота foreign_address_ без таблицы.
///
/// Вход: `foreign`; `word`. Выход: нет.
/// Зависимости: нет. Побочные эффекты: записывает слот.
///
/// # Safety
/// Объект обязан быть валидным изменяемым Foreign; требование безопасности.
pub unsafe fn set_foreign_address_slot_word(foreign: Tagged<Foreign>, word: u64) {
    // SAFETY: контракт функции — валидный изменяемый объект.
    unsafe {
        std::ptr::write((foreign_address_of(foreign) + K_FOREIGN_ADDRESS_OFFSET) as *mut u64, word);
    }
}

/// Читает слово слота без проверки типа (foreign_address_unchecked оригинала
/// без разрешения таблицей песочницы: shared-ветка таблицы — слой sandbox).
///
/// Вход: `foreign`. Выход: слово слота.
/// Зависимости: [`foreign_address_slot_word`]. Побочные эффекты: нет.
///
/// # Safety
/// Объект обязан быть валидным Foreign; требование безопасности.
pub unsafe fn foreign_address_unchecked_slot_word(foreign: Tagged<Foreign>) -> u64 {
    // SAFETY: контракт функции — валидный объект.
    unsafe {
        foreign_address_slot_word(foreign)
    }
}

/// Тег внешнего указателя: ветка без песочницы оригинала всегда null-тег.
///
/// Вход: `_foreign`. Выход: K_EXTERNAL_POINTER_NULL_TAG.
/// Зависимости: нет. Побочные эффекты: нет.
pub const fn get_tag(_foreign: Tagged<Foreign>) -> u16 {
    K_EXTERNAL_POINTER_NULL_TAG
}

/// Читает адрес TrustedForeign невыровненным доступом (UnalignedValueMember).
///
/// Вход: `foreign`. Выход: адрес C-объекта.
/// Зависимости: нет. Побочные эффекты: нет.
///
/// # Safety
/// Объект обязан быть валидным TrustedForeign; требование безопасности.
pub unsafe fn trusted_foreign_address(foreign: Tagged<TrustedForeign>) -> u64 {
    // SAFETY: контракт функции — валидный объект, поле на 8 байтов внутри.
    unsafe {
        crate::base::memory::read_unaligned_value_at::<u64>(
            (trusted_address_of(foreign) + K_TRUSTED_FOREIGN_ADDRESS_OFFSET) as *const u8,
        )
    }
}

/// Записывает адрес TrustedForeign невыровненной записью.
///
/// Вход: `foreign`; `value`. Выход: нет.
/// Зависимости: нет. Побочные эффекты: записывает поле.
///
/// # Safety
/// Объект обязан быть валидным изменяемым TrustedForeign; требование безопасности.
pub unsafe fn set_trusted_foreign_address(foreign: Tagged<TrustedForeign>, value: u64) {
    // SAFETY: контракт функции — валидный изменяемый объект.
    unsafe {
        crate::base::memory::write_unaligned_value_at::<u64>(
            (trusted_address_of(foreign) + K_TRUSTED_FOREIGN_ADDRESS_OFFSET) as *mut u8,
            value,
        );
    }
}

#[cfg(test)]
mod tests {
    use super::super::foreign::*;
    use super::super::tagged::{Foreign, Tagged, TrustedForeign};

    /// Выровненный буфер foreign объекта на 16 байтов.
    #[repr(align(8))]
    struct ForeignBuffer([u8; 16]);

    /// Проверяет сырой слот Foreign и plain-адрес TrustedForeign.
    #[test]
    fn foreign_slot_and_trusted_address() {
        assert_eq!(K_FOREIGN_ADDRESS_OFFSET, 8);
        assert_eq!(K_FOREIGN_SIZE, 16);
        assert_eq!(K_TRUSTED_FOREIGN_ADDRESS_OFFSET, 8);
        assert_eq!(K_EXTERNAL_POINTER_NULL_TAG, 0);
        let mut buf = ForeignBuffer([0u8; 16]);
        let base = std::ptr::addr_of_mut!(buf.0) as usize;
        let foreign = Tagged::<Foreign>::from_heap_address(base);
        let mut trusted_buf = ForeignBuffer([0u8; 16]);
        let trusted_base = std::ptr::addr_of_mut!(trusted_buf.0) as usize;
        let trusted = Tagged::<TrustedForeign>::from_heap_address(trusted_base);
        // SAFETY: объекты внутри валидных выровненных буферов.
        unsafe {
            set_foreign_address_slot_word(foreign, 0x00c0_ffee_1234);
            assert_eq!(foreign_address_slot_word(foreign), 0x00c0_ffee_1234);
            assert_eq!(foreign_address_unchecked_slot_word(foreign), 0x00c0_ffee_1234);
            assert_eq!(std::ptr::read((base + 8) as *const u64), 0x00c0_ffee_1234);
            assert_eq!(get_tag(foreign), K_EXTERNAL_POINTER_NULL_TAG);
            set_foreign_address_slot_word(foreign, 0);
            assert_eq!(foreign_address_slot_word(foreign), 0);
            set_trusted_foreign_address(trusted, 0xbeef_5678);
            assert_eq!(trusted_foreign_address(trusted), 0xbeef_5678);
            assert_eq!(std::ptr::read((trusted_base + 8) as *const u64), 0xbeef_5678);
        }
    }
}
