//! `FactoryBase::NewFixedArrayWithFiller` и маршруты
//! `TrustedFixedArray::New`/`ProtectedFixedArray::New` (factory-base.cc)
//! эталона R0 поверх fixed_array_base порта.
//!
//! Вход: предоставленные слова массива, слово карты, длина и filler
//! вызывающего слоя, режим барьера.
//! Выход: инициализированный заголовок (карта без барьера, длина,
//! обнулённый padding) и filler-элементы; маршрут вспомогательных массивов.
//! Зависимости: [`super::fixed_array_base`].
//! Побочные эффекты: записывает слова массива; паника при нулевой длине.
//! Безопасности: unsafe функция инициализации требует валидный массив.


use super::fixed_array_base::{set_length, K_FIXED_ARRAY_HEADER_SIZE, K_FIXED_ARRAY_PADDING_OFFSET};
use super::tagged::{FixedArray, Map, Tagged, K_HEAP_OBJECT_TAG};
use super::tagged_field::{WriteBarrierHook, WriteBarrierMode};

/// Маршрут вспомогательных массивов: пустой корень или аллокация.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum AuxArrayRoute {
    /// Канонический пустой массив корней.
    Empty,
    /// Аллокация New вызывающего слоя.
    Allocate,
}

/// TrustedFixedArray::New: нулевая длина даёт пустой trusted массив.
pub const fn trusted_fixed_array_route_of(length: u32) -> AuxArrayRoute {
    if length == 0 {
        AuxArrayRoute::Empty
    } else {
        AuxArrayRoute::Allocate
    }
}

/// ProtectedFixedArray::New: нулевая длина даёт пустой protected массив.
pub const fn protected_fixed_array_route_of(length: u32) -> AuxArrayRoute {
    if length == 0 {
        AuxArrayRoute::Empty
    } else {
        AuxArrayRoute::Allocate
    }
}

/// NewFixedArrayWithFiller эталона без фабрики: карта после аллокации без
/// барьера, длина, обнуление optional padding (TAGGED_SIZE_8_BYTES) и
/// MemsetTagged filler-ом всех элементов.
///
/// Вход: `array`; `map_word`; `length`; `filler_word`; `mode`; `barrier`.
/// Выход: нет.
/// Зависимости: [`set_length`].
/// Побочные эффекты: записывает заголовок и элементы; паника при
/// нулевой длине (DCHECK_LT оригинала).
///
/// # Safety
/// Массив обязан быть валидным FixedArray ёмкости не меньше length;
/// требование безопасности.
pub unsafe fn initialize_fixed_array_with_filler_of<B: WriteBarrierHook>(
    array: Tagged<FixedArray>,
    map_word: Tagged<Map>,
    length: u32,
    filler_word: usize,
    _mode: WriteBarrierMode,
    _barrier: &mut B,
) {
    // SAFETY: контракт функции — валидный массив вызывающего.
    unsafe {
        assert!(length > 0, "NewFixedArrayWithFiller: длина положительна");
        let address = array.ptr().wrapping_sub(K_HEAP_OBJECT_TAG);
        std::ptr::write(address as *mut usize, map_word.ptr());
        set_length(array.unchecked_cast(), length);
        std::ptr::write((address + K_FIXED_ARRAY_PADDING_OFFSET) as *mut u32, 0);
        for i in 0..length as usize {
            std::ptr::write((address + K_FIXED_ARRAY_HEADER_SIZE + i * 8) as *mut usize, filler_word);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::super::fixed_array_base::{length, K_FIXED_ARRAY_HEADER_SIZE, K_FIXED_ARRAY_PADDING_OFFSET};
    use super::super::fixed_array_with_filler::*;
    use super::super::tagged::{FixedArray, Map, Tagged};
    use super::super::tagged_field::{NoWriteBarrier, WriteBarrierMode};

    /// Буфер FixedArray на 8 слов.
    #[repr(align(8))]
    struct ArrayBuffer([usize; 8]);

    /// Проверяет инициализацию заголовка и filler-полей.
    #[test]
    fn initialize_with_filler() {
        let mut buf = ArrayBuffer([0xFFusize; 8]);
        // SAFETY: массив внутри валидного буфера теста.
        unsafe {
            let array = Tagged::<FixedArray>::from_heap_address(std::ptr::addr_of_mut!(buf.0) as usize);
            let map = Tagged::<Map>::from_raw(0x1111);
            initialize_fixed_array_with_filler_of(array, map, 3, 0x4D01, WriteBarrierMode::SkipWriteBarrier, &mut NoWriteBarrier);
            assert_eq!(buf.0[0], 0x1111);
            assert_eq!(*length(array.unchecked_cast()).value(), 3);
            // Padding обнулён (старшие 32 бита слова 1 на little-endian).
            assert_eq!(K_FIXED_ARRAY_PADDING_OFFSET, 12);
            let padding = (buf.0[1] >> 32) as u32;
            assert_eq!(padding, 0);
            assert_eq!(*length(array.unchecked_cast()).value(), 3);
            // Элементы заполнены, далее буфер не тронут.
            let first = K_FIXED_ARRAY_HEADER_SIZE / 8;
            assert_eq!(&buf.0[first..first + 3], &[0x4D01, 0x4D01, 0x4D01]);
            assert_eq!(buf.0[first + 3], 0xFF);
        }
    }

    /// Проверяет панику нулевой длины (DCHECK_LT(0, length)).
    #[test]
    #[should_panic]
    fn zero_length_panics() {
        let mut buf = ArrayBuffer([0usize; 8]);
        // SAFETY: массив валиден; паника ожидаема.
        unsafe {
            let array = Tagged::<FixedArray>::from_heap_address(std::ptr::addr_of_mut!(buf.0) as usize);
            initialize_fixed_array_with_filler_of(array, Tagged::<Map>::from_raw(0x1111), 0, 0x4D01, WriteBarrierMode::SkipWriteBarrier, &mut NoWriteBarrier);
        }
    }

    /// Проверяет маршруты Trusted/ProtectedFixedArray::New.
    #[test]
    fn aux_array_routes() {
        assert_eq!(trusted_fixed_array_route_of(0), AuxArrayRoute::Empty);
        assert_eq!(trusted_fixed_array_route_of(2), AuxArrayRoute::Allocate);
        assert_eq!(protected_fixed_array_route_of(0), AuxArrayRoute::Empty);
        assert_eq!(protected_fixed_array_route_of(2), AuxArrayRoute::Allocate);
    }
}
