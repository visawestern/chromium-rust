//! Порт `DeoptimizationData` из `deoptimization-data.h` и макросов
//! `object-macros.h` эталона R0 для 64-битной цели.
//!
//! DeoptimizationData наследует ProtectedFixedArray (заголовок 16,
//! элементы с @16): фиксированные индексы 0..11 (frame translation,
//! inlined count, protected/literal arrays, OSR offsets, optimization
//! id, wrapped SFI, inlining positions, deopt exit start, eager/lazy
//! deopt counts), записи деоптимизации с индекса 12 с шагом 3
//! (bytecode offset raw, translation index, pc; DEBUG-вариант с
//! node id и шагом 4 в целевой сборке is_debug=false не применяется).
//! Объектные слоты возвращаются как Object (типы ProtectedDeoptimization-
//! LiteralArray и др. — слои литеральных массивов), Smi-слоты — как
//! i32 значения Smi. New/Empty и GetInlinedFunction требуют фабрики/
//! литеральных массивов и здесь не переносятся.


use super::smi::from_int;
use super::tagged::{DeoptimizationData, Object, ProtectedFixedArray, Smi, Tagged, TrustedFixedArrayBase};
use super::tagged_field::{NoWriteBarrier, WriteBarrierHook, WriteBarrierMode};
use super::trusted_fixed_array::{protected_fixed_get, protected_fixed_set, trusted_length};

/// Индекс frame translation в DeoptimizationData.
pub const K_DEOPT_FRAME_TRANSLATION_INDEX: u32 = 0;
/// Индекс числа инлайн-функций.
pub const K_DEOPT_INLINED_FUNCTION_COUNT_INDEX: u32 = 1;
/// Индекс protected literal array.
pub const K_DEOPT_PROTECTED_LITERAL_ARRAY_INDEX: u32 = 2;
/// Индекс literal array.
pub const K_DEOPT_LITERAL_ARRAY_INDEX: u32 = 3;
/// Индекс OSR bytecode offset.
pub const K_DEOPT_OSR_BYTECODE_OFFSET_INDEX: u32 = 4;
/// Индекс OSR pc offset.
pub const K_DEOPT_OSR_PC_OFFSET_INDEX: u32 = 5;
/// Индекс optimization id.
pub const K_DEOPT_OPTIMIZATION_ID_INDEX: u32 = 6;
/// Индекс wrapped shared function info.
pub const K_DEOPT_WRAPPED_SFI_INDEX: u32 = 7;
/// Индекс позиций инлайнинга.
pub const K_DEOPT_INLINING_POSITIONS_INDEX: u32 = 8;
/// Индекс начала deopt exit.
pub const K_DEOPT_EXIT_START_INDEX: u32 = 9;
/// Индекс eager deopt count.
pub const K_DEOPT_EAGER_DEOPT_COUNT_INDEX: u32 = 10;
/// Индекс lazy deopt count.
pub const K_DEOPT_LAZY_DEOPT_COUNT_INDEX: u32 = 11;
/// Индекс первой записи деоптимизации.
pub const K_DEOPT_FIRST_ENTRY_INDEX: u32 = 12;
/// Смещение сырого bytecode offset внутри записи.
pub const K_DEOPT_ENTRY_BYTECODE_OFFSET_OFFSET: u32 = 0;
/// Смещение translation index внутри записи.
pub const K_DEOPT_ENTRY_TRANSLATION_INDEX_OFFSET: u32 = 1;
/// Смещение pc внутри записи.
pub const K_DEOPT_ENTRY_PC_OFFSET_OFFSET: u32 = 2;
/// Размер записи деоптимизации в целевой сборке без DEBUG (3 элемента).
pub const K_DEOPT_ENTRY_SIZE: u32 = 3;
/// Сентинел «не инлайн» для GetInlinedFunction (kNotInlinedIndex эталона).
pub const K_NOT_INLINED_INDEX: i32 = -1;

/// Представление данных как ProtectedFixedArray теми же битами.
///
/// Вход: `data`. Выход: массив базы. Зависимости: нет. Побочные эффекты: нет.
const fn protected(data: Tagged<DeoptimizationData>) -> Tagged<ProtectedFixedArray> {
    data.unchecked_cast()
}

/// Длина массива данных (ulength базы).
///
/// Вход: `data`. Выход: длина в элементах.
/// Зависимости: [`protected`], trusted_length. Побочные эффекты: нет.
///
/// # Safety
/// Объект обязан быть валидным DeoptimizationData; требование безопасности.
pub unsafe fn deopt_length(data: Tagged<DeoptimizationData>) -> u32 {
    // SAFETY: контракт функции — валидный DeoptimizationData.
    unsafe {
        trusted_length(protected(data).unchecked_cast::<TrustedFixedArrayBase>())
    }
}

/// Число записей деоптимизации (DeoptCount эталона; DCHECK длины ≥ 12
/// как always-active проверка).
///
/// Вход: `data`. Выход: число записей.
/// Зависимости: [`deopt_length`]. Побочные эффекты: паника при короткой длине.
///
/// # Safety
/// Объект обязан быть валидным DeoptimizationData; требование безопасности.
pub unsafe fn deopt_count(data: Tagged<DeoptimizationData>) -> u32 {
    // SAFETY: контракт функции — валидный DeoptimizationData.
    unsafe {
        let len = deopt_length(data);
        assert!(len >= K_DEOPT_FIRST_ENTRY_INDEX, "длина меньше первой записи деоптимизации");
        (len - K_DEOPT_FIRST_ENTRY_INDEX) / K_DEOPT_ENTRY_SIZE
    }
}

/// Длина массива для заданного числа записей (LengthFor эталона).
///
/// Вход: `count`. Выход: длина в элементах. Зависимости: нет. Побочные эффекты: нет.
pub const fn length_for_entries(count: u32) -> u32 {
    K_DEOPT_FIRST_ENTRY_INDEX + count * K_DEOPT_ENTRY_SIZE
}

/// Индекс первой ячейки записи (IndexForEntry эталона).
///
/// Вход: `entry`. Выход: индекс элемента. Зависимости: нет. Побочные эффекты: нет.
pub const fn index_for_entry(entry: u32) -> u32 {
    K_DEOPT_FIRST_ENTRY_INDEX + entry * K_DEOPT_ENTRY_SIZE
}

macro_rules! deopt_object_slot {
    ($getter:ident, $setter:ident, $index:ident) => {
        /// Читает фиксированный объектный слот DeoptimizationData.
        ///
        /// Вход: `data`. Выход: слот как Object. Зависимости: [`protected`], protected_fixed_get. Побочные эффекты: нет.
        ///
        /// # Safety
        /// Объект обязан быть валидным DeoptimizationData; требование безопасности.
        pub unsafe fn $getter(data: Tagged<DeoptimizationData>) -> Tagged<Object> {
            // SAFETY: контракт аксессора — валидный DeoptimizationData.
            unsafe {
                protected_fixed_get(protected(data), $index)
            }
        }

        /// Записывает фиксированный объектный слот с барьером.
        ///
        /// Вход: `data`; `value`; `mode`; `barrier`. Выход: нет.
        /// Зависимости: [`protected`], protected_fixed_set. Побочные эффекты: записывает слот и вызывает барьер.
        ///
        /// # Safety
        /// Объект обязан быть валидным DeoptimizationData; требование безопасности.
        pub unsafe fn $setter<B: WriteBarrierHook>(
            data: Tagged<DeoptimizationData>,
            value: Tagged<Object>,
            mode: WriteBarrierMode,
            barrier: &mut B,
        ) {
            // SAFETY: контракт аксессора — валидный DeoptimizationData.
            unsafe {
                protected_fixed_set(protected(data), $index, value, mode, barrier);
            }
        }
    };
}

deopt_object_slot!(frame_translation_of, set_frame_translation, K_DEOPT_FRAME_TRANSLATION_INDEX);
deopt_object_slot!(protected_literal_array_of, set_protected_literal_array, K_DEOPT_PROTECTED_LITERAL_ARRAY_INDEX);
deopt_object_slot!(literal_array_of, set_literal_array, K_DEOPT_LITERAL_ARRAY_INDEX);
deopt_object_slot!(wrapped_shared_function_info_of, set_wrapped_shared_function_info, K_DEOPT_WRAPPED_SFI_INDEX);
deopt_object_slot!(inlining_positions_of, set_inlining_positions, K_DEOPT_INLINING_POSITIONS_INDEX);

macro_rules! deopt_smi_slot {
    ($getter:ident, $setter:ident, $index:ident) => {
        /// Читает фиксированный Smi-слот DeoptimizationData как i32.
        ///
        /// Вход: `data`. Выход: значение Smi. Зависимости: [`protected`], protected_fixed_get. Побочные эффекты: нет.
        ///
        /// # Safety
        /// Объект обязан быть валидным DeoptimizationData; требование безопасности.
        pub unsafe fn $getter(data: Tagged<DeoptimizationData>) -> i32 {
            // SAFETY: контракт аксессора — валидный DeoptimizationData.
            unsafe {
                protected_fixed_get(protected(data), $index).unchecked_cast::<Smi>().value()
            }
        }

        /// Записывает фиксированный Smi-слот (Smi-записи без барьера,
        /// как set ProtectedFixedArray для Smi в эталоне).
        ///
        /// Вход: `data`; `value`. Выход: нет.
        /// Зависимости: [`protected`], protected_fixed_set. Побочные эффекты: записывает слот.
        ///
        /// # Safety
        /// Объект обязан быть валидным DeoptimizationData; требование безопасности.
        pub unsafe fn $setter(data: Tagged<DeoptimizationData>, value: i32) {
            // SAFETY: контракт аксессора — валидный DeoptimizationData.
            unsafe {
                protected_fixed_set(
                    protected(data),
                    $index,
                    from_int(value).unchecked_cast::<Object>(),
                    WriteBarrierMode::SkipWriteBarrier,
                    &mut NoWriteBarrier,
                );
            }
        }
    };
}

deopt_smi_slot!(inlined_function_count_of, set_inlined_function_count, K_DEOPT_INLINED_FUNCTION_COUNT_INDEX);
deopt_smi_slot!(osr_bytecode_offset_of, set_osr_bytecode_offset, K_DEOPT_OSR_BYTECODE_OFFSET_INDEX);
deopt_smi_slot!(osr_pc_offset_of, set_osr_pc_offset, K_DEOPT_OSR_PC_OFFSET_INDEX);
deopt_smi_slot!(optimization_id_of, set_optimization_id, K_DEOPT_OPTIMIZATION_ID_INDEX);
deopt_smi_slot!(deopt_exit_start_of, set_deopt_exit_start, K_DEOPT_EXIT_START_INDEX);
deopt_smi_slot!(eager_deopt_count_of, set_eager_deopt_count, K_DEOPT_EAGER_DEOPT_COUNT_INDEX);
deopt_smi_slot!(lazy_deopt_count_of, set_lazy_deopt_count, K_DEOPT_LAZY_DEOPT_COUNT_INDEX);

macro_rules! deopt_entry_smi {
    ($getter:ident, $setter:ident, $offset:ident) => {
        /// Читает Smi-элемент записи деоптимизации как i32.
        ///
        /// Вход: `data`; `entry`. Выход: значение элемента.
        /// Зависимости: [`protected`], protected_fixed_get. Побочные эффекты: паника вне длины.
        ///
        /// # Safety
        /// Объект обязан быть валидным DeoptimizationData; требование безопасности.
        pub unsafe fn $getter(data: Tagged<DeoptimizationData>, entry: u32) -> i32 {
            // SAFETY: контракт аксессора — валидный DeoptimizationData.
            unsafe {
                protected_fixed_get(protected(data), index_for_entry(entry) + $offset)
                    .unchecked_cast::<Smi>()
                    .value()
            }
        }

        /// Записывает Smi-элемент записи деоптимизации без барьера.
        ///
        /// Вход: `data`; `entry`; `value`. Выход: нет.
        /// Зависимости: [`protected`], protected_fixed_set. Побочные эффекты: записывает слот; паника вне длины.
        ///
        /// # Safety
        /// Объект обязан быть валидным DeoptimizationData; требование безопасности.
        pub unsafe fn $setter(data: Tagged<DeoptimizationData>, entry: u32, value: i32) {
            // SAFETY: контракт аксессора — валидный DeoptimizationData.
            unsafe {
                protected_fixed_set(
                    protected(data),
                    index_for_entry(entry) + $offset,
                    from_int(value).unchecked_cast::<Object>(),
                    WriteBarrierMode::SkipWriteBarrier,
                    &mut NoWriteBarrier,
                );
            }
        }
    };
}

deopt_entry_smi!(bytecode_offset_raw_of, set_bytecode_offset_raw, K_DEOPT_ENTRY_BYTECODE_OFFSET_OFFSET);
deopt_entry_smi!(translation_index_of, set_translation_index, K_DEOPT_ENTRY_TRANSLATION_INDEX_OFFSET);
deopt_entry_smi!(pc_of, set_pc, K_DEOPT_ENTRY_PC_OFFSET_OFFSET);

/// Сырой bytecode offset записи как есть (GetBytecodeOffsetOrBuiltinContinuationId
/// эталона возвращает BytecodeOffset-обёртку того же i32).
///
/// Вход: `data`; `entry`. Выход: сырое значение.
/// Зависимости: [`bytecode_offset_raw_of`]. Побочные эффекты: нет.
///
/// # Safety
/// Объект обязан быть валидным DeoptimizationData; требование безопасности.
pub unsafe fn get_bytecode_offset_or_builtin_continuation_id(data: Tagged<DeoptimizationData>, entry: u32) -> i32 {
    // SAFETY: контракт функции — валидный DeoptimizationData.
    unsafe {
        bytecode_offset_raw_of(data, entry)
    }
}

/// Записывает bytecode offset записи из i32 (SetBytecodeOffset эталона).
///
/// Вход: `data`; `entry`; `value`. Выход: нет.
/// Зависимости: [`set_bytecode_offset_raw`]. Побочные эффекты: записывает слот.
///
/// # Safety
/// Объект обязан быть валидным DeoptimizationData; требование безопасности.
pub unsafe fn set_bytecode_offset(data: Tagged<DeoptimizationData>, entry: u32, value: i32) {
    // SAFETY: контракт функции — валидный DeoptimizationData.
    unsafe {
        set_bytecode_offset_raw(data, entry, value);
    }
}

#[cfg(test)]
mod tests {
    use super::super::deoptimization_data::*;
    use super::super::tagged::{DeoptimizationData, Object, Tagged};
    use super::super::tagged_field::{NoWriteBarrier, RecordingBarrier, WriteBarrierMode};

    /// Буфер DeoptimizationData: заголовок 16 + 18 элементов по 8 байт.
    #[repr(align(8))]
    struct Buffer([u8; 160]);

    /// Проверяет индексы фиксированных слотов и записей деоптимизации.
    #[test]
    fn deoptimization_data_elements_and_entries() {
        assert_eq!(K_DEOPT_FRAME_TRANSLATION_INDEX, 0);
        assert_eq!(K_DEOPT_INLINED_FUNCTION_COUNT_INDEX, 1);
        assert_eq!(K_DEOPT_PROTECTED_LITERAL_ARRAY_INDEX, 2);
        assert_eq!(K_DEOPT_LITERAL_ARRAY_INDEX, 3);
        assert_eq!(K_DEOPT_OSR_BYTECODE_OFFSET_INDEX, 4);
        assert_eq!(K_DEOPT_OSR_PC_OFFSET_INDEX, 5);
        assert_eq!(K_DEOPT_OPTIMIZATION_ID_INDEX, 6);
        assert_eq!(K_DEOPT_WRAPPED_SFI_INDEX, 7);
        assert_eq!(K_DEOPT_INLINING_POSITIONS_INDEX, 8);
        assert_eq!(K_DEOPT_EXIT_START_INDEX, 9);
        assert_eq!(K_DEOPT_EAGER_DEOPT_COUNT_INDEX, 10);
        assert_eq!(K_DEOPT_LAZY_DEOPT_COUNT_INDEX, 11);
        assert_eq!(K_DEOPT_FIRST_ENTRY_INDEX, 12);
        assert_eq!(K_DEOPT_ENTRY_BYTECODE_OFFSET_OFFSET, 0);
        assert_eq!(K_DEOPT_ENTRY_TRANSLATION_INDEX_OFFSET, 1);
        assert_eq!(K_DEOPT_ENTRY_PC_OFFSET_OFFSET, 2);
        assert_eq!(K_DEOPT_ENTRY_SIZE, 3);
        assert_eq!(K_NOT_INLINED_INDEX, -1);
        assert_eq!(length_for_entries(2), 18);
        assert_eq!(index_for_entry(1), 15);
        let mut buf = Buffer([0u8; 160]);
        let base = std::ptr::addr_of_mut!(buf.0) as usize;
        let data = Tagged::<DeoptimizationData>::from_heap_address(base);
        let mut barrier = RecordingBarrier::default();
        // SAFETY: объект внутри валидного выровненного буфера.
        unsafe {
            std::ptr::write((base + 8) as *mut u32, 18);
            assert_eq!(deopt_length(data), 18);
            assert_eq!(deopt_count(data), 2);
            let translation = Tagged::<Object>::from_raw(0x1301);
            set_frame_translation(data, translation, WriteBarrierMode::UpdateWriteBarrier, &mut barrier);
            assert_eq!(barrier.calls, 1);
            assert_eq!(frame_translation_of(data), translation);
            let protected_literals = Tagged::<Object>::from_raw(0x1302);
            set_protected_literal_array(data, protected_literals, WriteBarrierMode::SkipWriteBarrier, &mut NoWriteBarrier);
            assert_eq!(protected_literal_array_of(data), protected_literals);
            let literals = Tagged::<Object>::from_raw(0x1303);
            set_literal_array(data, literals, WriteBarrierMode::SkipWriteBarrier, &mut NoWriteBarrier);
            assert_eq!(literal_array_of(data), literals);
            let wrapped = Tagged::<Object>::from_raw(0x1304);
            set_wrapped_shared_function_info(data, wrapped, WriteBarrierMode::SkipWriteBarrier, &mut NoWriteBarrier);
            assert_eq!(wrapped_shared_function_info_of(data), wrapped);
            let positions = Tagged::<Object>::from_raw(0x1305);
            set_inlining_positions(data, positions, WriteBarrierMode::SkipWriteBarrier, &mut NoWriteBarrier);
            assert_eq!(inlining_positions_of(data), positions);
            set_inlined_function_count(data, 3);
            assert_eq!(inlined_function_count_of(data), 3);
            set_osr_bytecode_offset(data, 111);
            assert_eq!(osr_bytecode_offset_of(data), 111);
            set_osr_pc_offset(data, 222);
            assert_eq!(osr_pc_offset_of(data), 222);
            set_optimization_id(data, 77);
            assert_eq!(optimization_id_of(data), 77);
            set_deopt_exit_start(data, 55);
            assert_eq!(deopt_exit_start_of(data), 55);
            set_eager_deopt_count(data, 2);
            assert_eq!(eager_deopt_count_of(data), 2);
            set_lazy_deopt_count(data, 1);
            assert_eq!(lazy_deopt_count_of(data), 1);
            set_bytecode_offset_raw(data, 1, 901);
            assert_eq!(bytecode_offset_raw_of(data, 1), 901);
            assert_eq!(get_bytecode_offset_or_builtin_continuation_id(data, 1), 901);
            set_translation_index(data, 1, 902);
            assert_eq!(translation_index_of(data, 1), 902);
            set_pc(data, 1, 903);
            assert_eq!(pc_of(data, 1), 903);
            set_bytecode_offset(data, 0, 801);
            assert_eq!(bytecode_offset_raw_of(data, 0), 801);
        }
    }

    /// Проверяет панику DeoptCount при длине меньше первой записи (DCHECK оригинала).
    #[test]
    #[should_panic]
    fn deopt_count_short_length_panics() {
        let mut buf = Buffer([0u8; 160]);
        let base = std::ptr::addr_of_mut!(buf.0) as usize;
        let data = Tagged::<DeoptimizationData>::from_heap_address(base);
        // SAFETY: объект валиден; паника ожидаема по DCHECK оригинала.
        unsafe {
            std::ptr::write((base + 8) as *mut u32, 5);
            let _ = deopt_count(data);
        }
    }
}
