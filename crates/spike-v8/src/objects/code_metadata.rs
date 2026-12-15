//! Чистая метаданная арифметика `Code` и `BytecodeArray` из
//! `code-inl.h` и `bytecode-array-inl.h` эталона R0.
//!
//! Code: body_size = instruction_size + metadata_size;
//! InstructionStreamObjectSize = InstructionStream::SizeFor(body);
//! relocation_size из InstructionStream (0 без стрима);
//! SizeIncludingMetadata суммирует размер стрима, релокации и
//! DeoptimizationData для optimized-кода. SourcePositionTable:
//! Baseline берёт таблицу байткода вызывающего слоя, прочие виды ма
//! собственной таблицей либо пустой корневой. BytecodeArray:
//! BytecodeArraySize и SizeIncludingMetadata с constant_pool,
//! handler_table и source_position_table allocated-размерами при
//! непустых слотах (TryCast/IsByteArray map-проверки эталона
//! заменены ненулевостью слота — сгенерированные типы относятся к
//! слою генератора). InstructionStart/End и contains с isolate
//! остаются в слоях Code/InstructionStream с sandbox-декодированием.


use super::bytecode_array::{
    constant_pool_of, handler_table_of, length_of as bytecode_length_of, object_size_for,
    source_position_table_of as bytecode_raw_source_table_of,
};
use super::code::{
    deoptimization_data_of, has_instruction_stream, has_source_position_table, instruction_size_of,
    instruction_stream_of, kind_of, metadata_size_of, source_position_table_of as code_source_table_of,
    uses_deoptimization_data_of,
};
use super::code_kind::CodeKind;
use super::instruction_stream::{relocation_info_of, size_for as istream_size_for};
use super::tagged::{
    BytecodeArray, Code, InstructionStream, Object, Tagged, TrustedByteArray, TrustedFixedArray,
    TrustedFixedArrayBase,
};
use super::trusted_fixed_array::{trusted_byte_allocated_size, trusted_fixed_allocated_size, trusted_length};

/// Размер тела Code: instruction_size + metadata_size (body_size эталона).
///
/// Вход: `code`. Выход: размер тела в байтах.
/// Зависимости: [`instruction_size_of`], [`metadata_size_of`]. Побочные эффекты: нет.
///
/// # Safety
/// Объект обязан быть валидным Code; требование безопасности.
pub unsafe fn body_size_of(code: Tagged<Code>) -> i32 {
    // SAFETY: контракт функции — валидный Code.
    unsafe {
        instruction_size_of(code) + metadata_size_of(code)
    }
}

/// Размер объекта InstructionStream для тела Code
/// (InstructionStreamObjectSize эталона).
///
/// Вход: `code`. Выход: размер стрима с паддингом кода.
/// Зависимости: [`body_size_of`], [`istream_size_for`]. Побочные эффекты: паника при отрицательном теле.
///
/// # Safety
/// Объект обязан быть валидным Code; требование безопасности.
pub unsafe fn instruction_stream_object_size_of(code: Tagged<Code>) -> i32 {
    // SAFETY: контракт функции — валидный Code.
    unsafe {
        let body = body_size_of(code);
        assert!(body >= 0, "body_size Code отрицателен");
        istream_size_for(body as u32) as i32
    }
}

/// Размер релокационной информации Code (relocation_size эталона:
/// длина TrustedByteArray стрима или ноль без стрима).
///
/// Вход: `code`. Выход: размер релокаций в байтах.
/// Зависимости: [`has_instruction_stream`], [`instruction_stream_of`], [`relocation_info_of`].
/// Побочные эффекты: паника при длине вне i32.
///
/// # Safety
/// Объект обязан быть валидным Code; требование безопасности.
pub unsafe fn relocation_size_of(code: Tagged<Code>) -> i32 {
    // SAFETY: контракт функции — валидный Code.
    unsafe {
        if !has_instruction_stream(code) {
            return 0;
        }
        let stream = instruction_stream_of(code).unchecked_cast::<InstructionStream>();
        let reloc = relocation_info_of(stream);
        let length = trusted_length(reloc.unchecked_cast::<TrustedFixedArrayBase>());
        i32::try_from(length).expect("relocation_size вне i32")
    }
}

/// Размер DeoptimizationData для optimized-кода, иначе ноль
/// (ветка uses_deoptimization_data в SizeIncludingMetadata эталона).
///
/// Вход: `code`. Выход: размер данных в байтах.
/// Зависимости: [`uses_deoptimization_data_of`], [`deoptimization_data_of`].
/// Побочные эффекты: нет.
///
/// # Safety
/// Объект обязан быть валидным Code; требование безопасности.
pub unsafe fn deoptimization_data_size_of(code: Tagged<Code>) -> i32 {
    // SAFETY: контракт функции — валидный Code.
    unsafe {
        if !uses_deoptimization_data_of(code) {
            return 0;
        }
        let data = deoptimization_data_of(code);
        trusted_fixed_allocated_size(data.unchecked_cast::<TrustedFixedArray>())
    }
}

/// Полный размер с метаданными (SizeIncludingMetadata эталона):
/// стрим + релокации + deoptimization data для optimized-кода.
///
/// Вход: `code`. Выход: суммарный размер.
/// Зависимости: [`instruction_stream_object_size_of`], [`relocation_size_of`],
/// [`deoptimization_data_size_of`]. Побочные эффекты: нет.
///
/// # Safety
/// Объект обязан быть валидным Code; требование безопасности.
pub unsafe fn size_including_metadata_of(code: Tagged<Code>) -> i32 {
    // SAFETY: контракт функции — валидный Code.
    unsafe {
        instruction_stream_object_size_of(code) + relocation_size_of(code) + deoptimization_data_size_of(code)
    }
}

/// Выбирает таблицу исходных позиций Code (SourcePositionTable эталона):
/// Baseline — таблицу байткода вызывающего слоя, прочие виды — свою
/// таблицу либо переданную пустую корневую при отсутствии.
///
/// Вход: `code`; `empty_table`; `baseline_table`. Выход: таблица как Object.
/// Зависимости: [`kind_of`], [`has_source_position_table`], [`code_source_table_of`].
/// Побочные эффекты: нет.
///
/// # Safety
/// Объект обязан быть валидным Code; требование безопасности.
pub unsafe fn code_source_position_table(
    code: Tagged<Code>,
    empty_table: Tagged<Object>,
    baseline_table: Tagged<Object>,
) -> Tagged<Object> {
    // SAFETY: контракт функции — валидный Code.
    unsafe {
        if kind_of(code) == CodeKind::Baseline {
            return baseline_table;
        }
        if !has_source_position_table(code) {
            return empty_table;
        }
        code_source_table_of(code)
    }
}

/// Размер собственно BytecodeArray без метаданных (BytecodeArraySize эталона).
///
/// Вход: `array`. Выход: размер в байтах.
/// Зависимости: [`bytecode_length_of`], [`object_size_for`]. Побочные эффекты: паника при размере вне i32.
///
/// # Safety
/// Объект обязан быть валидным BytecodeArray; требование безопасности.
pub unsafe fn bytecode_array_size_of(array: Tagged<BytecodeArray>) -> i32 {
    // SAFETY: контракт функции — валидный BytecodeArray.
    unsafe {
        i32::try_from(object_size_for(bytecode_length_of(array))).expect("размер BytecodeArray вне i32")
    }
}

/// Полный размер BytecodeArray с метаданными (SizeIncludingMetadata эталона):
/// массив плюс constant_pool, handler_table и source_position_table
/// при непустых слотах.
///
/// Вход: `array`. Выход: суммарный размер.
/// Зависимости: [`bytecode_array_size_of`], [`constant_pool_of`], [`handler_table_of`],
/// [`bytecode_raw_source_table_of`]. Побочные эффекты: нет.
///
/// # Safety
/// Объект обязан быть валидным BytecodeArray; требование безопасности.
pub unsafe fn bytecode_size_including_metadata_of(array: Tagged<BytecodeArray>) -> i32 {
    // SAFETY: контракт функции — валидный BytecodeArray.
    unsafe {
        let mut size = bytecode_array_size_of(array);
        let pool = constant_pool_of(array);
        if pool.ptr() != 0 {
            size += trusted_fixed_allocated_size(pool.unchecked_cast::<TrustedFixedArray>());
        }
        let handler = handler_table_of(array);
        if handler.ptr() != 0 {
            size += trusted_byte_allocated_size(handler.unchecked_cast::<TrustedByteArray>());
        }
        let table = bytecode_raw_source_table_of(array);
        if table.ptr() != 0 {
            size += trusted_byte_allocated_size(table.unchecked_cast::<TrustedByteArray>());
        }
        size
    }
}

/// Выбирает таблицу позиций BytecodeArray (SourcePositionTable эталона):
/// слот как Object при непустом значении, иначе переданная пустая корневая.
///
/// Вход: `array`; `empty_table`. Выход: таблица или пустая.
/// Зависимости: [`bytecode_raw_source_table_of`]. Побочные эффекты: нет.
///
/// # Safety
/// Объект обязан быть валидным BytecodeArray; требование безопасности.
pub unsafe fn bytecode_source_position_table(array: Tagged<BytecodeArray>, empty_table: Tagged<Object>) -> Tagged<Object> {
    // SAFETY: контракт функции — валидный BytecodeArray.
    unsafe {
        let table = bytecode_raw_source_table_of(array);
        if table.ptr() == 0 {
            empty_table
        } else {
            table
        }
    }
}

#[cfg(test)]
mod tests {
    use super::super::bytecode_array::{length_of as bytecode_length_of, set_constant_pool, set_handler_table, set_source_position_table};
    use super::super::code::{initialize_flags, set_instruction_size_of, set_metadata_size_of, set_raw_instruction_stream};
    use super::super::code_kind::CodeKind;
    use super::super::code_metadata::*;
    use super::super::smi::from_int;
    use super::super::tagged::{
        BytecodeArray, Code, InstructionStream, Object, ProtectedFixedArray, Tagged, TrustedByteArray,
        TrustedFixedArray,
    };
    use super::super::tagged_field::{NoWriteBarrier, WriteBarrierMode};

    /// Буферы Code (88), InstructionStream (64), доверенных массивов (64), BytecodeArray (96).
    #[repr(align(8))]
    struct CodeBuffer([u8; 88]);
    #[repr(align(8))]
    struct StreamBuffer([u8; 64]);
    #[repr(align(8))]
    struct TrustedBuffer([u8; 64]);
    #[repr(align(8))]
    struct BytecodeBuffer([u8; 96]);

    /// Проверяет body_size, размеры с метаданными и выбор таблицы позиций Code.
    #[test]
    fn code_metadata_sizes_and_table_choice() {
        let mut code_buf = CodeBuffer([0u8; 88]);
        let mut stream_buf = StreamBuffer([0u8; 64]);
        let mut reloc_buf = TrustedBuffer([0u8; 64]);
        let mut deopt_buf = TrustedBuffer([0u8; 64]);
        let code_base = std::ptr::addr_of_mut!(code_buf.0) as usize;
        let stream_base = std::ptr::addr_of_mut!(stream_buf.0) as usize;
        let reloc_base = std::ptr::addr_of_mut!(reloc_buf.0) as usize;
        let deopt_base = std::ptr::addr_of_mut!(deopt_buf.0) as usize;
        let code = Tagged::<Code>::from_heap_address(code_base);
        let stream = Tagged::<InstructionStream>::from_heap_address(stream_base);
        let empty = Tagged::<Object>::from_raw(0x1801);
        let baseline_table = Tagged::<Object>::from_raw(0x1802);
        let own_table = Tagged::<Object>::from_raw(0x1803);
        // SAFETY: объекты внутри валидных выровненных буферов.
        unsafe {
            initialize_flags(code, CodeKind::Builtin, false, true);
            set_instruction_size_of(code, 100);
            set_metadata_size_of(code, 20);
            assert_eq!(body_size_of(code), 120);
            assert_eq!(instruction_stream_object_size_of(code), 192);
            assert_eq!(relocation_size_of(code), 0);
            // Без таблицы позиций возвращается пустая корневая таблица.
            assert_eq!(code_source_position_table(code, empty, baseline_table), empty);
            super::super::code::set_source_position_table(
                code,
                own_table,
                WriteBarrierMode::SkipWriteBarrier,
                &mut NoWriteBarrier,
            );
            assert_eq!(code_source_position_table(code, empty, baseline_table), own_table);
            // Baseline берёт таблицу из байткода (параметр вызывающего слоя).
            initialize_flags(code, CodeKind::Baseline, false, false);
            assert_eq!(code_source_position_table(code, empty, baseline_table), baseline_table);
            initialize_flags(code, CodeKind::Maglev, false, true);
            // InstructionStream с relocation-информацией длиной 10.
            std::ptr::write((reloc_base + 8) as *mut u32, 10);
            let reloc = Tagged::<TrustedByteArray>::from_heap_address(reloc_base);
            super::super::instruction_stream::set_relocation_info_slot(
                stream,
                reloc.unchecked_cast::<Object>(),
                WriteBarrierMode::SkipWriteBarrier,
                &mut NoWriteBarrier,
            );
            set_raw_instruction_stream(
                code,
                stream.unchecked_cast::<Object>(),
                WriteBarrierMode::SkipWriteBarrier,
                &mut NoWriteBarrier,
            );
            assert_eq!(relocation_size_of(code), 10);
            // DeoptimizationData длиной 18 элементов: 16 + 18*8 = 160.
            std::ptr::write((deopt_base + 8) as *mut u32, 18);
            let deopt = Tagged::<ProtectedFixedArray>::from_heap_address(deopt_base);
            super::super::code::set_deoptimization_data(
                code,
                deopt.unchecked_cast::<Object>(),
                WriteBarrierMode::SkipWriteBarrier,
                &mut NoWriteBarrier,
            );
            assert_eq!(deoptimization_data_size_of(code), 160);
            assert_eq!(size_including_metadata_of(code), 192 + 10 + 160);
        }
    }

    /// Проверяет размеры BytecodeArray с метаданными и выбор его таблицы позиций.
    #[test]
    fn bytecode_array_metadata_sizes() {
        let mut bc_buf = BytecodeBuffer([0u8; 96]);
        let mut pool_buf = TrustedBuffer([0u8; 64]);
        let mut handler_buf = TrustedBuffer([0u8; 64]);
        let bc_base = std::ptr::addr_of_mut!(bc_buf.0) as usize;
        let pool_base = std::ptr::addr_of_mut!(pool_buf.0) as usize;
        let handler_base = std::ptr::addr_of_mut!(handler_buf.0) as usize;
        let array = Tagged::<BytecodeArray>::from_heap_address(bc_base);
        let empty = Tagged::<Object>::from_raw(0x1901);
        // SAFETY: объекты внутри валидных выровненных буферов.
        unsafe {
            std::ptr::write((bc_base + 8) as *mut usize, from_int(4).ptr());
            assert_eq!(bytecode_length_of(array), 4);
            assert_eq!(bytecode_array_size_of(array), 72);
            assert_eq!(bytecode_size_including_metadata_of(array), 72);
            assert_eq!(bytecode_source_position_table(array, empty), empty);
            std::ptr::write((pool_base + 8) as *mut u32, 2);
            let pool = Tagged::<TrustedFixedArray>::from_heap_address(pool_base);
            set_constant_pool(array, pool.unchecked_cast::<Object>(), WriteBarrierMode::SkipWriteBarrier, &mut NoWriteBarrier);
            std::ptr::write((handler_base + 8) as *mut u32, 5);
            let handler = Tagged::<TrustedByteArray>::from_heap_address(handler_base);
            set_handler_table(array, handler.unchecked_cast::<Object>(), WriteBarrierMode::SkipWriteBarrier, &mut NoWriteBarrier);
            assert_eq!(bytecode_size_including_metadata_of(array), 72 + 32 + 24);
            let table = Tagged::<Object>::from_raw(0x1902);
            set_source_position_table(array, table, WriteBarrierMode::SkipWriteBarrier, &mut NoWriteBarrier);
            assert_eq!(bytecode_source_position_table(array, empty), table);
        }
    }
}
