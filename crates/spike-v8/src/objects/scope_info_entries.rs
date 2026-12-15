//! Порт записей хвоста `ScopeInfo` из `scope-info-inl.h` эталона R0:
//! saved-class, function-variable, inferred name, outer scope, module
//! info и модульные переменные — доступы по вычисленным смещениям.
//!
//! Соответствие имён: `saved_class_variable_info` →
//! [`saved_class_variable_info`]/[`set_saved_class_variable_info`],
//! `function_variable_info_*` → одноимённые функции,
//! `inferred_function_name` → [`inferred_function_name`]/
//! [`set_inferred_function_name`], `outer_scope_info` →
//! [`outer_scope_info`]/[`set_outer_scope_info`], `module_info` →
//! [`module_info`]/[`set_module_info`], `module_variables_*` →
//! одноимённые функции, `module_variables_hashtable` →
//! [`module_variables_hashtable`]/[`set_module_variables_hashtable`].
//! Объединения оригинала (Union<Name,Smi> и др.) выражены Tagged<Object>
//! с unchecked-приведением на месте записи, union-маркёры не заведены
//! там, где заголовок уже несёт Tagged<Object>-форму. Проверки флагов
//! оригинала (DCHECK) здесь всегда активны.

use super::scope_info::{
    convert_offset_to_index, function_variable, has_inferred_function_name, has_module_variables_hashtable,
    has_outer_scope_info, has_saved_class_variable, module_info_offset, module_variable_count,
    module_variables_hashtable_offset, module_variables_offset, saved_class_variable_info_offset,
    scope_type, ScopeType, VariableAllocationInfo,
};
use super::smi::{from31_bit_pattern, from_int};
use super::tagged::{FixedArray, HeapObject, NameToIndexHashTable, Object, ScopeInfo, Smi, Tagged};
use super::tagged_field::{WriteBarrierHook, WriteBarrierMode};

/// Проверяет бит сохранённой классовой переменной (DCHECK оригинала как assert).
///
/// Вход: `info`. Выход: нет; паника без бита.
/// Зависимости: [`has_saved_class_variable`]. Побочные эффекты: паника при нарушении.
///
/// # Safety
/// Объект обязан быть валидным ScopeInfo; требование безопасности.
unsafe fn assert_saved_class(info: Tagged<ScopeInfo>) {
    // SAFETY: контракт помощника — валидный scope info.
    unsafe {
        assert!(has_saved_class_variable(info), "saved class variable info требует бита флага");
    }
}

/// Проверяет не-NONE распределение переменной функции (DCHECK оригинала).
///
/// Вход: `info`. Выход: нет; паника при NONE.
/// Зависимости: [`function_variable`]. Побочные эффекты: паника при нарушении.
///
/// # Safety
/// Объект обязан быть валидным ScopeInfo; требование безопасности.
unsafe fn assert_function_variable(info: Tagged<ScopeInfo>) {
    // SAFETY: контракт помощника — валидный scope info.
    unsafe {
        assert!(
            !matches!(function_variable(info), VariableAllocationInfo::None),
            "function variable info требует распределения переменной функции"
        );
    }
}

/// Проверяет модуль-счёт для записи модуля (DCHECK оригинала как assert).
///
/// Вход: `info`; `i`. Выход: нет; паника при выходе за счёт.
/// Зависимости: [`module_variable_count`]. Побочные эффекты: паника при нарушении.
///
/// # Safety
/// Объект обязан быть валидным ScopeInfo; требование безопасности.
unsafe fn assert_module_index(info: Tagged<ScopeInfo>, i: i32) {
    // SAFETY: контракт помощника — валидный scope info.
    unsafe {
        assert!(i >= 0 && i < module_variable_count(info), "индекс модульной переменной за пределами счёта");
    }
}

/// Читает saved class variable info обычной загрузкой (Union<Name, Smi> как Object).
///
/// Вход: `info`. Выход: значение поля.
/// Зависимости: [`saved_class_variable_info_offset`], [`super::scope_info::tail_member_at`]. Побочные эффекты: нет.
///
/// # Safety
/// Объект обязан быть валидным ScopeInfo с битом saved class; требование безопасности.
pub unsafe fn saved_class_variable_info(info: Tagged<ScopeInfo>) -> Tagged<Object> {
    // SAFETY: контракт функции — бит сохранённой переменной установлен до вызова.
    unsafe {
        assert_saved_class(info);
        let slot = convert_offset_to_index(saved_class_variable_info_offset(info));
        super::scope_info::tail_member_at(info, slot).load()
    }
}

/// Записывает saved class variable info с барьером.
///
/// Вход: `info`; `value`; `mode`; `barrier`. Выход: нет.
/// Зависимости: [`saved_class_variable_info_offset`], [`super::scope_info::tail_member_at`].
/// Побочные эффекты: записывает слот и вызывает барьер.
///
/// # Safety
/// Объект обязан быть валидным изменяемым ScopeInfo; требование безопасности.
pub unsafe fn set_saved_class_variable_info<B: WriteBarrierHook>(
    info: Tagged<ScopeInfo>,
    value: Tagged<Object>,
    mode: WriteBarrierMode,
    barrier: &mut B,
) {
    // SAFETY: контракт функции — бит сохранённой переменной установлен.
    unsafe {
        assert_saved_class(info);
        let slot = convert_offset_to_index(saved_class_variable_info_offset(info));
        super::scope_info::tail_member_at(info, slot)
            .store_with_barrier(info.unchecked_cast::<HeapObject>(), value, mode, barrier);
    }
}

/// Читает имя переменной функции (Union<Smi, String> как Object).
///
/// Вход: `info`. Выход: значение поля имени.
/// Зависимости: [`super::scope_info::function_variable_info_offset`], [`super::scope_info::tail_member_at`]. Побочные эффекты: нет.
///
/// # Safety
/// Объект обязан быть валидным ScopeInfo с распределённой переменной функции; требование безопасности.
pub unsafe fn function_variable_info_name(info: Tagged<ScopeInfo>) -> Tagged<Object> {
    // SAFETY: контракт функции — переменная функции распределена.
    unsafe {
        assert_function_variable(info);
        let slot = convert_offset_to_index(super::scope_info::function_variable_info_offset(info));
        super::scope_info::tail_member_at(info, slot).load()
    }
}

/// Записывает имя переменной функции с барьером.
///
/// Вход: `info`; `value`; `mode`; `barrier`. Выход: нет.
/// Зависимости: [`super::scope_info::function_variable_info_offset`], [`super::scope_info::tail_member_at`].
/// Побочные эффекты: записывает слот и вызывает барьер.
///
/// # Safety
/// Объект обязан быть валидным изменяемым ScopeInfo; требование безопасности.
pub unsafe fn set_function_variable_info_name<B: WriteBarrierHook>(
    info: Tagged<ScopeInfo>,
    value: Tagged<Object>,
    mode: WriteBarrierMode,
    barrier: &mut B,
) {
    // SAFETY: контракт функции — переменная функции распределена.
    unsafe {
        assert_function_variable(info);
        let slot = convert_offset_to_index(super::scope_info::function_variable_info_offset(info));
        super::scope_info::tail_member_at(info, slot)
            .store_with_barrier(info.unchecked_cast::<HeapObject>(), value, mode, barrier);
    }
}

/// Читает индекс слота переменной функции из Smi-поля записи.
///
/// Вход: `info`. Выход: значение индекса.
/// Зависимости: [`super::scope_info::function_variable_info_offset`], [`super::scope_info::tail_member_at`]. Побочные эффекты: нет.
///
/// # Safety
/// Объект обязан быть валидным ScopeInfo; требование безопасности.
pub unsafe fn function_variable_info_context_or_stack_slot_index(info: Tagged<ScopeInfo>) -> i32 {
    // SAFETY: контракт функции — переменная функции распределена.
    unsafe {
        assert_function_variable(info);
        let slot = convert_offset_to_index(super::scope_info::function_variable_info_offset(info) + 8);
        super::scope_info::tail_member_at(info, slot).load().unchecked_cast::<Smi>().value()
    }
}

/// Записывает индекс слота переменной функции plain-записью Smi.
///
/// Вход: `info`; `value`. Выход: нет.
/// Зависимости: [`super::scope_info::function_variable_info_offset`], [`super::scope_info::tail_member_at`], [`from_int`].
/// Побочные эффекты: записывает слот.
///
/// # Safety
/// Объект обязан быть валидным изменяемым ScopeInfo; требование безопасности.
pub unsafe fn set_function_variable_info_context_or_stack_slot_index(info: Tagged<ScopeInfo>, value: i32) {
    // SAFETY: контракт функции — переменная функции распределена.
    unsafe {
        assert_function_variable(info);
        let slot = convert_offset_to_index(super::scope_info::function_variable_info_offset(info) + 8);
        super::scope_info::tail_member_at(info, slot).store_no_write_barrier(from_int(value).unchecked_cast());
    }
}

/// Читает inferred function name (Union<String, Undefined> как Object).
///
/// Вход: `info`. Выход: значение поля.
/// Зависимости: [`super::scope_info::inferred_function_name_offset`], [`super::scope_info::tail_member_at`]. Побочные эффекты: нет.
///
/// # Safety
/// Объект обязан быть валидным ScopeInfo с битом inferred name; требование безопасности.
pub unsafe fn inferred_function_name(info: Tagged<ScopeInfo>) -> Tagged<Object> {
    // SAFETY: контракт функции — бит inferred name установлен.
    unsafe {
        assert!(has_inferred_function_name(info), "inferred name требует бита флага");
        let slot = convert_offset_to_index(super::scope_info::inferred_function_name_offset(info));
        super::scope_info::tail_member_at(info, slot).load()
    }
}

/// Записывает inferred function name с барьером.
///
/// Вход: `info`; `value`; `mode`; `barrier`. Выход: нет.
/// Зависимости: [`super::scope_info::inferred_function_name_offset`], [`super::scope_info::tail_member_at`].
/// Побочные эффекты: записывает слот и вызывает барьер.
///
/// # Safety
/// Объект обязан быть валидным изменяемым ScopeInfo; требование безопасности.
pub unsafe fn set_inferred_function_name<B: WriteBarrierHook>(
    info: Tagged<ScopeInfo>,
    value: Tagged<Object>,
    mode: WriteBarrierMode,
    barrier: &mut B,
) {
    // SAFETY: контракт функции — бит inferred name установлен.
    unsafe {
        assert!(has_inferred_function_name(info), "inferred name требует бита флага");
        let slot = convert_offset_to_index(super::scope_info::inferred_function_name_offset(info));
        super::scope_info::tail_member_at(info, slot)
            .store_with_barrier(info.unchecked_cast::<HeapObject>(), value, mode, barrier);
    }
}

/// Читает outer scope info.
///
/// Вход: `info`. Выход: внешний ScopeInfo.
/// Зависимости: [`super::scope_info::outer_scope_info_offset`], [`super::scope_info::tail_member_at`]. Побочные эффекты: нет.
///
/// # Safety
/// Объект обязан быть валидным ScopeInfo с битом outer scope; требование безопасности.
pub unsafe fn outer_scope_info(info: Tagged<ScopeInfo>) -> Tagged<ScopeInfo> {
    // SAFETY: контракт функции — бит outer scope установлен.
    unsafe {
        assert!(has_outer_scope_info(info), "outer scope info требует бита флага");
        let slot = convert_offset_to_index(super::scope_info::outer_scope_info_offset(info));
        super::scope_info::tail_member_at(info, slot).load().unchecked_cast()
    }
}

/// Записывает outer scope info с барьером.
///
/// Вход: `info`; `value`; `mode`; `barrier`. Выход: нет.
/// Зависимости: [`super::scope_info::outer_scope_info_offset`], [`super::scope_info::tail_member_at`].
/// Побочные эффекты: записывает слот и вызывает барьер.
///
/// # Safety
/// Объект обязан быть валидным изменяемым ScopeInfo; требование безопасности.
pub unsafe fn set_outer_scope_info<B: WriteBarrierHook>(
    info: Tagged<ScopeInfo>,
    value: Tagged<ScopeInfo>,
    mode: WriteBarrierMode,
    barrier: &mut B,
) {
    // SAFETY: контракт функции — бит outer scope установлен.
    unsafe {
        assert!(has_outer_scope_info(info), "outer scope info требует бита флага");
        let slot = convert_offset_to_index(super::scope_info::outer_scope_info_offset(info));
        super::scope_info::tail_member_at(info, slot)
            .store_with_barrier(info.unchecked_cast::<HeapObject>(), value.unchecked_cast(), mode, barrier);
    }
}

/// Читает module info (только MODULE_SCOPE).
///
/// Вход: `info`. Выход: FixedArray module info.
/// Зависимости: [`module_info_offset`], [`super::scope_info::tail_member_at`]. Побочные эффекты: нет.
///
/// # Safety
/// Объект обязан быть валидным ScopeInfo модульной области; требование безопасности.
pub unsafe fn module_info(info: Tagged<ScopeInfo>) -> Tagged<FixedArray> {
    // SAFETY: контракт функции — область обязана быть модульной.
    unsafe {
        assert!(matches!(scope_type(info), ScopeType::Module), "module info только для MODULE_SCOPE");
        let slot = convert_offset_to_index(module_info_offset(info));
        super::scope_info::tail_member_at(info, slot).load().unchecked_cast()
    }
}

/// Записывает module info с барьером (только MODULE_SCOPE).
///
/// Вход: `info`; `value`; `mode`; `barrier`. Выход: нет.
/// Зависимости: [`module_info_offset`], [`super::scope_info::tail_member_at`].
/// Побочные эффекты: записывает слот и вызывает барьер.
///
/// # Safety
/// Объект обязан быть валидным изменяемым ScopeInfo; требование безопасности.
pub unsafe fn set_module_info<B: WriteBarrierHook>(
    info: Tagged<ScopeInfo>,
    value: Tagged<FixedArray>,
    mode: WriteBarrierMode,
    barrier: &mut B,
) {
    // SAFETY: контракт функции — область обязана быть модульной.
    unsafe {
        assert!(matches!(scope_type(info), ScopeType::Module), "module info только для MODULE_SCOPE");
        let slot = convert_offset_to_index(module_info_offset(info));
        super::scope_info::tail_member_at(info, slot)
            .store_with_barrier(info.unchecked_cast::<HeapObject>(), value.unchecked_cast(), mode, barrier);
    }
}

/// Читает имя модульной переменной по индексу записи.
///
/// Вход: `info`; `i` в пределах счёта модуля. Выход: имя.
/// Зависимости: [`module_variables_offset`], [`super::scope_info::tail_member_at`]. Побочные эффекты: нет.
///
/// # Safety
/// Объект обязан быть валидным ScopeInfo; требование безопасности.
pub unsafe fn module_variables_name(info: Tagged<ScopeInfo>, i: i32) -> Tagged<super::tagged::String> {
    // SAFETY: контракт функции — индекс внутри счёта модуля.
    unsafe {
        assert_module_index(info, i);
        let slot = convert_offset_to_index(module_variables_offset(info) + i * 24);
        super::scope_info::tail_member_at(info, slot).load().unchecked_cast()
    }
}

/// Записывает имя модульной переменной с барьером.
///
/// Вход: `info`; `i`; `value`; `mode`; `barrier`. Выход: нет.
/// Зависимости: [`module_variables_offset`], [`super::scope_info::tail_member_at`].
/// Побочные эффекты: записывает слот и вызывает барьер.
///
/// # Safety
/// Объект обязан быть валидным изменяемым ScopeInfo; требование безопасности.
pub unsafe fn set_module_variables_name<B: WriteBarrierHook>(
    info: Tagged<ScopeInfo>,
    i: i32,
    value: Tagged<super::tagged::String>,
    mode: WriteBarrierMode,
    barrier: &mut B,
) {
    // SAFETY: контракт функции — индекс внутри счёта модуля.
    unsafe {
        assert_module_index(info, i);
        let slot = convert_offset_to_index(module_variables_offset(info) + i * 24);
        super::scope_info::tail_member_at(info, slot)
            .store_with_barrier(info.unchecked_cast::<HeapObject>(), value.unchecked_cast(), mode, barrier);
    }
}

/// Читает индекс модульной переменной из Smi слота записи.
///
/// Вход: `info`; `i`. Выход: индекс.
/// Зависимости: [`module_variables_offset`], [`super::scope_info::tail_member_at`]. Побочные эффекты: нет.
///
/// # Safety
/// Объект обязан быть валидным ScopeInfo; требование безопасности.
pub unsafe fn module_variables_index(info: Tagged<ScopeInfo>, i: i32) -> i32 {
    // SAFETY: контракт функции — индекс внутри счёта модуля.
    unsafe {
        assert_module_index(info, i);
        let slot = convert_offset_to_index(module_variables_offset(info) + i * 24 + 8);
        super::scope_info::tail_member_at(info, slot).load().unchecked_cast::<Smi>().value()
    }
}

/// Записывает индекс модульной переменной plain-записью Smi.
///
/// Вход: `info`; `i`; `value`. Выход: нет.
/// Зависимости: [`module_variables_offset`], [`super::scope_info::tail_member_at`], [`from_int`].
/// Побочные эффекты: записывает слот.
///
/// # Safety
/// Объект обязан быть валидным изменяемым ScopeInfo; требование безопасности.
pub unsafe fn set_module_variables_index(info: Tagged<ScopeInfo>, i: i32, value: i32) {
    // SAFETY: контракт функции — индекс внутри счёта модуля.
    unsafe {
        assert_module_index(info, i);
        let slot = convert_offset_to_index(module_variables_offset(info) + i * 24 + 8);
        super::scope_info::tail_member_at(info, slot).store_no_write_barrier(from_int(value).unchecked_cast());
    }
}

/// Читает упакованные свойства модульной переменной из Smi слота.
///
/// Вход: `info`; `i`. Выход: сырое целое свойств.
/// Зависимости: [`module_variables_offset`], [`super::scope_info::tail_member_at`]. Побочные эффекты: нет.
///
/// # Safety
/// Объект обязан быть валидным ScopeInfo; требование безопасности.
pub unsafe fn module_variables_properties(info: Tagged<ScopeInfo>, i: i32) -> i32 {
    // SAFETY: контракт функции — индекс внутри счёта модуля.
    unsafe {
        assert_module_index(info, i);
        let slot = convert_offset_to_index(module_variables_offset(info) + i * 24 + 16);
        super::scope_info::tail_member_at(info, slot).load().unchecked_cast::<Smi>().value()
    }
}

/// Записывает свойства модульной переменной через From31BitPattern.
///
/// Вход: `info`; `i`; `value`. Выход: нет.
/// Зависимости: [`module_variables_offset`], [`super::scope_info::tail_member_at`], [`from31_bit_pattern`].
/// Побочные эффекты: записывает слот.
///
/// # Safety
/// Объект обязан быть валидным изменяемым ScopeInfo; требование безопасности.
pub unsafe fn set_module_variables_properties(info: Tagged<ScopeInfo>, i: i32, value: i32) {
    // SAFETY: контракт функции — индекс внутри счёта модуля.
    unsafe {
        assert_module_index(info, i);
        let slot = convert_offset_to_index(module_variables_offset(info) + i * 24 + 16);
        super::scope_info::tail_member_at(info, slot)
            .store_no_write_barrier(from31_bit_pattern(value).unchecked_cast());
    }
}

/// Читает module variables hashtable (только при наличии по счёту).
///
/// Вход: `info`. Выход: таблица имён.
/// Зависимости: [`module_variables_hashtable_offset`], [`super::scope_info::tail_member_at`]. Побочные эффекты: нет.
///
/// # Safety
/// Объект обязан быть валидным ScopeInfo с hashtable по порогу 75; требование безопасности.
pub unsafe fn module_variables_hashtable(info: Tagged<ScopeInfo>) -> Tagged<NameToIndexHashTable> {
    // SAFETY: контракт функции — hashtable присутствует по порогу счёта.
    unsafe {
        assert!(has_module_variables_hashtable(info), "module variables hashtable отсутствует по порогу");
        let slot = convert_offset_to_index(module_variables_hashtable_offset(info));
        super::scope_info::tail_member_at(info, slot).load().unchecked_cast()
    }
}

/// Записывает module variables hashtable с барьером.
///
/// Вход: `info`; `value`; `mode`; `barrier`. Выход: нет.
/// Зависимости: [`module_variables_hashtable_offset`], [`super::scope_info::tail_member_at`].
/// Побочные эффекты: записывает слот и вызывает барьер.
///
/// # Safety
/// Объект обязан быть валидным изменяемым ScopeInfo; требование безопасности.
pub unsafe fn set_module_variables_hashtable<B: WriteBarrierHook>(
    info: Tagged<ScopeInfo>,
    value: Tagged<NameToIndexHashTable>,
    mode: WriteBarrierMode,
    barrier: &mut B,
) {
    // SAFETY: контракт функции — hashtable присутствует по порогу счёта.
    unsafe {
        assert!(has_module_variables_hashtable(info), "module variables hashtable отсутствует по порогу");
        let slot = convert_offset_to_index(module_variables_hashtable_offset(info));
        super::scope_info::tail_member_at(info, slot)
            .store_with_barrier(info.unchecked_cast::<HeapObject>(), value.unchecked_cast(), mode, barrier);
    }
}

#[cfg(test)]
mod tests {
    use super::super::scope_info::*;
    use super::super::scope_info_entries::*;
    use super::super::scope_info_locals::pack_variable_properties;
    use super::super::tagged::{FixedArray, Object, ScopeInfo, String, Tagged};
    use super::super::tagged_field::{NoWriteBarrier, RecordingBarrier, WriteBarrierMode};

    /// Проверяет saved-class, function-variable, inferred и outer записи.
    #[test]
    fn scope_info_tail_entries() {
        let mut words = vec![0u64; 40];
        let base = words.as_mut_ptr() as usize;
        let info = Tagged::<ScopeInfo>::from_heap_address(base);
        let mut barrier = RecordingBarrier::default();
        // SAFETY: буфер валиден, ёмкость хвоста по флагам и счёту.
        unsafe {
            set_flags(info, 0);
            set_scope_type(info, ScopeType::Function);
            set_context_local_count(info, 1);
            set_has_saved_class_variable(info, true);
            set_function_variable(info, VariableAllocationInfo::Stack);
            set_has_inferred_function_name(info, true);
            set_has_outer_scope_info(info, true);
            set_saved_class_variable_info(info, Tagged::<Object>::from_raw(from_int_like(111)), WriteBarrierMode::UpdateWriteBarrier, &mut barrier);
            assert_eq!(barrier.calls, 1);
            assert_eq!(saved_class_variable_info(info).ptr(), from_int_like(111));
            assert_eq!(std::ptr::read((base + 64) as *const usize), from_int_like(111));
            let fname = Tagged::<String>::from_heap_address(0x6000);
            set_function_variable_info_name(info, fname.unchecked_cast(), WriteBarrierMode::SkipWriteBarrier, &mut NoWriteBarrier);
            assert_eq!(function_variable_info_name(info).ptr(), fname.ptr());
            set_function_variable_info_context_or_stack_slot_index(info, 9);
            assert_eq!(function_variable_info_context_or_stack_slot_index(info), 9);
            assert_eq!(std::ptr::read((base + 80) as *const usize), 9usize << 32);
            let inferred = Tagged::<String>::from_heap_address(0x6100);
            set_inferred_function_name(info, inferred.unchecked_cast(), WriteBarrierMode::SkipWriteBarrier, &mut NoWriteBarrier);
            assert_eq!(inferred_function_name(info).ptr(), inferred.ptr());
            let outer = Tagged::<ScopeInfo>::from_heap_address(base + 0x100);
            set_outer_scope_info(info, outer, WriteBarrierMode::SkipWriteBarrier, &mut NoWriteBarrier);
            assert_eq!(outer_scope_info(info), outer);
            assert_eq!(std::ptr::read((base + 96) as *const usize), outer.ptr());
        }
    }

    /// Smi-кодирование значения фикстуры.
    fn from_int_like(value: usize) -> usize {
        value << 32
    }

    /// Проверяет module-info и записи модульных переменных.
    #[test]
    fn scope_info_module_entries() {
        let mut words = vec![0u64; 40];
        let base = words.as_mut_ptr() as usize;
        let info = Tagged::<ScopeInfo>::from_heap_address(base);
        let mut barrier = RecordingBarrier::default();
        // SAFETY: буфер валиден, ёмкость хвоста по флагам и счёту.
        unsafe {
            set_flags(info, 0);
            set_scope_type(info, ScopeType::Module);
            set_context_local_count(info, 1);
            set_module_variable_count(info, 2);
            assert_eq!(module_variable_count(info), 2);
            let module_info_value = Tagged::<FixedArray>::from_heap_address(0x8000);
            set_module_info(info, module_info_value, WriteBarrierMode::UpdateWriteBarrier, &mut barrier);
            assert_eq!(barrier.calls, 1);
            assert_eq!(module_info(info), module_info_value);
            assert_eq!(std::ptr::read((base + 72) as *const usize), module_info_value.ptr());
            let name1 = Tagged::<String>::from_heap_address(0x6200);
            set_module_variables_name(info, 1, name1, WriteBarrierMode::SkipWriteBarrier, &mut NoWriteBarrier);
            set_module_variables_index(info, 1, 77);
            let packed = pack_variable_properties(
                super::super::scope_info_locals::VariableMode::Const,
                super::super::scope_info_locals::InitializationFlag::CreatedInitialized,
                super::super::scope_info_locals::MaybeAssignedFlag::NotAssigned,
                false,
                4,
                super::super::scope_info_locals::IsStaticFlag::NotStatic,
            );
            set_module_variables_properties(info, 1, packed);
            assert_eq!(module_variables_name(info, 1), name1);
            assert_eq!(module_variables_index(info, 1), 77);
            assert_eq!(module_variables_properties(info, 1), packed);
            assert_eq!(std::ptr::read((base + 104) as *const usize), name1.ptr());
            assert_eq!(std::ptr::read((base + 112) as *const usize), 77usize << 32);
            assert_eq!(std::ptr::read((base + 120) as *const usize), (packed as usize) << 32);
            assert!(!has_module_variables_hashtable(info));
        }
    }

    /// Проверяет панику hashtable доступа при числе меньше 75.
    #[test]
    #[should_panic]
    fn module_hashtable_below_threshold_panics() {
        let mut words = vec![0u64; 40];
        let info = Tagged::<ScopeInfo>::from_heap_address(words.as_mut_ptr() as usize);
        // SAFETY: буфер валиден; объект не модульный — паника ожидаема.
        unsafe {
            let _ = module_variables_hashtable(info);
        }
    }
}
