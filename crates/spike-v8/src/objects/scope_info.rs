//! Порт ядра `ScopeInfo` из `v8/src/objects/scope-info.h` и
//! `scope-info-inl.h`/`scope-info.cc` эталона R0 для 64-битной цели:
//! флаги, Smi-заголовок и цепочка смещений variable-part хвоста.
//!
//! Соответствие имён: `flags()`/`set_flags` → [`flags_relaxed`]/
//! [`set_flags_relaxed`] (relaxed-варианты inl; [`flags`]/[`set_flags`]
//! делегируют в них как Flags()-хелпер оригинала), битовые аксессоры →
//! [`scope_type`] и др., `parameter_count` и прочие Smi-поля →
//! одноимённые функции, `*_offset()` цепочка → [`module_variable_count_offset`]
//! и др., `AllocatedSize`/`length()` → [`allocated_size`]/[`length`],
//! `ContextLength`/`ContextHeaderLength` → [`context_length`]/
//! [`context_header_length`], `StartPosition`/`EndPosition`/
//! `SetPositionInfo` → [`start_position`]/[`end_position`]/
//! [`set_position_info`]. Раскладка: flags u32 @8, padding @12,
//! parameter_count @16, context_local_count @24, position_info_start
//! @32, position_info_end @40, хвост data с @48. Локальные имена и
//! метаданные переменных (ContextLocal*) — следующий слой поверх хвоста.

use super::function_kind::FunctionKind;
use super::smi::from_int;
use super::tagged::{Object, ScopeInfo, Smi, Tagged, K_HEAP_OBJECT_TAG};
use super::tagged_member::TaggedMember;
use crate::base::bit_field::{BitField, BitFieldValue};

pub use super::scope_info_offsets::*;
use std::sync::atomic::{AtomicU32, Ordering};
/// Смещение flags_ в ScopeInfo.
pub const K_SCOPE_INFO_FLAGS_OFFSET: usize = 8;
/// Смещение optional_padding_ после flags_.
pub const K_SCOPE_INFO_PADDING_OFFSET: usize = 12;
/// Смещение parameter_count_ в ScopeInfo.
pub const K_SCOPE_INFO_PARAMETER_COUNT_OFFSET: usize = 16;
/// Смещение context_local_count_ в ScopeInfo.
pub const K_SCOPE_INFO_CONTEXT_LOCAL_COUNT_OFFSET: usize = 24;
/// Смещение position_info_start_ в ScopeInfo.
pub const K_SCOPE_INFO_POSITION_START_OFFSET: usize = 32;
/// Смещение position_info_end_ в ScopeInfo.
pub const K_SCOPE_INFO_POSITION_END_OFFSET: usize = 40;
/// Размер заголовка ScopeInfo (OFFSET_OF_DATA_START).
pub const K_SCOPE_INFO_HEADER_SIZE: i32 = 48;
/// Число фиксированных TaggedMember<Smi> слотов заголовка (parameter_count..position_info_end).
pub const K_SCOPE_INFO_FIXED_TAGGED_HEADER_SLOT_COUNT: i32 = 4;
/// Максимум инлайн-имен локальных переменных в объекте.
pub const K_SCOPE_INFO_MAX_INLINED_LOCAL_NAMES: i32 = 75;
/// Минимум слотов контекста без расширения (Context::MIN_CONTEXT_SLOTS).
pub const K_MIN_CONTEXT_SLOTS: i32 = 2;
/// Минимум слотов контекста с расширением (EXTENSION_INDEX + 1).
pub const K_MIN_CONTEXT_EXTENDED_SLOTS: i32 = 3;
/// Тип области видимости (ScopeType в эталоне, значения из globals.h).
#[repr(u32)]
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum ScopeType {
    /// Верхнеуровневая область скрипта.
    Script = 0,
    /// Верхнеуровневая REPL-область.
    ReplMode = 1,
    /// Область eval.
    Eval = 2,
    /// Модульная область.
    Module = 3,
    /// Область класса.
    Class = 4,
    /// Область функции.
    Function = 5,
    /// Область catch.
    Catch = 6,
    /// Блочная область.
    Block = 7,
    /// Область with.
    With = 8,
    /// Синтетическая ShadowRealm область.
    ShadowRealm = 9,
}
/// Режим языка (LanguageMode в эталоне).
#[repr(u32)]
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum LanguageMode {
    /// Нестрогий режим.
    Sloppy = 0,
    /// Строгий режим.
    Strict = 1,
}
/// Распределение переменной (VariableAllocationInfo в scope-info.tq).
#[repr(u32)]
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum VariableAllocationInfo {
    /// Не распределена.
    None = 0,
    /// На стеке.
    Stack = 1,
    /// В контексте.
    Context = 2,
    /// Не используется.
    Unused = 3,
}

macro_rules! impl_enum_bitfield {
    ($name:ident, $(($variant:ident, $val:expr)),+) => {
        impl $name {
            /// Числовое значение перечисления.
            pub const fn value(self) -> u32 {
                self as u32
            }
        }

        impl BitFieldValue<u32> for $name {
            /// Преобразует перечисление в базовое слово приведением.
            fn to_base(self) -> u32 {
                self.value()
            }

            /// Преобразует слово обратно в перечисление; недопустимые паникуют.
            fn from_base(value: u32) -> Self {
                match value {
                    $($val => $name::$variant,)+
                    _ => panic!("недопустимое значение перечисления поля ScopeInfo"),
                }
            }
        }
    };
}

impl_enum_bitfield!(
    ScopeType,
    (Script, 0),
    (ReplMode, 1),
    (Eval, 2),
    (Module, 3),
    (Class, 4),
    (Function, 5),
    (Catch, 6),
    (Block, 7),
    (With, 8),
    (ShadowRealm, 9)
);
impl_enum_bitfield!(LanguageMode, (Sloppy, 0), (Strict, 1));
impl_enum_bitfield!(
    VariableAllocationInfo,
    (None, 0),
    (Stack, 1),
    (Context, 2),
    (Unused, 3)
);
/// Поле типа области (сдвиг 0 размер 4).
pub type ScopeTypeBits = BitField<ScopeType, u32, 0, 4>;
/// Бит sloppy eval может расширять vars (сдвиг 4).
pub type SloppyEvalCanExtendVarsBit = BitField<bool, u32, 4, 1>;
/// Поле режима языка (сдвиг 5 размер 1).
pub type LanguageModeBit = BitField<LanguageMode, u32, 5, 1>;
/// Бит области объявлений (сдвиг 6).
pub type DeclarationScopeBit = BitField<bool, u32, 6, 1>;
/// Поле распределения receiver (сдвиг 7 размер 2).
pub type ReceiverVariableBits = BitField<VariableAllocationInfo, u32, 7, 2>;
/// Бит бренда приватности класса (сдвиг 9).
pub type ClassScopeHasPrivateBrandBit = BitField<bool, u32, 9, 1>;
/// Бит сохранённой классовой переменной (сдвиг 10).
pub type HasSavedClassVariableBit = BitField<bool, u32, 10, 1>;
/// Бит allocates arguments (сдвиг 11).
pub type AllocatesArgumentsBit = BitField<bool, u32, 11, 1>;
/// Поле распределения переменной функции (сдвиг 12 размер 2).
pub type FunctionVariableBits = BitField<VariableAllocationInfo, u32, 12, 2>;
/// Бит inferred function name (сдвиг 14).
pub type HasInferredFunctionNameBit = BitField<bool, u32, 14, 1>;
/// Бит простых параметров (сдвиг 15).
pub type HasSimpleParametersBit = BitField<bool, u32, 15, 1>;
/// Поле вида функции (сдвиг 16 размер 5).
pub type FunctionKindBits = BitField<FunctionKind, u32, 16, 5>;
/// Бит наличия outer scope info (сдвиг 21).
pub type HasOuterScopeInfoBit = BitField<bool, u32, 21, 1>;
/// Бит debug-evaluate области (сдвиг 22).
pub type IsDebugEvaluateScopeBit = BitField<bool, u32, 22, 1>;
/// Бит принудительного выделения контекста (сдвиг 23).
pub type ForceContextAllocationBit = BitField<bool, u32, 23, 1>;
/// Бит пропуска внешнего класса private-lookup (сдвиг 24).
pub type PrivateNameLookupSkipsOuterClassBit = BitField<bool, u32, 24, 1>;
/// Бит слота расширения контекста (сдвиг 25).
pub type HasContextExtensionSlotBit = BitField<bool, u32, 25, 1>;
/// Бит созданного расширения контекста (сдвиг 26).
pub type SomeContextHasExtensionBit = BitField<bool, u32, 26, 1>;
/// Бит скрытой области (сдвиг 27).
pub type IsHiddenBit = BitField<bool, u32, 27, 1>;
/// Бит обёрнутой функции (сдвиг 28).
pub type IsWrappedFunctionBit = BitField<bool, u32, 28, 1>;
/// Бит ячеек контекста (сдвиг 29).
pub type HasContextCellsBit = BitField<bool, u32, 29, 1>;
/// Бит hoisted в контексте (сдвиг 30).
pub type IsHoistedInContextBit = BitField<bool, u32, 30, 1>;
/// Адрес объекта без тега.
///
/// Вход: `info`. Выход: адрес в куче. Зависимости: нет. Побочные эффекты: нет.
const fn info_address(info: Tagged<ScopeInfo>) -> usize {
    info.ptr().wrapping_sub(K_HEAP_OBJECT_TAG)
}
/// Атомарное представление flags_.
///
/// Вход: `info`. Выход: ссылка на AtomicU32 флагов.
/// Зависимости: [`info_address`]. Побочные эффекты: нет.
///
/// # Safety
/// Объект обязан быть валидным ScopeInfo; требование безопасности.
unsafe fn flags_atomic<'a>(info: Tagged<ScopeInfo>) -> &'a AtomicU32 {
    // SAFETY: контракт помощника — валидное выровненное поле флагов.
    unsafe {
        &*((info_address(info) + K_SCOPE_INFO_FLAGS_OFFSET) as *const AtomicU32)
    }
}
/// Ссылка на Smi-поле заголовка по смещению.
///
/// Вход: `info`; `offset`. Выход: ссылка на член поля.
/// Зависимости: [`info_address`]. Побочные эффекты: нет.
///
/// # Safety
/// Смещение обязано указывать на валидное Smi-поле заголовка; требование безопасности.
unsafe fn smi_member_at<'a>(info: Tagged<ScopeInfo>, offset: usize) -> &'a TaggedMember<Smi> {
    // SAFETY: контракт помощника — валидное поле заголовка по смещению.
    unsafe {
        &*((info_address(info) + offset) as *const TaggedMember<Smi>)
    }
}
/// Ссылка на слот хвоста по индексу.
///
/// Вход: `info`; `index`. Выход: ссылка на член слота.
/// Зависимости: [`info_address`]. Побочные эффекты: нет.
///
/// # Safety
/// Индекс обязан быть в пределах длины хвоста; требование безопасности.
pub(super) unsafe fn tail_member_at<'a>(info: Tagged<ScopeInfo>, index: i32) -> &'a TaggedMember<Object> {
    // SAFETY: контракт помощника — индекс внутри хвоста валидного объекта.
    unsafe {
        &*((info_address(info) + K_SCOPE_INFO_HEADER_SIZE as usize + (index as usize) * 8)
            as *const TaggedMember<Object>)
    }
}
/// Relaxed-загрузка флагов (flags(RelaxedLoadTag) в эталоне).
///
/// Вход: `info`. Выход: слово флагов.
/// Зависимости: [`flags_atomic`]. Побочные эффекты: нет.
///
/// # Safety
/// Объект обязан быть валидным ScopeInfo; требование безопасности.
pub unsafe fn flags_relaxed(info: Tagged<ScopeInfo>) -> u32 {
    // SAFETY: контракт функции — валидный scope info.
    unsafe {
        flags_atomic(info).load(Ordering::Relaxed)
    }
}

/// Relaxed-запись флагов.
///
/// Вход: `info`; `value`. Выход: нет.
/// Зависимости: [`flags_atomic`]. Побочные эффекты: записывает флаги.
///
/// # Safety
/// Объект обязан быть валидным изменяемым ScopeInfo; требование безопасности.
pub unsafe fn set_flags_relaxed(info: Tagged<ScopeInfo>, value: u32) {
    // SAFETY: контракт функции — валидный изменяемый scope info.
    unsafe {
        flags_atomic(info).store(value, Ordering::Relaxed);
    }
}

/// Флаги relaxed-семантики (Flags()-хелпер оригинала).
///
/// Вход: `info`. Выход: слово флагов.
/// Зависимости: [`flags_relaxed`]. Побочные эффекты: нет.
///
/// # Safety
/// Объект обязан быть валидным ScopeInfo; требование безопасности.
pub unsafe fn flags(info: Tagged<ScopeInfo>) -> u32 {
    // SAFETY: контракт функции — валидный scope info.
    unsafe {
        flags_relaxed(info)
    }
}

/// Записывает флаги relaxed-записью.
///
/// Вход: `info`; `value`. Выход: нет.
/// Зависимости: [`set_flags_relaxed`]. Побочные эффекты: записывает флаги.
///
/// # Safety
/// Объект обязан быть валидным изменяемым ScopeInfo; требование безопасности.
pub unsafe fn set_flags(info: Tagged<ScopeInfo>, value: u32) {
    // SAFETY: контракт функции — валидный изменяемый scope info.
    unsafe {
        set_flags_relaxed(info, value);
    }
}

macro_rules! flag_getter {
    ($getter:ident, $bit:ty, $ret:ty) => {
        /// Читает поле флагов декодированием битового поля.
        ///
        /// Вход: `info`. Выход: декодированное значение.
        /// Зависимости: [`flags`]. Побочные эффекты: нет.
        ///
        /// # Safety
        /// Объект обязан быть валидным ScopeInfo; требование безопасности.
        pub unsafe fn $getter(info: Tagged<ScopeInfo>) -> $ret {
            // SAFETY: контракт аксессора — валидный scope info.
            unsafe {
                <$bit>::decode(flags(info))
            }
        }
    };
}

macro_rules! flag_setter {
    ($setter:ident, $bit:ty, $ty:ty) => {
        /// Записывает поле флагов сохранением остальных битов.
        ///
        /// Вход: `info`; `value`. Выход: нет.
        /// Зависимости: [`flags`], [`set_flags`]. Побочные эффекты: записывает флаги.
        ///
        /// # Safety
        /// Объект обязан быть валидным изменяемым ScopeInfo; требование безопасности.
        pub unsafe fn $setter(info: Tagged<ScopeInfo>, value: $ty) {
            // SAFETY: контракт аксессора — валидный изменяемый scope info.
            unsafe {
                set_flags(info, <$bit>::update(flags(info), value));
            }
        }
    };
}

flag_getter!(scope_type, ScopeTypeBits, ScopeType);
flag_setter!(set_scope_type, ScopeTypeBits, ScopeType);
flag_getter!(sloppy_eval_can_extend_vars, SloppyEvalCanExtendVarsBit, bool);
flag_setter!(set_sloppy_eval_can_extend_vars, SloppyEvalCanExtendVarsBit, bool);
flag_getter!(language_mode, LanguageModeBit, LanguageMode);
flag_setter!(set_language_mode, LanguageModeBit, LanguageMode);
flag_getter!(is_declaration_scope, DeclarationScopeBit, bool);
flag_setter!(set_declaration_scope, DeclarationScopeBit, bool);
flag_getter!(receiver_variable, ReceiverVariableBits, VariableAllocationInfo);
flag_setter!(set_receiver_variable, ReceiverVariableBits, VariableAllocationInfo);
flag_getter!(class_scope_has_private_brand, ClassScopeHasPrivateBrandBit, bool);
flag_setter!(set_class_scope_has_private_brand, ClassScopeHasPrivateBrandBit, bool);
flag_getter!(has_saved_class_variable, HasSavedClassVariableBit, bool);
flag_setter!(set_has_saved_class_variable, HasSavedClassVariableBit, bool);
flag_getter!(allocates_arguments, AllocatesArgumentsBit, bool);
flag_setter!(set_allocates_arguments, AllocatesArgumentsBit, bool);
flag_getter!(function_variable, FunctionVariableBits, VariableAllocationInfo);
flag_setter!(set_function_variable, FunctionVariableBits, VariableAllocationInfo);
flag_getter!(has_inferred_function_name, HasInferredFunctionNameBit, bool);
flag_setter!(set_has_inferred_function_name, HasInferredFunctionNameBit, bool);
flag_getter!(has_simple_parameters, HasSimpleParametersBit, bool);
flag_setter!(set_has_simple_parameters, HasSimpleParametersBit, bool);
flag_getter!(function_kind, FunctionKindBits, FunctionKind);
flag_setter!(set_function_kind, FunctionKindBits, FunctionKind);
flag_getter!(has_outer_scope_info, HasOuterScopeInfoBit, bool);
flag_setter!(set_has_outer_scope_info, HasOuterScopeInfoBit, bool);
flag_getter!(is_debug_evaluate_scope, IsDebugEvaluateScopeBit, bool);
flag_setter!(set_is_debug_evaluate_scope, IsDebugEvaluateScopeBit, bool);
flag_getter!(force_context_allocation, ForceContextAllocationBit, bool);
flag_setter!(set_force_context_allocation, ForceContextAllocationBit, bool);
flag_getter!(private_name_lookup_skips_outer_class, PrivateNameLookupSkipsOuterClassBit, bool);
flag_setter!(set_private_name_lookup_skips_outer_class, PrivateNameLookupSkipsOuterClassBit, bool);
flag_getter!(has_context_extension_slot_flag, HasContextExtensionSlotBit, bool);
flag_setter!(set_has_context_extension_slot_flag, HasContextExtensionSlotBit, bool);
flag_getter!(some_context_has_extension, SomeContextHasExtensionBit, bool);
flag_getter!(is_hidden, IsHiddenBit, bool);
flag_setter!(set_is_hidden, IsHiddenBit, bool);
flag_getter!(is_wrapped_function_bit, IsWrappedFunctionBit, bool);
flag_setter!(set_is_wrapped_function, IsWrappedFunctionBit, bool);
flag_getter!(has_context_cells, HasContextCellsBit, bool);
flag_setter!(set_has_context_cells, HasContextCellsBit, bool);
flag_getter!(is_hoisted_in_context, IsHoistedInContextBit, bool);
flag_setter!(set_is_hoisted_in_context, IsHoistedInContextBit, bool);

/// Помечает расширение контекста созданным (mark_some_context_has_extension).
///
/// Вход: `info`. Выход: нет.
/// Зависимости: [`flags`], [`set_flags_relaxed`]. Побочные эффекты: записывает флаги.
///
/// # Safety
/// Объект обязан быть валидным изменяемым ScopeInfo; требование безопасности.
pub unsafe fn mark_some_context_has_extension(info: Tagged<ScopeInfo>) {
    // SAFETY: контракт функции — валидный изменяемый scope info.
    unsafe {
        set_flags_relaxed(info, SomeContextHasExtensionBit::update(flags(info), true));
    }
}

/// Читает parameter_count_ как значение Smi.
///
/// Вход: `info`. Выход: значение поля.
/// Зависимости: [`smi_member_at`]. Побочные эффекты: нет.
///
/// # Safety
/// Объект обязан быть валидным ScopeInfo; требование безопасности.
pub unsafe fn parameter_count(info: Tagged<ScopeInfo>) -> i32 {
    // SAFETY: контракт функции — валидный scope info.
    unsafe {
        smi_member_at(info, K_SCOPE_INFO_PARAMETER_COUNT_OFFSET).load().value()
    }
}

/// Записывает parameter_count_ значением Smi без барьера (Smi-тип поля).
///
/// Вход: `info`; `value`. Выход: нет.
/// Зависимости: [`smi_member_at`], [`from_int`]. Побочные эффекты: записывает поле.
///
/// # Safety
/// Объект обязан быть валидным изменяемым ScopeInfo; требование безопасности.
pub unsafe fn set_parameter_count(info: Tagged<ScopeInfo>, value: i32) {
    // SAFETY: контракт функции — валидный изменяемый scope info.
    unsafe {
        smi_member_at(info, K_SCOPE_INFO_PARAMETER_COUNT_OFFSET)
            .store_no_write_barrier(from_int(value));
    }
}

/// Читает context_local_count_ как значение Smi.
///
/// Вход: `info`. Выход: значение поля.
/// Зависимости: [`smi_member_at`]. Побочные эффекты: нет.
///
/// # Safety
/// Объект обязан быть валидным ScopeInfo; требование безопасности.
pub unsafe fn context_local_count(info: Tagged<ScopeInfo>) -> i32 {
    // SAFETY: контракт функции — валидный scope info.
    unsafe {
        smi_member_at(info, K_SCOPE_INFO_CONTEXT_LOCAL_COUNT_OFFSET).load().value()
    }
}

/// Записывает context_local_count_ значением Smi без барьера.
///
/// Вход: `info`; `value`. Выход: нет.
/// Зависимости: [`smi_member_at`], [`from_int`]. Побочные эффекты: записывает поле.
///
/// # Safety
/// Объект обязан быть валидным изменяемым ScopeInfo; требование безопасности.
pub unsafe fn set_context_local_count(info: Tagged<ScopeInfo>, value: i32) {
    // SAFETY: контракт функции — валидный изменяемый scope info.
    unsafe {
        smi_member_at(info, K_SCOPE_INFO_CONTEXT_LOCAL_COUNT_OFFSET)
            .store_no_write_barrier(from_int(value));
    }
}

/// Стартовая позиция области из поля position_info_start_.
///
/// Вход: `info`. Выход: значение поля.
/// Зависимости: [`smi_member_at`]. Побочные эффекты: нет.
///
/// # Safety
/// Объект обязан быть валидным ScopeInfo; требование безопасности.
pub unsafe fn start_position(info: Tagged<ScopeInfo>) -> i32 {
    // SAFETY: контракт функции — валидный scope info.
    unsafe {
        smi_member_at(info, K_SCOPE_INFO_POSITION_START_OFFSET).load().value()
    }
}

/// Конечная позиция области из поля position_info_end_.
///
/// Вход: `info`. Выход: значение поля.
/// Зависимости: [`smi_member_at`]. Побочные эффекты: нет.
///
/// # Safety
/// Объект обязан быть валидным ScopeInfo; требование безопасности.
pub unsafe fn end_position(info: Tagged<ScopeInfo>) -> i32 {
    // SAFETY: контракт функции — валидный scope info.
    unsafe {
        smi_member_at(info, K_SCOPE_INFO_POSITION_END_OFFSET).load().value()
    }
}

/// Записывает обе позиции области с проверкой start не позже end.
///
/// Вход: `info`; `start`; `end`. Выход: нет.
/// Зависимости: [`smi_member_at`], [`from_int`]. Побочные эффекты: записывает оба поля.
///
/// # Safety
/// Объект обязан быть валидным изменяемым ScopeInfo; требование безопасности.
pub unsafe fn set_position_info(info: Tagged<ScopeInfo>, start: i32, end: i32) {
    assert!(start <= end, "SetPositionInfo: start позже end");
    // SAFETY: контракт функции — валидный изменяемый scope info.
    unsafe {
        smi_member_at(info, K_SCOPE_INFO_POSITION_START_OFFSET).store_no_write_barrier(from_int(start));
        smi_member_at(info, K_SCOPE_INFO_POSITION_END_OFFSET).store_no_write_barrier(from_int(end));
    }
}

#[cfg(test)]
mod tests {
    use super::super::function_kind::FunctionKind;
    use super::super::scope_info::*;
    use super::super::smi::from_int;
    use super::super::tagged::{Object, ScopeInfo, Tagged};
    use super::super::tagged_field::WriteBarrierMode;

    /// Буфер scope info на 120 байтов по расчётному размеру сценария.
    #[repr(align(8))]
    struct ScopeBuffer([u8; 120]);

    /// Проверяет флаги, заголовок Smi, цепочку смещений и размеры ScopeInfo.
    #[test]
    fn scope_info_flags_header_and_offsets() {
        assert_eq!(K_SCOPE_INFO_FLAGS_OFFSET, 8);
        assert_eq!(K_SCOPE_INFO_PARAMETER_COUNT_OFFSET, 16);
        assert_eq!(K_SCOPE_INFO_CONTEXT_LOCAL_COUNT_OFFSET, 24);
        assert_eq!(K_SCOPE_INFO_POSITION_START_OFFSET, 32);
        assert_eq!(K_SCOPE_INFO_HEADER_SIZE, 48);
        assert_eq!(K_SCOPE_INFO_FIXED_TAGGED_HEADER_SLOT_COUNT, 4);
        assert_eq!(K_SCOPE_INFO_MAX_INLINED_LOCAL_NAMES, 75);
        assert_eq!(K_MIN_CONTEXT_SLOTS, 2);
        assert_eq!(K_MIN_CONTEXT_EXTENDED_SLOTS, 3);
        assert_eq!(ScopeType::Script.value(), 0);
        assert_eq!(ScopeType::Module.value(), 3);
        assert_eq!(ScopeType::Function.value(), 5);
        assert_eq!(ScopeType::ShadowRealm.value(), 9);
        assert_eq!(LanguageMode::Sloppy.value(), 0);
        assert_eq!(LanguageMode::Strict.value(), 1);
        assert_eq!(VariableAllocationInfo::None.value(), 0);
        assert_eq!(VariableAllocationInfo::Stack.value(), 1);
        assert_eq!(VariableAllocationInfo::Context.value(), 2);
        assert_eq!(VariableAllocationInfo::Unused.value(), 3);
        let mut buf = ScopeBuffer([0u8; 120]);
        let base = std::ptr::addr_of_mut!(buf.0) as usize;
        let info = Tagged::<ScopeInfo>::from_heap_address(base);
        // SAFETY: объект внутри валидного выровненного буфера.
        unsafe {
            set_flags(info, 0);
            set_scope_type(info, ScopeType::Function);
            set_language_mode(info, LanguageMode::Strict);
            set_declaration_scope(info, true);
            set_sloppy_eval_can_extend_vars(info, true);
            set_receiver_variable(info, VariableAllocationInfo::Stack);
            set_function_variable(info, VariableAllocationInfo::Context);
            set_has_simple_parameters(info, true);
            set_function_kind(info, FunctionKind::AsyncFunction);
            set_has_outer_scope_info(info, true);
            set_parameter_count(info, 4);
            set_context_local_count(info, 2);
            set_position_info(info, 10, 99);
            assert_eq!(scope_type(info), ScopeType::Function);
            assert_eq!(language_mode(info), LanguageMode::Strict);
            assert!(is_declaration_scope(info));
            assert!(sloppy_eval_can_extend_vars(info));
            assert_eq!(receiver_variable(info), VariableAllocationInfo::Stack);
            assert!(has_receiver(info));
            assert!(has_allocated_receiver(info));
            assert_eq!(function_variable(info), VariableAllocationInfo::Context);
            assert!(has_function_name(info));
            assert!(has_context_allocated_function_name(info));
            assert!(has_simple_parameters(info));
            assert_eq!(function_kind(info), FunctionKind::AsyncFunction);
            assert!(has_outer_scope_info(info));
            assert!(!is_debug_evaluate_scope(info));
            assert!(!has_context_cells(info));
            assert!(!is_hoisted_in_context(info));
            assert_eq!(parameter_count(info), 4);
            assert_eq!(context_local_count(info), 2);
            assert_eq!(start_position(info), 10);
            assert_eq!(end_position(info), 99);
            assert_eq!(module_variable_count_offset(info), 48);
            assert_eq!(context_local_names_offset(info), 48);
            assert_eq!(context_local_names_hashtable_offset(info), 64);
            assert_eq!(context_local_infos_offset(info), 64);
            assert_eq!(saved_class_variable_info_offset(info), 80);
            assert_eq!(function_variable_info_offset(info), 80);
            assert_eq!(inferred_function_name_offset(info), 96);
            assert_eq!(outer_scope_info_offset(info), 96);
            assert_eq!(module_info_offset(info), 104);
            assert_eq!(module_variables_offset(info), 104);
            assert_eq!(module_variables_hashtable_offset(info), 104);
            assert_eq!(dependent_code_offset(info), 104);
            assert_eq!(unused_parameter_bits_offset(info), 112);
            assert_eq!(allocated_size(info), 120);
            assert_eq!(length(info), 9);
            assert_eq!(size_for(9), 120);
            assert_eq!(offset_of_element_at(2), 64);
            assert_eq!(convert_offset_to_index(64), 2);
            assert_eq!(context_length(info), 5);
            assert_eq!(context_header_length(info), 2);
            assert!(has_context(info));
            assert!(!can_only_access_fixed_formal_parameters(info));
            set_function_kind(info, FunctionKind::NormalFunction);
            assert!(can_only_access_fixed_formal_parameters(info));
            assert!(!is_sloppy_normal_js_function(info));
            set_language_mode(info, LanguageMode::Sloppy);
            assert!(is_sloppy_normal_js_function(info));
            set_tail_slot(info, 0, Tagged::<Object>::from_raw(from_int(42).ptr()), WriteBarrierMode::SkipWriteBarrier, &mut crate::objects::tagged_field::NoWriteBarrier);
            assert_eq!(tail_slot(info, 0).ptr(), from_int(42).ptr());
            set_tail_smi(info, 1, from_int(7));
            assert_eq!(tail_slot(info, 1).ptr(), from_int(7).ptr());
            assert_eq!(unique_id_in_script(info), 10);
            set_scope_type(info, ScopeType::Script);
            assert_eq!(unique_id_in_script(info), -2);
            set_scope_type(info, ScopeType::Function);
            set_is_wrapped_function(info, true);
            assert!(is_wrapped_function_scope(info));
            assert_eq!(unique_id_in_script(info), -1);
        }
    }

}
