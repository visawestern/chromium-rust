//! `FixedDoubleArray::New` обеих форм (fixed-primitive-array-inl.h)
//! эталона R0 поверх fixed_double_array порта.
//!
//! Вход: длина вызывающего слоя и колбэк значений элементов.
//! Выход: маршрут пустого массива/аллокации и заполненный массив.
//! Зависимости: [`super::fixed_double_array`].
//! Побочные эффекты: записывает элементы предоставленного массива;
//! паника сверх kMaxLength (fatal оригинала).
//! Безопасности: unsafe функция заполнения требует валидный массив.


use super::fixed_double_array::{set, size_for, K_MAX_LENGTH};
use super::tagged::{FixedDoubleArray, Tagged};

/// Маршрут FixedDoubleArray::New.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum FixedDoubleArrayRoute {
    /// Нулевая длина: канонический пустой FixedArray корней.
    EmptyFixedArray,
    /// Аллокация фабрикой с размером заголовка и элементов.
    Allocate {
        /// Размер в байтах.
        size: i32,
    },
}

/// New: длина сверх kMaxLength фатальна (assert), нулевая даёт пустой массив,
/// иначе аллокацию SizeFor.
pub fn new_fixed_double_array_route_of(length: u32) -> FixedDoubleArrayRoute {
    assert!(length <= K_MAX_LENGTH, "FixedDoubleArray::New: недопустимый размер {length}");
    if length == 0 {
        FixedDoubleArrayRoute::EmptyFixedArray
    } else {
        FixedDoubleArrayRoute::Allocate {
            size: size_for(length as i32),
        }
    }
}

/// Новый HeapNumber-массив с инициализацией элементов колбэком:
/// последовательная запись set для i из 0..length.
///
/// Вход: `array`; `length`; `elements_callback`.
/// Выход: нет.
/// Зависимости: [`set`].
/// Побочные эффекты: записывает элементы массива.
///
/// # Safety
/// Массив обязан быть валидным FixedDoubleArray ёмкости не меньше length;
/// требование безопасности.
pub unsafe fn fill_fixed_double_array_of<C: FnMut(u32) -> f64>(
    array: Tagged<FixedDoubleArray>,
    length: u32,
    elements_callback: &mut C,
) {
    // SAFETY: контракт функции — валидный массив достаточной длины.
    unsafe {
        for i in 0..length {
            set(array, i, elements_callback(i));
        }
    }
}

#[cfg(test)]
mod tests {
    use super::super::fixed_double_array::{get_scalar, size_for, K_MAX_LENGTH};
    use super::super::fixed_double_array_new::*;
    use super::super::tagged::{FixedDoubleArray, Tagged};

    /// Буфер FixedDoubleArray на 40 байт (заголовок 16 + 3 double).
    #[repr(align(8))]
    struct DoubleArrayBuffer([u8; 40]);

    /// Проверяет маршрут New по длине.
    #[test]
    fn new_route() {
        assert_eq!(new_fixed_double_array_route_of(0), FixedDoubleArrayRoute::EmptyFixedArray);
        assert_eq!(
            new_fixed_double_array_route_of(3),
            FixedDoubleArrayRoute::Allocate { size: size_for(3) }
        );
        assert_eq!(
            new_fixed_double_array_route_of(K_MAX_LENGTH),
            FixedDoubleArrayRoute::Allocate { size: size_for(K_MAX_LENGTH as i32) }
        );
    }

    /// Проверяет фатальную панику длины сверх kMaxLength.
    #[test]
    #[should_panic]
    fn over_max_panics() {
        let _ = new_fixed_double_array_route_of(K_MAX_LENGTH + 1);
    }

    /// Проверяет заполнение массива значениями колбэка.
    #[test]
    fn fill_with_callback() {
        let mut buf = DoubleArrayBuffer([0u8; 40]);
        // SAFETY: объект внутри валидного буфера теста.
        unsafe {
            let array = Tagged::<FixedDoubleArray>::from_heap_address(std::ptr::addr_of_mut!(buf.0) as usize);
            // Длина в заголовке нужна для границ записи.
            std::ptr::write((std::ptr::addr_of_mut!(buf.0) as usize + 8) as *mut u32, 3);
            let mut callback = |i: u32| i as f64 + 0.5;
            fill_fixed_double_array_of(array, 3, &mut callback);
            assert_eq!(get_scalar(array, 0), 0.5);
            assert_eq!(get_scalar(array, 1), 1.5);
            assert_eq!(get_scalar(array, 2), 2.5);
            // NaN канонизируется.
            let mut nan_callback = |_i: u32| f64::NAN;
            fill_fixed_double_array_of(array, 1, &mut nan_callback);
            assert!(get_scalar(array, 0).is_nan());
        }
    }
}
