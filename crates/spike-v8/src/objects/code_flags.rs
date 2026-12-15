//! Флаги, вид кода и примитивные поля `Code` из `code.h`/`code-inl.h`
//! эталона R0 (вынесено из code.rs по пределу 600 строк; реэкспорт оттуда).
//!
//! flags u32 @52 relaxed: kind @0 (4 бита), is_disabled_builtin @4,
//! is_turbofanned @5, is_context_specialized @6,
//! marked_for_deoptimization @7, embedded_objects_cleared @8,
//! can_have_weak_objects @9 (gearbox-бит отсутствует в целевой сборке).

use super::code::{
    code_address, K_CODE_BUILTIN_ID_OFFSET, K_CODE_CODE_COMMENTS_OFFSET_OFFSET, K_CODE_FLAGS_OFFSET,
    K_CODE_HANDLER_TABLE_OFFSET_OFFSET, K_CODE_INLINED_BYTECODE_SIZE_OFFSET, K_CODE_INSTRUCTION_SIZE_OFFSET,
    K_CODE_METADATA_SIZE_OFFSET, K_CODE_OSR_OFFSET_OFFSET, K_CODE_PARAMETER_COUNT_OFFSET,
    K_CODE_UNWINDING_INFO_OFFSET_OFFSET, K_NO_BUILTIN_ID,
};
use super::code_kind::CodeKind;
use super::tagged::{Code, Tagged};
use crate::base::bit_field::BitField;
use std::sync::atomic::{AtomicU32, Ordering};

/// Битовое поле вида кода в flags (сдвиг 0 размер 4).
pub type KindField = BitField<CodeKind, u32, 0, 4>;
/// Бит is_disabled_builtin в flags (сдвиг 4).
pub type IsDisabledBuiltinField = BitField<bool, u32, 4, 1>;
/// Бит is_turbofanned в flags (сдвиг 5).
pub type IsTurbofannedField = BitField<bool, u32, 5, 1>;
/// Бит is_context_specialized в flags (сдвиг 6).
pub type IsContextSpecializedField = BitField<bool, u32, 6, 1>;
/// Бит marked_for_deoptimization в flags (сдвиг 7).
pub type MarkedForDeoptimizationField = BitField<bool, u32, 7, 1>;
/// Бит embedded_objects_cleared в flags (сдвиг 8).
pub type EmbeddedObjectsClearedField = BitField<bool, u32, 8, 1>;
/// Бит can_have_weak_objects в flags (сдвиг 9).
pub type CanHaveWeakObjectsField = BitField<bool, u32, 9, 1>;

/// Атомарное представление flags_.
///
/// Вход: `code`. Выход: ссылка на AtomicU32 флагов.
/// Зависимости: [`code_address`]. Побочные эффекты: нет.
///
/// # Safety
/// Объект обязан быть валидным Code; требование безопасности.
unsafe fn flags_atomic<'a>(code: Tagged<Code>) -> &'a AtomicU32 {
    // SAFETY: контракт помощника — валидное выровненное поле флагов.
    unsafe {
        &*((code_address(code) + K_CODE_FLAGS_OFFSET) as *const AtomicU32)
    }
}

/// Relaxed-чтение flags_ (DECL_RELAXED_UINT32_ACCESSORS эталона).
///
/// Вход: `code`. Выход: слово флагов. Зависимости: [`flags_atomic`]. Побочные эффекты: нет.
///
/// # Safety
/// Объект обязан быть валидным Code; требование безопасности.
pub unsafe fn flags_relaxed(code: Tagged<Code>) -> u32 {
    // SAFETY: контракт функции — валидный Code.
    unsafe {
        flags_atomic(code).load(Ordering::Relaxed)
    }
}

/// Relaxed-запись flags_.
///
/// Вход: `code`; `value`. Выход: нет. Зависимости: [`flags_atomic`]. Побочные эффекты: записывает поле.
///
/// # Safety
/// Объект обязан быть валидным изменяемым Code; требование безопасности.
pub unsafe fn set_flags_relaxed(code: Tagged<Code>, value: u32) {
    // SAFETY: контракт функции — валидный изменяемый Code.
    unsafe {
        flags_atomic(code).store(value, Ordering::Relaxed);
    }
}

/// Вид кода из поля KindField флагов (kind() эталона, relaxed).
///
/// Вход: `code`. Выход: вид кода. Зависимости: [`flags_relaxed`]. Побочные эффекты: паника при недопустимых битах вида.
///
/// # Safety
/// Объект обязан быть валидным Code; требование безопасности.
pub unsafe fn kind_of(code: Tagged<Code>) -> CodeKind {
    // SAFETY: контракт функции — валидный Code.
    unsafe {
        KindField::decode(flags_relaxed(code))
    }
}

/// Инициализирует flags из вида и двух битов (initialize_flags эталона;
/// DCHECK: интерпретируемый код инициализацию не проходит).
///
/// Вход: `code`; `kind` не Interpreted; `context_specialized`; `turbofanned`. Выход: нет.
/// Зависимости: [`set_flags_relaxed`]. Побочные эффекты: перезаписывает слово флагов; паника для Interpreted.
///
/// # Safety
/// Объект обязан быть валидным изменяемым Code; требование безопасности.
pub unsafe fn initialize_flags(code: Tagged<Code>, kind: CodeKind, context_specialized: bool, turbofanned: bool) {
    assert!(kind != CodeKind::InterpretedFunction, "initialize_flags: интерпретируемый код запрещён");
    // SAFETY: контракт функции — валидный изменяемый Code.
    unsafe {
        let value = KindField::encode(kind)
            | IsContextSpecializedField::encode(context_specialized)
            | IsTurbofannedField::encode(turbofanned);
        set_flags_relaxed(code, value);
    }
}

macro_rules! flag_bit {
    ($getter:ident, $bit:ty) => {
        /// Читает булев бит flags Code.
        ///
        /// Вход: `code`. Выход: значение бита. Зависимости: [`flags_relaxed`]. Побочные эффекты: нет.
        ///
        /// # Safety
        /// Объект обязан быть валидным Code; требование безопасности.
        pub unsafe fn $getter(code: Tagged<Code>) -> bool {
            // SAFETY: контракт аксессора — валидный Code.
            unsafe {
                <$bit>::decode(flags_relaxed(code))
            }
        }
    };
    ($getter:ident, $setter:ident, $bit:ty) => {
        /// Читает булев бит flags Code.
        ///
        /// Вход: `code`. Выход: значение бита. Зависимости: [`flags_relaxed`]. Побочные эффекты: нет.
        ///
        /// # Safety
        /// Объект обязан быть валидным Code; требование безопасности.
        pub unsafe fn $getter(code: Tagged<Code>) -> bool {
            // SAFETY: контракт аксессора — валидный Code.
            unsafe {
                <$bit>::decode(flags_relaxed(code))
            }
        }

        /// Записывает булев бит flags Code сохранением остальных битов.
        ///
        /// Вход: `code`; `value`. Выход: нет.
        /// Зависимости: [`flags_relaxed`], [`set_flags_relaxed`]. Побочные эффекты: записывает флаги.
        ///
        /// # Safety
        /// Объект обязан быть валидным изменяемым Code; требование безопасности.
        pub unsafe fn $setter(code: Tagged<Code>, value: bool) {
            // SAFETY: контракт аксессора — валидный изменяемый Code.
            unsafe {
                set_flags_relaxed(code, <$bit>::update(flags_relaxed(code), value));
            }
        }
    };
}

flag_bit!(is_disabled_builtin, set_is_disabled_builtin, IsDisabledBuiltinField);
flag_bit!(is_turbofanned, IsTurbofannedField);
flag_bit!(is_context_specialized, IsContextSpecializedField);
flag_bit!(marked_for_deoptimization, set_marked_for_deoptimization, MarkedForDeoptimizationField);
flag_bit!(embedded_objects_cleared, set_embedded_objects_cleared, EmbeddedObjectsClearedField);
flag_bit!(can_have_weak_objects, set_can_have_weak_objects, CanHaveWeakObjectsField);

/// Есть ли builtin по id (is_builtin эталона: id не равен kNoBuiltinId).
///
/// Вход: `code`. Выход: признак builtin. Зависимости: [`builtin_id_bits_of`]. Побочные эффекты: нет.
///
/// # Safety
/// Объект обязан быть валидным Code; требование безопасности.
pub unsafe fn is_builtin(code: Tagged<Code>) -> bool {
    // SAFETY: контракт функции — валидный Code.
    unsafe {
        builtin_id_bits_of(code) != K_NO_BUILTIN_ID
    }
}

/// Оптимизированный ли код (is_optimized_code эталона).
///
/// Вход: `code`. Выход: признак вида. Зависимости: [`kind_of`]. Побочные эффекты: нет.
///
/// # Safety
/// Объект обязан быть валидным Code; требование безопасности.
pub unsafe fn is_optimized_code(code: Tagged<Code>) -> bool {
    // SAFETY: контракт функции — валидный Code.
    unsafe {
        super::code_kind::is_optimized_js_function(kind_of(code))
    }
}

/// Wasm-код ли по виду WASM_FUNCTION (is_wasm_code эталона).
///
/// Вход: `code`. Выход: признак вида. Зависимости: [`kind_of`]. Побочные эффекты: нет.
///
/// # Safety
/// Объект обязан быть валидным Code; требование безопасности.
pub unsafe fn is_wasm_code(code: Tagged<Code>) -> bool {
    // SAFETY: контракт функции — валидный Code.
    unsafe {
        kind_of(code) == CodeKind::WasmFunction
    }
}

/// Maglev-код ли по виду (is_maglevved эталона).
///
/// Вход: `code`. Выход: признак вида. Зависимости: [`kind_of`]. Побочные эффекты: нет.
///
/// # Safety
/// Объект обязан быть валидным Code; требование безопасности.
pub unsafe fn is_maglevved(code: Tagged<Code>) -> bool {
    // SAFETY: контракт функции — валидный Code.
    unsafe {
        kind_of(code) == CodeKind::Maglev
    }
}

macro_rules! prim_field {
    ($getter:ident, $setter:ident, $ty:ty, $offset:ident) => {
        /// Читает примитивное поле Code обычной загрузкой.
        ///
        /// Вход: `code`. Выход: значение поля. Зависимости: [`code_address`]. Побочные эффекты: нет.
        ///
        /// # Safety
        /// Объект обязан быть валидным Code; требование безопасности.
        pub unsafe fn $getter(code: Tagged<Code>) -> $ty {
            // SAFETY: контракт аксессора — валидный Code.
            unsafe {
                std::ptr::read((code_address(code) + $offset) as *const $ty)
            }
        }

        /// Записывает примитивное поле Code обычной записью.
        ///
        /// Вход: `code`; `value`. Выход: нет. Зависимости: [`code_address`]. Побочные эффекты: записывает поле.
        ///
        /// # Safety
        /// Объект обязан быть валидным изменяемым Code; требование безопасности.
        pub unsafe fn $setter(code: Tagged<Code>, value: $ty) {
            // SAFETY: контракт аксессора — валидный изменяемый Code.
            unsafe {
                std::ptr::write((code_address(code) + $offset) as *mut $ty, value);
            }
        }
    };
}

prim_field!(instruction_size_of, set_instruction_size_of, i32, K_CODE_INSTRUCTION_SIZE_OFFSET);
prim_field!(metadata_size_of, set_metadata_size_of, i32, K_CODE_METADATA_SIZE_OFFSET);
prim_field!(inlined_bytecode_size_of, set_inlined_bytecode_size_of, u32, K_CODE_INLINED_BYTECODE_SIZE_OFFSET);
prim_field!(osr_offset_of, set_osr_offset_of, i32, K_CODE_OSR_OFFSET_OFFSET);
prim_field!(handler_table_offset_of, set_handler_table_offset_of, i32, K_CODE_HANDLER_TABLE_OFFSET_OFFSET);
prim_field!(unwinding_info_offset_of, set_unwinding_info_offset_of, i32, K_CODE_UNWINDING_INFO_OFFSET_OFFSET);
prim_field!(code_comments_offset_of, set_code_comments_offset_of, i32, K_CODE_CODE_COMMENTS_OFFSET_OFFSET);
prim_field!(parameter_count_of, set_parameter_count_of, u16, K_CODE_PARAMETER_COUNT_OFFSET);
prim_field!(builtin_id_bits_of, set_builtin_id_bits, i16, K_CODE_BUILTIN_ID_OFFSET);

/// Число параметров без приёмника (parameter_count_without_receiver эталона).
///
/// Вход: `code`. Выход: счёт без приёмника с wrapping-вычитанием эталона.
/// Зависимости: [`parameter_count_of`]. Побочные эффекты: нет.
///
/// # Safety
/// Объект обязан быть валидным Code; требование безопасности.
pub unsafe fn parameter_count_without_receiver_of(code: Tagged<Code>) -> u16 {
    // SAFETY: контракт функции — валидный Code.
    unsafe {
        parameter_count_of(code).wrapping_sub(1)
    }
}

