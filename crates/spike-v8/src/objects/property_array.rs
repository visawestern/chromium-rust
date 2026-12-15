//! Порт `PropertyArray` из `property-array.h`, `property-array-inl.h`
//! и `property-array.tq` эталона R0 для 64-битной цели.
//!
//! Раскладка (база HeapObject): length_and_hash (Smi) @8, элементы
//! Object с @16 (flexible array). Поле длины занимает 10 младших бит
//! Smi-значения (kMaxLength 1023), хеш — следующие 21 бит со сдвигом
//! 10 (kSmiValueSize 32 минус длина минус знаковый бит); нулевой хеш
//! — сентинел отсутствия. Доступы элементов в эталоне relaxed даже
//! для plain-вариантов, seq_cst-варианты — для shared-объектов без
//! барьеров: здесь seq_cst-операции без хука барьера, relaxed-запись
//! принимает режим и хук. CopyElements требует isolate/барьерной
//! политики копирования и относится к фабричному слою.


use super::smi::from_int;
use super::tagged::{HeapObject, Object, PropertyArray, Smi, Tagged, K_HEAP_OBJECT_TAG};
use super::tagged_field::{NoWriteBarrier, WriteBarrierHook, WriteBarrierMode};
use super::tagged_member::TaggedMember;
use crate::base::bit_field::BitField;

/// Смещение length_and_hash_ в PropertyArray.
pub const K_PA_LENGTH_AND_HASH_OFFSET: usize = 8;
/// Размер заголовка PropertyArray (OFFSET_OF_DATA_START в эталоне).
pub const K_PA_HEADER_SIZE: usize = 16;
/// Ширина поля длины в битах (kLengthFieldSize в эталоне).
pub const K_PA_LENGTH_FIELD_SIZE: u32 = 10;
/// Максимальная длина PropertyArray (LengthField::kMax).
pub const K_PA_MAX_LENGTH: u32 = (1 << 10) - 1;
/// Сдвиг поля хеша в length_and_hash.
pub const K_PA_HASH_SHIFT: u32 = 10;
/// Ширина поля хеша: kSmiValueSize (32) минус длина (10) минус знаковый бит.
pub const K_PA_HASH_SIZE: u32 = 21;
/// Сентинел отсутствия хеша (kNoHashSentinel в эталоне).
pub const K_PA_NO_HASH_SENTINEL: i32 = 0;

/// Поле длины в length_and_hash (сдвиг 0 размер 10).
pub type LengthField = BitField<u32, u32, 0, 10>;
/// Поле хеша в length_and_hash (сдвиг 10 размер 21).
pub type HashField = BitField<u32, u32, 10, 21>;

/// Адрес объекта PropertyArray без тега.
///
/// Вход: `array`. Выход: адрес в куче. Зависимости: нет. Побочные эффекты: нет.
const fn array_address(array: Tagged<PropertyArray>) -> usize {
    array.ptr().wrapping_sub(K_HEAP_OBJECT_TAG)
}

/// Ссылка на TaggedMember-слот по смещению.
///
/// Вход: `array`; `offset`. Выход: ссылка на член поля.
/// Зависимости: [`array_address`]. Побочные эффекты: нет.
///
/// # Safety
/// Смещение обязано указывать на валидный слот; требование безопасности.
unsafe fn member_at<'a, T>(array: Tagged<PropertyArray>, offset: usize) -> &'a TaggedMember<T> {
    // SAFETY: контракт помощника — валидный слот PropertyArray.
    unsafe {
        &*((array_address(array) + offset) as *const TaggedMember<T>)
    }
}

/// Ссылка на элементный слот с проверкой индекса против длины
/// (DCHECK_LT эталона как always-active проверка).
///
/// Вход: `array`; `index` меньше длины. Выход: ссылка на слот элемента.
/// Зависимости: [`member_at`], [`length_of`]. Побочные эффекты: паника вне длины.
///
/// # Safety
/// Объект обязан быть валидным PropertyArray; требование безопасности.
unsafe fn element_member<'a>(array: Tagged<PropertyArray>, index: u32) -> &'a TaggedMember<Object> {
    // SAFETY: контракт помощника — валидный PropertyArray.
    unsafe {
        assert!(index < length_of(array) as u32, "индекс элемента PropertyArray вне длины");
        member_at(array, K_PA_HEADER_SIZE + index as usize * 8)
    }
}

/// Читает length_and_hash_ как Smi int.
///
/// Вход: `array`. Выход: упакованное значение.
/// Зависимости: [`member_at`]. Побочные эффекты: нет.
///
/// # Safety
/// Объект обязан быть валидным PropertyArray; требование безопасности.
pub unsafe fn length_and_hash_of(array: Tagged<PropertyArray>) -> i32 {
    // SAFETY: контракт функции — валидный PropertyArray.
    unsafe {
        member_at::<Smi>(array, K_PA_LENGTH_AND_HASH_OFFSET).load().value()
    }
}

/// Читает length_and_hash_ с acquire.
///
/// Вход: `array`. Выход: упакованное значение.
/// Зависимости: [`member_at`]. Побочные эффекты: нет.
///
/// # Safety
/// Объект обязан быть валидным PropertyArray; требование безопасности.
pub unsafe fn length_and_hash_acquire(array: Tagged<PropertyArray>) -> i32 {
    // SAFETY: контракт функции — валидный PropertyArray.
    unsafe {
        member_at::<Smi>(array, K_PA_LENGTH_AND_HASH_OFFSET).acquire_load().value()
    }
}

/// Длина из поля LengthField (length() эталона).
///
/// Вход: `array`. Выход: длина в элементах.
/// Зависимости: [`length_and_hash_of`]. Побочные эффекты: нет.
///
/// # Safety
/// Объект обязан быть валидным PropertyArray; требование безопасности.
pub unsafe fn length_of(array: Tagged<PropertyArray>) -> i32 {
    // SAFETY: контракт функции — валидный PropertyArray.
    unsafe {
        LengthField::decode(length_and_hash_of(array) as u32) as i32
    }
}

/// Длина с acquire-загрузкой упакованного поля.
///
/// Вход: `array`. Выход: длина в элементах.
/// Зависимости: [`length_and_hash_acquire`]. Побочные эффекты: нет.
///
/// # Safety
/// Объект обязан быть валидным PropertyArray; требование безопасности.
pub unsafe fn length_acquire_of(array: Tagged<PropertyArray>) -> i32 {
    // SAFETY: контракт функции — валидный PropertyArray.
    unsafe {
        LengthField::decode(length_and_hash_acquire(array) as u32) as i32
    }
}

/// Инициализирует длину нового массива (initialize_length эталона:
/// поле валидируется, хеш сбрасывается записью всей длины).
///
/// Вход: `array`; `length` не больше 1023. Выход: нет.
/// Зависимости: [`member_at`]. Побочные эффекты: записывает слот; паника сверх поля.
///
/// # Safety
/// Объект обязан быть валидным изменяемым PropertyArray; требование безопасности.
pub unsafe fn initialize_length(array: Tagged<PropertyArray>, length: u32) {
    assert!(length <= K_PA_MAX_LENGTH, "длина PropertyArray вне поля длины");
    // SAFETY: контракт функции — валидный изменяемый PropertyArray.
    unsafe {
        member_at::<Smi>(array, K_PA_LENGTH_AND_HASH_OFFSET).store_no_write_barrier(from_int(length as i32));
    }
}

/// Хеш из поля HashField (Hash() эталона).
///
/// Вход: `array`. Выход: хеш или сентинел 0.
/// Зависимости: [`length_and_hash_of`]. Побочные эффекты: нет.
///
/// # Safety
/// Объект обязан быть валидным PropertyArray; требование безопасности.
pub unsafe fn hash_of(array: Tagged<PropertyArray>) -> i32 {
    // SAFETY: контракт функции — валидный PropertyArray.
    unsafe {
        HashField::decode(length_and_hash_of(array) as u32) as i32
    }
}

/// Записывает хеш с сохранением длины release-записью (SetHash эталона).
///
/// Вход: `array`; `hash`. Выход: нет.
/// Зависимости: [`length_and_hash_of`], [`member_at`]. Побочные эффекты: записывает слот.
///
/// # Safety
/// Объект обязан быть валидным изменяемым PropertyArray; требование безопасности.
pub unsafe fn set_hash(array: Tagged<PropertyArray>, hash: i32) {
    // SAFETY: контракт функции — валидный изменяемый PropertyArray.
    unsafe {
        let value = HashField::update(length_and_hash_of(array) as u32, hash as u32);
        member_at::<Smi>(array, K_PA_LENGTH_AND_HASH_OFFSET).release_store_no_write_barrier(from_int(value as i32));
    }
}

/// Relaxed-чтение элемента (plain get эталона тоже relaxed в inl).
///
/// Вход: `array`; `index` меньше длины. Выход: значение элемента.
/// Зависимости: [`element_member`]. Побочные эффекты: паника вне длины.
///
/// # Safety
/// Объект обязан быть валидным PropertyArray; требование безопасности.
pub unsafe fn get_relaxed(array: Tagged<PropertyArray>, index: u32) -> Tagged<Object> {
    // SAFETY: контракт функции — валидный PropertyArray.
    unsafe {
        element_member(array, index).relaxed_load()
    }
}

/// SeqCst-чтение элемента для shared-объектов.
///
/// Вход: `array`; `index` меньше длины. Выход: значение элемента.
/// Зависимости: [`element_member`]. Побочные эффекты: паника вне длины.
///
/// # Safety
/// Объект обязан быть валидным PropertyArray; требование безопасности.
pub unsafe fn get_seq_cst(array: Tagged<PropertyArray>, index: u32) -> Tagged<Object> {
    // SAFETY: контракт функции — валидный PropertyArray.
    unsafe {
        element_member(array, index).seq_cst_load()
    }
}

/// Relaxed-запись элемента с барьером (set с режимом эталона).
///
/// Вход: `array`; `index` меньше длины; `value`; `mode`; `barrier`. Выход: нет.
/// Зависимости: [`element_member`]. Побочные эффекты: записывает слот; паника вне длины.
///
/// # Safety
/// Объект обязан быть валидным PropertyArray; требование безопасности.
pub unsafe fn set_relaxed<B: WriteBarrierHook>(
    array: Tagged<PropertyArray>,
    index: u32,
    value: Tagged<Object>,
    mode: WriteBarrierMode,
    barrier: &mut B,
) {
    // SAFETY: контракт функции — валидный PropertyArray.
    unsafe {
        element_member(array, index)
            .relaxed_store_with_barrier(array.unchecked_cast::<HeapObject>(), value, mode, barrier);
    }
}

/// SeqCst-запись элемента shared-объекта без барьера (set SeqCstAccessTag эталона).
///
/// Вход: `array`; `index` меньше длины; `value`. Выход: нет.
/// Зависимости: [`element_member`]. Побочные эффекты: записывает слот; паника вне длины.
///
/// # Safety
/// Объект обязан быть валидным PropertyArray; требование безопасности.
pub unsafe fn set_seq_cst(array: Tagged<PropertyArray>, index: u32, value: Tagged<Object>) {
    // SAFETY: контракт функции — валидный PropertyArray.
    unsafe {
        element_member(array, index).seq_cst_store_no_write_barrier(value);
    }
}

/// SeqCst-обмен элемента с возвратом прежнего значения (Swap эталона).
///
/// Вход: `array`; `index` меньше длины; `value`. Выход: прежнее значение.
/// Зависимости: [`element_member`]. Побочные эффекты: записывает слот; паника вне длины.
///
/// # Safety
/// Объект обязан быть валидным PropertyArray; требование безопасности.
pub unsafe fn swap_seq_cst(array: Tagged<PropertyArray>, index: u32, value: Tagged<Object>) -> Tagged<Object> {
    // SAFETY: контракт функции — валидный PropertyArray.
    unsafe {
        element_member(array, index).seq_cst_swap(
            array.unchecked_cast::<HeapObject>(),
            value,
            WriteBarrierMode::SkipWriteBarrier,
            &mut NoWriteBarrier,
        )
    }
}

/// SeqCst-сравнение с обменом элемента (CompareAndSwap эталона).
///
/// Вход: `array`; `index` меньше длины; `expected`; `value`. Выход: прежнее фактическое значение.
/// Зависимости: [`element_member`]. Побочные эффекты: записывает слот при совпадении; паника вне длины.
///
/// # Safety
/// Объект обязан быть валидным PropertyArray; требование безопасности.
pub unsafe fn compare_and_swap_seq_cst(
    array: Tagged<PropertyArray>,
    index: u32,
    expected: Tagged<Object>,
    value: Tagged<Object>,
) -> Tagged<Object> {
    // SAFETY: контракт функции — валидный PropertyArray.
    unsafe {
        element_member(array, index).seq_cst_compare_and_swap(
            array.unchecked_cast::<HeapObject>(),
            expected,
            value,
            WriteBarrierMode::SkipWriteBarrier,
            &mut NoWriteBarrier,
        )
    }
}

/// Размер объекта для заданной длины (SizeFor эталона).
///
/// Вход: `length` неотрицательная. Выход: размер в байтах.
/// Зависимости: нет. Побочные эффекты: паника при отрицательной длине.
pub const fn size_for_length(length: i32) -> i32 {
    assert!(length >= 0, "длина PropertyArray отрицательна");
    K_PA_HEADER_SIZE as i32 + length * 8
}

/// Смещение элемента в байтах от начала объекта (OffsetOfElementAt эталона).
///
/// Вход: `index` неотрицательный. Выход: смещение. Зависимости: нет. Побочные эффекты: паника при отрицательном индексе.
pub const fn offset_of_element_at(index: i32) -> i32 {
    size_for_length(index)
}

/// Индекс элемента по смещению в словах (OffsetInWordsToIndex эталона).
///
/// Вход: `offset_in_words`. Выход: индекс элемента. Зависимости: нет. Побочные эффекты: нет.
pub const fn offset_in_words_to_index(offset_in_words: i32) -> i32 {
    offset_in_words - (K_PA_HEADER_SIZE / 8) as i32
}

#[cfg(test)]
mod tests {
    use super::super::property_array::*;
    use super::super::tagged::{Object, PropertyArray, Tagged};
    use super::super::tagged_field::{NoWriteBarrier, RecordingBarrier, WriteBarrierMode};

    /// Буфер PropertyArray: заголовок 16 + 4 слота по 8 байт.
    #[repr(align(8))]
    struct Buffer([u8; 48]);

    /// Проверяет длину/хеш и элементные доступы PropertyArray.
    #[test]
    fn property_array_length_hash_and_elements() {
        assert_eq!(K_PA_LENGTH_AND_HASH_OFFSET, 8);
        assert_eq!(K_PA_HEADER_SIZE, 16);
        assert_eq!(K_PA_LENGTH_FIELD_SIZE, 10);
        assert_eq!(K_PA_MAX_LENGTH, 1023);
        assert_eq!(K_PA_HASH_SHIFT, 10);
        assert_eq!(K_PA_HASH_SIZE, 21);
        assert_eq!(K_PA_NO_HASH_SENTINEL, 0);
        assert_eq!(size_for_length(4), 48);
        assert_eq!(offset_of_element_at(2), 32);
        assert_eq!(offset_in_words_to_index(5), 3);
        let mut buf = Buffer([0u8; 48]);
        let array = Tagged::<PropertyArray>::from_heap_address(std::ptr::addr_of_mut!(buf.0) as usize);
        let mut barrier = RecordingBarrier::default();
        // SAFETY: объект внутри валидного выровненного буфера.
        unsafe {
            initialize_length(array, 4);
            assert_eq!(length_of(array), 4);
            assert_eq!(length_acquire_of(array), 4);
            assert_eq!(hash_of(array), 0);
            set_hash(array, 12345);
            assert_eq!(hash_of(array), 12345);
            assert_eq!(length_of(array), 4);
            assert_eq!(length_and_hash_of(array), 4 | (12345 << 10));
            let v0 = Tagged::<Object>::from_raw(0x1601);
            set_relaxed(array, 0, v0, WriteBarrierMode::UpdateWriteBarrier, &mut barrier);
            assert_eq!(barrier.calls, 1);
            assert_eq!(get_relaxed(array, 0), v0);
            let v1 = Tagged::<Object>::from_raw(0x1602);
            set_seq_cst(array, 1, v1);
            assert_eq!(get_seq_cst(array, 1), v1);
            let v2 = Tagged::<Object>::from_raw(0x1603);
            assert_eq!(swap_seq_cst(array, 1, v2), v1);
            assert_eq!(get_seq_cst(array, 1), v2);
            assert_eq!(compare_and_swap_seq_cst(array, 1, v1, v0), v2);
            assert_eq!(get_seq_cst(array, 1), v2);
            assert_eq!(compare_and_swap_seq_cst(array, 1, v2, v0), v2);
            assert_eq!(get_seq_cst(array, 1), v0);
            let _unused = NoWriteBarrier;
        }
    }

    /// Проверяет панику initialize_length сверх длины поля (валидность эталона).
    #[test]
    #[should_panic]
    fn initialize_length_too_large_panics() {
        let mut buf = Buffer([0u8; 48]);
        let array = Tagged::<PropertyArray>::from_heap_address(std::ptr::addr_of_mut!(buf.0) as usize);
        // SAFETY: объект валиден; паника ожидаема по валидности поля длины.
        unsafe {
            initialize_length(array, 1024);
        }
    }
}
