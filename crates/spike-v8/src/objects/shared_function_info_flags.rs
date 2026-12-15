//! Битовые поля флагов SharedFunctionInfo из shared-function-info.h
//! эталона R0 (вынесено из shared_function_info.rs по пределу 600 строк;
//! реэкспорт оттуда).

use super::function_kind::FunctionKind;
use super::scope_info::LanguageMode;
use super::shared_function_info_fields::{flags2, flags_relaxed, set_flags2, set_flags_relaxed};
use super::tagged::{SharedFunctionInfo, Tagged};
use crate::base::bit_field::{BitField, BitFieldValue};

/// Синтаксический вид функции (FunctionSyntaxKind в эталоне).
#[repr(u32)]
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum FunctionSyntaxKind {
    /// Анонимное выражение.
    AnonymousExpression = 0,
    /// Именованное выражение.
    NamedExpression = 1,
    /// Объявление.
    Declaration = 2,
    /// Аксессор или метод.
    AccessorOrMethod = 3,
    /// Обёрнутая функция.
    Wrapped = 4,
}

impl FunctionSyntaxKind {
    /// Числовое значение вида.
    pub const fn value(self) -> u32 {
        self as u32
    }
}

impl BitFieldValue<u32> for FunctionSyntaxKind {
    /// Преобразует вид в базовое слово приведением.
    fn to_base(self) -> u32 {
        self.value()
    }

    /// Преобразует слово обратно в вид; недопустимые паникуют.
    fn from_base(value: u32) -> Self {
        match value {
            0 => FunctionSyntaxKind::AnonymousExpression,
            1 => FunctionSyntaxKind::NamedExpression,
            2 => FunctionSyntaxKind::Declaration,
            3 => FunctionSyntaxKind::AccessorOrMethod,
            4 => FunctionSyntaxKind::Wrapped,
            _ => panic!("недопустимый FunctionSyntaxKind из битового поля: {value}"),
        }
    }
}

/// Поле вида функции в flags (сдвиг 0 размер 5).
pub type FunctionKindBits = BitField<FunctionKind, u32, 0, 5>;
/// Бит native (сдвиг 5).
pub type IsNativeBit = BitField<bool, u32, 5, 1>;
/// Бит strict (сдвиг 6).
pub type IsStrictBit = BitField<bool, u32, 6, 1>;
/// Поле синтаксического вида (сдвиг 7 размер 3).
pub type FunctionSyntaxKindBits = BitField<FunctionSyntaxKind, u32, 7, 3>;
/// Бит class constructor (сдвиг 10).
pub type IsClassConstructorBit = BitField<bool, u32, 10, 1>;
/// Бит duplicate parameters (сдвиг 11).
pub type HasDuplicateParametersBit = BitField<bool, u32, 11, 1>;
/// Бит allow lazy compilation (сдвиг 12).
pub type AllowLazyCompilationBit = BitField<bool, u32, 12, 1>;
/// Поле индекса карты функции сырыми битами (сдвиг 13 размер 5).
pub type FunctionMapIndexBits = BitField<u32, u32, 13, 5>;
/// Поле причины отключения оптимизации сырым словом (сдвиг 18 размер 4).
pub type DisabledOptimizationReasonBits = BitField<u32, u32, 18, 4>;
/// Бит requires instance members initializer (сдвиг 22).
pub type RequiresInstanceMembersInitializerBit = BitField<bool, u32, 22, 1>;
/// Бит construct as builtin (сдвиг 23).
pub type ConstructAsBuiltinBit = BitField<bool, u32, 23, 1>;
/// Бит name should print as anonymous (сдвиг 24).
pub type NameShouldPrintAsAnonymousBit = BitField<bool, u32, 24, 1>;
/// Бит reported binary coverage (сдвиг 25).
pub type HasReportedBinaryCoverageBit = BitField<bool, u32, 25, 1>;
/// Бит top-level (сдвиг 26).
pub type IsTopLevelBit = BitField<bool, u32, 26, 1>;
/// Бит properties are final (сдвиг 27).
pub type PropertiesAreFinalBit = BitField<bool, u32, 27, 1>;
/// Бит private name lookup skips outer class (сдвиг 28).
pub type PrivateNameLookupSkipsOuterClassBit = BitField<bool, u32, 28, 1>;
/// Бит hoisted in context (сдвиг 29).
pub type IsHoistedInContextBit = BitField<bool, u32, 29, 1>;
/// Бит class scope has private brand в flags2 (сдвиг 0).
pub type ClassScopeHasPrivateBrandBit = BitField<bool, u8, 0, 1>;
/// Бит static private methods/accessors в flags2 (сдвиг 1).
pub type HasStaticPrivateMethodsOrAccessorsBit = BitField<bool, u8, 1, 1>;
/// Бит sparkplug compiling в flags2 (сдвиг 2).
pub type IsSparkplugCompilingBit = BitField<bool, u8, 2, 1>;
/// Бит maglev compilation failed в flags2 (сдвиг 3).
pub type MaglevCompilationFailedBit = BitField<bool, u8, 3, 1>;
/// Поле решения tiering сырым словом в flags2 (сдвиг 4 размер 3).
pub type CachedTieringDecisionBits = BitField<u32, u8, 4, 3>;
/// Бит context independent compiled в flags2 (сдвиг 7).
pub type FunctionContextIndependentCompiledBit = BitField<bool, u8, 7, 1>;

macro_rules! flag_bool_u32 {
    ($getter:ident, $setter:ident, $bit:ty) => {
        /// Читает булев бит флагов SFI.
        ///
        /// Вход: `info`. Выход: значение бита. Зависимости: [`flags_relaxed`]. Побочные эффекты: нет.
        ///
        /// # Safety
        /// Объект обязан быть валидным SharedFunctionInfo; требование безопасности.
        pub unsafe fn $getter(info: Tagged<SharedFunctionInfo>) -> bool {
            // SAFETY: контракт аксессора — валидный SFI.
            unsafe {
                <$bit>::decode(flags_relaxed(info))
            }
        }

        /// Записывает булев бит флагов сохранением остальных битов.
        ///
        /// Вход: `info`; `value`. Выход: нет. Зависимости: [`flags_relaxed`], [`set_flags_relaxed`]. Побочные эффекты: записывает флаги.
        ///
        /// # Safety
        /// Объект обязан быть валидным изменяемым SharedFunctionInfo; требование безопасности.
        pub unsafe fn $setter(info: Tagged<SharedFunctionInfo>, value: bool) {
            // SAFETY: контракт аксессора — валидный изменяемый SFI.
            unsafe {
                set_flags_relaxed(info, <$bit>::update(flags_relaxed(info), value));
            }
        }
    };
}

flag_bool_u32!(is_native, set_is_native, IsNativeBit);
flag_bool_u32!(is_strict, set_is_strict, IsStrictBit);
flag_bool_u32!(is_class_constructor, set_is_class_constructor, IsClassConstructorBit);
flag_bool_u32!(has_duplicate_parameters, set_has_duplicate_parameters, HasDuplicateParametersBit);
flag_bool_u32!(allows_lazy_compilation, set_allows_lazy_compilation, AllowLazyCompilationBit);
flag_bool_u32!(requires_instance_members_initializer, set_requires_instance_members_initializer, RequiresInstanceMembersInitializerBit);
flag_bool_u32!(construct_as_builtin, set_construct_as_builtin, ConstructAsBuiltinBit);
flag_bool_u32!(name_should_print_as_anonymous, set_name_should_print_as_anonymous, NameShouldPrintAsAnonymousBit);
flag_bool_u32!(has_reported_binary_coverage, set_has_reported_binary_coverage, HasReportedBinaryCoverageBit);
flag_bool_u32!(is_toplevel, set_is_toplevel, IsTopLevelBit);
flag_bool_u32!(properties_are_final, set_properties_are_final, PropertiesAreFinalBit);
flag_bool_u32!(private_name_lookup_skips_outer_class, set_private_name_lookup_skips_outer_class, PrivateNameLookupSkipsOuterClassBit);
flag_bool_u32!(is_hoisted_in_context, set_is_hoisted_in_context, IsHoistedInContextBit);

macro_rules! flag_bool_u8 {
    ($getter:ident, $setter:ident, $bit:ty) => {
        /// Читает булев бит flags2 SFI.
        ///
        /// Вход: `info`. Выход: значение бита. Зависимости: [`flags2`]. Побочные эффекты: нет.
        ///
        /// # Safety
        /// Объект обязан быть валидным SharedFunctionInfo; требование безопасности.
        pub unsafe fn $getter(info: Tagged<SharedFunctionInfo>) -> bool {
            // SAFETY: контракт аксессора — валидный SFI.
            unsafe {
                <$bit>::decode(flags2(info))
            }
        }

        /// Записывает булев бит flags2 сохранением остальных битов.
        ///
        /// Вход: `info`; `value`. Выход: нет. Зависимости: [`flags2`], [`set_flags2`]. Побочные эффекты: записывает флаги.
        ///
        /// # Safety
        /// Объект обязан быть валидным изменяемым SharedFunctionInfo; требование безопасности.
        pub unsafe fn $setter(info: Tagged<SharedFunctionInfo>, value: bool) {
            // SAFETY: контракт аксессора — валидный изменяемый SFI.
            unsafe {
                set_flags2(info, <$bit>::update(flags2(info), value));
            }
        }
    };
}

flag_bool_u8!(class_scope_has_private_brand, set_class_scope_has_private_brand_flag2, ClassScopeHasPrivateBrandBit);
flag_bool_u8!(has_static_private_methods_or_accessors, set_has_static_private_methods_or_accessors, HasStaticPrivateMethodsOrAccessorsBit);
flag_bool_u8!(is_sparkplug_compiling, set_is_sparkplug_compiling, IsSparkplugCompilingBit);
flag_bool_u8!(maglev_compilation_failed, set_maglev_compilation_failed, MaglevCompilationFailedBit);
flag_bool_u8!(function_context_independent_compiled, set_function_context_independent_compiled, FunctionContextIndependentCompiledBit);

/// Вид функции из поля FunctionKindBits флагов (kind() в эталоне, relaxed).
///
/// Вход: `info`. Выход: FunctionKind.
/// Зависимости: [`flags_relaxed`]. Побочные эффекты: нет.
///
/// # Safety
/// Объект обязан быть валидным SharedFunctionInfo; требование безопасности.
pub unsafe fn kind(info: Tagged<SharedFunctionInfo>) -> FunctionKind {
    // SAFETY: контракт функции — валидный SFI.
    unsafe {
        FunctionKindBits::decode(flags_relaxed(info))
    }
}

/// Записывает вид функции в поле флагов.
///
/// Вход: `info`; `value`. Выход: нет.
/// Зависимости: [`flags_relaxed`], [`set_flags_relaxed`]. Побочные эффекты: записывает флаги.
///
/// # Safety
/// Объект обязан быть валидным изменяемым SharedFunctionInfo; требование безопасности.
pub unsafe fn set_kind(info: Tagged<SharedFunctionInfo>, value: FunctionKind) {
    // SAFETY: контракт функции — валидный изменяемый SFI.
    unsafe {
        set_flags_relaxed(info, FunctionKindBits::update(flags_relaxed(info), value));
    }
}

/// Синтаксический вид функции из поля флагов.
///
/// Вход: `info`. Выход: FunctionSyntaxKind.
/// Зависимости: [`flags_relaxed`]. Побочные эффекты: нет.
///
/// # Safety
/// Объект обязан быть валидным SharedFunctionInfo; требование безопасности.
pub unsafe fn function_syntax_kind(info: Tagged<SharedFunctionInfo>) -> FunctionSyntaxKind {
    // SAFETY: контракт функции — валидный SFI.
    unsafe {
        FunctionSyntaxKindBits::decode(flags_relaxed(info))
    }
}

/// Записывает синтаксический вид функции в поле флагов.
///
/// Вход: `info`; `value`. Выход: нет.
/// Зависимости: [`flags_relaxed`], [`set_flags_relaxed`]. Побочные эффекты: записывает флаги.
///
/// # Safety
/// Объект обязан быть валидным изменяемым SharedFunctionInfo; требование безопасности.
pub unsafe fn set_function_syntax_kind(info: Tagged<SharedFunctionInfo>, value: FunctionSyntaxKind) {
    // SAFETY: контракт функции — валидный изменяемый SFI.
    unsafe {
        set_flags_relaxed(info, FunctionSyntaxKindBits::update(flags_relaxed(info), value));
    }
}

/// Сырые биты индекса карты функции из поля флагов (без базы контекстов).
///
/// Вход: `info`. Выход: значение поля FunctionMapIndexBits.
/// Зависимости: [`flags_relaxed`]. Побочные эффекты: нет.
///
/// # Safety
/// Объект обязан быть валидным SharedFunctionInfo; требование безопасности.
pub unsafe fn function_map_index_bits(info: Tagged<SharedFunctionInfo>) -> u32 {
    // SAFETY: контракт функции — валидный SFI.
    unsafe {
        FunctionMapIndexBits::decode(flags_relaxed(info))
    }
}

/// Записывает сырые биты индекса карты функции в поле флагов.
///
/// Вход: `info`; `value`. Выход: нет.
/// Зависимости: [`flags_relaxed`], [`set_flags_relaxed`]. Побочные эффекты: записывает флаги.
///
/// # Safety
/// Объект обязан быть валидным изменяемым SharedFunctionInfo; требование безопасности.
pub unsafe fn set_function_map_index_bits(info: Tagged<SharedFunctionInfo>, value: u32) {
    // SAFETY: контракт функции — валидный изменяемый SFI.
    unsafe {
        set_flags_relaxed(info, FunctionMapIndexBits::update(flags_relaxed(info), value));
    }
}

/// Сырая причина отключения оптимизации из поля флагов (enum BailoutReason — слой codegen).
///
/// Вход: `info`. Выход: сырые 4 бита причины.
/// Зависимости: [`flags_relaxed`]. Побочные эффекты: нет.
///
/// # Safety
/// Объект обязан быть валидным SharedFunctionInfo; требование безопасности.
pub unsafe fn disabled_optimization_reason_bits(info: Tagged<SharedFunctionInfo>) -> u32 {
    // SAFETY: контракт функции — валидный SFI.
    unsafe {
        DisabledOptimizationReasonBits::decode(flags_relaxed(info))
    }
}

/// Записывает сырую причину отключения оптимизации в поле флагов.
///
/// Вход: `info`; `value`. Выход: нет.
/// Зависимости: [`flags_relaxed`], [`set_flags_relaxed`]. Побочные эффекты: записывает флаги.
///
/// # Safety
/// Объект обязан быть валидным изменяемым SharedFunctionInfo; требование безопасности.
pub unsafe fn set_disabled_optimization_reason_bits(info: Tagged<SharedFunctionInfo>, value: u32) {
    // SAFETY: контракт функции — валидный изменяемый SFI.
    unsafe {
        set_flags_relaxed(info, DisabledOptimizationReasonBits::update(flags_relaxed(info), value));
    }
}

/// Режим языка по strict-биту (language_mode() эталона через construct_language_mode).
///
/// Вход: `info`. Выход: Strict при бите, иначе Sloppy.
/// Зависимости: [`is_strict`]. Побочные эффекты: нет.
///
/// # Safety
/// Объект обязан быть валидным SharedFunctionInfo; требование безопасности.
pub unsafe fn language_mode(info: Tagged<SharedFunctionInfo>) -> LanguageMode {
    // SAFETY: контракт функции — валидный SFI.
    unsafe {
        if is_strict(info) {
            LanguageMode::Strict
        } else {
            LanguageMode::Sloppy
        }
    }
}

/// Записывает строгий бит по режиму; переход только вверх по цепочке
/// оригинала проверяется debug-assert-ом, пересчёт индекса карты —
/// слой contexts (UpdateFunctionMapIndex), здесь не выполняется.
///
/// Вход: `info`; `value`. Выход: нет.
/// Зависимости: [`set_is_strict`], [`language_mode`]. Побочные эффекты: записывает флаги.
///
/// # Safety
/// Объект обязан быть валидным изменяемым SharedFunctionInfo; требование безопасности.
pub unsafe fn set_language_mode(info: Tagged<SharedFunctionInfo>, value: LanguageMode) {
    // SAFETY: контракт функции — валидный изменяемый SFI.
    unsafe {
        debug_assert!(
            matches!(language_mode(info), LanguageMode::Strict) == matches!(value, LanguageMode::Strict)
                || matches!(value, LanguageMode::Strict),
            "set_language_mode: переход только вверх по цепочке"
        );
        set_is_strict(info, matches!(value, LanguageMode::Strict));
    }
}

/// Нестрогий ли режим по перечислению языка (is_sloppy в эталоне).
///
/// Вход: `mode`. Выход: true для Sloppy.
/// Зависимости: нет. Побочные эффекты: нет.
pub const fn is_sloppy_mode(mode: LanguageMode) -> bool {
    matches!(mode, LanguageMode::Sloppy)
}

/// Нестрогая обычная JS-функция SFI (формула inl оригинала).
///
/// Вход: `info`. Выход: NormalFunction в нестрогом режиме.
/// Зависимости: [`kind`], [`language_mode`]. Побочные эффекты: нет.
///
/// # Safety
/// Объект обязан быть валидным SharedFunctionInfo; требование безопасности.
pub unsafe fn is_sloppy_normal_js_function(info: Tagged<SharedFunctionInfo>) -> bool {
    // SAFETY: контракт функции — валидный SFI.
    unsafe {
        matches!(kind(info), FunctionKind::NormalFunction) && is_sloppy_mode(language_mode(info))
    }
}

/// Сырое решение tiering из flags2 (enum CachedTieringDecision — слой tiering).
///
/// Вход: `info`. Выход: сырые 3 бита решения.
/// Зависимости: [`flags2`]. Побочные эффекты: нет.
///
/// # Safety
/// Объект обязан быть валидным SharedFunctionInfo; требование безопасности.
pub unsafe fn cached_tiering_decision_bits(info: Tagged<SharedFunctionInfo>) -> u32 {
    // SAFETY: контракт функции — валидный SFI.
    unsafe {
        CachedTieringDecisionBits::decode(flags2(info))
    }
}

/// Записывает сырое решение tiering в flags2.
///
/// Вход: `info`; `value`. Выход: нет.
/// Зависимости: [`flags2`], [`set_flags2`]. Побочные эффекты: записывает флаги.
///
/// # Safety
/// Объект обязан быть валидным изменяемым SharedFunctionInfo; требование безопасности.
pub unsafe fn set_cached_tiering_decision_bits(info: Tagged<SharedFunctionInfo>, value: u32) {
    // SAFETY: контракт функции — валидный изменяемый SFI.
    unsafe {
        set_flags2(info, CachedTieringDecisionBits::update(flags2(info), value));
    }
}

