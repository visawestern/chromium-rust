//! Порт `BytecodeArray` и `BytecodeWrapper` из `bytecode-array.h`,
//! `bytecode-array-inl.h` и `bytecode-array.tq` эталона R0 для
//! 64-битной цели.
//!
//! Раскладка BytecodeArray (база ExposedTrustedObject 8 в целевой
//! схеме): length (Smi, const) @8, wrapper @16, защищённые слоты
//! source_position_table @24, handler_table @32, constant_pool @40,
//! frame_size i32 @48, parameter_size u16 @52, max_arguments u16
//! @54, incoming_new_target_or_generator_register i32 @56,
//! optional_padding u32 @60, байты переменной длины с @64
//! (kHeaderSize/kBytesOffset). Размер объекта — OBJECT_POINTER_ALIGN
//! (64 + length) с выравниванием 8. Слоты таблиц возвращаются как
//! Object (ProtectedPointer-эквивалент Object-слота с барьером;
//! приведение к TrustedByteArray/TrustedFixedArray — слой доверенных
//! массивов). Регистр интерпретатора хранится сырыми битами i32
//! (кодировка Register — слой интерпретатора; ноль означает
//! invalid_value оригинала). BytecodeWrapper (база Struct): слот
//! bytecode trusted-указателя @8 сырым словом без разрешения
//! trusted-таблицей, размер 16. Верификация байткода и CopyBytecodesTo
//! — слои интерпретатора.


use super::tagged::{BytecodeArray, BytecodeWrapper, HeapObject, Object, Smi, Tagged, K_HEAP_OBJECT_TAG};
use super::tagged_field::{WriteBarrierHook, WriteBarrierMode};
use super::tagged_member::TaggedMember;
/// Смещение length_ в BytecodeArray.
pub const K_BC_LENGTH_OFFSET: usize = 8;
/// Смещение wrapper_ в BytecodeArray.
pub const K_BC_WRAPPER_OFFSET: usize = 16;
/// Смещение source_position_table_ в BytecodeArray.
pub const K_BC_SOURCE_POSITION_TABLE_OFFSET: usize = 24;
/// Смещение handler_table_ в BytecodeArray.
pub const K_BC_HANDLER_TABLE_OFFSET: usize = 32;
/// Смещение constant_pool_ в BytecodeArray.
pub const K_BC_CONSTANT_POOL_OFFSET: usize = 40;
/// Смещение frame_size_ в BytecodeArray.
pub const K_BC_FRAME_SIZE_OFFSET: usize = 48;
/// Смещение parameter_size_ в BytecodeArray.
pub const K_BC_PARAMETER_SIZE_OFFSET: usize = 52;
/// Смещение max_arguments_ в BytecodeArray.
pub const K_BC_MAX_ARGUMENTS_OFFSET: usize = 54;
/// Смещение incoming_new_target_or_generator_register_ в BytecodeArray.
pub const K_BC_INCOMING_REGISTER_OFFSET: usize = 56;
/// Смещение optional_padding_ в BytecodeArray.
pub const K_BC_OPTIONAL_PADDING_OFFSET: usize = 60;
/// Смещение байтов байткода (kBytesOffset в эталоне).
pub const K_BC_BYTES_OFFSET: usize = 64;
/// Размер фиксированного заголовка BytecodeArray (kHeaderSize в эталоне).
pub const K_BC_HEADER_SIZE: usize = 64;
/// Предельный размер одного BytecodeArray (kMaxSize = 512 * MB).
pub const K_BC_MAX_SIZE: usize = 512 * 1024 * 1024;
/// Предельная длина байткода (kMaxLength = kMaxSize − kHeaderSize).
pub const K_BC_MAX_LENGTH: usize = K_BC_MAX_SIZE - K_BC_HEADER_SIZE;
/// Смещение bytecode_ в BytecodeWrapper.
pub const K_BC_WRAPPER_BYTECODE_OFFSET: usize = 8;
/// Размер объекта BytecodeWrapper в байтах.
pub const K_BC_WRAPPER_SIZE: usize = 16;
/// Адрес объекта BytecodeArray без тега.
///
/// Вход: `array`. Выход: адрес в куче. Зависимости: нет. Побочные эффекты: нет.
const fn array_address(array: Tagged<BytecodeArray>) -> usize {
    array.ptr().wrapping_sub(K_HEAP_OBJECT_TAG)
}
/// Ссылка на TaggedMember-слот по смещению.
///
/// Вход: `array`; `offset`. Выход: ссылка на член поля.
/// Зависимости: [`array_address`]. Побочные эффекты: нет.
///
/// # Safety
/// Смещение обязано указывать на валидный слот; требование безопасности.
unsafe fn member_at<'a, T>(array: Tagged<BytecodeArray>, offset: usize) -> &'a TaggedMember<T> {
    // SAFETY: контракт помощника — валидный слот BytecodeArray.
    unsafe {
        &*((array_address(array) + offset) as *const TaggedMember<T>)
    }
}
/// Читает длину байткода из Smi length_.
///
/// Вход: `array`. Выход: длина в байтах.
/// Зависимости: [`member_at`]. Побочные эффекты: нет.
///
/// # Safety
/// Объект обязан быть валидным BytecodeArray; требование безопасности.
pub unsafe fn length_of(array: Tagged<BytecodeArray>) -> i32 {
    // SAFETY: контракт функции — валидный BytecodeArray.
    unsafe {
        member_at::<Smi>(array, K_BC_LENGTH_OFFSET).load().value()
    }
}
/// Читает длину байткода с acquire (length(AcquireLoadTag) эталона).
///
/// Вход: `array`. Выход: длина в байтах.
/// Зависимости: [`member_at`]. Побочные эффекты: нет.
///
/// # Safety
/// Объект обязан быть валидным BytecodeArray; требование безопасности.
pub unsafe fn length_acquire(array: Tagged<BytecodeArray>) -> i32 {
    // SAFETY: контракт функции — валидный BytecodeArray.
    unsafe {
        member_at::<Smi>(array, K_BC_LENGTH_OFFSET).acquire_load().value()
    }
}
/// Размер объекта для заданной длины байткода
/// (OBJECT_POINTER_ALIGN(kHeaderSize + length) в эталоне).
///
/// Вход: `length`. Выход: полный размер с выравниванием указателя.
/// Зависимости: нет. Побочные эффекты: нет.
pub const fn object_size_for(length: i32) -> usize {
    let total = K_BC_HEADER_SIZE + length as usize;
    (total + 7) & !7
}
/// Читает wrapper_ обычной загрузкой.
///
/// Вход: `array`. Выход: обёртка байткода.
/// Зависимости: [`member_at`]. Побочные эффекты: нет.
///
/// # Safety
/// Объект обязан быть валидным BytecodeArray; требование безопасности.
pub unsafe fn wrapper_of(array: Tagged<BytecodeArray>) -> Tagged<BytecodeWrapper> {
    // SAFETY: контракт функции — валидный BytecodeArray.
    unsafe {
        member_at::<BytecodeWrapper>(array, K_BC_WRAPPER_OFFSET).load()
    }
}
/// Записывает wrapper_ с барьером.
///
/// Вход: `array`; `value`; `mode`; `barrier`. Выход: нет.
/// Зависимости: [`member_at`]. Побочные эффекты: записывает слот и вызывает барьер.
///
/// # Safety
/// Объект обязан быть валидным BytecodeArray; требование безопасности.
pub unsafe fn set_wrapper<B: WriteBarrierHook>(
    array: Tagged<BytecodeArray>,
    value: Tagged<BytecodeWrapper>,
    mode: WriteBarrierMode,
    barrier: &mut B,
) {
    // SAFETY: контракт функции — валидный BytecodeArray.
    unsafe {
        member_at::<BytecodeWrapper>(array, K_BC_WRAPPER_OFFSET)
            .store_with_barrier(array.unchecked_cast::<HeapObject>(), value, mode, barrier);
    }
}
macro_rules! bc_object_slot {
    ($getter:ident, $setter:ident, $offset:ident) => {
        /// Читает защищённый слот таблицы обычной загрузкой.
        ///
        /// Вход: `array`. Выход: слот как Object. Зависимости: [`member_at`]. Побочные эффекты: нет.
        ///
        /// # Safety
        /// Объект обязан быть валидным BytecodeArray; требование безопасности.
        pub unsafe fn $getter(array: Tagged<BytecodeArray>) -> Tagged<Object> {
            // SAFETY: контракт аксессора — валидный BytecodeArray.
            unsafe {
                member_at::<Object>(array, $offset).load()
            }
        }
        /// Записывает защищённый слот таблицы с барьером.
        ///
        /// Вход: `array`; `value`; `mode`; `barrier`. Выход: нет.
        /// Зависимости: [`member_at`]. Побочные эффекты: записывает слот и вызывает барьер.
        ///
        /// # Safety
        /// Объект обязан быть валидным BytecodeArray; требование безопасности.
        pub unsafe fn $setter<B: WriteBarrierHook>(
            array: Tagged<BytecodeArray>,
            value: Tagged<Object>,
            mode: WriteBarrierMode,
            barrier: &mut B,
        ) {
            // SAFETY: контракт аксессора — валидный BytecodeArray.
            unsafe {
                member_at::<Object>(array, $offset)
                    .store_with_barrier(array.unchecked_cast::<HeapObject>(), value, mode, barrier);
            }
        }
    };
}
bc_object_slot!(source_position_table_of, set_source_position_table, K_BC_SOURCE_POSITION_TABLE_OFFSET);
bc_object_slot!(handler_table_of, set_handler_table, K_BC_HANDLER_TABLE_OFFSET);
bc_object_slot!(constant_pool_of, set_constant_pool, K_BC_CONSTANT_POOL_OFFSET);
/// Читает frame_size_ обычной загрузкой i32.
///
/// Вход: `array`. Выход: размер кадра в байтах.
/// Зависимости: [`array_address`]. Побочные эффекты: нет.
///
/// # Safety
/// Объект обязан быть валидным BytecodeArray; требование безопасности.
pub unsafe fn frame_size_of(array: Tagged<BytecodeArray>) -> i32 {
    // SAFETY: контракт функции — валидный BytecodeArray.
    unsafe {
        std::ptr::read((array_address(array) + K_BC_FRAME_SIZE_OFFSET) as *const i32)
    }
}
/// Записывает frame_size_ (DCHECK эталона как проверки: неотрицателен
/// и кратен размеру системного указателя 8).
///
/// Вход: `array`; `value`. Выход: нет.
/// Зависимости: [`array_address`]. Побочные эффекты: записывает поле; паника вне контракта.
///
/// # Safety
/// Объект обязан быть валидным изменяемым BytecodeArray; требование безопасности.
pub unsafe fn set_frame_size(array: Tagged<BytecodeArray>, value: i32) {
    assert!(value >= 0, "frame_size: отрицательное значение");
    assert!(value % 8 == 0, "frame_size обязан быть кратен размеру указателя");
    // SAFETY: контракт функции — валидный изменяемый BytecodeArray.
    unsafe {
        std::ptr::write((array_address(array) + K_BC_FRAME_SIZE_OFFSET) as *mut i32, value);
    }
}
/// Число регистров кадра: frame_size / размер указателя (register_count эталона).
///
/// Вход: `array`. Выход: счёт регистров.
/// Зависимости: [`frame_size_of`]. Побочные эффекты: нет.
///
/// # Safety
/// Объект обязан быть валидным BytecodeArray; требование безопасности.
pub unsafe fn register_count_of(array: Tagged<BytecodeArray>) -> i32 {
    // SAFETY: контракт функции — валидный BytecodeArray.
    unsafe {
        frame_size_of(array) / 8
    }
}

/// Читает parameter_count (parameter_size_) обычной загрузкой u16.
///
/// Вход: `array`. Выход: число параметров со слотом приёмника.
/// Зависимости: [`array_address`]. Побочные эффекты: нет.
///
/// # Safety
/// Объект обязан быть валидным BytecodeArray; требование безопасности.
pub unsafe fn parameter_count_of(array: Tagged<BytecodeArray>) -> u16 {
    // SAFETY: контракт функции — валидный BytecodeArray.
    unsafe {
        std::ptr::read((array_address(array) + K_BC_PARAMETER_SIZE_OFFSET) as *const u16)
    }
}

/// Записывает parameter_count (DCHECK эталона: не меньше слота приёмника 1).
///
/// Вход: `array`; `value`. Выход: нет.
/// Зависимости: [`array_address`]. Побочные эффекты: записывает поле; паника при нуле.
///
/// # Safety
/// Объект обязан быть валидным изменяемым BytecodeArray; требование безопасности.
pub unsafe fn set_parameter_count(array: Tagged<BytecodeArray>, value: u16) {
    assert!(value >= 1, "parameter_count обязан включать слот приёмника");
    // SAFETY: контракт функции — валидный изменяемый BytecodeArray.
    unsafe {
        std::ptr::write((array_address(array) + K_BC_PARAMETER_SIZE_OFFSET) as *mut u16, value);
    }
}

/// Число параметров без приёмника (parameter_count_without_receiver эталона).
///
/// Вход: `array`. Выход: счёт без приёмника.
/// Зависимости: [`parameter_count_of`]. Побочные эффекты: нет.
///
/// # Safety
/// Объект обязан быть валидным BytecodeArray; требование безопасности.
pub unsafe fn parameter_count_without_receiver_of(array: Tagged<BytecodeArray>) -> u16 {
    // SAFETY: контракт функции — валидный BytecodeArray.
    unsafe {
        parameter_count_of(array).wrapping_sub(1)
    }
}

/// Читает max_arguments_ обычной загрузкой u16.
///
/// Вход: `array`. Выход: максимум аргументов.
/// Зависимости: [`array_address`]. Побочные эффекты: нет.
///
/// # Safety
/// Объект обязан быть валидным BytecodeArray; требование безопасности.
pub unsafe fn max_arguments_of(array: Tagged<BytecodeArray>) -> u16 {
    // SAFETY: контракт функции — валидный BytecodeArray.
    unsafe {
        std::ptr::read((array_address(array) + K_BC_MAX_ARGUMENTS_OFFSET) as *const u16)
    }
}

/// Записывает max_arguments_ обычной записью u16.
///
/// Вход: `array`; `value`. Выход: нет.
/// Зависимости: [`array_address`]. Побочные эффекты: записывает поле.
///
/// # Safety
/// Объект обязан быть валидным изменяемым BytecodeArray; требование безопасности.
pub unsafe fn set_max_arguments(array: Tagged<BytecodeArray>, value: u16) {
    // SAFETY: контракт функции — валидный изменяемый BytecodeArray.
    unsafe {
        std::ptr::write((array_address(array) + K_BC_MAX_ARGUMENTS_OFFSET) as *mut u16, value);
    }
}

/// Максимальный размер кадра: frame_size + (max_arguments << 3)
/// (max_frame_size эталона, сдвиг указателя 8 байт — log2 = 3).
///
/// Вход: `array`. Выход: максимум кадра.
/// Зависимости: [`frame_size_of`], [`max_arguments_of`]. Побочные эффекты: нет.
///
/// # Safety
/// Объект обязан быть валидным BytecodeArray; требование безопасности.
pub unsafe fn max_frame_size_of(array: Tagged<BytecodeArray>) -> i32 {
    // SAFETY: контракт функции — валидный BytecodeArray.
    unsafe {
        frame_size_of(array) + (i32::from(max_arguments_of(array)) << 3)
    }
}

/// Читает сырые биты incoming-регистра i32 (кодировка Register — слой
/// интерпретатора; ноль у оригинала — invalid_value).
///
/// Вход: `array`. Выход: значение поля битами.
/// Зависимости: [`array_address`]. Побочные эффекты: нет.
///
/// # Safety
/// Объект обязан быть валидным BytecodeArray; требование безопасности.
pub unsafe fn incoming_register_bits_of(array: Tagged<BytecodeArray>) -> i32 {
    // SAFETY: контракт функции — валидный BytecodeArray.
    unsafe {
        std::ptr::read((array_address(array) + K_BC_INCOMING_REGISTER_OFFSET) as *const i32)
    }
}

/// Записывает сырые биты incoming-регистра i32.
///
/// Вход: `array`; `value`. Выход: нет.
/// Зависимости: [`array_address`]. Побочные эффекты: записывает поле.
///
/// # Safety
/// Объект обязан быть валидным изменяемым BytecodeArray; требование безопасности.
pub unsafe fn set_incoming_register_bits(array: Tagged<BytecodeArray>, value: i32) {
    // SAFETY: контракт функции — валидный изменяемый BytecodeArray.
    unsafe {
        std::ptr::write((array_address(array) + K_BC_INCOMING_REGISTER_OFFSET) as *mut i32, value);
    }
}

/// Недействителен ли incoming-регистр (сырое ноль — invalid_value эталона).
///
/// Вход: `array`. Выход: признак недействительности.
/// Зависимости: [`incoming_register_bits_of`]. Побочные эффекты: нет.
///
/// # Safety
/// Объект обязан быть валидным BytecodeArray; требование безопасности.
pub unsafe fn incoming_register_is_invalid(array: Tagged<BytecodeArray>) -> bool {
    // SAFETY: контракт функции — валидный BytecodeArray.
    unsafe {
        incoming_register_bits_of(array) == 0
    }
}

/// Читает optional_padding_ обычной загрузкой u32.
///
/// Вход: `array`. Выход: биты паддинга.
/// Зависимости: [`array_address`]. Побочные эффекты: нет.
///
/// # Safety
/// Объект обязан быть валидным BytecodeArray; требование безопасности.
pub unsafe fn padding_bits(array: Tagged<BytecodeArray>) -> u32 {
    // SAFETY: контракт функции — валидный BytecodeArray.
    unsafe {
        std::ptr::read((array_address(array) + K_BC_OPTIONAL_PADDING_OFFSET) as *const u32)
    }
}

/// Записывает optional_padding_ обычной записью u32.
///
/// Вход: `array`; `value`. Выход: нет.
/// Зависимости: [`array_address`]. Побочные эффекты: записывает поле.
///
/// # Safety
/// Объект обязан быть валидным изменяемым BytecodeArray; требование безопасности.
pub unsafe fn set_padding_bits(array: Tagged<BytecodeArray>, value: u32) {
    // SAFETY: контракт функции — валидный изменяемый BytecodeArray.
    unsafe {
        std::ptr::write((array_address(array) + K_BC_OPTIONAL_PADDING_OFFSET) as *mut u32, value);
    }
}

/// Читает байт байткода по индексу с проверкой длины
/// (get(index) эталона со строгой проверкой границ).
///
/// Вход: `array`; `index` в [0, length). Выход: байт байткода.
/// Зависимости: [`array_address`], [`length_of`]. Побочные эффекты: паника вне длины.
///
/// # Safety
/// Объект обязан быть валидным BytecodeArray; требование безопасности.
pub unsafe fn byte_at(array: Tagged<BytecodeArray>, index: i32) -> u8 {
    // SAFETY: контракт функции — валидный BytecodeArray.
    unsafe {
        let length = length_of(array);
        assert!(index >= 0 && index < length, "индекс байткода вне длины");
        std::ptr::read((array_address(array) + K_BC_BYTES_OFFSET + index as usize) as *const u8)
    }
}

/// Записывает байт байткода по индексу с проверкой длины.
///
/// Вход: `array`; `index` в [0, length); `value`. Выход: нет.
/// Зависимости: [`array_address`], [`length_of`]. Побочные эффекты: записывает байт; паника вне длины.
///
/// # Safety
/// Объект обязан быть валидным изменяемым BytecodeArray; требование безопасности.
pub unsafe fn set_byte_at(array: Tagged<BytecodeArray>, index: i32, value: u8) {
    // SAFETY: контракт функции — валидный изменяемый BytecodeArray.
    unsafe {
        let length = length_of(array);
        assert!(index >= 0 && index < length, "индекс байткода вне длины");
        std::ptr::write((array_address(array) + K_BC_BYTES_OFFSET + index as usize) as *mut u8, value);
    }
}

/// Адрес объекта BytecodeWrapper без тега.
///
/// Вход: `wrapper`. Выход: адрес в куче. Зависимости: нет. Побочные эффекты: нет.
const fn wrapper_address(wrapper: Tagged<BytecodeWrapper>) -> usize {
    wrapper.ptr().wrapping_sub(K_HEAP_OBJECT_TAG)
}

/// Читает сырое слово bytecode_ в BytecodeWrapper
/// (без разрешения trusted-таблицей — слой песочницы).
///
/// Вход: `wrapper`. Выход: слово слота.
/// Зависимости: [`wrapper_address`]. Побочные эффекты: нет.
///
/// # Safety
/// Объект обязан быть валидным BytecodeWrapper; требование безопасности.
pub unsafe fn bytecode_slot_word(wrapper: Tagged<BytecodeWrapper>) -> u64 {
    // SAFETY: контракт функции — валидный BytecodeWrapper.
    unsafe {
        std::ptr::read((wrapper_address(wrapper) + K_BC_WRAPPER_BYTECODE_OFFSET) as *const u64)
    }
}

/// Записывает сырое слово bytecode_ в BytecodeWrapper.
///
/// Вход: `wrapper`; `word`. Выход: нет.
/// Зависимости: [`wrapper_address`]. Побочные эффекты: записывает слот.
///
/// # Safety
/// Объект обязан быть валидным изменяемым BytecodeWrapper; требование безопасности.
pub unsafe fn set_bytecode_slot_word(wrapper: Tagged<BytecodeWrapper>, word: u64) {
    // SAFETY: контракт функции — валидный изменяемый BytecodeWrapper.
    unsafe {
        std::ptr::write((wrapper_address(wrapper) + K_BC_WRAPPER_BYTECODE_OFFSET) as *mut u64, word);
    }
}

/// Задан ли bytecode в обёртке: слот непуст (has_bytecode эталона).
///
/// Вход: `wrapper`. Выход: признак наличия.
/// Зависимости: [`bytecode_slot_word`]. Побочные эффекты: нет.
///
/// # Safety
/// Объект обязан быть валидным BytecodeWrapper; требование безопасности.
pub unsafe fn has_bytecode(wrapper: Tagged<BytecodeWrapper>) -> bool {
    // SAFETY: контракт функции — валидный BytecodeWrapper.
    unsafe {
        bytecode_slot_word(wrapper) != 0
    }
}

/// Очищает слот bytecode в ноль (clear_bytecode эталона).
///
/// Вход: `wrapper`. Выход: нет.
/// Зависимости: [`set_bytecode_slot_word`]. Побочные эффекты: записывает слот.
///
/// # Safety
/// Объект обязан быть валидным изменяемым BytecodeWrapper; требование безопасности.
pub unsafe fn clear_bytecode(wrapper: Tagged<BytecodeWrapper>) {
    // SAFETY: контракт функции — валидный изменяемый BytecodeWrapper.
    unsafe {
        set_bytecode_slot_word(wrapper, 0);
    }
}

#[cfg(test)]
mod tests {
    use super::super::bytecode_array::*;
    use super::super::smi::from_int;
    use super::super::tagged::{BytecodeArray, BytecodeWrapper, Object, Tagged};
    use super::super::tagged_field::{NoWriteBarrier, RecordingBarrier, WriteBarrierMode};

    /// Буфер BytecodeArray: заголовок 64 + 32 байта байткода; wrapper — 16 байт.
    #[repr(align(8))]
    struct Buffer([u8; 96]);
    #[repr(align(8))]
    struct WrapperBuffer([u8; 16]);

    /// Проверяет раскладку заголовка, слоты таблиц и байты переменной длины.
    #[test]
    fn bytecode_array_fields() {
        assert_eq!(K_BC_LENGTH_OFFSET, 8);
        assert_eq!(K_BC_WRAPPER_OFFSET, 16);
        assert_eq!(K_BC_SOURCE_POSITION_TABLE_OFFSET, 24);
        assert_eq!(K_BC_HANDLER_TABLE_OFFSET, 32);
        assert_eq!(K_BC_CONSTANT_POOL_OFFSET, 40);
        assert_eq!(K_BC_FRAME_SIZE_OFFSET, 48);
        assert_eq!(K_BC_PARAMETER_SIZE_OFFSET, 52);
        assert_eq!(K_BC_MAX_ARGUMENTS_OFFSET, 54);
        assert_eq!(K_BC_INCOMING_REGISTER_OFFSET, 56);
        assert_eq!(K_BC_OPTIONAL_PADDING_OFFSET, 60);
        assert_eq!(K_BC_BYTES_OFFSET, 64);
        assert_eq!(K_BC_HEADER_SIZE, 64);
        assert_eq!(K_BC_MAX_SIZE, 512 * 1024 * 1024);
        assert_eq!(K_BC_MAX_LENGTH, 512 * 1024 * 1024 - 64);
        let mut buf = Buffer([0u8; 96]);
        let base = std::ptr::addr_of_mut!(buf.0) as usize;
        let array = Tagged::<BytecodeArray>::from_heap_address(base);
        let mut barrier = RecordingBarrier::default();
        // SAFETY: объект внутри валидного выровненного буфера.
        unsafe {
            std::ptr::write((base + 8) as *mut usize, from_int(4).ptr());
            assert_eq!(length_of(array), 4);
            assert_eq!(length_acquire(array), 4);
            assert_eq!(object_size_for(4), 72);
            assert_eq!(object_size_for(0), 64);
            assert_eq!(object_size_for(9), 80);
            let wrapper = Tagged::<BytecodeWrapper>::from_raw(0xe101);
            set_wrapper(array, wrapper, WriteBarrierMode::UpdateWriteBarrier, &mut barrier);
            assert_eq!(barrier.calls, 1);
            assert_eq!(wrapper_of(array), wrapper);
            let pos = Tagged::<Object>::from_raw(0xe102);
            set_source_position_table(array, pos, WriteBarrierMode::SkipWriteBarrier, &mut NoWriteBarrier);
            assert_eq!(source_position_table_of(array), pos);
            let handler = Tagged::<Object>::from_raw(0xe103);
            set_handler_table(array, handler, WriteBarrierMode::SkipWriteBarrier, &mut NoWriteBarrier);
            assert_eq!(handler_table_of(array), handler);
            let pool = Tagged::<Object>::from_raw(0xe104);
            set_constant_pool(array, pool, WriteBarrierMode::UpdateWriteBarrier, &mut barrier);
            assert_eq!(constant_pool_of(array), pool);
            set_frame_size(array, 64);
            assert_eq!(frame_size_of(array), 64);
            assert_eq!(register_count_of(array), 8);
            set_parameter_count(array, 3);
            assert_eq!(parameter_count_of(array), 3);
            assert_eq!(parameter_count_without_receiver_of(array), 2);
            set_max_arguments(array, 5);
            assert_eq!(max_arguments_of(array), 5);
            assert_eq!(max_frame_size_of(array), 64 + (5 << 3));
            set_incoming_register_bits(array, 0);
            assert!(incoming_register_is_invalid(array));
            set_incoming_register_bits(array, 0x1234);
            assert!(!incoming_register_is_invalid(array));
            assert_eq!(incoming_register_bits_of(array), 0x1234);
            set_padding_bits(array, 0x7777);
            assert_eq!(padding_bits(array), 0x7777);
            set_byte_at(array, 0, 0xab);
            set_byte_at(array, 3, 0xcd);
            assert_eq!(byte_at(array, 0), 0xab);
            assert_eq!(byte_at(array, 3), 0xcd);
        }
    }

    /// Проверяет панику set_frame_size при невыровненном размере (DCHECK оригинала).
    #[test]
    #[should_panic]
    fn set_frame_size_unaligned_panics() {
        let mut buf = Buffer([0u8; 96]);
        let array = Tagged::<BytecodeArray>::from_heap_address(std::ptr::addr_of_mut!(buf.0) as usize);
        // SAFETY: объект валиден; паника ожидаема по DCHECK оригинала.
        unsafe {
            set_frame_size(array, 12);
        }
    }

    /// Проверяет панику set_parameter_count ниже слота приёмника (DCHECK оригинала).
    #[test]
    #[should_panic]
    fn set_parameter_count_below_receiver_panics() {
        let mut buf = Buffer([0u8; 96]);
        let array = Tagged::<BytecodeArray>::from_heap_address(std::ptr::addr_of_mut!(buf.0) as usize);
        // SAFETY: объект валиден; паника ожидаема по DCHECK оригинала.
        unsafe {
            set_parameter_count(array, 0);
        }
    }

    /// Проверяет слот BytecodeWrapper: установка, наличие и очистка.
    #[test]
    fn bytecode_wrapper_slot() {
        assert_eq!(K_BC_WRAPPER_BYTECODE_OFFSET, 8);
        assert_eq!(K_BC_WRAPPER_SIZE, 16);
        let mut buf = WrapperBuffer([0u8; 16]);
        let wrapper = Tagged::<BytecodeWrapper>::from_heap_address(std::ptr::addr_of_mut!(buf.0) as usize);
        // SAFETY: объект внутри валидного выровненного буфера.
        unsafe {
            assert!(!has_bytecode(wrapper));
            set_bytecode_slot_word(wrapper, 0xcccc_0300);
            assert!(has_bytecode(wrapper));
            assert_eq!(bytecode_slot_word(wrapper), 0xcccc_0300);
            clear_bytecode(wrapper);
            assert!(!has_bytecode(wrapper));
        }
    }
}
