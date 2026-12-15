//! Порт обёртки `AbstractCode` из `abstract-code.h` и
//! `abstract-code-inl.h` эталона R0.
//!
//! AbstractCode — не настоящий объект, а представление
//! Union<Code, BytecodeArray> с диспетчеризацией веток по
//! instance type map (IsCode/IsBytecodeArray) в оригинале.
//! Сгенерированные значения instance type относятся к слою
//! генератора Torque/metagen (см. instance_type.rs: портированы
//! только строковые значения заголовка), поэтому здесь ветка
//! передаётся явно типом аргумента, а касты GetCode/
//! GetBytecodeArray — unchecked-приведениями битов SbxCast
//! эталона. SourcePositionTable и SizeIncludingMetadata требуют
//! isolate/метаданных и относятся к слоям Code/BytecodeArray.


use super::bytecode_array::{length_of as bytecode_length_of, object_size_for, K_BC_BYTES_OFFSET};
use super::code::{builtin_id_bits_of, has_instruction_stream, instruction_size_of, kind_of, K_NO_BUILTIN_ID};
use super::code_kind::CodeKind;
use super::tagged::{AbstractCode, BytecodeArray, Code, Tagged, K_HEAP_OBJECT_TAG};

/// Представляет Code как AbstractCode теми же битами (ToUnionType эталона).
///
/// Вход: `code`. Выход: абстрактное представление.
/// Зависимости: нет. Побочные эффекты: нет.
pub const fn code_to_abstract(code: Tagged<Code>) -> Tagged<AbstractCode> {
    code.unchecked_cast()
}

/// Представляет BytecodeArray как AbstractCode теми же битами.
///
/// Вход: `bytecode`. Выход: абстрактное представление.
/// Зависимости: нет. Побочные эффекты: нет.
pub const fn bytecode_to_abstract(bytecode: Tagged<BytecodeArray>) -> Tagged<AbstractCode> {
    bytecode.unchecked_cast()
}

/// Достаёт Code из абстрактного представления unchecked-кастом
/// (GetCode/SbxCast эталона; map-проверка — слой генератора типов).
///
/// Вход: `abstract_code`. Выход: Code теми же битами.
/// Зависимости: нет. Побочные эффекты: нет.
pub const fn get_code(abstract_code: Tagged<AbstractCode>) -> Tagged<Code> {
    abstract_code.unchecked_cast()
}

/// Достаёт BytecodeArray из абстрактного представления unchecked-кастом
/// (GetBytecodeArray/SbxCast эталона).
///
/// Вход: `abstract_code`. Выход: BytecodeArray теми же битами.
/// Зависимости: нет. Побочные эффекты: нет.
pub const fn get_bytecode_array(abstract_code: Tagged<AbstractCode>) -> Tagged<BytecodeArray> {
    abstract_code.unchecked_cast()
}

/// Вид кода в Code-ветке (kind() эталона для Code).
///
/// Вход: `code`. Выход: вид кода.
/// Зависимости: kind_of. Побочные эффекты: нет.
///
/// # Safety
/// Объект обязан быть валидным Code; требование безопасности.
pub unsafe fn kind_of_code_branch(code: Tagged<Code>) -> CodeKind {
    // SAFETY: контракт функции — валидный Code.
    unsafe {
        kind_of(code)
    }
}

/// Вид кода в BytecodeArray-ветке всегда INTERPRETED_FUNCTION (kind() эталона).
///
/// Вход: `bytecode` для симметрии ветки. Выход: интерпретируемый вид.
/// Зависимости: нет. Побочные эффекты: нет.
pub const fn kind_of_bytecode_branch(_bytecode: Tagged<BytecodeArray>) -> CodeKind {
    CodeKind::InterpretedFunction
}

/// Биты builtin id в Code-ветке (builtin_id() эталона для Code).
///
/// Вход: `code`. Выход: сырой builtin id.
/// Зависимости: [`builtin_id_bits_of`]. Побочные эффекты: нет.
///
/// # Safety
/// Объект обязан быть валидным Code; требование безопасности.
pub unsafe fn builtin_id_bits_of_code_branch(code: Tagged<Code>) -> i16 {
    // SAFETY: контракт функции — валидный Code.
    unsafe {
        builtin_id_bits_of(code)
    }
}

/// Builtin id в BytecodeArray-ветке всегда отсутствует (kNoBuiltinId эталона).
///
/// Вход: `bytecode`. Выход: K_NO_BUILTIN_ID.
/// Зависимости: нет. Побочные эффекты: нет.
pub const fn builtin_id_bits_of_bytecode_branch(_bytecode: Tagged<BytecodeArray>) -> i16 {
    K_NO_BUILTIN_ID
}

/// Размер инструкций в Code-ветке (InstructionSize эталона для Code).
///
/// Вход: `code`. Выход: instruction_size.
/// Зависимости: [`instruction_size_of`]. Побочные эффекты: нет.
///
/// # Safety
/// Объект обязан быть валидным Code; требование безопасности.
pub unsafe fn instruction_size_of_code_branch(code: Tagged<Code>) -> i32 {
    // SAFETY: контракт функции — валидный Code.
    unsafe {
        instruction_size_of(code)
    }
}

/// Размер инструкций в BytecodeArray-ветке равен длине байткода
/// (InstructionSize эталона для BytecodeArray).
///
/// Вход: `bytecode`. Выход: длина.
/// Зависимости: [`bytecode_length_of`]. Побочные эффекты: нет.
///
/// # Safety
/// Объект обязан быть валидным BytecodeArray; требование безопасности.
pub unsafe fn instruction_size_of_bytecode_branch(bytecode: Tagged<BytecodeArray>) -> i32 {
    // SAFETY: контракт функции — валидный BytecodeArray.
    unsafe {
        bytecode_length_of(bytecode)
    }
}

/// Есть ли instruction stream (has_instruction_stream эталона:
/// DCHECK-ветка только Code).
///
/// Вход: `code`. Выход: признак наличия.
/// Зависимости: [`has_instruction_stream`]. Побочные эффекты: нет.
///
/// # Safety
/// Объект обязан быть валидным Code; требование безопасности.
pub unsafe fn has_instruction_stream_of_code_branch(code: Tagged<Code>) -> bool {
    // SAFETY: контракт функции — валидный Code.
    unsafe {
        has_instruction_stream(code)
    }
}

/// Адрес первого байта байткода (GetFirstBytecodeAddress эталона):
/// адрес объекта без тега плюс kBytesOffset.
///
/// Вход: `bytecode`. Выход: адрес байтов.
/// Зависимости: нет. Побочные эффекты: нет.
pub const fn bytecode_branch_first_bytecode_address(bytecode: Tagged<BytecodeArray>) -> usize {
    bytecode.ptr().wrapping_sub(K_HEAP_OBJECT_TAG) + K_BC_BYTES_OFFSET
}

/// Внутри ли диапазона объекта адрес (contains эталона для
/// BytecodeArray: адрес объекта без тега ≤ pc ≤ адрес + Size).
///
/// Вход: `bytecode`; `pc`. Выход: признак попадания.
/// Зависимости: [`bytecode_length_of`], [`object_size_for`]. Побочные эффекты: нет.
///
/// # Safety
/// Объект обязан быть валидным BytecodeArray; требование безопасности.
pub unsafe fn bytecode_branch_contains(bytecode: Tagged<BytecodeArray>, pc: usize) -> bool {
    // SAFETY: контракт функции — валидный BytecodeArray.
    unsafe {
        let address = bytecode.ptr().wrapping_sub(K_HEAP_OBJECT_TAG);
        let size = object_size_for(bytecode_length_of(bytecode));
        address <= pc && pc <= address + size
    }
}

#[cfg(test)]
mod tests {
    use super::super::abstract_code::*;
    use super::super::bytecode_array::length_of as bytecode_length_of;
    use super::super::code_kind::CodeKind;
    use super::super::smi::from_int;
    use super::super::tagged::{AbstractCode, BytecodeArray, Code, Tagged};

    /// Буферы Code (88) и BytecodeArray (64 заголовок + 16 байт).
    #[repr(align(8))]
    struct CodeBuffer([u8; 88]);
    #[repr(align(8))]
    struct BytecodeBuffer([u8; 80]);

    /// Проверяет ветки Code/BytecodeArray и касты AbstractCode.
    #[test]
    fn abstract_code_branches() {
        let mut code_buf = CodeBuffer([0u8; 88]);
        let mut bc_buf = BytecodeBuffer([0u8; 80]);
        let code_base = std::ptr::addr_of_mut!(code_buf.0) as usize;
        let bc_base = std::ptr::addr_of_mut!(bc_buf.0) as usize;
        let code = Tagged::<Code>::from_heap_address(code_base);
        let bytecode = Tagged::<BytecodeArray>::from_heap_address(bc_base);
        // SAFETY: объекты внутри валидных выровненных буферов.
        unsafe {
            super::super::code::initialize_flags(code, CodeKind::Maglev, false, true);
            super::super::code::set_instruction_size_of(code, 1234);
            super::super::code::set_builtin_id_bits(code, 42);
            std::ptr::write((bc_base + 8) as *mut usize, from_int(4).ptr());
            assert_eq!(bytecode_length_of(bytecode), 4);
            assert_eq!(code_to_abstract(code), Tagged::<AbstractCode>::from_raw(code.ptr()));
            assert_eq!(bytecode_to_abstract(bytecode).ptr(), bytecode.ptr());
            assert_eq!(get_code(code_to_abstract(code)), code);
            assert_eq!(get_bytecode_array(bytecode_to_abstract(bytecode)), bytecode);
            assert_eq!(kind_of_code_branch(code), CodeKind::Maglev);
            assert_eq!(kind_of_bytecode_branch(bytecode), CodeKind::InterpretedFunction);
            assert_eq!(builtin_id_bits_of_code_branch(code), 42);
            assert_eq!(builtin_id_bits_of_bytecode_branch(bytecode), -1);
            assert_eq!(instruction_size_of_code_branch(code), 1234);
            assert_eq!(instruction_size_of_bytecode_branch(bytecode), 4);
            assert_eq!(bytecode_branch_first_bytecode_address(bytecode), bc_base + 64);
            assert!(bytecode_branch_contains(bytecode, bc_base));
            assert!(bytecode_branch_contains(bytecode, bc_base + 72));
            assert!(!bytecode_branch_contains(bytecode, bc_base + 73));
            assert!(!bytecode_branch_contains(bytecode, bc_base - 1));
            assert!(!has_instruction_stream_of_code_branch(code));
            super::super::code::set_raw_instruction_stream(
                code,
                Tagged::<super::super::tagged::Object>::from_raw(0x1701),
                super::super::tagged_field::WriteBarrierMode::SkipWriteBarrier,
                &mut super::super::tagged_field::NoWriteBarrier,
            );
            assert!(has_instruction_stream_of_code_branch(code));
        }
    }
}
