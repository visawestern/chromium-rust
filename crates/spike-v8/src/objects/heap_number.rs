//! Порт `HeapNumber` из `v8/src/objects/heap-number.h` и
//! `heap-number-inl.h` эталона R0 для 64-битной цели, плюс чтение
//! объединения Number (Union<Smi, HeapNumber> из globals.h).
//!
//! Соответствие имён: `value()`/`set_value` → [`value`]/[`set_value`],
//! `value_as_bits()`/`set_value_as_bits` → [`value_as_bits`]/
//! [`set_value_as_bits`], `is_the_hole()` → [`is_the_hole`] (биты
//! kHoleNanInt64), константы масок → `K_SIGN_MASK` и др. Раскладка:
//! map-слово @0, UnalignedDoubleMember value_ @8, размер 16. Чтение
//! объединения [`number_as_f64`] выбирает ветку по тегу Smi.

use super::fixed_double_array::K_HOLE_NAN_INT64;
use super::tagged::{HeapNumber, Number, Object, Tagged, K_HEAP_OBJECT_TAG};

/// Смещение value_ в HeapNumber.
pub const K_HEAP_NUMBER_VALUE_OFFSET: usize = 8;
/// Размер объекта HeapNumber в байтах.
pub const K_HEAP_NUMBER_SIZE: usize = 16;
/// Маска знака double в верхнем слове (kSignMask эталона).
pub const K_SIGN_MASK: u32 = 0x8000_0000;
/// Маска экспоненты double (kExponentMask эталона).
pub const K_EXPONENT_MASK: u32 = 0x7ff0_0000;
/// Маска мантиссы верхнего слова (kMantissaMask эталона).
pub const K_MANTISSA_MASK: u32 = 0xf_ffff;
/// Число битов мантиссы double.
pub const K_MANTISSA_BITS: u32 = 52;
/// Число битов экспоненты double.
pub const K_EXPONENT_BITS: u32 = 11;
/// Смещение экспоненты double.
pub const K_EXPONENT_BIAS: i32 = 1023;
/// Сдвиг экспоненты в верхнем слове.
pub const K_EXPONENT_SHIFT: u32 = 20;
/// Экспонента Inf/NaN без bias ((kExponentMask >> shift) - bias).
pub const K_INFINITY_OR_NAN_EXPONENT: i32 = 1024;
/// Биты элемента-дыры double (kHoleNanInt64 вне MIPS).
pub const K_HOLE_NAN: u64 = K_HOLE_NAN_INT64;

/// Адрес объекта без тега.
///
/// Вход: `number`. Выход: адрес в куче. Зависимости: нет. Побочные эффекты: нет.
const fn number_address(number: Tagged<HeapNumber>) -> usize {
    number.ptr().wrapping_sub(K_HEAP_OBJECT_TAG)
}

/// Адрес поля value_.
///
/// Вход: `number`. Выход: адрес поля. Зависимости: [`number_address`]. Побочные эффекты: нет.
const fn value_address(number: Tagged<HeapNumber>) -> usize {
    number_address(number) + K_HEAP_NUMBER_VALUE_OFFSET
}

/// Читает значение HeapNumber невыровненным чтением (value() эталона).
///
/// Вход: `number`. Выход: значение double.
/// Зависимости: нет. Побочные эффекты: нет.
///
/// # Safety
/// Объект обязан быть валидным HeapNumber; требование безопасности.
pub unsafe fn value(number: Tagged<HeapNumber>) -> f64 {
    // SAFETY: контракт функции — валидный объект, поле на 8 байтов внутри.
    unsafe {
        crate::base::memory::read_unaligned_value_at::<f64>(value_address(number) as *const u8)
    }
}

/// Записывает значение HeapNumber невыровненной записью.
///
/// Вход: `number`; `new_value`. Выход: нет.
/// Зависимости: нет. Побочные эффекты: записывает 8 байтов поля.
///
/// # Safety
/// Объект обязан быть валидным изменяемым HeapNumber; требование безопасности.
pub unsafe fn set_value(number: Tagged<HeapNumber>, new_value: f64) {
    // SAFETY: контракт функции — валидный изменяемый объект.
    unsafe {
        crate::base::memory::write_unaligned_value_at::<f64>(value_address(number) as *mut u8, new_value);
    }
}

/// Читает биты значения HeapNumber (value_as_bits() эталона).
///
/// Вход: `number`. Выход: биты double.
/// Зависимости: [`value`]-адресация. Побочные эффекты: нет.
///
/// # Safety
/// Объект обязан быть валидным HeapNumber; требование безопасности.
pub unsafe fn value_as_bits(number: Tagged<HeapNumber>) -> u64 {
    // SAFETY: контракт функции — валидный объект, поле на 8 байтов внутри.
    unsafe {
        crate::base::memory::read_unaligned_value_at::<u64>(value_address(number) as *const u8)
    }
}

/// Записывает биты значения HeapNumber.
///
/// Вход: `number`; `bits`. Выход: нет.
/// Зависимости: нет. Побочные эффекты: записывает 8 байтов поля.
///
/// # Safety
/// Объект обязан быть валидным изменяемым HeapNumber; требование безопасности.
pub unsafe fn set_value_as_bits(number: Tagged<HeapNumber>, bits: u64) {
    // SAFETY: контракт функции — валидный изменяемый объект.
    unsafe {
        crate::base::memory::write_unaligned_value_at::<u64>(value_address(number) as *mut u8, bits);
    }
}

/// Содержит ли HeapNumber биты дыры (is_the_hole эталона).
///
/// Вход: `number`. Выход: сравнение битов с K_HOLE_NAN_INT64.
/// Зависимости: [`value_as_bits`]. Побочные эффекты: нет.
///
/// # Safety
/// Объект обязан быть валидным HeapNumber; требование безопасности.
pub unsafe fn is_the_hole(number: Tagged<HeapNumber>) -> bool {
    // SAFETY: контракт функции — валидный объект.
    unsafe {
        value_as_bits(number) == K_HOLE_NAN_INT64
    }
}

/// Читает значение объединения Number как f64 по тегу Smi.
///
/// Вход: `number`. Выход: Smi как f64 или значение HeapNumber.
/// Зависимости: [`value`]. Побочные эффекты: нет.
///
/// # Safety
/// Значение обязано быть валидным Number (Smi или HeapNumber); требование безопасности.
pub unsafe fn number_as_f64(number: Tagged<Number>) -> f64 {
    // SAFETY: контракт функции — валидное Number по тегу ветки.
    unsafe {
        let object: Tagged<Object> = number.unchecked_cast();
        if object.is_smi() {
            f64::from(object.unchecked_cast::<super::tagged::Smi>().value())
        } else {
            value(number.unchecked_cast())
        }
    }
}

#[cfg(test)]
mod tests {
    use super::super::heap_number::*;
    use super::super::smi::from_int;
    use super::super::tagged::{HeapNumber, Number, Tagged};

    /// Выровненный буфер heap number на 16 байтов.
    #[repr(align(8))]
    struct NumberBuffer([u8; 16]);

    /// Проверяет значение HeapNumber, биты, дыру и Number-объединение.
    #[test]
    fn heap_number_value_and_union() {
        assert_eq!(K_HEAP_NUMBER_VALUE_OFFSET, 8);
        assert_eq!(K_HEAP_NUMBER_SIZE, 16);
        assert_eq!(K_SIGN_MASK, 0x8000_0000);
        assert_eq!(K_EXPONENT_MASK, 0x7ff0_0000);
        assert_eq!(K_MANTISSA_MASK, 0xf_ffff);
        assert_eq!(K_MANTISSA_BITS, 52);
        assert_eq!(K_EXPONENT_BITS, 11);
        assert_eq!(K_EXPONENT_BIAS, 1023);
        assert_eq!(K_EXPONENT_SHIFT, 20);
        assert_eq!(K_INFINITY_OR_NAN_EXPONENT, 1024);
        let mut buf = NumberBuffer([0u8; 16]);
        let base = std::ptr::addr_of_mut!(buf.0) as usize;
        let number = Tagged::<HeapNumber>::from_heap_address(base);
        // SAFETY: объект внутри валидного выровненного буфера.
        unsafe {
            set_value(number, 3.25);
            assert_eq!(value(number), 3.25);
            assert_eq!(value_as_bits(number), 3.25f64.to_bits());
            assert_eq!(std::ptr::read((base + 8) as *const u64), 3.25f64.to_bits());
            set_value_as_bits(number, (-0.5f64).to_bits());
            assert_eq!(value(number), -0.5);
            assert!(!is_the_hole(number));
            set_value_as_bits(number, K_HOLE_NAN_INT64);
            assert!(is_the_hole(number));
            set_value(number, 2.5);
            assert_eq!(number_as_f64(number.unchecked_cast()), 2.5);
            assert_eq!(number_as_f64(Tagged::<Number>::from_raw(from_int(-7).ptr())), -7.0);
            assert_eq!(number_as_f64(Tagged::<Number>::from_raw(from_int(42).ptr())), 42.0);
        }
    }
}
