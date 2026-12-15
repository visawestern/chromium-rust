//! Порт ядра `SharedFunctionInfo` из `shared-function-info.h` и
//! `shared-function-info-inl.h` эталона R0 для 64-битной цели.
//!
//! Соответствие имён: поля → аксессоры по смещениям раскладки
//! (trusted_data слово слота @8 без разрешения таблицей песочницы —
//! слой sandbox; untrusted_function_data @16, name_or_scope_info @24
//! release/acquire, outer_scope_info_or_feedback_metadata @32,
//! script @40 release/acquire, length u16 @48,
//! formal_parameter_count u16 @50, function_token_offset u16 @52,
//! expected_nof_properties u8 @54, flags2 u8 @55, flags atomic u32 @56,
//! function_literal_id atomic i32 @60, unique_id i32 @64, age u16 @68,
//! feedback_slot u16 @70; размер 72). Биты flags: FunctionKind @0(5),
//! native @5, strict @6, syntax kind @7(3), class-constructor @10,
//! duplicate-params @11, lazy @12, map-index @13(5) — getter/setter
//! здесь сырые биты поля: оригинал прибавляет FIRST_FUNCTION_MAP_INDEX
//! из контекстов, что отложено слою contexts; disabled-reason @18(4)
//! сырым словом (enum BailoutReason — слой codegen); далее були вплоть
//! до hoisted @29. flags2: brand @0, static-private @1, sparkplug @2,
//! maglev-failed @3, tiering decision @4(3) сырым словом, context-
//! independent @7. GetCode/AbstractCode/деоптимизация/дискард — слои
//! codegen/heap и здесь не переносятся.


pub use super::shared_function_info_fields::*;
pub use super::shared_function_info_flags::*;
pub use super::shared_function_info_ids::*;

/// Смещение trusted_function_data_ в SharedFunctionInfo.
pub const K_SFI_TRUSTED_DATA_OFFSET: usize = 8;
/// Смещение untrusted_function_data_ в SharedFunctionInfo.
pub const K_SFI_UNTRUSTED_DATA_OFFSET: usize = 16;
/// Смещение name_or_scope_info_ в SharedFunctionInfo.
pub const K_SFI_NAME_OR_SCOPE_INFO_OFFSET: usize = 24;
/// Смещение outer_scope_info_or_feedback_metadata_ в SharedFunctionInfo.
pub const K_SFI_OUTER_SCOPE_INFO_OFFSET: usize = 32;
/// Смещение script_ в SharedFunctionInfo.
pub const K_SFI_SCRIPT_OFFSET: usize = 40;
/// Смещение length_ в SharedFunctionInfo.
pub const K_SFI_LENGTH_OFFSET: usize = 48;
/// Смещение formal_parameter_count_ в SharedFunctionInfo.
pub const K_SFI_FORMAL_PARAMETER_COUNT_OFFSET: usize = 50;
/// Смещение function_token_offset_ в SharedFunctionInfo.
pub const K_SFI_FUNCTION_TOKEN_OFFSET_OFFSET: usize = 52;
/// Смещение expected_nof_properties_ в SharedFunctionInfo.
pub const K_SFI_EXPECTED_NOF_PROPERTIES_OFFSET: usize = 54;
/// Смещение flags2_ в SharedFunctionInfo.
pub const K_SFI_FLAGS2_OFFSET: usize = 55;
/// Смещение flags_ в SharedFunctionInfo.
pub const K_SFI_FLAGS_OFFSET: usize = 56;
/// Смещение function_literal_id_ в SharedFunctionInfo.
pub const K_SFI_FUNCTION_LITERAL_ID_OFFSET: usize = 60;
/// Смещение unique_id_ в SharedFunctionInfo.
pub const K_SFI_UNIQUE_ID_OFFSET: usize = 64;
/// Смещение age_ в SharedFunctionInfo.
pub const K_SFI_AGE_OFFSET: usize = 68;
/// Смещение feedback_slot_ в SharedFunctionInfo.
pub const K_SFI_FEEDBACK_SLOT_OFFSET: usize = 70;
/// Размер объекта SharedFunctionInfo в байтах.
pub const K_SFI_SIZE: usize = 72;
/// Сентинел «не адаптируй аргументы» для formal_parameter_count (0 в эталоне).
pub const K_DONT_ADAPT_ARGUMENTS_SENTINEL: u16 = 0;
/// Число слотов приёмника в formal parameter count (kJSArgcReceiverSlots).
pub const K_JS_ARGC_RECEIVER_SLOTS: u16 = 1;

#[cfg(test)]
mod tests {
    use super::super::function_kind::FunctionKind;
    use super::super::scope_info::LanguageMode;
    use super::super::shared_function_info::*;
    use super::super::tagged::{HeapObject, NameOrScopeInfo, Object, ScopeInfo, SharedFunctionInfo, Tagged};
    use super::super::tagged_field::{NoWriteBarrier, RecordingBarrier, WriteBarrierMode};

    /// Буфер SFI на 72 байта и отдельный буфер scope info.
    #[repr(align(8))]
    struct SfiBuffer([u8; 72]);
    #[repr(align(8))]
    struct ScopeBuffer([u8; 48]);

    /// Проверяет раскладку полей, флаги и счётчики параметров SFI.
    #[test]
    fn shared_function_info_core_fields() {
        assert_eq!(K_SFI_TRUSTED_DATA_OFFSET, 8);
        assert_eq!(K_SFI_UNTRUSTED_DATA_OFFSET, 16);
        assert_eq!(K_SFI_NAME_OR_SCOPE_INFO_OFFSET, 24);
        assert_eq!(K_SFI_OUTER_SCOPE_INFO_OFFSET, 32);
        assert_eq!(K_SFI_SCRIPT_OFFSET, 40);
        assert_eq!(K_SFI_LENGTH_OFFSET, 48);
        assert_eq!(K_SFI_FORMAL_PARAMETER_COUNT_OFFSET, 50);
        assert_eq!(K_SFI_FUNCTION_TOKEN_OFFSET_OFFSET, 52);
        assert_eq!(K_SFI_EXPECTED_NOF_PROPERTIES_OFFSET, 54);
        assert_eq!(K_SFI_FLAGS2_OFFSET, 55);
        assert_eq!(K_SFI_FLAGS_OFFSET, 56);
        assert_eq!(K_SFI_FUNCTION_LITERAL_ID_OFFSET, 60);
        assert_eq!(K_SFI_UNIQUE_ID_OFFSET, 64);
        assert_eq!(K_SFI_AGE_OFFSET, 68);
        assert_eq!(K_SFI_FEEDBACK_SLOT_OFFSET, 70);
        assert_eq!(K_SFI_SIZE, 72);
        assert_eq!(K_DONT_ADAPT_ARGUMENTS_SENTINEL, 0);
        assert_eq!(FunctionSyntaxKind::AnonymousExpression.value(), 0);
        assert_eq!(FunctionSyntaxKind::Wrapped.value(), 4);
        let mut buf = SfiBuffer([0u8; 72]);
        let mut scope_buf = ScopeBuffer([0u8; 48]);
        let base = std::ptr::addr_of_mut!(buf.0) as usize;
        let info = Tagged::<SharedFunctionInfo>::from_heap_address(base);
        let scope = Tagged::<ScopeInfo>::from_heap_address(std::ptr::addr_of_mut!(scope_buf.0) as usize);
        let mut barrier = RecordingBarrier::default();
        // SAFETY: объект внутри валидного выровненного буфера.
        unsafe {
            set_trusted_data_slot_word(info, 0xaaaa_0001);
            assert_eq!(trusted_data_slot_word(info), 0xaaaa_0001);
            set_untrusted_function_data(info, Tagged::<Object>::from_raw(0x9001), WriteBarrierMode::UpdateWriteBarrier, &mut barrier);
            assert_eq!(barrier.calls, 1);
            assert_eq!(untrusted_function_data(info).ptr(), 0x9001);
            set_name_or_scope_info(info, scope.unchecked_cast(), WriteBarrierMode::SkipWriteBarrier, &mut NoWriteBarrier);
            assert_eq!(name_or_scope_info(info), scope.unchecked_cast::<NameOrScopeInfo>());
            assert_eq!(name_or_scope_info_acquire(info), scope.unchecked_cast::<NameOrScopeInfo>());
            set_outer_scope_info_or_feedback_metadata(info, scope.unchecked_cast(), WriteBarrierMode::SkipWriteBarrier, &mut NoWriteBarrier);
            assert_eq!(outer_scope_info_or_feedback_metadata(info).ptr(), scope.ptr());
            assert_eq!(outer_scope_info_or_feedback_metadata_acquire(info).ptr(), scope.ptr());
            let script = Tagged::<HeapObject>::from_heap_address(0x8000);
            set_script(info, script, WriteBarrierMode::SkipWriteBarrier, &mut NoWriteBarrier);
            assert_eq!(script_of(info), script);
            assert_eq!(raw_script(info).ptr(), script.ptr());
            set_length_field(info, 7);
            assert_eq!(length_field(info), 7);
            set_formal_parameter_count(info, 4);
            assert_eq!(formal_parameter_count(info), 4);
            assert_eq!(internal_formal_parameter_count_with_receiver(info), 4);
            assert_eq!(internal_formal_parameter_count_without_receiver(info), 3);
            set_internal_formal_parameter_count(info, 1);
            assert_eq!(internal_formal_parameter_count_without_receiver(info), 0);
            dont_adapt_arguments(info);
            assert_eq!(formal_parameter_count(info), K_DONT_ADAPT_ARGUMENTS_SENTINEL);
            assert_eq!(internal_formal_parameter_count_without_receiver(info), 0);
            set_function_token_offset(info, 1234);
            assert_eq!(function_token_offset(info), 1234);
            set_expected_nof_properties(info, 9);
            assert_eq!(expected_nof_properties(info), 9);
            set_function_literal_id(info, -55);
            assert_eq!(function_literal_id(info), -55);
            set_unique_id(info, 4242);
            assert_eq!(unique_id(info), 4242);
            set_age(info, 3);
            assert_eq!(age(info), 3);
            assert_eq!(compare_exchange_age(info, 3, 4), 3);
            assert_eq!(age(info), 4);
            assert_eq!(compare_exchange_age(info, 3, 9), 4);
            assert_eq!(age(info), 4);
            set_feedback_slot(info, 8);
            assert_eq!(feedback_slot(info), 8);
        }
    }

    /// Проверяет битовые поля флагов и flags2 SFI.
    #[test]
    fn shared_function_info_flag_bits() {
        let mut buf = SfiBuffer([0u8; 72]);
        let base = std::ptr::addr_of_mut!(buf.0) as usize;
        let info = Tagged::<SharedFunctionInfo>::from_heap_address(base);
        // SAFETY: объект внутри валидного выровненного буфера.
        unsafe {
                        set_flags_relaxed(info, 0);
            assert!(!is_native(info));
            assert_eq!(language_mode(info), LanguageMode::Sloppy);
            assert_eq!(kind(info), FunctionKind::NormalFunction);
            set_kind(info, FunctionKind::GetterFunction);
            set_is_native(info, true);
            set_is_strict(info, true);
            set_function_syntax_kind(info, FunctionSyntaxKind::AccessorOrMethod);
            set_is_class_constructor(info, false);
            set_has_duplicate_parameters(info, true);
            set_allows_lazy_compilation(info, true);
            set_function_map_index_bits(info, 17);
            set_requires_instance_members_initializer(info, true);
            set_construct_as_builtin(info, true);
            set_name_should_print_as_anonymous(info, true);
            set_has_reported_binary_coverage(info, true);
            set_is_toplevel(info, true);
            set_properties_are_final(info, true);
            set_private_name_lookup_skips_outer_class(info, true);
            set_is_hoisted_in_context(info, true);
            assert_eq!(kind(info), FunctionKind::GetterFunction);
            assert!(is_native(info));
            assert_eq!(language_mode(info), LanguageMode::Strict);
            assert!(!is_sloppy_normal_js_function(info));
            assert_eq!(function_syntax_kind(info), FunctionSyntaxKind::AccessorOrMethod);
            assert!(!is_class_constructor(info));
            assert!(has_duplicate_parameters(info));
            assert!(allows_lazy_compilation(info));
            assert_eq!(function_map_index_bits(info), 17);
            assert!(requires_instance_members_initializer(info));
            assert!(construct_as_builtin(info));
            assert!(name_should_print_as_anonymous(info));
            assert!(has_reported_binary_coverage(info));
            assert!(is_toplevel(info));
            assert!(properties_are_final(info));
            assert!(private_name_lookup_skips_outer_class(info));
            assert!(is_hoisted_in_context(info));
            assert_eq!(
                flags_relaxed(info),
                7 | (1 << 5) | (1 << 6) | (3 << 7) | (1 << 11) | (1 << 12) | (17 << 13)
                    | (1 << 22) | (1 << 23) | (1 << 24) | (1 << 25) | (1 << 26) | (1 << 27) | (1 << 28) | (1 << 29)
            );
            set_flags2(info, 0);
            set_class_scope_has_private_brand_flag2(info, true);
            set_has_static_private_methods_or_accessors(info, true);
            set_is_sparkplug_compiling(info, true);
            set_maglev_compilation_failed(info, true);
            set_cached_tiering_decision_bits(info, 5);
            set_function_context_independent_compiled(info, true);
            assert_eq!(flags2(info), 0b1101_1111);
            assert!(class_scope_has_private_brand(info));
            assert!(has_static_private_methods_or_accessors(info));
            assert!(is_sparkplug_compiling(info));
            assert!(maglev_compilation_failed(info));
            assert_eq!(cached_tiering_decision_bits(info), 5);
            assert!(function_context_independent_compiled(info));
            assert_eq!(std::ptr::read((base + 56) as *const u32), flags_relaxed(info));
        }
    }

    /// Проверяет панику set_internal_formal_parameter_count при нуле.
    #[test]
    #[should_panic]
    fn internal_formal_parameter_count_zero_panics() {
        let mut buf = SfiBuffer([0u8; 72]);
        let info = Tagged::<SharedFunctionInfo>::from_heap_address(std::ptr::addr_of_mut!(buf.0) as usize);
        // SAFETY: объект валиден; паника ожидаема по контракту слота приёмника.
        unsafe {
            set_internal_formal_parameter_count(info, 0);
        }
    }
}
