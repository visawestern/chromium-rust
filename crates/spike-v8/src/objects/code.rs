//! Порт полей `Code` из `code.h`/`code-inl.h` (раскладка
//! CODE_DATA_FIELDS) и `CodeWrapper` эталона R0 для 64-битной цели.
//!
//! База ExposedTrustedObject в целевой схеме спайка без sandbox-поля
//! self_indirect_pointer_ имеет размер 8 (sizeof HeapObject); при
//! включённом sandbox база была бы 16 — смещения ниже даны для
//! схемы без сжатия указателей из модуля objects. Раскладка от базы:
//! deoptimization_data_or_interpreter_data (защищённый указатель,
//! здесь слот Object) @8, position_table @16, wrapper @24,
//! instruction_stream @32, затем untagged-часть: instruction_start
//! (слово внешнего указателя @40, без sandbox-тега — слой sandbox),
//! dispatch_handle u32 @48 (plain чтение, relaxed запись эталона),
//! flags u32 @52 relaxed, instruction_size @56, metadata_size @60,
//! inlined_bytecode_size @64, osr_offset @68, handler_table_offset
//! @72, unwinding_info_offset @76, code_comments_offset @80
//! (constant_pool_offset на x64 отсутствует: размер поля 0),
//! parameter_count u16 @84, builtin_id i16 @86; jump_table_info
//! отсутствует в целевой сборке (disassembler выключен по реестру
//! gn-args: debugging features false). Размер 88, padding после
//! unaligned_size пуст. Биты flags (без gearbox): kind @0 (4 бита),
//! is_disabled_builtin @4, is_turbofanned @5, is_context_specialized
//! @6, marked_for_deoptimization @7, embedded_objects_cleared @8,
//! can_have_weak_objects @9. Типизированные геттеры слотов
//! (DeoptimizationData/BytecodeArray/TrustedByteArray/
//! InstructionStream) возвращают слот как Object с проверками вида
//! эталона — приведение типов относится к слоям этих объектов.
//! CodeAsData/релякации/дизассемблер — слои codegen.


use super::code_kind::{code_kind_uses_deoptimization_data, CodeKind};
use super::tagged::{Code, CodeWrapper, HeapObject, Object, Tagged, K_HEAP_OBJECT_TAG};
use super::tagged_field::{WriteBarrierHook, WriteBarrierMode};
use super::tagged_member::TaggedMember;
pub use super::code_flags::*;
pub use super::code_tables::*;
use std::sync::atomic::{AtomicU32, Ordering};

/// Размер базы ExposedTrustedObject в целевой схеме без sandbox-поля.
pub const K_EXPOSED_TRUSTED_OBJECT_SIZE: usize = 8;
/// Смещение deoptimization_data_or_interpreter_data_ в Code.
pub const K_CODE_DEOPTIMIZATION_DATA_OR_INTERPRETER_DATA_OFFSET: usize = 8;
/// Смещение position_table_ в Code.
pub const K_CODE_POSITION_TABLE_OFFSET: usize = 16;
/// Смещение wrapper_ в Code.
pub const K_CODE_WRAPPER_OFFSET: usize = 24;
/// Смещение instruction_stream_ в Code.
pub const K_CODE_INSTRUCTION_STREAM_OFFSET: usize = 32;
/// Смещение instruction_start_ в Code.
pub const K_CODE_INSTRUCTION_START_OFFSET: usize = 40;
/// Смещение dispatch_handle_ в Code.
pub const K_CODE_DISPATCH_HANDLE_OFFSET: usize = 48;
/// Смещение flags_ в Code.
pub const K_CODE_FLAGS_OFFSET: usize = 52;
/// Смещение instruction_size_ в Code.
pub const K_CODE_INSTRUCTION_SIZE_OFFSET: usize = 56;
/// Смещение metadata_size_ в Code.
pub const K_CODE_METADATA_SIZE_OFFSET: usize = 60;
/// Смещение inlined_bytecode_size_ в Code.
pub const K_CODE_INLINED_BYTECODE_SIZE_OFFSET: usize = 64;
/// Смещение osr_offset_ в Code.
pub const K_CODE_OSR_OFFSET_OFFSET: usize = 68;
/// Смещение handler_table_offset_ в Code.
pub const K_CODE_HANDLER_TABLE_OFFSET_OFFSET: usize = 72;
/// Смещение unwinding_info_offset_ в Code.
pub const K_CODE_UNWINDING_INFO_OFFSET_OFFSET: usize = 76;
/// Смещение code_comments_offset_ в Code (constant_pool отсутствует на x64).
pub const K_CODE_CODE_COMMENTS_OFFSET_OFFSET: usize = 80;
/// Смещение parameter_count_ в Code.
pub const K_CODE_PARAMETER_COUNT_OFFSET: usize = 84;
/// Смещение builtin_id_ в Code.
pub const K_CODE_BUILTIN_ID_OFFSET: usize = 86;
/// Конец untagged-полей Code до паддинга (kUnalignedSize в эталоне).
pub const K_CODE_UNALIGNED_SIZE: usize = 88;
/// Размер объекта Code в байтах (kSize в эталоне).
pub const K_CODE_SIZE: usize = 88;
/// Смещение code_ в CodeWrapper.
pub const K_CODE_WRAPPER_CODE_OFFSET: usize = 8;
/// Размер объекта CodeWrapper в байтах.
pub const K_CODE_WRAPPER_SIZE: usize = 16;
/// Сентинел отсутствия builtin (`Builtin::kNoBuiltinId` в эталоне).
pub const K_NO_BUILTIN_ID: i16 = -1;

/// Адрес объекта Code без тега.
///
/// Вход: `code`. Выход: адрес в куче. Зависимости: нет. Побочные эффекты: нет.
pub(super) const fn code_address(code: Tagged<Code>) -> usize {
    code.ptr().wrapping_sub(K_HEAP_OBJECT_TAG)
}
/// Ссылка на TaggedMember-поле Code по смещению.
///
/// Вход: `code`; `offset`. Выход: ссылка на член поля.
/// Зависимости: [`code_address`]. Побочные эффекты: нет.
///
/// # Safety
/// Смещение обязано указывать на валидное TaggedMember-поле; требование безопасности.
unsafe fn member_at<'a, T>(code: Tagged<Code>, offset: usize) -> &'a TaggedMember<T> {
    // SAFETY: контракт помощника — валидное поле Code по смещению.
    unsafe {
        &*((code_address(code) + offset) as *const TaggedMember<T>)
    }
}
macro_rules! code_object_slot {
    ($getter:ident, $setter:ident, $ty:ty, $offset:ident) => {
        /// Читает слот Code обычной загрузкой.
        ///
        /// Вход: `code`. Выход: значение слота. Зависимости: [`member_at`]. Побочные эффекты: нет.
        ///
        /// # Safety
        /// Объект обязан быть валидным Code; требование безопасности.
        pub unsafe fn $getter(code: Tagged<Code>) -> Tagged<$ty> {
            // SAFETY: контракт аксессора — валидный Code.
            unsafe {
                member_at::<$ty>(code, $offset).load()
            }
        }
        /// Записывает слот Code с барьером.
        ///
        /// Вход: `code`; `value`; `mode`; `barrier`. Выход: нет.
        /// Зависимости: [`member_at`]. Побочные эффекты: записывает поле и вызывает барьер.
        ///
        /// # Safety
        /// Объект обязан быть валидным Code; требование безопасности.
        pub unsafe fn $setter<B: WriteBarrierHook>(
            code: Tagged<Code>,
            value: Tagged<$ty>,
            mode: WriteBarrierMode,
            barrier: &mut B,
        ) {
            // SAFETY: контракт аксессора — валидный Code.
            unsafe {
                member_at::<$ty>(code, $offset)
                    .store_with_barrier(code.unchecked_cast::<HeapObject>(), value, mode, barrier);
            }
        }
    };
}
code_object_slot!(deoptimization_data_or_interpreter_data_of, set_deoptimization_data_or_interpreter_data, Object, K_CODE_DEOPTIMIZATION_DATA_OR_INTERPRETER_DATA_OFFSET);
code_object_slot!(position_table_of, set_position_table, Object, K_CODE_POSITION_TABLE_OFFSET);
code_object_slot!(wrapper_of, set_wrapper, CodeWrapper, K_CODE_WRAPPER_OFFSET);

/// Читает deoptimization data с проверкой вида (SBXCHECK оригинала как
/// always-active проверка; приведение к DeoptimizationData — слой данных).
///
/// Вход: `code`. Выход: слот как Object. Зависимости: [`kind_of`],
/// [`deoptimization_data_or_interpreter_data_of`]. Побочные эффекты: паника вне optimized-вида.
///
/// # Safety
/// Объект обязан быть валидным Code; требование безопасности.
pub unsafe fn deoptimization_data_of(code: Tagged<Code>) -> Tagged<Object> {
    // SAFETY: контракт функции — валидный Code.
    unsafe {
        assert!(
            code_kind_uses_deoptimization_data(kind_of(code)),
            "deoptimization_data доступна только optimized-коду"
        );
        deoptimization_data_or_interpreter_data_of(code)
    }
}
/// Записывает deoptimization data с проверкой вида и барьером.
///
/// Вход: `code`; `value`; `mode`; `barrier`. Выход: нет.
/// Зависимости: [`kind_of`], [`set_deoptimization_data_or_interpreter_data`].
/// Побочные эффекты: записывает поле; паника вне optimized-вида.
///
/// # Safety
/// Объект обязан быть валидным Code; требование безопасности.
pub unsafe fn set_deoptimization_data<B: WriteBarrierHook>(
    code: Tagged<Code>,
    value: Tagged<Object>,
    mode: WriteBarrierMode,
    barrier: &mut B,
) {
    // SAFETY: контракт функции — валидный Code.
    unsafe {
        assert!(
            code_kind_uses_deoptimization_data(kind_of(code)),
            "deoptimization_data доступна только optimized-коду"
        );
        set_deoptimization_data_or_interpreter_data(code, value, mode, barrier);
    }
}
/// Использует ли код deoptimization data по виду (uses_deoptimization_data эталона).
///
/// Вход: `code`. Выход: признак вида. Зависимости: [`kind_of`]. Побочные эффекты: нет.
///
/// # Safety
/// Объект обязан быть валидным Code; требование безопасности.
pub unsafe fn uses_deoptimization_data_of(code: Tagged<Code>) -> bool {
    // SAFETY: контракт функции — валидный Code.
    unsafe {
        code_kind_uses_deoptimization_data(kind_of(code))
    }
}
/// Читает bytecode/interpreter data с проверкой Baseline (SBXCHECK_EQ эталона).
///
/// Вход: `code`. Выход: слот как Object. Зависимости: [`kind_of`],
/// [`deoptimization_data_or_interpreter_data_of`]. Побочные эффекты: паника вне Baseline.
///
/// # Safety
/// Объект обязан быть валидным Code; требование безопасности.
pub unsafe fn bytecode_or_interpreter_data_of(code: Tagged<Code>) -> Tagged<Object> {
    // SAFETY: контракт функции — валидный Code.
    unsafe {
        assert_eq!(kind_of(code), CodeKind::Baseline, "bytecode data доступна только Baseline");
        deoptimization_data_or_interpreter_data_of(code)
    }
}
/// Записывает bytecode/interpreter data с проверкой Baseline и барьером.
///
/// Вход: `code`; `value`; `mode`; `barrier`. Выход: нет.
/// Зависимости: [`kind_of`], [`set_deoptimization_data_or_interpreter_data`].
/// Побочные эффекты: записывает поле; паника вне Baseline.
///
/// # Safety
/// Объект обязан быть валидным Code; требование безопасности.
pub unsafe fn set_bytecode_or_interpreter_data<B: WriteBarrierHook>(
    code: Tagged<Code>,
    value: Tagged<Object>,
    mode: WriteBarrierMode,
    barrier: &mut B,
) {
    // SAFETY: контракт функции — валидный Code.
    unsafe {
        assert_eq!(kind_of(code), CodeKind::Baseline, "bytecode data доступна только Baseline");
        set_deoptimization_data_or_interpreter_data(code, value, mode, barrier);
    }
}
/// Очищает deopt/interpreter слот в пустое значение (ClearProtectedPointerField эталона).
///
/// Вход: `code`. Выход: нет.
/// Зависимости: [`member_at`]. Побочные эффекты: записывает слот.
///
/// # Safety
/// Объект обязан быть валидным изменяемым Code; требование безопасности.
pub unsafe fn clear_deoptimization_data_and_interpreter_data(code: Tagged<Code>) {
    // SAFETY: контракт функции — валидный изменяемый Code.
    unsafe {
        member_at::<Object>(code, K_CODE_DEOPTIMIZATION_DATA_OR_INTERPRETER_DATA_OFFSET)
            .store_no_write_barrier(Tagged::default());
    }
}
/// Непуст ли deopt/interpreter слот (IsProtectedPointerFieldEmpty эталона).
///
/// Вход: `code`. Выход: признак непустоты. Зависимости: [`deoptimization_data_or_interpreter_data_of`]. Побочные эффекты: нет.
///
/// # Safety
/// Объект обязан быть валидным Code; требование безопасности.
pub unsafe fn has_deoptimization_data_or_interpreter_data(code: Tagged<Code>) -> bool {
    // SAFETY: контракт функции — валидный Code.
    unsafe {
        deoptimization_data_or_interpreter_data_of(code).ptr() != 0
    }
}
/// Читает raw instruction stream обычной загрузкой.
///
/// Вход: `code`. Выход: слот как Object. Зависимости: [`member_at`]. Побочные эффекты: нет.
///
/// # Safety
/// Объект обязан быть валидным Code; требование безопасности.
pub unsafe fn raw_instruction_stream_of(code: Tagged<Code>) -> Tagged<Object> {
    // SAFETY: контракт функции — валидный Code.
    unsafe {
        member_at::<Object>(code, K_CODE_INSTRUCTION_STREAM_OFFSET).load()
    }
}
/// Читает raw instruction stream с relaxed (RELAXED_GETTER эталона).
///
/// Вход: `code`. Выход: слот как Object. Зависимости: [`member_at`]. Побочные эффекты: нет.
///
/// # Safety
/// Объект обязан быть валидным Code; требование безопасности.
pub unsafe fn raw_instruction_stream_relaxed(code: Tagged<Code>) -> Tagged<Object> {
    // SAFETY: контракт функции — валидный Code.
    unsafe {
        member_at::<Object>(code, K_CODE_INSTRUCTION_STREAM_OFFSET).relaxed_load()
    }
}
/// Записывает raw instruction stream release-записью с барьером
/// (set_raw_instruction_stream эталона).
///
/// Вход: `code`; `value`; `mode`; `barrier`. Выход: нет.
/// Зависимости: [`member_at`]. Побочные эффекты: записывает поле и вызывает барьер.
///
/// # Safety
/// Объект обязан быть валидным Code; требование безопасности.
pub unsafe fn set_raw_instruction_stream<B: WriteBarrierHook>(
    code: Tagged<Code>,
    value: Tagged<Object>,
    mode: WriteBarrierMode,
    barrier: &mut B,
) {
    // SAFETY: контракт функции — валидный Code.
    unsafe {
        member_at::<Object>(code, K_CODE_INSTRUCTION_STREAM_OFFSET)
            .release_store_with_barrier(code.unchecked_cast::<HeapObject>(), value, mode, barrier);
    }
}
/// Читает instruction stream теми же битами слота (типизированный
/// InstructionStream — слой InstructionStream; здесь возврат Object).
///
/// Вход: `code`. Выход: слот инструкций. Зависимости: [`raw_instruction_stream_of`]. Побочные эффекты: нет.
///
/// # Safety
/// Объект обязан быть валидным Code; требование безопасности.
pub unsafe fn instruction_stream_of(code: Tagged<Code>) -> Tagged<Object> {
    // SAFETY: контракт функции — валидный Code.
    unsafe {
        raw_instruction_stream_of(code)
    }
}
/// Есть ли instruction stream: сырое слово слота не ноль (has_instruction_stream эталона).
///
/// Вход: `code`. Выход: признак наличия. Зависимости: [`raw_instruction_stream_of`]. Побочные эффекты: нет.
///
/// # Safety
/// Объект обязан быть валидным Code; требование безопасности.
pub unsafe fn has_instruction_stream(code: Tagged<Code>) -> bool {
    // SAFETY: контракт функции — валидный Code.
    unsafe {
        raw_instruction_stream_of(code).ptr() != 0
    }
}
/// Есть ли instruction stream, relaxed-чтение слота.
///
/// Вход: `code`. Выход: признак наличия. Зависимости: [`raw_instruction_stream_relaxed`]. Побочные эффекты: нет.
///
/// # Safety
/// Объект обязан быть валидным Code; требование безопасности.
pub unsafe fn has_instruction_stream_relaxed(code: Tagged<Code>) -> bool {
    // SAFETY: контракт функции — валидный Code.
    unsafe {
        raw_instruction_stream_relaxed(code).ptr() != 0
    }
}
/// Читает сырое слово instruction_start_ (без sandbox-тега — слой sandbox).
///
/// Вход: `code`. Выход: слово слота. Зависимости: [`code_address`]. Побочные эффекты: нет.
///
/// # Safety
/// Объект обязан быть валидным Code; требование безопасности.
pub unsafe fn instruction_start_slot_word(code: Tagged<Code>) -> u64 {
    // SAFETY: контракт функции — валидный Code, слот на 8 байтов внутри.
    unsafe {
        std::ptr::read((code_address(code) + K_CODE_INSTRUCTION_START_OFFSET) as *const u64)
    }
}
/// Записывает сырое слово instruction_start_.
///
/// Вход: `code`; `word`. Выход: нет. Зависимости: [`code_address`]. Побочные эффекты: записывает слот.
///
/// # Safety
/// Объект обязан быть валидным изменяемым Code; требование безопасности.
pub unsafe fn set_instruction_start_slot_word(code: Tagged<Code>, word: u64) {
    // SAFETY: контракт функции — валидный изменяемый Code.
    unsafe {
        std::ptr::write((code_address(code) + K_CODE_INSTRUCTION_START_OFFSET) as *mut u64, word);
    }
}

/// Атомарное представление dispatch_handle_.
///
/// Вход: `code`. Выход: ссылка на AtomicU32 хендла.
/// Зависимости: [`code_address`]. Побочные эффекты: нет.
///
/// # Safety
/// Объект обязан быть валидным Code; требование безопасности.
unsafe fn dispatch_atomic<'a>(code: Tagged<Code>) -> &'a AtomicU32 {
    // SAFETY: контракт помощника — валидное выровненное поле хендла.
    unsafe {
        &*((code_address(code) + K_CODE_DISPATCH_HANDLE_OFFSET) as *const AtomicU32)
    }
}

/// Читает биты dispatch handle обычной загрузкой (js_dispatch_handle эталона).
///
/// Вход: `code`. Выход: биты хендла. Зависимости: [`code_address`]. Побочные эффекты: нет.
///
/// # Safety
/// Объект обязан быть валидным Code; требование безопасности.
pub unsafe fn dispatch_handle_bits(code: Tagged<Code>) -> u32 {
    // SAFETY: контракт функции — валидный Code.
    unsafe {
        std::ptr::read((code_address(code) + K_CODE_DISPATCH_HANDLE_OFFSET) as *const u32)
    }
}

/// Записывает биты dispatch handle relaxed-записью (set_js_dispatch_handle эталона).
///
/// Вход: `code`; `bits`. Выход: нет. Зависимости: [`dispatch_atomic`]. Побочные эффекты: записывает поле.
///
/// # Safety
/// Объект обязан быть валидным изменяемым Code; требование безопасности.
pub unsafe fn set_dispatch_handle_bits(code: Tagged<Code>, bits: u32) {
    // SAFETY: контракт функции — валидный изменяемый Code.
    unsafe {
        dispatch_atomic(code).store(bits, Ordering::Relaxed);
    }
}

/// Зануляет паддинг после untagged-полей (clear_padding эталона;
/// в целевой раскладке диапазон пуст).
///
/// Вход: `code`. Выход: нет. Зависимости: нет. Побочные эффекты: записывает диапазон паддинга.
///
/// # Safety
/// Объект обязан быть валидным изменяемым Code; требование безопасности.
pub unsafe fn clear_padding(code: Tagged<Code>) {
    // SAFETY: контракт функции — валидный изменяемый Code.
    unsafe {
        let base = code_address(code);
        let mut offset = K_CODE_UNALIGNED_SIZE;
        while offset < K_CODE_SIZE {
            std::ptr::write((base + offset) as *mut u8, 0);
            offset += 1;
        }
    }
}

/// Читает сырое слово code_ в CodeWrapper (без разрешения trusted-таблицей).
///
/// Вход: `wrapper`. Выход: слово слота. Зависимости: нет. Побочные эффекты: нет.
///
/// # Safety
/// Объект обязан быть валидным CodeWrapper; требование безопасности.
pub unsafe fn code_slot_word(wrapper: Tagged<CodeWrapper>) -> u64 {
    // SAFETY: контракт функции — валидный CodeWrapper, слот на 8 байтов внутри.
    unsafe {
        std::ptr::read((wrapper.ptr().wrapping_sub(K_HEAP_OBJECT_TAG) + K_CODE_WRAPPER_CODE_OFFSET) as *const u64)
    }
}

/// Записывает сырое слово code_ в CodeWrapper.
///
/// Вход: `wrapper`; `word`. Выход: нет. Зависимости: нет. Побочные эффекты: записывает слот.
///
/// # Safety
/// Объект обязан быть валидным изменяемым CodeWrapper; требование безопасности.
pub unsafe fn set_code_slot_word(wrapper: Tagged<CodeWrapper>, word: u64) {
    // SAFETY: контракт функции — валидный изменяемый CodeWrapper.
    unsafe {
        std::ptr::write((wrapper.ptr().wrapping_sub(K_HEAP_OBJECT_TAG) + K_CODE_WRAPPER_CODE_OFFSET) as *mut u64, word);
    }
}

#[cfg(test)]
mod tests {
    use super::super::code::*;
    use super::super::code_kind::CodeKind;
    use super::super::tagged::{Code, CodeWrapper, Object, Tagged};
    use super::super::tagged_field::{NoWriteBarrier, RecordingBarrier, WriteBarrierMode};

    /// Буфер Code на 88 байт и CodeWrapper на 16 байт.
    #[repr(align(8))]
    struct CodeBuffer([u8; 88]);
    #[repr(align(8))]
    struct WrapperBuffer([u8; 16]);

    /// Проверяет раскладку полей Code, флаги и предикаты видов.
    #[test]
    fn code_fields_and_flags() {
        assert_eq!(K_EXPOSED_TRUSTED_OBJECT_SIZE, 8);
        assert_eq!(K_CODE_DEOPTIMIZATION_DATA_OR_INTERPRETER_DATA_OFFSET, 8);
        assert_eq!(K_CODE_POSITION_TABLE_OFFSET, 16);
        assert_eq!(K_CODE_WRAPPER_OFFSET, 24);
        assert_eq!(K_CODE_INSTRUCTION_STREAM_OFFSET, 32);
        assert_eq!(K_CODE_INSTRUCTION_START_OFFSET, 40);
        assert_eq!(K_CODE_DISPATCH_HANDLE_OFFSET, 48);
        assert_eq!(K_CODE_FLAGS_OFFSET, 52);
        assert_eq!(K_CODE_INSTRUCTION_SIZE_OFFSET, 56);
        assert_eq!(K_CODE_METADATA_SIZE_OFFSET, 60);
        assert_eq!(K_CODE_INLINED_BYTECODE_SIZE_OFFSET, 64);
        assert_eq!(K_CODE_OSR_OFFSET_OFFSET, 68);
        assert_eq!(K_CODE_HANDLER_TABLE_OFFSET_OFFSET, 72);
        assert_eq!(K_CODE_UNWINDING_INFO_OFFSET_OFFSET, 76);
        assert_eq!(K_CODE_CODE_COMMENTS_OFFSET_OFFSET, 80);
        assert_eq!(K_CODE_PARAMETER_COUNT_OFFSET, 84);
        assert_eq!(K_CODE_BUILTIN_ID_OFFSET, 86);
        assert_eq!(K_CODE_UNALIGNED_SIZE, 88);
        assert_eq!(K_CODE_SIZE, 88);
        let mut buf = CodeBuffer([0u8; 88]);
        let base = std::ptr::addr_of_mut!(buf.0) as usize;
        let code = Tagged::<Code>::from_heap_address(base);
        let mut barrier = RecordingBarrier::default();
        // SAFETY: объект внутри валидного выровненного буфера.
        unsafe {
            assert_eq!(kind_of(code), CodeKind::BytecodeHandler);
            set_builtin_id_bits(code, K_NO_BUILTIN_ID);
            assert!(!is_builtin(code));
            initialize_flags(code, CodeKind::Maglev, true, false);
            assert_eq!(kind_of(code), CodeKind::Maglev);
            assert!(is_maglevved(code));
            assert!(is_optimized_code(code));
            assert!(is_context_specialized(code));
            assert!(!is_turbofanned(code));
            assert_eq!(flags_relaxed(code), 12 | (1 << 6));
            set_is_disabled_builtin(code, true);
            assert!(is_disabled_builtin(code));
            assert_eq!(kind_of(code), CodeKind::Maglev);
            set_marked_for_deoptimization(code, true);
            assert!(marked_for_deoptimization(code));
            set_embedded_objects_cleared(code, true);
            assert!(embedded_objects_cleared(code));
            set_can_have_weak_objects(code, true);
            assert!(can_have_weak_objects(code));
            assert!(uses_deoptimization_data_of(code));
            let deopt = Tagged::<Object>::from_raw(0xc101);
            set_deoptimization_data(code, deopt, WriteBarrierMode::UpdateWriteBarrier, &mut barrier);
            assert_eq!(barrier.calls, 1);
            assert_eq!(deoptimization_data_of(code), deopt);
            assert!(has_deoptimization_data_or_interpreter_data(code));
            clear_deoptimization_data_and_interpreter_data(code);
            assert!(!has_deoptimization_data_or_interpreter_data(code));
            let pos = Tagged::<Object>::from_raw(0xc102);
            set_source_position_table(code, pos, WriteBarrierMode::SkipWriteBarrier, &mut NoWriteBarrier);
            assert!(has_source_position_table(code));
            assert!(!has_bytecode_offset_table(code));
            assert_eq!(source_position_table_of(code), pos);
            clear_source_position_table_and_bytecode_offset_table(code);
            assert!(!has_source_position_table_or_bytecode_offset_table(code));
            initialize_flags(code, CodeKind::Baseline, false, false);
            set_bytecode_offset_table(code, pos, WriteBarrierMode::SkipWriteBarrier, &mut NoWriteBarrier);
            assert!(has_bytecode_offset_table(code));
            assert!(!has_source_position_table(code));
            assert_eq!(bytecode_offset_table_of(code), pos);
            let bytecode_data = Tagged::<Object>::from_raw(0xc103);
            set_bytecode_or_interpreter_data(code, bytecode_data, WriteBarrierMode::SkipWriteBarrier, &mut NoWriteBarrier);
            assert_eq!(bytecode_or_interpreter_data_of(code), bytecode_data);
            assert!(!is_wasm_code(code));
            let wrapper = Tagged::<CodeWrapper>::from_raw(0xc104);
            set_wrapper(code, wrapper, WriteBarrierMode::UpdateWriteBarrier, &mut barrier);
            assert_eq!(wrapper_of(code), wrapper);
            assert!(!has_instruction_stream(code));
            let stream = Tagged::<Object>::from_raw(0xc105);
            set_raw_instruction_stream(code, stream, WriteBarrierMode::SkipWriteBarrier, &mut NoWriteBarrier);
            assert!(has_instruction_stream(code));
            assert!(has_instruction_stream_relaxed(code));
            assert_eq!(raw_instruction_stream_of(code), stream);
            assert_eq!(raw_instruction_stream_relaxed(code), stream);
            assert_eq!(instruction_stream_of(code), stream);
            set_instruction_start_slot_word(code, 0xaaaa_0100);
            assert_eq!(instruction_start_slot_word(code), 0xaaaa_0100);
            set_dispatch_handle_bits(code, 0x6161);
            assert_eq!(dispatch_handle_bits(code), 0x6161);
            set_instruction_size_of(code, 1234);
            assert_eq!(instruction_size_of(code), 1234);
            set_metadata_size_of(code, 56);
            assert_eq!(metadata_size_of(code), 56);
            set_inlined_bytecode_size_of(code, 78);
            assert_eq!(inlined_bytecode_size_of(code), 78);
            set_osr_offset_of(code, -1);
            assert_eq!(osr_offset_of(code), -1);
            set_handler_table_offset_of(code, 90);
            assert_eq!(handler_table_offset_of(code), 90);
            set_unwinding_info_offset_of(code, 91);
            assert_eq!(unwinding_info_offset_of(code), 91);
            set_code_comments_offset_of(code, 92);
            assert_eq!(code_comments_offset_of(code), 92);
            set_parameter_count_of(code, 5);
            assert_eq!(parameter_count_of(code), 5);
            assert_eq!(parameter_count_without_receiver_of(code), 4);
            assert_eq!(builtin_id_bits_of(code), -1);
            set_builtin_id_bits(code, 42);
            assert_eq!(builtin_id_bits_of(code), 42);
            assert!(is_builtin(code));
            clear_padding(code);
            assert_eq!(std::ptr::read((base + 52) as *const u32), flags_relaxed(code));
        }
    }

    /// Проверяет слот CodeWrapper (TrustedPointerMember сырым словом).
    #[test]
    fn code_wrapper_slot_word() {
        assert_eq!(K_CODE_WRAPPER_CODE_OFFSET, 8);
        assert_eq!(K_CODE_WRAPPER_SIZE, 16);
        let mut buf = WrapperBuffer([0u8; 16]);
        let wrapper = Tagged::<CodeWrapper>::from_heap_address(std::ptr::addr_of_mut!(buf.0) as usize);
        // SAFETY: объект внутри валидного выровненного буфера.
        unsafe {
            set_code_slot_word(wrapper, 0xbbbb_0200);
            assert_eq!(code_slot_word(wrapper), 0xbbbb_0200);
        }
    }

    /// Проверяет панику deoptimization_data() вне оптимизированного кода (SBXCHECK оригинала).
    #[test]
    #[should_panic]
    fn deoptimization_data_on_baseline_panics() {
        let mut buf = CodeBuffer([0u8; 88]);
        let code = Tagged::<Code>::from_heap_address(std::ptr::addr_of_mut!(buf.0) as usize);
        // SAFETY: объект валиден; паника ожидаема по SBXCHECK оригинала.
        unsafe {
            initialize_flags(code, CodeKind::Baseline, false, false);
            let _ = deoptimization_data_of(code);
        }
    }
}
