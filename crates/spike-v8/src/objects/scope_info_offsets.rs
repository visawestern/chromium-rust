//! Производные предикаты, цепочка смещений и длины ScopeInfo из
//! scope-info-inl.h и scope-info.cc эталона R0 (вынесено из scope_info.rs
//! по пределу 600 строк файла; реэкспорт оттуда).

use super::function_kind::{is_default_constructor, FunctionKind};
use super::scope_info::*;
use super::smi::from_int;
use super::tagged::{HeapObject, Object, ScopeInfo, Smi, Tagged};
use super::tagged_field::{WriteBarrierHook, WriteBarrierMode};

/// Скриптовая ли область (SCRIPT_SCOPE или REPL_MODE_SCOPE).
///
/// Вход: `info`. Выход: сравнение типа области.
/// Зависимости: [`scope_type`]. Побочные эффекты: нет.
///
/// # Safety
/// Объект обязан быть валидным ScopeInfo; требование безопасности.
pub unsafe fn is_script_scope(info: Tagged<ScopeInfo>) -> bool {
    // SAFETY: контракт функции — валидный scope info.
    unsafe {
        matches!(scope_type(info), ScopeType::Script | ScopeType::ReplMode)
    }
}

/// Есть ли receiver-переменная (allocation не NONE).
///
/// Вход: `info`. Выход: сравнение распределения receiver.
/// Зависимости: [`receiver_variable`]. Побочные эффекты: нет.
///
/// # Safety
/// Объект обязан быть валидным ScopeInfo; требование безопасности.
pub unsafe fn has_receiver(info: Tagged<ScopeInfo>) -> bool {
    // SAFETY: контракт функции — валидный scope info.
    unsafe {
        !matches!(receiver_variable(info), VariableAllocationInfo::None)
    }
}

/// Распределён ли receiver (STACK, CONTEXT или debug-evaluate).
///
/// Вход: `info`. Выход: формула оригинала из cc.
/// Зависимости: [`receiver_variable`], [`is_debug_evaluate_scope`]. Побочные эффекты: нет.
///
/// # Safety
/// Объект обязан быть валидным ScopeInfo; требование безопасности.
pub unsafe fn has_allocated_receiver(info: Tagged<ScopeInfo>) -> bool {
    // SAFETY: контракт функции — валидный scope info.
    unsafe {
        matches!(
            receiver_variable(info),
            VariableAllocationInfo::Stack | VariableAllocationInfo::Context
        ) || is_debug_evaluate_scope(info)
    }
}

/// Нестрогая обычная JS-функция (NormalFunction в нестрогом режиме).
///
/// Вход: `info`. Выход: обе проверки.
/// Зависимости: [`function_kind`], [`language_mode`]. Побочные эффекты: нет.
///
/// # Safety
/// Объект обязан быть валидным ScopeInfo; требование безопасности.
pub unsafe fn is_sloppy_normal_js_function(info: Tagged<ScopeInfo>) -> bool {
    // SAFETY: контракт функции — валидный scope info.
    unsafe {
        matches!(function_kind(info), FunctionKind::NormalFunction)
            && matches!(language_mode(info), LanguageMode::Sloppy)
    }
}

/// Доступ только к фиксированным формальным параметрам (формула cc оригинала).
///
/// Вход: `info`. Выход: конъюнкция условий заголовка cc.
/// Зависимости: [`is_sloppy_normal_js_function`], [`function_kind`],
/// [`allocates_arguments`], [`has_simple_parameters`]. Побочные эффекты: нет.
///
/// # Safety
/// Объект обязан быть валидным ScopeInfo; требование безопасности.
pub unsafe fn can_only_access_fixed_formal_parameters(info: Tagged<ScopeInfo>) -> bool {
    // SAFETY: контракт функции — валидный scope info.
    unsafe {
        !is_sloppy_normal_js_function(info)
            && matches!(
                function_kind(info),
                FunctionKind::NormalFunction | FunctionKind::ArrowFunction
            )
            && !allocates_arguments(info)
            && has_simple_parameters(info)
    }
}

/// Есть ли функция-имя (FunctionVariable не NONE).
///
/// Вход: `info`. Выход: сравнение распределения.
/// Зависимости: [`function_variable`]. Побочные эффекты: нет.
///
/// # Safety
/// Объект обязан быть валидным ScopeInfo; требование безопасности.
pub unsafe fn has_function_name(info: Tagged<ScopeInfo>) -> bool {
    // SAFETY: контракт функции — валидный scope info.
    unsafe {
        !matches!(function_variable(info), VariableAllocationInfo::None)
    }
}

/// Выделено ли имя функции в контексте.
///
/// Вход: `info`. Выход: сравнение распределения с CONTEXT.
/// Зависимости: [`function_variable`]. Побочные эффекты: нет.
///
/// # Safety
/// Объект обязан быть валидным ScopeInfo; требование безопасности.
pub unsafe fn has_context_allocated_function_name(info: Tagged<ScopeInfo>) -> bool {
    // SAFETY: контракт функции — валидный scope info.
    unsafe {
        matches!(function_variable(info), VariableAllocationInfo::Context)
    }
}

/// Обёрнутая ли функция (бит IsWrappedFunction).
///
/// Вход: `info`. Выход: значение бита.
/// Зависимости: [`is_wrapped_function_bit`]. Побочные эффекты: нет.
///
/// # Safety
/// Объект обязан быть валидным ScopeInfo; требование безопасности.
pub unsafe fn is_wrapped_function_scope(info: Tagged<ScopeInfo>) -> bool {
    // SAFETY: контракт функции — валидный scope info.
    unsafe {
        debug_assert!(matches!(scope_type(info), ScopeType::Function));
        is_wrapped_function_bit(info)
    }
}

/// Размер заголовка контекста: extended-слоты при бите расширения.
///
/// Вход: `info`. Выход: 3 или 2 (MIN_CONTEXT_EXTENDED_SLOTS/MIN_CONTEXT_SLOTS).
/// Зависимости: [`has_context_extension_slot_flag`]. Побочные эффекты: нет.
///
/// # Safety
/// Объект обязан быть валидным ScopeInfo; требование безопасности.
pub unsafe fn context_header_length(info: Tagged<ScopeInfo>) -> i32 {
    // SAFETY: контракт функции — валидный scope info.
    unsafe {
        if has_context_extension_slot_flag(info) {
            K_MIN_CONTEXT_EXTENDED_SLOTS
        } else {
            K_MIN_CONTEXT_SLOTS
        }
    }
}

/// Длина контекста области (формула ContextLength из cc оригинала).
///
/// Вход: `info`. Выход: 0 без контекста или header + locals + имя.
/// Зависимости: [`context_local_count`], [`context_header_length`],
/// [`has_context_allocated_function_name`], [`scope_type`]. Побочные эффекты: нет.
///
/// # Safety
/// Объект обязан быть валидным ScopeInfo; требование безопасности.
pub unsafe fn context_length(info: Tagged<ScopeInfo>) -> i32 {
    // SAFETY: контракт функции — валидный scope info.
    unsafe {
        let context_locals = context_local_count(info);
        let function_name_context_slot = has_context_allocated_function_name(info);
        let force_context = force_context_allocation(info);
        let kind = scope_type(info);
        let has_context = context_locals > 0
            || force_context
            || function_name_context_slot
            || matches!(kind, ScopeType::With | ScopeType::Class | ScopeType::Module)
            || (matches!(kind, ScopeType::Block) && sloppy_eval_can_extend_vars(info) && is_declaration_scope(info))
            || (matches!(kind, ScopeType::Function) && sloppy_eval_can_extend_vars(info));
        if !has_context {
            return 0;
        }
        context_header_length(info) + context_locals + i32::from(function_name_context_slot)
    }
}

/// Есть ли контекст у области (ContextLength положительна).
///
/// Вход: `info`. Выход: comparison длины контекста с нулём.
/// Зависимости: [`context_length`]. Побочные эффекты: нет.
///
/// # Safety
/// Объект обязан быть валидным ScopeInfo; требование безопасности.
pub unsafe fn has_context(info: Tagged<ScopeInfo>) -> bool {
    // SAFETY: контракт функции — валидный scope info.
    unsafe {
        context_length(info) > 0
    }
}

/// Уникальный id в скрипте (формула cc оригинала).
///
/// Вход: `info`. Выход: -2/-1 или стартовая позиция с поправкой конструктора.
/// Зависимости: [`is_script_scope`], [`start_position`], [`function_kind`]. Побочные эффекты: нет.
///
/// # Safety
/// Объект обязан быть валидным ScopeInfo; требование безопасности.
pub unsafe fn unique_id_in_script(info: Tagged<ScopeInfo>) -> i32 {
    // SAFETY: контракт функции — валидный scope info.
    unsafe {
        let kind = scope_type(info);
        if is_script_scope(info) || matches!(kind, ScopeType::Eval | ScopeType::Module) {
            return -2;
        }
        if is_wrapped_function_scope(info) {
            return -1;
        }
        start_position(info) + i32::from(is_default_constructor(function_kind(info)))
    }
}

/// Смещение счёта модульных переменных: всегда начало хвоста (48).
///
/// Вход: `_info`. Выход: K_SCOPE_INFO_HEADER_SIZE.
/// Зависимости: нет. Побочные эффекты: нет.
pub const fn module_variable_count_offset(_info: Tagged<ScopeInfo>) -> i32 {
    K_SCOPE_INFO_HEADER_SIZE
}

/// Смещение инлайн-имён контекстных локалов (после счёта модуля при MODULE).
///
/// Вход: `info`. Выход: байтовое смещение.
/// Зависимости: [`scope_type`]. Побочные эффекты: нет.
///
/// # Safety
/// Объект обязан быть валидным ScopeInfo; требование безопасности.
pub unsafe fn context_local_names_offset(info: Tagged<ScopeInfo>) -> i32 {
    // SAFETY: контракт функции — валидный scope info.
    unsafe {
        module_variable_count_offset(info)
            + if matches!(scope_type(info), ScopeType::Module) { 8 } else { 0 }
    }
}

/// Смещение хеш-таблицы имён после инлайн-имён (до 75 слотов).
///
/// Вход: `info`. Выход: байтовое смещение.
/// Зависимости: [`context_local_names_offset`], [`context_local_count`]. Побочные эффекты: нет.
///
/// # Safety
/// Объект обязан быть валидным ScopeInfo; требование безопасности.
pub unsafe fn context_local_names_hashtable_offset(info: Tagged<ScopeInfo>) -> i32 {
    // SAFETY: контракт функции — валидный scope info.
    unsafe {
        let local_count = context_local_count(info);
        let inlined_count = if local_count < K_SCOPE_INFO_MAX_INLINED_LOCAL_NAMES { local_count } else { 0 };
        context_local_names_offset(info) + inlined_count * 8
    }
}

/// Смещение метаданных контекстных локалов после хеш-таблицы имён.
///
/// Вход: `info`. Выход: байтовое смещение.
/// Зависимости: [`context_local_names_hashtable_offset`], [`context_local_count`]. Побочные эффекты: нет.
///
/// # Safety
/// Объект обязан быть валидным ScopeInfo; требование безопасности.
pub unsafe fn context_local_infos_offset(info: Tagged<ScopeInfo>) -> i32 {
    // SAFETY: контракт функции — валидный scope info.
    unsafe {
        let has_hashtable = context_local_count(info) >= K_SCOPE_INFO_MAX_INLINED_LOCAL_NAMES;
        context_local_names_hashtable_offset(info) + if has_hashtable { 8 } else { 0 }
    }
}

/// Смещение информации сохранённой классовой переменной.
///
/// Вход: `info`. Выход: байтовое смещение.
/// Зависимости: [`context_local_infos_offset`], [`context_local_count`]. Побочные эффекты: нет.
///
/// # Safety
/// Объект обязан быть валидным ScopeInfo; требование безопасности.
pub unsafe fn saved_class_variable_info_offset(info: Tagged<ScopeInfo>) -> i32 {
    // SAFETY: контракт функции — валидный scope info.
    unsafe {
        context_local_infos_offset(info) + context_local_count(info) * 8
    }
}

/// Смещение информации переменной функции.
///
/// Вход: `info`. Выход: байтовое смещение.
/// Зависимости: [`saved_class_variable_info_offset`], [`has_saved_class_variable`]. Побочные эффекты: нет.
///
/// # Safety
/// Объект обязан быть валидным ScopeInfo; требование безопасности.
pub unsafe fn function_variable_info_offset(info: Tagged<ScopeInfo>) -> i32 {
    // SAFETY: контракт функции — валидный scope info.
    unsafe {
        saved_class_variable_info_offset(info) + if has_saved_class_variable(info) { 8 } else { 0 }
    }
}

/// Смещение inferred function name.
///
/// Вход: `info`. Выход: байтовое смещение после FunctionVariableInfo (16 байт при наличии).
/// Зависимости: [`function_variable_info_offset`], [`function_variable`]. Побочные эффекты: нет.
///
/// # Safety
/// Объект обязан быть валидным ScopeInfo; требование безопасности.
pub unsafe fn inferred_function_name_offset(info: Tagged<ScopeInfo>) -> i32 {
    // SAFETY: контракт функции — валидный scope info.
    unsafe {
        function_variable_info_offset(info)
            + if !matches!(function_variable(info), VariableAllocationInfo::None) { 16 } else { 0 }
    }
}

/// Смещение outer scope info.
///
/// Вход: `info`. Выход: байтовое смещение после inferred name при наличии.
/// Зависимости: [`inferred_function_name_offset`], [`has_inferred_function_name`]. Побочные эффекты: нет.
///
/// # Safety
/// Объект обязан быть валидным ScopeInfo; требование безопасности.
pub unsafe fn outer_scope_info_offset(info: Tagged<ScopeInfo>) -> i32 {
    // SAFETY: контракт функции — валидный scope info.
    unsafe {
        inferred_function_name_offset(info) + if has_inferred_function_name(info) { 8 } else { 0 }
    }
}

/// Смещение module info.
///
/// Вход: `info`. Выход: байтовое смещение после outer scope info при наличии.
/// Зависимости: [`outer_scope_info_offset`], [`has_outer_scope_info`]. Побочные эффекты: нет.
///
/// # Safety
/// Объект обязан быть валидным ScopeInfo; требование безопасности.
pub unsafe fn module_info_offset(info: Tagged<ScopeInfo>) -> i32 {
    // SAFETY: контракт функции — валидный scope info.
    unsafe {
        outer_scope_info_offset(info) + if has_outer_scope_info(info) { 8 } else { 0 }
    }
}

/// Смещение модульных переменных.
///
/// Вход: `info`. Выход: байтовое смещение после module info при MODULE.
/// Зависимости: [`module_info_offset`], [`scope_type`]. Побочные эффекты: нет.
///
/// # Safety
/// Объект обязан быть валидным ScopeInfo; требование безопасности.
pub unsafe fn module_variables_offset(info: Tagged<ScopeInfo>) -> i32 {
    // SAFETY: контракт функции — валидный scope info.
    unsafe {
        module_info_offset(info) + if matches!(scope_type(info), ScopeType::Module) { 8 } else { 0 }
    }
}

/// Смещение module variables hashtable после записей переменных (24 байта каждая).
///
/// Вход: `info`. Выход: байтовое смещение.
/// Зависимости: [`module_variables_offset`], [`module_variable_count`]. Побочные эффекты: нет.
///
/// # Safety
/// Объект обязан быть валидным ScopeInfo; требование безопасности.
pub unsafe fn module_variables_hashtable_offset(info: Tagged<ScopeInfo>) -> i32 {
    // SAFETY: контракт функции — валидный scope info.
    unsafe {
        let count = if matches!(scope_type(info), ScopeType::Module) {
            module_variable_count(info)
        } else {
            0
        };
        module_variables_offset(info) + count * 24
    }
}

/// Есть ли module variables hashtable (модуль с не менее 75 переменными).
///
/// Вход: `info`. Выход: обе проверки inl.
/// Зависимости: [`scope_type`], [`module_variable_count`]. Побочные эффекты: нет.
///
/// # Safety
/// Объект обязан быть валидным ScopeInfo; требование безопасности.
pub unsafe fn has_module_variables_hashtable(info: Tagged<ScopeInfo>) -> bool {
    // SAFETY: контракт функции — валидный scope info.
    unsafe {
        matches!(scope_type(info), ScopeType::Module)
            && module_variable_count(info) >= K_SCOPE_INFO_MAX_INLINED_LOCAL_NAMES
    }
}

/// Смещение dependent code после module variables hashtable при наличии.
///
/// Вход: `info`. Выход: байтовое смещение.
/// Зависимости: [`module_variables_hashtable_offset`], [`has_module_variables_hashtable`]. Побочные эффекты: нет.
///
/// # Safety
/// Объект обязан быть валидным ScopeInfo; требование безопасности.
pub unsafe fn dependent_code_offset(info: Tagged<ScopeInfo>) -> i32 {
    // SAFETY: контракт функции — валидный scope info.
    unsafe {
        module_variables_hashtable_offset(info) + if has_module_variables_hashtable(info) { 8 } else { 0 }
    }
}

/// Смещение unused parameter bits после dependent code при sloppy-eval бите.
///
/// Вход: `info`. Выход: байтовое смещение.
/// Зависимости: [`dependent_code_offset`], [`sloppy_eval_can_extend_vars`]. Побочные эффекты: нет.
///
/// # Safety
/// Объект обязан быть валидным ScopeInfo; требование безопасности.
pub unsafe fn unused_parameter_bits_offset(info: Tagged<ScopeInfo>) -> i32 {
    // SAFETY: контракт функции — валидный scope info.
    unsafe {
        dependent_code_offset(info) + if sloppy_eval_can_extend_vars(info) { 8 } else { 0 }
    }
}

/// Выделенный размер объекта (UnusedParameterBitsOffset + слот для FUNCTION_SCOPE).
///
/// Вход: `info`. Выход: размер в байтах.
/// Зависимости: [`unused_parameter_bits_offset`], [`scope_type`]. Побочные эффекты: нет.
///
/// # Safety
/// Объект обязан быть валидным ScopeInfo; требование безопасности.
pub unsafe fn allocated_size(info: Tagged<ScopeInfo>) -> i32 {
    // SAFETY: контракт функции — валидный scope info.
    unsafe {
        unused_parameter_bits_offset(info)
            + if matches!(scope_type(info), ScopeType::Function) { 8 } else { 0 }
    }
}

/// Число слотов variable-part хвоста (AllocatedSize минус заголовок, в словах).
///
/// Вход: `info`. Выход: длина хвоста.
/// Зависимости: [`allocated_size`]. Побочные эффекты: нет.
///
/// # Safety
/// Объект обязан быть валидным ScopeInfo; требование безопасности.
pub unsafe fn length(info: Tagged<ScopeInfo>) -> i32 {
    // SAFETY: контракт функции — валидный scope info.
    unsafe {
        (allocated_size(info) - K_SCOPE_INFO_HEADER_SIZE) / 8
    }
}

/// Полный размер для заданной длины хвоста (SizeFor в эталоне).
///
/// Вход: `length`. Выход: header + length * 8.
/// Зависимости: нет. Побочные эффекты: нет.
pub const fn size_for(length: i32) -> i32 {
    K_SCOPE_INFO_HEADER_SIZE.wrapping_add(length.wrapping_mul(8))
}

/// Смещение слота хвоста по индексу (OffsetOfElementAt в эталоне).
///
/// Вход: `index`. Выход: байтовое смещение.
/// Зависимости: нет. Побочные эффекты: нет.
pub const fn offset_of_element_at(index: i32) -> i32 {
    K_SCOPE_INFO_HEADER_SIZE.wrapping_add(index.wrapping_mul(8))
}

/// Индекс слота хвоста по байтовому смещению (ConvertOffsetToIndex эталона).
///
/// Вход: `offset`. Выход: индекс слота.
/// Зависимости: нет. Побочные эффекты: нет.
pub const fn convert_offset_to_index(offset: i32) -> i32 {
    (offset - K_SCOPE_INFO_HEADER_SIZE) / 8
}

/// Число модульных переменных из слота 0 хвоста (только MODULE_SCOPE).
///
/// Вход: `info`. Выход: значение Smi слота 0.
/// Зависимости: [`tail_slot`]. Побочные эффекты: нет.
///
/// # Safety
/// Объект обязан быть валидным ScopeInfo; требование безопасности.
pub unsafe fn module_variable_count(info: Tagged<ScopeInfo>) -> i32 {
    // SAFETY: контракт функции — валидный scope info; слот 0 читается напрямую без цикла length().
    unsafe {
        debug_assert!(matches!(scope_type(info), ScopeType::Module));
        tail_member_at(info, 0).load().unchecked_cast::<Smi>().value()
    }
}

/// Записывает счёт модульных переменных в слот 0 хвоста (set_module_variable_count).
///
/// Вход: `info`; `value`. Выход: нет.
/// Зависимости: [`tail_member_at`]. Побочные эффекты: записывает слот 0.
///
/// # Safety
/// Объект обязан быть валидным изменяемым ScopeInfo; требование безопасности.
pub unsafe fn set_module_variable_count(info: Tagged<ScopeInfo>, value: i32) {
    // SAFETY: контракт функции — валидный изменяемый scope info.
    unsafe {
        debug_assert!(matches!(scope_type(info), ScopeType::Module));
        tail_member_at(info, 0).store_no_write_barrier(from_int(value).unchecked_cast());
    }
}

/// Читает слот хвоста обычной загрузкой по индексу.
///
/// Вход: `info`; `index` в пределах длины. Выход: значение слота.
/// Зависимости: [`tail_member_at`], [`length`]. Побочные эффекты: нет.
///
/// # Safety
/// Объект обязан быть валидным ScopeInfo; требование безопасности.
pub unsafe fn tail_slot(info: Tagged<ScopeInfo>, index: i32) -> Tagged<Object> {
    // SAFETY: контракт функции — индекс внутри вычисленной длины хвоста.
    unsafe {
        assert!(index >= 0 && index < length(info), "tail_slot: индекс за пределами ScopeInfo");
        tail_member_at(info, index).load()
    }
}

/// Записывает слот хвоста с барьером (set с режимом в эталоне).
///
/// Вход: `info`; `index`; `value`; `mode`; `barrier`. Выход: нет.
/// Зависимости: [`tail_member_at`], [`length`]. Побочные эффекты: записывает слот и вызывает барьер.
///
/// # Safety
/// Объект обязан быть валидным изменяемым ScopeInfo; требование безопасности.
pub unsafe fn set_tail_slot<B: WriteBarrierHook>(
    info: Tagged<ScopeInfo>,
    index: i32,
    value: Tagged<Object>,
    mode: WriteBarrierMode,
    barrier: &mut B,
) {
    // SAFETY: контракт функции — индекс внутри хвоста изменяемого объекта.
    unsafe {
        assert!(index >= 0 && index < length(info), "set_tail_slot: индекс за пределами ScopeInfo");
        tail_member_at(info, index)
            .store_with_barrier(info.unchecked_cast::<HeapObject>(), value, mode, barrier);
    }
}

/// Записывает Smi-слот хвоста без барьера (set(Tagged<Smi>) оригинала).
///
/// Вход: `info`; `index`; `value`. Выход: нет.
/// Зависимости: [`tail_member_at`], [`length`]. Побочные эффекты: записывает слот.
///
/// # Safety
/// Объект обязан быть валидным изменяемым ScopeInfo; требование безопасности.
pub unsafe fn set_tail_smi(info: Tagged<ScopeInfo>, index: i32, value: Tagged<Smi>) {
    // SAFETY: контракт функции — индекс внутри хвоста изменяемого объекта.
    unsafe {
        assert!(index >= 0 && index < length(info), "set_tail_smi: индекс за пределами ScopeInfo");
        tail_member_at(info, index).store_no_write_barrier(value.unchecked_cast());
    }
}


#[cfg(test)]
mod tests {
    use super::*;
    use super::super::smi::from_int;
    use super::super::tagged::{ScopeInfo, Tagged};

    /// Буфер scope info на 120 байтов.
    #[repr(align(8))]
    struct ScopeBuffer([u8; 120]);

    /// Проверяет module-scope ветку смещений и счёта модульных переменных.
    #[test]
    fn scope_info_module_offsets() {
        let mut buf = ScopeBuffer([0u8; 120]);
        let base = std::ptr::addr_of_mut!(buf.0) as usize;
        let info = Tagged::<ScopeInfo>::from_heap_address(base);
        // SAFETY: объект внутри валидного выровненного буфера.
        unsafe {
            set_flags(info, 0);
            set_scope_type(info, ScopeType::Module);
            set_context_local_count(info, 1);
            set_tail_smi(info, 0, from_int(3));
            assert_eq!(module_variable_count(info), 3);
            assert!(!has_module_variables_hashtable(info));
            assert_eq!(context_local_names_offset(info), 56);
            assert_eq!(module_variables_offset(info), 80);
            assert_eq!(module_info_offset(info), 72);
            assert_eq!(allocated_size(info), 152);
            assert_eq!(length(info), 13);
            assert_eq!(context_length(info), 3);
        }
    }
}
