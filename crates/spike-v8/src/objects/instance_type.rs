//! Порт ручной части `v8/src/objects/instance-type.h` и строковых
//! предикатов `instance-type-inl.h` эталона R0.
//!
//! Соответствие имён: маски/теги → константы `K_*`, строковые типы →
//! [`InstanceType`] и константы `*_STRING_TYPE`, предикаты
//! `InstanceTypeChecker::Is*` → функции `is_*` над сырым словом
//! instance_type (чтение поля из Tagged<Map> — слой Map), списки
//! `UNIQUE_*_INSTANCE_TYPE_MAP_LIST_GENERATOR` → таблицы
//! [`UNIQUE_LEAF_INSTANCE_TYPE_MAPS`] и [`UNIQUE_INSTANCE_TYPE_MAPS`]
//! (имя карты, имя поля, имя класса). Остальные значения InstanceType
//! назначает генератор Torque/metagen при сборке в эталоне; собственная
//! генерация — слой генератора (спайк В), здесь они не выдуманы.
//! Static-roots ветка предикатов не выбрана: в целевой сборке
//! STATIC_ROOTS выключен, работают word-формулы оригинала.

/// Маска не-строковых типов: все биты выше бита 6 (`kIsNotStringMask`).
pub const K_IS_NOT_STRING_MASK: u32 = !0x7f;
/// Тег строки в старших битах (`kStringTag`).
pub const K_STRING_TAG: u32 = 0;
/// Маска представления строки биты 0-2 (`kStringRepresentationMask`).
pub const K_STRING_REPRESENTATION_MASK: u32 = (1 << 3) - 1;
/// Тег SeqString (`kSeqStringTag`).
pub const K_SEQ_STRING_TAG: u32 = 0x0;
/// Тег ConsString (`kConsStringTag`).
pub const K_CONS_STRING_TAG: u32 = 0x1;
/// Тег ExternalString (`kExternalStringTag`).
pub const K_EXTERNAL_STRING_TAG: u32 = 0x2;
/// Тег SlicedString (`kSlicedStringTag`).
pub const K_SLICED_STRING_TAG: u32 = 0x3;
/// Тег ThinString (`kThinStringTag`).
pub const K_THIN_STRING_TAG: u32 = 0x5;
/// Маска косвенности строки (`kIsIndirectStringMask`).
pub const K_IS_INDIRECT_STRING_MASK: u32 = 1 << 0;
/// Тег косвенной строки (`kIsIndirectStringTag`).
pub const K_IS_INDIRECT_STRING_TAG: u32 = 1 << 0;
/// Бит thin строки (`kThinStringTagBit`).
pub const K_THIN_STRING_TAG_BIT: u32 = 1 << 2;
/// Маска кодировки строки бит 3 (`kStringEncodingMask`).
pub const K_STRING_ENCODING_MASK: u32 = 1 << 3;
/// Тег двухбайтной строки (`kTwoByteStringTag`).
pub const K_TWO_BYTE_STRING_TAG: u32 = 0;
/// Тег однобайтной строки (`kOneByteStringTag`).
pub const K_ONE_BYTE_STRING_TAG: u32 = 1 << 3;
/// Комбинированная маска представления и кодировки.
pub const K_STRING_REPRESENTATION_AND_ENCODING_MASK: u32 =
    K_STRING_REPRESENTATION_MASK | K_STRING_ENCODING_MASK;
/// Seq+однобайтный комбинированный тег.
pub const K_SEQ_ONE_BYTE_STRING_TAG: u32 = K_SEQ_STRING_TAG | K_ONE_BYTE_STRING_TAG;
/// Seq+двухбайтный комбинированный тег.
pub const K_SEQ_TWO_BYTE_STRING_TAG: u32 = K_SEQ_STRING_TAG | K_TWO_BYTE_STRING_TAG;
/// External+однобайтный комбинированный тег.
pub const K_EXTERNAL_ONE_BYTE_STRING_TAG: u32 = K_EXTERNAL_STRING_TAG | K_ONE_BYTE_STRING_TAG;
/// External+двухбайтный комбинированный тег.
pub const K_EXTERNAL_TWO_BYTE_STRING_TAG: u32 = K_EXTERNAL_STRING_TAG | K_TWO_BYTE_STRING_TAG;
/// Маска некэшируемой внешней строки бит 4 (`kUncachedExternalStringMask`).
pub const K_UNCACHED_EXTERNAL_STRING_MASK: u32 = 1 << 4;
/// Тег некэшируемой внешней строки (`kUncachedExternalStringTag`).
pub const K_UNCACHED_EXTERNAL_STRING_TAG: u32 = 1 << 4;
/// Маска неинтернализованности бит 5 (`kIsNotInternalizedMask`).
pub const K_IS_NOT_INTERNALIZED_MASK: u32 = 1 << 5;
/// Тег неинтернализованной строки (`kNotInternalizedTag`).
pub const K_NOT_INTERNALIZED_TAG: u32 = 1 << 5;
/// Тег интернализованной строки (`kInternalizedTag`).
pub const K_INTERNALIZED_TAG: u32 = 0;
/// Маска разделяемости строки бит 6 (`kSharedStringMask`).
pub const K_SHARED_STRING_MASK: u32 = 1 << 6;
/// Тег разделяемой строки (`kSharedStringTag`).
pub const K_SHARED_STRING_TAG: u32 = 1 << 6;
/// Маска представления, кодировки и разделяемости.
pub const K_STRING_REPRESENTATION_ENCODING_AND_SHARED_MASK: u32 =
    K_STRING_REPRESENTATION_AND_ENCODING_MASK | K_SHARED_STRING_MASK;
/// Маска кандидата на сокращение ConsString.
pub const K_SHORTCUT_TYPE_MASK: u32 =
    K_IS_NOT_STRING_MASK | K_IS_NOT_INTERNALIZED_MASK | K_STRING_REPRESENTATION_MASK;
/// Тег кандидата на сокращение.
pub const K_SHORTCUT_TYPE_TAG: u32 = K_CONS_STRING_TAG | K_NOT_INTERNALIZED_TAG;

/// Кандидат ли ConsString на сокращение по маске эталона.
///
/// Вход: `instance_type` — сырое слово типа.
/// Выход: true при совпадении маски кандидата (IsShortcutCandidate).
/// Зависимости: нет. Побочные эффекты: нет.
pub const fn is_shortcut_candidate(instance_type: u32) -> bool {
    (instance_type & K_SHORTCUT_TYPE_MASK) == K_SHORTCUT_TYPE_TAG
}

/// Строковые значения InstanceType из заголовка эталона (остальные
/// значения назначает генератор Torque/metagen отдельным слоем).
#[repr(u16)]
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum InstanceType {
    /// Внутренняя двухбайтная строка: 0|0|0.
    InternalizedTwoByteString = 0,
    /// Внутренняя однобайтовая строка: 0|8|0.
    InternalizedOneByteString = 8,
    /// Внешняя внутренняя двухбайтная: 2|0|0.
    ExternalInternalizedTwoByteString = 2,
    /// Внешняя внутренняя однобайтовая: 2|8|0.
    ExternalInternalizedOneByteString = 10,
    /// Некэшируемая внешняя внутренняя двухбайтная: 2|16.
    UncachedExternalInternalizedTwoByteString = 18,
    /// Некэшируемая внешняя внутренняя однобайтовая: 2|8|16.
    UncachedExternalInternalizedOneByteString = 26,
    /// Последовательная двухбайтная: 0|32.
    SeqTwoByteString = 32,
    /// Последовательная однобайтовая: 8|32.
    SeqOneByteString = 40,
    /// Склеенная двухбайтная: 1|32.
    ConsTwoByteString = 33,
    /// Склеенная однобайтовая: 1|8|32.
    ConsOneByteString = 41,
    /// Нарезанная двухбайтная: 3|32.
    SlicedTwoByteString = 35,
    /// Нарезанная однобайтовая: 3|8|32.
    SlicedOneByteString = 43,
    /// Внешняя двухбайтная: 2|32.
    ExternalTwoByteString = 34,
    /// Внешняя однобайтовая: 2|8|32.
    ExternalOneByteString = 42,
    /// Некэшируемая внешняя двухбайтная: 2|16|32.
    UncachedExternalTwoByteString = 50,
    /// Некэшируемая внешняя однобайтовая: 2|8|16|32.
    UncachedExternalOneByteString = 58,
    /// Тонкая двухбайтная: 5|32.
    ThinTwoByteString = 37,
    /// Тонкая однобайтовая: 5|8|32.
    ThinOneByteString = 45,
    /// Разделяемая последовательная двухбайтная: 32|64.
    SharedSeqTwoByteString = 96,
    /// Разделяемая последовательная однобайтовая: 40|64.
    SharedSeqOneByteString = 104,
    /// Разделяемая внешняя двухбайтная: 34|64.
    SharedExternalTwoByteString = 98,
    /// Разделяемая внешняя однобайтовая: 42|64.
    SharedExternalOneByteString = 106,
    /// Разделяемая некэшируемая внешняя двухбайтная: 50|64.
    SharedUncachedExternalTwoByteString = 114,
    /// Разделяемая некэшируемая внешняя однобайтовая: 58|64.
    SharedUncachedExternalOneByteString = 122,
}

impl InstanceType {
    /// Числовое значение типа как в поле карты (`InstanceType` как u16).
    pub const fn value(self) -> u16 {
        self as u16
    }
}

/// Тип внутренней двухбайтной строки.
pub const INTERNALIZED_TWO_BYTE_STRING_TYPE: u16 = InstanceType::InternalizedTwoByteString.value();
/// Тип внутренней однобайтной строки.
pub const INTERNALIZED_ONE_BYTE_STRING_TYPE: u16 = InstanceType::InternalizedOneByteString.value();
/// Тип внешней внутренней двухбайтной строки.
pub const EXTERNAL_INTERNALIZED_TWO_BYTE_STRING_TYPE: u16 =
    InstanceType::ExternalInternalizedTwoByteString.value();
/// Тип внешней внутренней однобайтной строки.
pub const EXTERNAL_INTERNALIZED_ONE_BYTE_STRING_TYPE: u16 =
    InstanceType::ExternalInternalizedOneByteString.value();
/// Тип некэшируемой внешней внутренней двухбайтной строки.
pub const UNCACHED_EXTERNAL_INTERNALIZED_TWO_BYTE_STRING_TYPE: u16 =
    InstanceType::UncachedExternalInternalizedTwoByteString.value();
/// Тип некэшируемой внешней внутренней однобайтной строки.
pub const UNCACHED_EXTERNAL_INTERNALIZED_ONE_BYTE_STRING_TYPE: u16 =
    InstanceType::UncachedExternalInternalizedOneByteString.value();
/// Тип последовательной двухбайтной строки.
pub const SEQ_TWO_BYTE_STRING_TYPE: u16 = InstanceType::SeqTwoByteString.value();
/// Тип последовательной однобайтной строки.
pub const SEQ_ONE_BYTE_STRING_TYPE: u16 = InstanceType::SeqOneByteString.value();
/// Тип склеенной двухбайтной строки.
pub const CONS_TWO_BYTE_STRING_TYPE: u16 = InstanceType::ConsTwoByteString.value();
/// Тип склеенной однобайтной строки.
pub const CONS_ONE_BYTE_STRING_TYPE: u16 = InstanceType::ConsOneByteString.value();
/// Тип нарезанной двухбайтной строки.
pub const SLICED_TWO_BYTE_STRING_TYPE: u16 = InstanceType::SlicedTwoByteString.value();
/// Тип нарезанной однобайтной строки.
pub const SLICED_ONE_BYTE_STRING_TYPE: u16 = InstanceType::SlicedOneByteString.value();
/// Тип внешней двухбайтной строки.
pub const EXTERNAL_TWO_BYTE_STRING_TYPE: u16 = InstanceType::ExternalTwoByteString.value();
/// Тип внешней однобайтной строки.
pub const EXTERNAL_ONE_BYTE_STRING_TYPE: u16 = InstanceType::ExternalOneByteString.value();
/// Тип некэшируемой внешней двухбайтной строки.
pub const UNCACHED_EXTERNAL_TWO_BYTE_STRING_TYPE: u16 =
    InstanceType::UncachedExternalTwoByteString.value();
/// Тип некэшируемой внешней однобайтной строки.
pub const UNCACHED_EXTERNAL_ONE_BYTE_STRING_TYPE: u16 =
    InstanceType::UncachedExternalOneByteString.value();
/// Тип тонкой двухбайтной строки.
pub const THIN_TWO_BYTE_STRING_TYPE: u16 = InstanceType::ThinTwoByteString.value();
/// Тип тонкой однобайтной строки.
pub const THIN_ONE_BYTE_STRING_TYPE: u16 = InstanceType::ThinOneByteString.value();
/// Тип разделяемой последовательной двухбайтной строки.
pub const SHARED_SEQ_TWO_BYTE_STRING_TYPE: u16 = InstanceType::SharedSeqTwoByteString.value();
/// Тип разделяемой последовательной однобайтной строки.
pub const SHARED_SEQ_ONE_BYTE_STRING_TYPE: u16 = InstanceType::SharedSeqOneByteString.value();
/// Тип разделяемой внешней двухбайтной строки.
pub const SHARED_EXTERNAL_TWO_BYTE_STRING_TYPE: u16 = InstanceType::SharedExternalTwoByteString.value();
/// Тип разделяемой внешней однобайтной строки.
pub const SHARED_EXTERNAL_ONE_BYTE_STRING_TYPE: u16 = InstanceType::SharedExternalOneByteString.value();
/// Тип разделяемой некэшируемой внешней двухбайтной строки.
pub const SHARED_UNCACHED_EXTERNAL_TWO_BYTE_STRING_TYPE: u16 =
    InstanceType::SharedUncachedExternalTwoByteString.value();
/// Тип разделяемой некэшируемой внешней однобайтной строки.
pub const SHARED_UNCACHED_EXTERNAL_ONE_BYTE_STRING_TYPE: u16 =
    InstanceType::SharedUncachedExternalOneByteString.value();

/// Является ли тип строкой (`IsString` по маске заголовка).
pub const fn is_string(instance_type: u16) -> bool {
    (instance_type as u32 & K_IS_NOT_STRING_MASK) == K_STRING_TAG
}

/// Попадает ли слово в диапазон типов включительно (InstanceRangeChecker ядро).
pub const fn in_instance_range(instance_type: u16, first: u16, last: u16) -> bool {
    instance_type >= first && instance_type <= last
}

/// Последовательная ли строка (IsSeqString по instance_type).
pub const fn is_seq_string(instance_type: u16) -> bool {
    (instance_type as u32 & (K_IS_NOT_STRING_MASK | K_STRING_REPRESENTATION_MASK)) == K_SEQ_STRING_TAG
}

/// Косвенная ли строка (IsIndirectString по instance_type): cons, sliced
/// или thin.
pub const fn is_indirect_string(instance_type: u16) -> bool {
    (instance_type as u32 & (K_IS_NOT_STRING_MASK | K_IS_INDIRECT_STRING_MASK))
        == K_IS_INDIRECT_STRING_TAG
}

/// Прямая ли строка: отрицание косвенности.
pub const fn is_direct_string(instance_type: u16) -> bool {
    !is_indirect_string(instance_type)
}

/// Последовательная однобайтовая строка.
pub const fn is_seq_one_byte_string(instance_type: u16) -> bool {
    (instance_type as u32 & (K_IS_NOT_STRING_MASK | K_STRING_REPRESENTATION_AND_ENCODING_MASK))
        == (K_STRING_TAG | K_SEQ_ONE_BYTE_STRING_TAG)
}

/// Последовательная двухбайтная строка.
pub const fn is_seq_two_byte_string(instance_type: u16) -> bool {
    (instance_type as u32 & (K_IS_NOT_STRING_MASK | K_STRING_REPRESENTATION_AND_ENCODING_MASK))
        == (K_STRING_TAG | K_SEQ_TWO_BYTE_STRING_TAG)
}

/// Внешняя ли строка.
pub const fn is_external_string(instance_type: u16) -> bool {
    (instance_type as u32 & (K_IS_NOT_STRING_MASK | K_STRING_REPRESENTATION_MASK)) == K_EXTERNAL_STRING_TAG
}

/// Внешняя однобайтовая строка.
pub const fn is_external_one_byte_string(instance_type: u16) -> bool {
    (instance_type as u32 & (K_IS_NOT_STRING_MASK | K_STRING_REPRESENTATION_AND_ENCODING_MASK))
        == (K_STRING_TAG | K_EXTERNAL_ONE_BYTE_STRING_TAG)
}

/// Внешняя двухбайтная строка.
pub const fn is_external_two_byte_string(instance_type: u16) -> bool {
    (instance_type as u32 & (K_IS_NOT_STRING_MASK | K_STRING_REPRESENTATION_AND_ENCODING_MASK))
        == (K_STRING_TAG | K_EXTERNAL_TWO_BYTE_STRING_TAG)
}

/// Некэшируемая внешняя строка.
pub const fn is_uncached_external_string(instance_type: u16) -> bool {
    (instance_type as u32
        & (K_IS_NOT_STRING_MASK | K_UNCACHED_EXTERNAL_STRING_MASK | K_STRING_REPRESENTATION_MASK))
        == (K_EXTERNAL_STRING_TAG | K_UNCACHED_EXTERNAL_STRING_TAG)
}

/// Склеенная ли строка.
pub const fn is_cons_string(instance_type: u16) -> bool {
    (instance_type as u32 & (K_IS_NOT_STRING_MASK | K_STRING_REPRESENTATION_MASK)) == K_CONS_STRING_TAG
}

/// Нарезанная ли строка.
pub const fn is_sliced_string(instance_type: u16) -> bool {
    (instance_type as u32 & (K_IS_NOT_STRING_MASK | K_STRING_REPRESENTATION_MASK)) == K_SLICED_STRING_TAG
}

/// Тонкая ли строка.
pub const fn is_thin_string(instance_type: u16) -> bool {
    (instance_type as u32 & (K_IS_NOT_STRING_MASK | K_STRING_REPRESENTATION_MASK)) == K_THIN_STRING_TAG
}

/// Однобайтовая ли строка (DCHECK строки в эталоне как debug_assert).
pub const fn is_one_byte_string(instance_type: u16) -> bool {
    debug_assert!(is_string(instance_type));
    (instance_type as u32 & K_STRING_ENCODING_MASK) == K_ONE_BYTE_STRING_TAG
}

/// Двухбайтная ли строка (DCHECK строки в эталоне как debug_assert).
pub const fn is_two_byte_string(instance_type: u16) -> bool {
    debug_assert!(is_string(instance_type));
    (instance_type as u32 & K_STRING_ENCODING_MASK) == K_TWO_BYTE_STRING_TAG
}

/// Интернализованная ли строка.
pub const fn is_internalized_string(instance_type: u16) -> bool {
    (instance_type as u32 & (K_IS_NOT_STRING_MASK | K_IS_NOT_INTERNALIZED_MASK))
        == (K_STRING_TAG | K_INTERNALIZED_TAG)
}

/// Разделяемая ли строка по биту 6 без флага общей таблицы.
pub const fn is_shared_string(instance_type: u16) -> bool {
    debug_assert!(is_string(instance_type));
    (instance_type as u32 & K_SHARED_STRING_MASK) == K_SHARED_STRING_TAG
}

/// Разделяемая ли строка с флагом shared_string_table эталона (TODO v8:12007):
/// бит 6 или (флаг включён и строка интернализована).
pub const fn is_shared_string_with_table(instance_type: u16, shared_string_table: bool) -> bool {
    is_shared_string(instance_type) || (shared_string_table && is_internalized_string(instance_type))
}

/// Листья unique-карт (UNIQUE_LEAF_INSTANCE_TYPE_MAP_LIST_GENERATOR): имя карты, поле, класс.
pub const UNIQUE_LEAF_INSTANCE_TYPE_MAPS: &[(&str, &str, &str)] = &[
    ("AccessorInfoMap", "accessor_info_map", "AccessorInfo"),
    ("AccessorPairMap", "accessor_pair_map", "AccessorPair"),
    ("AllocationMementoMap", "allocation_memento_map", "AllocationMemento"),
    ("ArrayBoilerplateDescriptionMap", "array_boilerplate_description_map", "ArrayBoilerplateDescription"),
    ("BreakPointMap", "break_point_map", "BreakPoint"),
    ("BreakPointInfoMap", "break_point_info_map", "BreakPointInfo"),
    ("BytecodeArrayMap", "bytecode_array_map", "BytecodeArray"),
    ("CellMap", "cell_map", "Cell"),
    ("WeakCellMap", "weak_cell_map", "WeakCell"),
    ("InstructionStreamMap", "instruction_stream_map", "InstructionStream"),
    ("CodeMap", "code_map", "Code"),
    ("CoverageInfoMap", "coverage_info_map", "CoverageInfo"),
    ("DebugInfoMap", "debug_info_map", "DebugInfo"),
    ("DictionaryTemplateInfoMap", "dictionary_template_info_map", "DictionaryTemplateInfo"),
    ("FreeSpaceMap", "free_space_map", "FreeSpace"),
    ("FeedbackVectorMap", "feedback_vector_map", "FeedbackVector"),
    ("FixedDoubleArrayMap", "fixed_double_array_map", "FixedDoubleArray"),
    ("FunctionTemplateInfoMap", "function_template_info_map", "FunctionTemplateInfo"),
    ("InterpreterDataMap", "interpreter_data_map", "InterpreterData"),
    ("MegaDomHandlerMap", "mega_dom_handler_map", "MegaDomHandler"),
    ("ObjectTemplateInfoMap", "object_template_info_map", "ObjectTemplateInfo"),
    ("PreparseDataMap", "preparse_data_map", "PreparseData"),
    ("PropertyArrayMap", "property_array_map", "PropertyArray"),
    ("PrototypeInfoMap", "prototype_info_map", "PrototypeInfo"),
    ("SharedFunctionInfoMap", "shared_function_info_map", "SharedFunctionInfo"),
    ("SmallOrderedHashSetMap", "small_ordered_hash_set_map", "SmallOrderedHashSet"),
    ("SmallOrderedHashMapMap", "small_ordered_hash_map_map", "SmallOrderedHashMap"),
    ("SmallOrderedNameDictionaryMap", "small_ordered_name_dictionary_map", "SmallOrderedNameDictionary"),
    ("SwissNameDictionaryMap", "swiss_name_dictionary_map", "SwissNameDictionary"),
    ("SymbolMap", "symbol_map", "Symbol"),
    ("TransitionArrayMap", "transition_array_map", "TransitionArray"),
    ("Tuple2Map", "tuple2_map", "Tuple2"),
];

/// Все unique-карты включая wasm (IF_WASM) из UNIQUE_INSTANCE_TYPE_MAP_LIST_GENERATOR.
pub const UNIQUE_INSTANCE_TYPE_MAPS: &[(&str, &str, &str)] = &[
    ("AccessorInfoMap", "accessor_info_map", "AccessorInfo"),
    ("AccessorPairMap", "accessor_pair_map", "AccessorPair"),
    ("AllocationMementoMap", "allocation_memento_map", "AllocationMemento"),
    ("ArrayBoilerplateDescriptionMap", "array_boilerplate_description_map", "ArrayBoilerplateDescription"),
    ("BreakPointMap", "break_point_map", "BreakPoint"),
    ("BreakPointInfoMap", "break_point_info_map", "BreakPointInfo"),
    ("BytecodeArrayMap", "bytecode_array_map", "BytecodeArray"),
    ("CellMap", "cell_map", "Cell"),
    ("WeakCellMap", "weak_cell_map", "WeakCell"),
    ("InstructionStreamMap", "instruction_stream_map", "InstructionStream"),
    ("CodeMap", "code_map", "Code"),
    ("CoverageInfoMap", "coverage_info_map", "CoverageInfo"),
    ("DebugInfoMap", "debug_info_map", "DebugInfo"),
    ("DictionaryTemplateInfoMap", "dictionary_template_info_map", "DictionaryTemplateInfo"),
    ("FreeSpaceMap", "free_space_map", "FreeSpace"),
    ("FeedbackVectorMap", "feedback_vector_map", "FeedbackVector"),
    ("FixedDoubleArrayMap", "fixed_double_array_map", "FixedDoubleArray"),
    ("FunctionTemplateInfoMap", "function_template_info_map", "FunctionTemplateInfo"),
    ("InterpreterDataMap", "interpreter_data_map", "InterpreterData"),
    ("MegaDomHandlerMap", "mega_dom_handler_map", "MegaDomHandler"),
    ("ObjectTemplateInfoMap", "object_template_info_map", "ObjectTemplateInfo"),
    ("PreparseDataMap", "preparse_data_map", "PreparseData"),
    ("PropertyArrayMap", "property_array_map", "PropertyArray"),
    ("PrototypeInfoMap", "prototype_info_map", "PrototypeInfo"),
    ("SharedFunctionInfoMap", "shared_function_info_map", "SharedFunctionInfo"),
    ("SmallOrderedHashSetMap", "small_ordered_hash_set_map", "SmallOrderedHashSet"),
    ("SmallOrderedHashMapMap", "small_ordered_hash_map_map", "SmallOrderedHashMap"),
    ("SmallOrderedNameDictionaryMap", "small_ordered_name_dictionary_map", "SmallOrderedNameDictionary"),
    ("SwissNameDictionaryMap", "swiss_name_dictionary_map", "SwissNameDictionary"),
    ("SymbolMap", "symbol_map", "Symbol"),
    ("TransitionArrayMap", "transition_array_map", "TransitionArray"),
    ("Tuple2Map", "tuple2_map", "Tuple2"),
    ("ByteArrayMap", "byte_array_map", "ByteArray"),
    ("ContextCellMap", "context_cell_map", "ContextCell"),
    ("NameDictionaryMap", "name_dictionary_map", "NameDictionary"),
    ("OrderedNameDictionaryMap", "ordered_name_dictionary_map", "OrderedNameDictionary"),
    ("GlobalDictionaryMap", "global_dictionary_map", "GlobalDictionary"),
    ("GlobalPropertyCellMap", "global_property_cell_map", "PropertyCell"),
    ("HeapNumberMap", "heap_number_map", "HeapNumber"),
    ("WeakFixedArrayMap", "weak_fixed_array_map", "WeakFixedArray"),
    ("WeakHomomorphicFixedArrayMap", "weak_homomorphic_fixed_array_map", "WeakHomomorphicFixedArray"),
    ("ScopeInfoMap", "scope_info_map", "ScopeInfo"),
    ("SloppyArgumentsElementsMap", "sloppy_arguments_elements_map", "SloppyArgumentsElements"),
    ("WeakArrayListMap", "weak_array_list_map", "WeakArrayList"),
    ("DescriptorArrayMap", "descriptor_array_map", "DescriptorArray"),
    ("OnHeapBasicBlockProfilerDataMap", "on_heap_basic_block_profiler_data_map", "OnHeapBasicBlockProfilerData"),
    ("TurbofanBitsetTypeMap", "turbofan_bitset_type_map", "TurbofanBitsetType"),
    ("TurbofanUnionTypeMap", "turbofan_union_type_map", "TurbofanUnionType"),
    ("TurbofanRangeTypeMap", "turbofan_range_type_map", "TurbofanRangeType"),
    ("TurbofanHeapConstantTypeMap", "turbofan_heap_constant_type_map", "TurbofanHeapConstantType"),
    ("TurbofanOtherNumberConstantTypeMap", "turbofan_other_number_constant_type_map", "TurbofanOtherNumberConstantType"),
    ("TurboshaftWord32RangeTypeMap", "turboshaft_word32range_type_map", "TurboshaftWord32RangeType"),
    ("TurboshaftWord32SetTypeMap", "turboshaft_word32set_type_map", "TurboshaftWord32SetType"),
    ("TurboshaftWord64RangeTypeMap", "turboshaft_word64range_type_map", "TurboshaftWord64RangeType"),
    ("TurboshaftWord64SetTypeMap", "turboshaft_word64set_type_map", "TurboshaftWord64SetType"),
    ("TurboshaftFloat64RangeTypeMap", "turboshaft_float64range_type_map", "TurboshaftFloat64RangeType"),
    ("TurboshaftFloat64SetTypeMap", "turboshaft_float64set_type_map", "TurboshaftFloat64SetType"),
    ("SortStateMap", "sort_state_map", "SortState"),
    ("WasmFastApiCallDataMap", "wasm_fast_api_call_data_map", "WasmFastApiCallData"),
    ("WasmStringViewIterMap", "wasm_string_view_iter_map", "WasmStringViewIter"),
];

#[cfg(test)]
mod tests {
    use super::super::instance_type::*;

    /// Проверяет маски и значения строковых instance type из заголовка эталона.
    #[test]
    fn masks_and_string_type_values() {
        assert_eq!(K_IS_NOT_STRING_MASK, !0x7fu32);
        assert_eq!(K_STRING_REPRESENTATION_MASK, 7);
        assert_eq!(K_STRING_ENCODING_MASK, 1 << 3);
        assert_eq!(K_UNCACHED_EXTERNAL_STRING_MASK, 1 << 4);
        assert_eq!(K_IS_NOT_INTERNALIZED_MASK, 1 << 5);
        assert_eq!(K_SHARED_STRING_MASK, 1 << 6);
        assert_eq!(INTERNALIZED_TWO_BYTE_STRING_TYPE, 0);
        assert_eq!(INTERNALIZED_ONE_BYTE_STRING_TYPE, 8);
        assert_eq!(EXTERNAL_INTERNALIZED_TWO_BYTE_STRING_TYPE, 2);
        assert_eq!(UNCACHED_EXTERNAL_INTERNALIZED_ONE_BYTE_STRING_TYPE, 2 | 8 | 16);
        assert_eq!(SEQ_TWO_BYTE_STRING_TYPE, 32);
        assert_eq!(CONS_ONE_BYTE_STRING_TYPE, 1 | 8 | 32);
        assert_eq!(THIN_TWO_BYTE_STRING_TYPE, 5 | 32);
        assert_eq!(SHARED_SEQ_ONE_BYTE_STRING_TYPE, 32 | 8 | 64);
        assert_eq!(InstanceType::SeqOneByteString.value(), SEQ_ONE_BYTE_STRING_TYPE);
    }

    /// Проверяет строковые предикаты по сырому instance_type слову.
    #[test]
    fn string_predicates() {
        assert!(is_string(SEQ_ONE_BYTE_STRING_TYPE));
        assert!(!is_string(0x8000));
        assert!(is_seq_string(SEQ_TWO_BYTE_STRING_TYPE | 64));
        assert!(!is_seq_string(CONS_TWO_BYTE_STRING_TYPE));
        assert!(is_seq_one_byte_string(SEQ_ONE_BYTE_STRING_TYPE));
        assert!(!is_seq_one_byte_string(SEQ_TWO_BYTE_STRING_TYPE));
        assert!(is_seq_two_byte_string(SEQ_TWO_BYTE_STRING_TYPE));
        assert!(is_external_string(EXTERNAL_ONE_BYTE_STRING_TYPE));
        assert!(is_external_one_byte_string(EXTERNAL_ONE_BYTE_STRING_TYPE));
        assert!(is_external_two_byte_string(UNCACHED_EXTERNAL_TWO_BYTE_STRING_TYPE));
        assert!(is_uncached_external_string(UNCACHED_EXTERNAL_TWO_BYTE_STRING_TYPE));
        assert!(!is_uncached_external_string(EXTERNAL_TWO_BYTE_STRING_TYPE));
        assert!(is_cons_string(CONS_TWO_BYTE_STRING_TYPE));
        assert!(is_sliced_string(SLICED_ONE_BYTE_STRING_TYPE));
        assert!(is_thin_string(THIN_TWO_BYTE_STRING_TYPE));
        assert!(is_one_byte_string(SEQ_ONE_BYTE_STRING_TYPE));
        assert!(is_two_byte_string(SEQ_TWO_BYTE_STRING_TYPE));
        assert!(is_internalized_string(INTERNALIZED_ONE_BYTE_STRING_TYPE));
        assert!(!is_internalized_string(SEQ_ONE_BYTE_STRING_TYPE));
        assert!(is_shared_string(SHARED_SEQ_TWO_BYTE_STRING_TYPE));
        assert!(!is_shared_string(SEQ_TWO_BYTE_STRING_TYPE));
        assert!(is_shared_string_with_table(INTERNALIZED_TWO_BYTE_STRING_TYPE, true));
        assert!(!is_shared_string_with_table(INTERNALIZED_TWO_BYTE_STRING_TYPE, false));
        assert!(is_shortcut_candidate(CONS_TWO_BYTE_STRING_TYPE as u32));
        assert!(!is_shortcut_candidate(SEQ_TWO_BYTE_STRING_TYPE as u32));
        assert!(in_instance_range(10, 5, 20));
        assert!(!in_instance_range(4, 5, 20));
    }

    /// Проверяет предикаты косвенности строки (cons/sliced/thin).
    #[test]
    fn indirect_predicates() {
        for instance_type in [
            CONS_TWO_BYTE_STRING_TYPE,
            SLICED_ONE_BYTE_STRING_TYPE,
            THIN_TWO_BYTE_STRING_TYPE,
        ] {
            assert!(is_indirect_string(instance_type), "тип {instance_type}");
            assert!(!is_direct_string(instance_type), "тип {instance_type}");
        }
        for instance_type in [
            SEQ_ONE_BYTE_STRING_TYPE,
            EXTERNAL_TWO_BYTE_STRING_TYPE,
            INTERNALIZED_ONE_BYTE_STRING_TYPE,
        ] {
            assert!(!is_indirect_string(instance_type), "тип {instance_type}");
            assert!(is_direct_string(instance_type), "тип {instance_type}");
        }
    }

    /// Проверяет таблицы unique instance type maps из заголовка эталона.
    #[test]
    fn unique_map_tables() {
        assert!(UNIQUE_LEAF_INSTANCE_TYPE_MAPS.contains(&("CellMap", "cell_map", "Cell")));
        assert!(UNIQUE_LEAF_INSTANCE_TYPE_MAPS.contains(&("Tuple2Map", "tuple2_map", "Tuple2")));
        assert!(UNIQUE_INSTANCE_TYPE_MAPS.contains(&("HeapNumberMap", "heap_number_map", "HeapNumber")));
        assert!(UNIQUE_INSTANCE_TYPE_MAPS.len() > UNIQUE_LEAF_INSTANCE_TYPE_MAPS.len());
        assert_eq!(UNIQUE_INSTANCE_TYPE_MAPS[0], UNIQUE_LEAF_INSTANCE_TYPE_MAPS[0]);
    }
}
