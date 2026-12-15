//! Порт `v8/src/objects/smi.h` эталона R0 для 64-битной схемы тегов
//! (`SmiTagging<8>`: 32-битное значение в старшей половине адреса).
//!
//! Формат: `[32-bit signed int][31 bits zero padding] 0`. Проверки
//! допустимости в порте всегда активны (в эталоне — DCHECK); нарушение
//! контракта вызывает панику. `LexicographicCompare` требует Isolate и в
//! этот слой не входит.

use super::tagged::{Address, Object, Smi, Tagged, K_SMI_TAG};

/// Сдвиг тега Smi на 64-битной цели равен 31 (`kSmiShiftSize`).
pub const K_SMI_SHIFT_SIZE: u32 = 31;
/// Размер значения Smi на 64-битной цели равен 32 (`kSmiValueSize`).
pub const K_SMI_VALUE_SIZE: u32 = 32;
/// Полный сдвиг значения: тег (1) плюс сдвиг тега (31).
pub const K_SMI_SHIFT_BITS: u32 = K_SMI_TAG_BITS + K_SMI_SHIFT_SIZE;

/// Биты тега Smi.
const K_SMI_TAG_BITS: u32 = 1;
/// Минимальное значение Smi (`kSmiMinValue` как int).
pub const K_SMI_MIN_VALUE: i32 = i32::MIN;
/// Максимальное значение Smi (`kSmiMaxValue` как int).
pub const K_SMI_MAX_VALUE: i32 = i32::MAX;

const _: () = assert!(std::mem::size_of::<Address>() == 8, "только 64-битная схема SmiTagging<8>");
const _: () = assert!(K_SMI_VALUE_SIZE + K_SMI_SHIFT_SIZE + K_SMI_TAG_BITS == 64);

/// Можно ли представить знаковое значение как Smi на 64-битной цели.
///
/// Вход: `value` — проверяемое значение.
/// Выход: true в диапазоне [i32::MIN, i32::MAX].
/// Зависимости: нет. Побочные эффекты: нет.
pub const fn is_valid_smi_i64(value: i64) -> bool {
    value >= K_SMI_MIN_VALUE as i64 && value <= K_SMI_MAX_VALUE as i64
}

/// Можно ли представить беззнаковое значение как Smi на 64-битной цели.
///
/// Вход: `value` — проверяемое значение.
/// Выход: true при `value <= i32::MAX`.
/// Зависимости: нет. Побочные эффекты: нет.
pub const fn is_valid_smi_u64(value: u64) -> bool {
    value <= K_SMI_MAX_VALUE as u64
}

/// Кодирует адрес-значение в Smi (`AddressToSmi` в эталоне).
///
/// Вход: `value` — значение, уже обязанное помещаться в Smi-диапазон.
/// Выход: адрес со сдвигом на 32 бита и тегом 0.
/// Зависимости: нет. Побочные эффекты: нет.
pub const fn address_to_smi(value: Address) -> Address {
    (value << K_SMI_SHIFT_BITS) | K_SMI_TAG
}

/// Кодирует int в Smi (`IntToSmi` в эталоне; знак расширяется в Address).
///
/// Вход: `value` — целое значение.
/// Выход: адрес Smi.
/// Зависимости: [`address_to_smi`]. Побочные эффекты: нет.
pub const fn int_to_smi(value: i32) -> Address {
    address_to_smi(value as i64 as Address)
}

/// Кодирует целое заданной ширины в Smi (`IntegralToSmi` в эталоне).
///
/// Вход: `value` — знаковое значение.
/// Выход: адрес Smi с битами значения как есть (без проверки диапазона;
/// для проверки используйте [`try_integral_to_smi_i64`]).
/// Зависимости: нет. Побочные эффекты: нет.
pub const fn integral_to_smi_i64(value: i64) -> Address {
    ((value as Address) << K_SMI_SHIFT_BITS) | K_SMI_TAG
}

/// Пробное кодирование знакового значения: None вне диапазона Smi.
///
/// Вход: `value` — проверяемое значение.
/// Выход: адрес Smi или None (`TryIntegralToSmi` в эталоне).
/// Зависимости: нет. Побочные эффекты: нет.
pub const fn try_integral_to_smi_i64(value: i64) -> Option<Address> {
    if is_valid_smi_i64(value) {
        Some(integral_to_smi_i64(value))
    } else {
        None
    }
}

/// Пробное кодирование беззнакового значения: None вне диапазона Smi.
///
/// Вход: `value` — проверяемое значение.
/// Выход: адрес Smi или None.
/// Зависимости: нет. Побочные эффекты: нет.
pub const fn try_integral_to_smi_u64(value: u64) -> Option<Address> {
    if is_valid_smi_u64(value) {
        Some(address_to_smi(value as Address))
    } else {
        None
    }
}

/// Декодирует адрес Smi в int (`SmiToInt`: сдвиг вниз и отброс старших бит).
///
/// Вход: `value` — адрес с тегом Smi.
/// Выход: знаковое значение Smi.
/// Зависимости: нет. Побочные эффекты: нет.
pub const fn smi_value(value: Address) -> i32 {
    ((value as i64) >> K_SMI_SHIFT_BITS) as i32
}

/// Создаёт Smi из int (`Smi::FromInt` в эталоне).
///
/// Вход: `value` — значение вне диапазона вызывает панику (строже DCHECK).
/// Выход: тегированный Smi.
/// Зависимости: [`int_to_smi`], [`Tagged::from_raw`]. Побочные эффекты: паника при недопустимом значении.
pub fn from_int(value: i32) -> Tagged<Smi> {
    assert!(is_valid_smi_i64(i64::from(value)), "значение вне диапазона Smi");
    Tagged::from_raw(int_to_smi(value))
}

/// Создаёт Smi из uint32 в диапазоне [0, kSmiMaxValue] (`Smi::FromUInt`).
///
/// Вход: `value` — значение вне диапазона вызывает панику.
/// Выход: тегированный Smi.
/// Зависимости: [`address_to_smi`]. Побочные эффекты: паника при недопустимом значении.
pub fn from_uint(value: u32) -> Tagged<Smi> {
    assert!(is_valid_smi_u64(u64::from(value)), "значение вне диапазона Smi");
    Tagged::from_raw(address_to_smi(value as Address))
}

/// Создаёт Smi из intptr (`Smi::FromIntptr` в эталоне).
///
/// Вход: `value` — значение вне диапазона вызывает панику.
/// Выход: тегированный Smi.
/// Зависимости: [`integral_to_smi_i64`]. Побочные эффекты: паника при недопустимом значении.
pub fn from_intptr(value: i64) -> Tagged<Smi> {
    assert!(is_valid_smi_i64(value), "значение вне диапазона Smi");
    Tagged::from_raw(integral_to_smi_i64(value))
}

/// Нулевой Smi (`Smi::zero` в эталоне).
///
/// Вход: нет.
/// Выход: Smi со значением 0 и адресом 0.
/// Зависимости: [`from_int`]. Побочные эффекты: нет.
pub const fn zero() -> Tagged<Smi> {
    Tagged::from_raw(K_SMI_TAG)
}

/// Преобразует Smi в int (`Smi::ToInt` в эталоне).
///
/// Вход: `object` — значение, обязанное быть Smi.
/// Выход: знаковое значение.
/// Зависимости: [`smi_value`]. Побочные эффекты: нет.
pub const fn to_int(object: Tagged<Object>) -> i32 {
    smi_value(object.ptr())
}

/// Преобразует положительный Smi в uint32 (`Smi::ToUInt` в эталоне).
///
/// Вход: `object` — значение, обязанное быть неотрицательным Smi;
/// отрицательное значение вызывает панику (в эталоне DCHECK_GE).
/// Выход: значение как u32.
/// Зависимости: [`to_int`]. Побочные эффекты: паника при отрицательном значении.
pub fn to_uint(object: Tagged<Object>) -> u32 {
    let value = to_int(object);
    assert!(value >= 0, "SmiToUInt требует неотрицательное значение");
    value as u32
}

/// Smi как неотрицательный: неположительные значения дают ноль
/// (`Smi::ToUint32Smi` в эталоне).
///
/// Вход: `smi` — исходный Smi.
/// Выход: нулевой или тот же положительный Smi.
/// Зависимости: [`from_int`]. Побочные эффекты: нет.
pub fn to_uint32_smi(smi: Tagged<Smi>) -> Tagged<Smi> {
    let value = smi.value();
    if value <= 0 {
        from_int(0)
    } else {
        from_int(value)
    }
}

/// Принудительно вписывает 31-битный паттерн в диапазон Smi, меняя не более
/// старшего бита (`Smi::From31BitPattern` в эталоне). На 64-битной схеме
/// сдвиг равен нулю и преобразование тождественно.
/// Вход: `value` — значение из диапазона [0, 2^31-1] по контракту эталона.
/// Выход: тегированный Smi.
/// Зависимости: [`from_int`]. Побочные эффекты: нет.
pub fn from31_bit_pattern(value: i32) -> Tagged<Smi> {
    let shift = 32 - K_SMI_VALUE_SIZE;
    from_int((value << shift) >> shift)
}

/// Обратное к [`from31_bit_pattern`]: восстанавливает паттерн маской
/// 0x7FFFFFFF (`Smi::To31BitPattern` в эталоне).
///
/// Вход: `object` — значение, обязанное быть Smi.
/// Выход: младшие 31 бит значения.
/// Зависимости: [`to_int`]. Побочные эффекты: нет.
pub const fn to31_bit_pattern(object: Tagged<Object>) -> u32 {
    (to_int(object) as u32) & 0x7fff_ffff
}

#[cfg(test)]
mod tests {
    use super::super::smi::*;
    use super::super::tagged::{Object, Tagged};

    /// Проверяет кодирование Smi на 64-битной схеме и обратное декодирование.
    #[test]
    fn smi_roundtrip() {
        assert_eq!(K_SMI_MIN_VALUE, i32::MIN);
        assert_eq!(K_SMI_MAX_VALUE, i32::MAX);
        assert_eq!(zero().ptr(), 0);
        assert_eq!(from_int(1).ptr(), 0x0000_0001_0000_0000);
        assert_eq!(from_int(-1).ptr(), 0xffff_ffff_0000_0000);
        // Векторы сверены с настоящим smi.h эталона, скомпилированным отдельно.
        assert_eq!(from_int(12345).ptr(), 0x0000_3039_0000_0000);
        assert_eq!(from_int(-12345).ptr(), 0xffff_cfc7_0000_0000);
        assert_eq!(from_int(i32::MAX).ptr(), 0x7fff_ffff_0000_0000);
        assert_eq!(from_int(i32::MIN).ptr(), 0x8000_0000_0000_0000);
        for value in [i32::MIN, -12345, -1, 0, 1, 12345, i32::MAX] {
            let smi = from_int(value);
            assert_eq!(smi.value(), value);
            assert_eq!(to_int(Tagged::<Object>::from_raw(smi.ptr())), value);
        }
        assert_eq!(to_uint32_smi(from_int(-5)).value(), 0);
        assert_eq!(to_uint32_smi(from_int(7)).value(), 7);
        assert_eq!(to_uint(from_int(5).into_object()), 5);
    }

    /// Проверяет допустимость, 31-битный паттерн и пробное преобразование.
    #[test]
    fn smi_validity_and_pattern() {
        assert!(is_valid_smi_i64(i64::from(i32::MIN)));
        assert!(!is_valid_smi_i64(i64::from(i32::MIN) - 1));
        assert!(is_valid_smi_u64(u64::from(u32::MAX / 2)));
        assert!(!is_valid_smi_u64(i32::MAX as u64 + 1));
        assert_eq!(to31_bit_pattern(from_int(-1).into_object()), 0x7fff_ffffu32);
        assert_eq!(to31_bit_pattern(from_int(i32::MIN).into_object()), 0);
        assert_eq!(from31_bit_pattern(i32::MAX).value(), i32::MAX);
        assert_eq!(try_integral_to_smi_i64(42), Some(from_int(42).ptr()));
        assert_eq!(try_integral_to_smi_i64(i64::from(i32::MAX) + 1), None);
        assert_eq!(try_integral_to_smi_u64(i32::MAX as u64 + 1), None);
        assert!(from_int(3).is_smi());
        assert!(!from_int(3).is_heap_object());
    }
}
