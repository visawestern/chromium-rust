//! Порт `InterpreterData` из `shared-function-info.h` и
//! `shared-function-info-inl.h` эталона R0 для 64-битной цели.
//!
//! Раскладка (база ExposedTrustedObject 8 в целевой схеме):
//! bytecode_array (защищённый слот) @8, interpreter_trampoline
//! (защищённый слот) @16; размер 24. Геттеры с DCHECK наличия
//! оригинала портированы always-active проверками (пустой слот —
//! null-адрес 0); clear записывает null без барьера, как
//! SKIP_WRITE_BARRIER эталона.


use super::tagged::{BytecodeArray, Code, HeapObject, InterpreterData, Tagged, K_HEAP_OBJECT_TAG};
use super::tagged_field::{WriteBarrierHook, WriteBarrierMode};
use super::tagged_member::TaggedMember;

/// Смещение bytecode_array_ в InterpreterData.
pub const K_INTERPRETER_DATA_BYTECODE_ARRAY_OFFSET: usize = 8;
/// Смещение interpreter_trampoline_ в InterpreterData.
pub const K_INTERPRETER_DATA_TRAMPOLINE_OFFSET: usize = 16;
/// Размер объекта InterpreterData в байтах.
pub const K_INTERPRETER_DATA_SIZE: usize = 24;

/// Адрес объекта InterpreterData без тега.
///
/// Вход: `data`. Выход: адрес в куче. Зависимости: нет. Побочные эффекты: нет.
const fn data_address(data: Tagged<InterpreterData>) -> usize {
    data.ptr().wrapping_sub(K_HEAP_OBJECT_TAG)
}

/// Ссылка на TaggedMember-слот по смещению.
///
/// Вход: `data`; `offset`. Выход: ссылка на член поля.
/// Зависимости: [`data_address`]. Побочные эффекты: нет.
///
/// # Safety
/// Смещение обязано указывать на валидный слот; требование безопасности.
unsafe fn member_at<'a, T>(data: Tagged<InterpreterData>, offset: usize) -> &'a TaggedMember<T> {
    // SAFETY: контракт помощника — валидный слот InterpreterData.
    unsafe {
        &*((data_address(data) + offset) as *const TaggedMember<T>)
    }
}

/// Задан ли bytecode_array: слот не null (has_bytecode_array эталона).
///
/// Вход: `data`. Выход: признак наличия.
/// Зависимости: [`member_at`]. Побочные эффекты: нет.
///
/// # Safety
/// Объект обязан быть валидным InterpreterData; требование безопасности.
pub unsafe fn has_bytecode_array(data: Tagged<InterpreterData>) -> bool {
    // SAFETY: контракт функции — валидный InterpreterData.
    unsafe {
        member_at::<BytecodeArray>(data, K_INTERPRETER_DATA_BYTECODE_ARRAY_OFFSET).load().ptr() != 0
    }
}

/// Читает bytecode_array с проверкой наличия (DCHECK оригинала как assert).
///
/// Вход: `data`. Выход: массив байткода.
/// Зависимости: [`member_at`], [`has_bytecode_array`]. Побочные эффекты: паника при пустом слоте.
///
/// # Safety
/// Объект обязан быть валидным InterpreterData; требование безопасности.
pub unsafe fn bytecode_array_of(data: Tagged<InterpreterData>) -> Tagged<BytecodeArray> {
    // SAFETY: контракт функции — валидный InterpreterData.
    unsafe {
        assert!(has_bytecode_array(data), "bytecode_array отсутствует");
        member_at::<BytecodeArray>(data, K_INTERPRETER_DATA_BYTECODE_ARRAY_OFFSET).load()
    }
}

/// Записывает bytecode_array с барьером.
///
/// Вход: `data`; `value`; `mode`; `barrier`. Выход: нет.
/// Зависимости: [`member_at`]. Побочные эффекты: записывает слот и вызывает барьер.
///
/// # Safety
/// Объект обязан быть валидным InterpreterData; требование безопасности.
pub unsafe fn set_bytecode_array<B: WriteBarrierHook>(
    data: Tagged<InterpreterData>,
    value: Tagged<BytecodeArray>,
    mode: WriteBarrierMode,
    barrier: &mut B,
) {
    // SAFETY: контракт функции — валидный InterpreterData.
    unsafe {
        member_at::<BytecodeArray>(data, K_INTERPRETER_DATA_BYTECODE_ARRAY_OFFSET)
            .store_with_barrier(data.unchecked_cast::<HeapObject>(), value, mode, barrier);
    }
}

/// Очищает bytecode_array в null без барьера (clear эталона с SKIP_WRITE_BARRIER).
///
/// Вход: `data`. Выход: нет. Зависимости: [`member_at`]. Побочные эффекты: записывает слот.
///
/// # Safety
/// Объект обязан быть валидным изменяемым InterpreterData; требование безопасности.
pub unsafe fn clear_bytecode_array(data: Tagged<InterpreterData>) {
    // SAFETY: контракт функции — валидный изменяемый InterpreterData.
    unsafe {
        member_at::<BytecodeArray>(data, K_INTERPRETER_DATA_BYTECODE_ARRAY_OFFSET)
            .store_no_write_barrier(Tagged::default());
    }
}

/// Задан ли interpreter_trampoline: слот не null (has_interpreter_trampoline эталона).
///
/// Вход: `data`. Выход: признак наличия.
/// Зависимости: [`member_at`]. Побочные эффекты: нет.
///
/// # Safety
/// Объект обязан быть валидным InterpreterData; требование безопасности.
pub unsafe fn has_interpreter_trampoline(data: Tagged<InterpreterData>) -> bool {
    // SAFETY: контракт функции — валидный InterpreterData.
    unsafe {
        member_at::<Code>(data, K_INTERPRETER_DATA_TRAMPOLINE_OFFSET).load().ptr() != 0
    }
}

/// Читает interpreter_trampoline с проверкой наличия (DCHECK оригинала как assert).
///
/// Вход: `data`. Выход: trampoline-код.
/// Зависимости: [`member_at`], [`has_interpreter_trampoline`]. Побочные эффекты: паника при пустом слоте.
///
/// # Safety
/// Объект обязан быть валидным InterpreterData; требование безопасности.
pub unsafe fn interpreter_trampoline_of(data: Tagged<InterpreterData>) -> Tagged<Code> {
    // SAFETY: контракт функции — валидный InterpreterData.
    unsafe {
        assert!(has_interpreter_trampoline(data), "interpreter_trampoline отсутствует");
        member_at::<Code>(data, K_INTERPRETER_DATA_TRAMPOLINE_OFFSET).load()
    }
}

/// Записывает interpreter_trampoline с барьером.
///
/// Вход: `data`; `value`; `mode`; `barrier`. Выход: нет.
/// Зависимости: [`member_at`]. Побочные эффекты: записывает слот и вызывает барьер.
///
/// # Safety
/// Объект обязан быть валидным InterpreterData; требование безопасности.
pub unsafe fn set_interpreter_trampoline<B: WriteBarrierHook>(
    data: Tagged<InterpreterData>,
    value: Tagged<Code>,
    mode: WriteBarrierMode,
    barrier: &mut B,
) {
    // SAFETY: контракт функции — валидный InterpreterData.
    unsafe {
        member_at::<Code>(data, K_INTERPRETER_DATA_TRAMPOLINE_OFFSET)
            .store_with_barrier(data.unchecked_cast::<HeapObject>(), value, mode, barrier);
    }
}

/// Очищает interpreter_trampoline в null без барьера (clear эталона).
///
/// Вход: `data`. Выход: нет. Зависимости: [`member_at`]. Побочные эффекты: записывает слот.
///
/// # Safety
/// Объект обязан быть валидным изменяемым InterpreterData; требование безопасности.
pub unsafe fn clear_interpreter_trampoline(data: Tagged<InterpreterData>) {
    // SAFETY: контракт функции — валидный изменяемый InterpreterData.
    unsafe {
        member_at::<Code>(data, K_INTERPRETER_DATA_TRAMPOLINE_OFFSET).store_no_write_barrier(Tagged::default());
    }
}

#[cfg(test)]
mod tests {
    use super::super::interpreter_data::*;
    use super::super::tagged::{BytecodeArray, Code, InterpreterData, Tagged};
    use super::super::tagged_field::{NoWriteBarrier, RecordingBarrier, WriteBarrierMode};

    /// Буфер InterpreterData на 24 байта.
    #[repr(align(8))]
    struct Buffer([u8; 24]);

    /// Проверяет слоты bytecode_array и interpreter_trampoline.
    #[test]
    fn interpreter_data_slots() {
        assert_eq!(K_INTERPRETER_DATA_BYTECODE_ARRAY_OFFSET, 8);
        assert_eq!(K_INTERPRETER_DATA_TRAMPOLINE_OFFSET, 16);
        assert_eq!(K_INTERPRETER_DATA_SIZE, 24);
        let mut buf = Buffer([0u8; 24]);
        let data = Tagged::<InterpreterData>::from_heap_address(std::ptr::addr_of_mut!(buf.0) as usize);
        let mut barrier = RecordingBarrier::default();
        // SAFETY: объект внутри валидного выровненного буфера.
        unsafe {
            assert!(!has_bytecode_array(data));
            assert!(!has_interpreter_trampoline(data));
            let bytecode = Tagged::<BytecodeArray>::from_raw(0x1401);
            set_bytecode_array(data, bytecode, WriteBarrierMode::UpdateWriteBarrier, &mut barrier);
            assert_eq!(barrier.calls, 1);
            assert!(has_bytecode_array(data));
            assert_eq!(bytecode_array_of(data), bytecode);
            let trampoline = Tagged::<Code>::from_raw(0x1402);
            set_interpreter_trampoline(data, trampoline, WriteBarrierMode::SkipWriteBarrier, &mut NoWriteBarrier);
            assert!(has_interpreter_trampoline(data));
            assert_eq!(interpreter_trampoline_of(data), trampoline);
            clear_bytecode_array(data);
            assert!(!has_bytecode_array(data));
            clear_interpreter_trampoline(data);
            assert!(!has_interpreter_trampoline(data));
        }
    }

    /// Проверяет панику bytecode_array() без установленного массива (DCHECK оригинала).
    #[test]
    #[should_panic]
    fn bytecode_array_without_value_panics() {
        let mut buf = Buffer([0u8; 24]);
        let data = Tagged::<InterpreterData>::from_heap_address(std::ptr::addr_of_mut!(buf.0) as usize);
        // SAFETY: объект валиден; паника ожидаема по DCHECK оригинала.
        unsafe {
            let _ = bytecode_array_of(data);
        }
    }
}
