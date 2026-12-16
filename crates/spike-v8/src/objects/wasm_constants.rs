//! Константы бинарного формата WebAssembly (`wasm-constants.h`)
//! эталона R0: заголовок модуля, коды типов, секций и флагов.
//!
//! Вход: нет (константы) или код вызывающего слоя.
//! Выход: значения бинарного формата.
//! Зависимости: нет.
//! Побочные эффекты: нет.
//! Имена секций custom в эталоне не гарантированы; здесь они явно
//! пронумерованы после стандартных 0..14 как маркеры.
//! Покрыта часть заголовка до кодов секций и имён custom-секций; остальные
//! перечисления (name section kinds и прочее) остаются следующему слою.
//! Безопасности: unsafe нет.


/// Магия заголовка модуля (kWasmMagic).
pub const K_WASM_MAGIC: u32 = 0x6d736100;
/// Версия формата (kWasmVersion).
pub const K_WASM_VERSION: u32 = 0x01;

/// Пустой тип (kVoidCode).
pub const K_VOID_CODE: u8 = 0x40;
/// i32 (kI32Code).
pub const K_I32_CODE: u8 = 0x7f;
/// i64 (kI64Code).
pub const K_I64_CODE: u8 = 0x7e;
/// f32 (kF32Code).
pub const K_F32_CODE: u8 = 0x7d;
/// f64 (kF64Code).
pub const K_F64_CODE: u8 = 0x7c;
/// SIMD 128 (kS128Code).
pub const K_S128_CODE: u8 = 0x7b;
/// Упакованный i8 (kI8Code).
pub const K_I8_CODE: u8 = 0x78;
/// Упакованный i16 (kI16Code).
pub const K_I16_CODE: u8 = 0x77;
/// Упакованный f16 (kF16Code).
pub const K_F16_CODE: u8 = 0x76;
/// Нет исключения (kNoExnCode).
pub const K_NO_EXN_CODE: u8 = 0x74;
/// Нет функции (kNoFuncCode).
pub const K_NO_FUNC_CODE: u8 = 0x73;
/// Нет внешнего (kNoExternCode).
pub const K_NO_EXTERN_CODE: u8 = 0x72;
/// Нет значения (kNoneCode).
pub const K_NONE_CODE: u8 = 0x71;
/// funcref (kFuncRefCode).
pub const K_FUNC_REF_CODE: u8 = 0x70;
/// externref (kExternRefCode).
pub const K_EXTERN_REF_CODE: u8 = 0x6f;
/// anyref (kAnyRefCode).
pub const K_ANY_REF_CODE: u8 = 0x6e;
/// eqref (kEqRefCode).
pub const K_EQ_REF_CODE: u8 = 0x6d;
/// i31ref (kI31RefCode).
pub const K_I31_REF_CODE: u8 = 0x6c;
/// structref (kStructRefCode).
pub const K_STRUCT_REF_CODE: u8 = 0x6b;
/// arrayref (kArrayRefCode).
pub const K_ARRAY_REF_CODE: u8 = 0x6a;
/// ref (kRefCode).
pub const K_REF_CODE: u8 = 0x64;
/// ref null (kRefNullCode).
pub const K_REF_NULL_CODE: u8 = 0x63;
/// exact (kExactCode).
pub const K_EXACT_CODE: u8 = 0x62;
/// exnref (kExnRefCode).
pub const K_EXN_REF_CODE: u8 = 0x69;
/// contref (kContRefCode).
pub const K_CONT_REF_CODE: u8 = 0x68;
/// Нет продолжения (kNoContCode).
pub const K_NO_CONT_CODE: u8 = 0x75;
/// stringref (kStringRefCode).
pub const K_STRING_REF_CODE: u8 = 0x67;
/// stringview_wtf8 (kStringViewWtf8Code).
pub const K_STRING_VIEW_WTF8_CODE: u8 = 0x66;
/// stringview_wtf16 (kStringViewWtf16Code).
pub const K_STRING_VIEW_WTF16_CODE: u8 = 0x60;
/// stringview_iter (kStringViewIterCode).
pub const K_STRING_VIEW_ITER_CODE: u8 = 0x61;
/// waitqueue ref (kWaitqueueRefCode).
pub const K_WAITQUEUE_REF_CODE: u8 = 0x5c;
/// Нет waitqueue (kNoWaitqueueCode).
pub const K_NO_WAITQUEUE_CODE: u8 = 0x5b;

/// Нижняя граница кодов heap-типов (kFirstHeapTypeCode).
pub const K_FIRST_HEAP_TYPE_CODE: u8 = K_NO_WAITQUEUE_CODE;
/// Верхняя граница кодов heap-типов (kLastHeapTypeCode).
pub const K_LAST_HEAP_TYPE_CODE: u8 = K_NO_CONT_CODE;

/// Флаг общего типа (kSharedFlagCode).
pub const K_SHARED_FLAG_CODE: u8 = 0x65;
/// Функциональный тип (kWasmFunctionTypeCode).
pub const K_WASM_FUNCTION_TYPE_CODE: u8 = 0x60;
/// Структурный тип (kWasmStructTypeCode).
pub const K_WASM_STRUCT_TYPE_CODE: u8 = 0x5f;
/// Массивный тип (kWasmArrayTypeCode).
pub const K_WASM_ARRAY_TYPE_CODE: u8 = 0x5e;
/// Тип продолжения (kWasmContTypeCode).
pub const K_WASM_CONT_TYPE_CODE: u8 = 0x5d;
/// Подтип (kWasmSubtypeCode).
pub const K_WASM_SUBTYPE_CODE: u8 = 0x50;
/// Финальный подтип (kWasmSubtypeFinalCode).
pub const K_WASM_SUBTYPE_FINAL_CODE: u8 = 0x4f;
/// Рекурсивная группа типов (kWasmRecursiveTypeGroupCode).
pub const K_WASM_RECURSIVE_TYPE_GROUP_CODE: u8 = 0x4e;
/// Дескриптор (kWasmDescriptorCode).
pub const K_WASM_DESCRIPTOR_CODE: u8 = 0x4d;
/// Описывает (kWasmDescribesCode).
pub const K_WASM_DESCRIBES_CODE: u8 = 0x4c;

/// Бит точного внешнего вида (kExternalExactBit).
pub const K_EXTERNAL_EXACT_BIT: u8 = 1 << 5;
/// Внешняя функция (kExternalFunction).
pub const K_EXTERNAL_FUNCTION: u8 = 0;
/// Внешняя таблица (kExternalTable).
pub const K_EXTERNAL_TABLE: u8 = 1;
/// Внешняя память (kExternalMemory).
pub const K_EXTERNAL_MEMORY: u8 = 2;
/// Внешний глобальный объект (kExternalGlobal).
pub const K_EXTERNAL_GLOBAL: u8 = 3;
/// Внешний тег (kExternalTag).
pub const K_EXTERNAL_TAG: u8 = 4;
/// Точная внешняя функция (kExternalExactFunction).
pub const K_EXTERNAL_EXACT_FUNCTION: u8 = K_EXTERNAL_FUNCTION | K_EXTERNAL_EXACT_BIT;

/// Компактный импорт по модулю (kCompactImportByModule).
pub const K_COMPACT_IMPORT_BY_MODULE: u8 = 0x7F;
/// Компактный импорт по модулю и типу (kCompactImportByModuleAndType).
pub const K_COMPACT_IMPORT_BY_MODULE_AND_TYPE: u8 = 0x7E;

/// Пределы без максимума (kNoMaximum).
pub const K_NO_MAXIMUM: u8 = 0x00;
/// Пределы с максимумом (kWithMaximum).
pub const K_WITH_MAXIMUM: u8 = 0x01;
/// Общие пределы без максимума (kSharedNoMaximum).
pub const K_SHARED_NO_MAXIMUM: u8 = 0x02;
/// Общие пределы с максимумом (kSharedWithMaximum).
pub const K_SHARED_WITH_MAXIMUM: u8 = 0x03;
/// 64-битные пределы без максимума (kMemory64NoMaximum).
pub const K_MEMORY64_NO_MAXIMUM: u8 = 0x04;
/// 64-битные пределы с максимумом (kMemory64WithMaximum).
pub const K_MEMORY64_WITH_MAXIMUM: u8 = 0x05;
/// 64-битные общие пределы без максимума (kMemory64SharedNoMaximum).
pub const K_MEMORY64_SHARED_NO_MAXIMUM: u8 = 0x06;
/// 64-битные общие пределы с максимумом (kMemory64SharedWithMaximum).
pub const K_MEMORY64_SHARED_WITH_MAXIMUM: u8 = 0x07;

/// Активный сегмент с нулевым индексом (kActiveNoIndex).
pub const K_ACTIVE_NO_INDEX: u8 = 0;
/// Пассивный сегмент (kPassive).
pub const K_PASSIVE: u8 = 1;
/// Активный сегмент с индексом (kActiveWithIndex).
pub const K_ACTIVE_WITH_INDEX: u8 = 2;

/// Неизвестная секция (kUnknownSectionCode).
pub const K_UNKNOWN_SECTION_CODE: i8 = 0;
/// Секция типов (kTypeSectionCode).
pub const K_TYPE_SECTION_CODE: i8 = 1;
/// Секция импорта (kImportSectionCode).
pub const K_IMPORT_SECTION_CODE: i8 = 2;
/// Секция функций (kFunctionSectionCode).
pub const K_FUNCTION_SECTION_CODE: i8 = 3;
/// Секция таблиц (kTableSectionCode).
pub const K_TABLE_SECTION_CODE: i8 = 4;
/// Секция памяти (kMemorySectionCode).
pub const K_MEMORY_SECTION_CODE: i8 = 5;
/// Секция глобальных объектов (kGlobalSectionCode).
pub const K_GLOBAL_SECTION_CODE: i8 = 6;
/// Секция экспорта (kExportSectionCode).
pub const K_EXPORT_SECTION_CODE: i8 = 7;
/// Секция старта (kStartSectionCode).
pub const K_START_SECTION_CODE: i8 = 8;
/// Секция элементов (kElementSectionCode).
pub const K_ELEMENT_SECTION_CODE: i8 = 9;
/// Секция кода (kCodeSectionCode).
pub const K_CODE_SECTION_CODE: i8 = 10;
/// Секция данных (kDataSectionCode).
pub const K_DATA_SECTION_CODE: i8 = 11;
/// Секция числа сегментов данных (kDataCountSectionCode).
pub const K_DATA_COUNT_SECTION_CODE: i8 = 12;
/// Секция тегов (kTagSectionCode).
pub const K_TAG_SECTION_CODE: i8 = 13;
/// Секция литералов stringref (kStringRefSectionCode).
pub const K_STRING_REF_SECTION_CODE: i8 = 14;
/// Маркер секции имён (kNameSectionCode; значение не гарантировано).
pub const K_NAME_SECTION_CODE: i8 = 15;
/// Маркер source map (kSourceMappingURLSectionCode).
pub const K_SOURCE_MAPPING_URL_SECTION_CODE: i8 = 16;
/// Маркер DWARF .debug_info (kDebugInfoSectionCode).
pub const K_DEBUG_INFO_SECTION_CODE: i8 = 17;
/// Маркер внешнего отладочного пути (kExternalDebugInfoSectionCode).
pub const K_EXTERNAL_DEBUG_INFO_SECTION_CODE: i8 = 18;
/// Маркер build id (kBuildIdSectionCode).
pub const K_BUILD_ID_SECTION_CODE: i8 = 19;
/// Маркер трассировки инструкций (kInstTraceSectionCode).
pub const K_INST_TRACE_SECTION_CODE: i8 = 20;
/// Маркер подсказок ветвлений (kBranchHintsSectionCode).
pub const K_BRANCH_HINTS_SECTION_CODE: i8 = 21;
/// Маркер приоритета компиляции (kCompilationPrioritySectionCode).
pub const K_COMPILATION_PRIORITY_SECTION_CODE: i8 = 22;
/// Маркер частот инструкций (kInstFrequenciesSectionCode).
pub const K_INST_FREQUENCIES_SECTION_CODE: i8 = 23;
/// Маркер целей вызовов (kCallTargetsSectionCode).
pub const K_CALL_TARGETS_SECTION_CODE: i8 = 24;
/// Маркер дескрипторов (kDescriptorsSectionCode).
pub const K_DESCRIPTORS_SECTION_CODE: i8 = 25;
/// Первая секция модуля (kFirstSectionInModule).
pub const K_FIRST_SECTION_IN_MODULE: i8 = K_TYPE_SECTION_CODE;
/// Последняя известная секция модуля (kLastKnownModuleSection).
pub const K_LAST_KNOWN_MODULE_SECTION: i8 = K_STRING_REF_SECTION_CODE;
/// Первая неупорядоченная секция (kFirstUnorderedSection).
pub const K_FIRST_UNORDERED_SECTION: i8 = K_DATA_COUNT_SECTION_CODE;

/// Имя секции name (kNameString).
pub const K_NAME_STRING: &str = "name";
/// Имя source map (kSourceMappingURLString).
pub const K_SOURCE_MAPPING_URL_STRING: &str = "sourceMappingURL";
/// Имя трассировки инструкций (kInstTraceString).
pub const K_INST_TRACE_STRING: &str = "metadata.code.trace_inst";
/// Имя подсказок ветвлений (kBranchHintsString).
pub const K_BRANCH_HINTS_STRING: &str = "metadata.code.branch_hint";
/// Имя приоритета компиляции (kCompilationPriorityString).
pub const K_COMPILATION_PRIORITY_STRING: &str = "metadata.code.compilation_priority";
/// Имя частот инструкций (kInstructionFrequenciesString).
pub const K_INSTRUCTION_FREQUENCIES_STRING: &str = "metadata.code.instr_freq";
/// Имя целей вызовов (kCallTargetsString).
pub const K_CALL_TARGETS_STRING: &str = "metadata.code.call_targets";
/// Имя DWARF .debug_info (kDebugInfoString).
pub const K_DEBUG_INFO_STRING: &str = ".debug_info";
/// Имя внешнего отладочного пути (kExternalDebugInfoString).
pub const K_EXTERNAL_DEBUG_INFO_STRING: &str = "external_debug_info";
/// Имя build id (kBuildIdString).
pub const K_BUILD_ID_STRING: &str = "build_id";

#[cfg(test)]
mod tests {
    use super::super::wasm_constants::*;

    /// Проверяет заголовок модуля и границы heap-типов.
    #[test]
    fn header_and_value_types() {
        assert_eq!(K_WASM_MAGIC, 0x6d736100);
        assert_eq!(K_WASM_VERSION, 0x01);
        assert_eq!(K_VOID_CODE, 0x40);
        assert_eq!(K_I32_CODE, 0x7f);
        assert_eq!(K_I64_CODE, 0x7e);
        assert_eq!(K_F32_CODE, 0x7d);
        assert_eq!(K_F64_CODE, 0x7c);
        assert_eq!(K_S128_CODE, 0x7b);
        assert_eq!(K_FUNC_REF_CODE, 0x70);
        assert_eq!(K_REF_NULL_CODE, 0x63);
        assert_eq!(K_FIRST_HEAP_TYPE_CODE, K_NO_WAITQUEUE_CODE);
        assert_eq!(K_LAST_HEAP_TYPE_CODE, K_NO_CONT_CODE);
        const { assert!(K_FIRST_HEAP_TYPE_CODE <= K_LAST_HEAP_TYPE_CODE) };
        for code in [
            K_FUNC_REF_CODE,
            K_EXTERN_REF_CODE,
            K_ANY_REF_CODE,
            K_EQ_REF_CODE,
            K_I31_REF_CODE,
            K_STRUCT_REF_CODE,
            K_ARRAY_REF_CODE,
            K_REF_NULL_CODE,
            K_EXN_REF_CODE,
            K_CONT_REF_CODE,
        ] {
            assert!((K_FIRST_HEAP_TYPE_CODE..=K_LAST_HEAP_TYPE_CODE).contains(&code));
        }
    }

    /// Проверяет коды определений типов и импорта/экспорта.
    #[test]
    fn type_and_import_codes() {
        assert_eq!(K_SHARED_FLAG_CODE, 0x65);
        assert_eq!(K_WASM_FUNCTION_TYPE_CODE, 0x60);
        assert_eq!(K_WASM_STRUCT_TYPE_CODE, 0x5f);
        assert_eq!(K_WASM_ARRAY_TYPE_CODE, 0x5e);
        assert_eq!(K_WASM_CONT_TYPE_CODE, 0x5d);
        assert_eq!(K_WASM_SUBTYPE_CODE, 0x50);
        assert_eq!(K_EXTERNAL_FUNCTION, 0);
        assert_eq!(K_EXTERNAL_TABLE, 1);
        assert_eq!(K_EXTERNAL_MEMORY, 2);
        assert_eq!(K_EXTERNAL_GLOBAL, 3);
        assert_eq!(K_EXTERNAL_TAG, 4);
        assert_eq!(K_EXTERNAL_EXACT_BIT, 1 << 5);
        assert_eq!(K_EXTERNAL_EXACT_FUNCTION, K_EXTERNAL_FUNCTION | K_EXTERNAL_EXACT_BIT);
        assert_eq!(K_COMPACT_IMPORT_BY_MODULE, 0x7F);
        assert_eq!(K_COMPACT_IMPORT_BY_MODULE_AND_TYPE, 0x7E);
    }

    /// Проверяет флаги пределов и сегментов.
    #[test]
    fn limits_and_segment_flags() {
        assert_eq!(K_NO_MAXIMUM, 0x00);
        assert_eq!(K_WITH_MAXIMUM, 0x01);
        assert_eq!(K_SHARED_NO_MAXIMUM, 0x02);
        assert_eq!(K_SHARED_WITH_MAXIMUM, 0x03);
        assert_eq!(K_MEMORY64_NO_MAXIMUM, 0x04);
        assert_eq!(K_MEMORY64_WITH_MAXIMUM, 0x05);
        assert_eq!(K_MEMORY64_SHARED_NO_MAXIMUM, 0x06);
        assert_eq!(K_MEMORY64_SHARED_WITH_MAXIMUM, 0x07);
        assert_eq!(K_ACTIVE_NO_INDEX, 0);
        assert_eq!(K_PASSIVE, 1);
        assert_eq!(K_ACTIVE_WITH_INDEX, 2);
    }

    /// Проверяет коды секций: стандартные 1..=14, помощники и маркеры
    /// custom-секций больше 14 и различаются.
    #[test]
    fn section_codes() {
        assert_eq!(K_UNKNOWN_SECTION_CODE, 0);
        assert_eq!(K_TYPE_SECTION_CODE, 1);
        assert_eq!(K_IMPORT_SECTION_CODE, 2);
        assert_eq!(K_CODE_SECTION_CODE, 10);
        assert_eq!(K_DATA_SECTION_CODE, 11);
        assert_eq!(K_DATA_COUNT_SECTION_CODE, 12);
        assert_eq!(K_TAG_SECTION_CODE, 13);
        assert_eq!(K_STRING_REF_SECTION_CODE, 14);
        assert_eq!(K_FIRST_SECTION_IN_MODULE, K_TYPE_SECTION_CODE);
        assert_eq!(K_LAST_KNOWN_MODULE_SECTION, K_STRING_REF_SECTION_CODE);
        assert_eq!(K_FIRST_UNORDERED_SECTION, K_DATA_COUNT_SECTION_CODE);
        let custom = [
            K_NAME_SECTION_CODE,
            K_SOURCE_MAPPING_URL_SECTION_CODE,
            K_DEBUG_INFO_SECTION_CODE,
            K_EXTERNAL_DEBUG_INFO_SECTION_CODE,
            K_BUILD_ID_SECTION_CODE,
            K_INST_TRACE_SECTION_CODE,
            K_BRANCH_HINTS_SECTION_CODE,
            K_COMPILATION_PRIORITY_SECTION_CODE,
            K_INST_FREQUENCIES_SECTION_CODE,
            K_CALL_TARGETS_SECTION_CODE,
            K_DESCRIPTORS_SECTION_CODE,
        ];
        for (index, code) in custom.iter().enumerate() {
            assert!(*code > K_LAST_KNOWN_MODULE_SECTION);
            assert!(!custom[..index].contains(code));
        }
    }

    /// Проверяет имена custom-секций.
    #[test]
    fn custom_section_names() {
        assert_eq!(K_NAME_STRING, "name");
        assert_eq!(K_SOURCE_MAPPING_URL_STRING, "sourceMappingURL");
        assert_eq!(K_INST_TRACE_STRING, "metadata.code.trace_inst");
        assert_eq!(K_BRANCH_HINTS_STRING, "metadata.code.branch_hint");
        assert_eq!(K_INSTRUCTION_FREQUENCIES_STRING, "metadata.code.instr_freq");
        assert_eq!(K_CALL_TARGETS_STRING, "metadata.code.call_targets");
        assert_eq!(K_DEBUG_INFO_STRING, ".debug_info");
        assert_eq!(K_EXTERNAL_DEBUG_INFO_STRING, "external_debug_info");
        assert_eq!(K_BUILD_ID_STRING, "build_id");
    }
}
