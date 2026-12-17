//! `wasm::WasmModule` (`wasm-module.h`) эталона R0: агрегат модуля.
//!
//! Вход: поля декодированного модуля.
//! Выход: доступ к типам, сигнатурам, каноническим индексам, функциям и
//! приоритетам.
//! Зависимости: все сущности wasm-слоя порта.
//! Побочные эффекты: AddTypeForTesting меняет таблицу типов.
//! Смоделировано подмножество полей (сущности, счётчики, сегменты,
//! приоритеты, отладочные символы, build id); хранилище сигнатур,
//! мьютексы и типовой фидбек остаются слою кучи. canonical_type
//! сводится к canonical_type_id.
//! Безопасности: unsafe нет.


use std::collections::BTreeMap;

use super::wasm_function_signature::FunctionSignature;
use super::wasm_memory::WasmMemory;
use super::wasm_module_entities::{
    WasmExport, WasmFunction, WasmGlobal, WasmImport, WasmTable, WasmTag,
};
use super::wasm_module_helpers::{CompilationPriority, WasmDebugSymbols};
use super::wasm_module_primitives::{CanonicalTypeIndex, ModuleTypeIndex, WireBytesRef};
use super::wasm_segments::{WasmDataSegment, WasmElemSegment, WasmStringRefLiteral};
use super::wasm_lazily_generated_names::LazilyGeneratedNames;
use super::wasm_signature_storage::WasmModuleSignatureStorage;
use super::wasm_type_feedback_storage::TypeFeedbackStorage;
use super::wasm_type_definition::{TypeDefinition, TypeDefinitionKind};
use super::wasm_value_type::{
    SharedFlag, ValueType, K_IS_SHARED_MASK, K_PAYLOAD_MASK, K_PAYLOAD_SHIFT,
    K_REF_TYPE_KIND_SHIFT, K_TYPE_KIND_MASK,
};

/// Статическое представление модуля (WasmModule эталона): смоделированное
/// подмножество полей и чистые методы доступа.
#[derive(Debug, Clone, PartialEq)]
pub struct WasmModule {
    /// Индекс стартовой функции (−1, если нет).
    pub start_function_index: i32,
    /// Размер буфера нетэгированных глобальных.
    pub untagged_globals_buffer_size: u32,
    /// Размер буфера тегированных глобальных.
    pub tagged_globals_buffer_size: u32,
    /// Число импортированных глобальных.
    pub num_imported_globals: u32,
    /// Число импортированных изменяемых глобальных.
    pub num_imported_mutable_globals: u32,
    /// Число импортированных функций.
    pub num_imported_functions: u32,
    /// Число импортированных таблиц.
    pub num_imported_tables: u32,
    /// Число импортированных тегов.
    pub num_imported_tags: u32,
    /// Число объявленных функций (без импортированных).
    pub num_declared_functions: u32,
    /// Число экспортированных функций.
    pub num_exported_functions: u32,
    /// Число объявленных сегментов данных.
    pub num_declared_data_segments: u32,
    /// Позиция секции кода.
    pub code: WireBytesRef,
    /// Имя модуля.
    pub name: WireBytesRef,
    /// Позиция секции имён.
    pub name_section: WireBytesRef,
    /// Есть ли wasm-gc типы.
    pub is_wasm_gc: bool,
    /// Есть ли shared-элементы кроме памяти.
    pub has_shared_part: bool,
    /// Определения типов по индексу.
    pub types: Vec<TypeDefinition>,
    /// Канонические индексы типов.
    pub isorecursive_canonical_type_ids: Vec<CanonicalTypeIndex>,
    /// Функции.
    pub functions: Vec<WasmFunction>,
    /// Глобальные переменные.
    pub globals: Vec<WasmGlobal>,
    /// Сегменты данных.
    pub data_segments: Vec<WasmDataSegment>,
    /// Таблицы.
    pub tables: Vec<WasmTable>,
    /// Памяти.
    pub memories: Vec<WasmMemory>,
    /// Импорты.
    pub import_table: Vec<WasmImport>,
    /// Экспорты.
    pub export_table: Vec<WasmExport>,
    /// Теги.
    pub tags: Vec<WasmTag>,
    /// Литералы stringref.
    pub stringref_literals: Vec<WasmStringRefLiteral>,
    /// Сегменты элементов.
    pub elem_segments: Vec<WasmElemSegment>,
    /// Приоритеты компиляции по индексу функции.
    pub compilation_priorities: BTreeMap<u32, CompilationPriority>,
    /// Отладочные символы по видам.
    pub debug_symbols: [WasmDebugSymbols; WasmDebugSymbols::K_NUM_TYPES as usize],
    /// Build id.
    pub build_id: WireBytesRef,
    /// Хранилище сигнатур модуля (mutable в эталоне; мьютекс остаётся
    /// вызывающему слою).
    pub signature_storage: WasmModuleSignatureStorage,
    /// Обратная связь типов функций (под мьютексом в эталоне).
    pub type_feedback: TypeFeedbackStorage,
    /// Лениво сгенерированные имена функций.
    pub lazily_generated_names: LazilyGeneratedNames,
    /// Функции, помеченные для tierup (под мьютексом подсказок в эталоне).
    pub marked_for_tierup: std::collections::HashSet<u32>,
    /// Отображение слотов обратной связи на смещения wire-байтов.
    pub feedback_slots_to_wire_byte_offsets: std::collections::HashMap<u32, Vec<u32>>,
}

impl Default for WasmModule {
    /// Пустой модуль.
    fn default() -> Self {
        Self::new()
    }
}

impl WasmModule {
    /// Пустой модуль с start_function_index = −1.
    pub fn new() -> Self {
        Self {
            start_function_index: -1,
            untagged_globals_buffer_size: 0,
            tagged_globals_buffer_size: 0,
            num_imported_globals: 0,
            num_imported_mutable_globals: 0,
            num_imported_functions: 0,
            num_imported_tables: 0,
            num_imported_tags: 0,
            num_declared_functions: 0,
            num_exported_functions: 0,
            num_declared_data_segments: 0,
            code: WireBytesRef::empty(),
            name: WireBytesRef::empty(),
            name_section: WireBytesRef::empty(),
            is_wasm_gc: false,
            has_shared_part: false,
            types: Vec::new(),
            isorecursive_canonical_type_ids: Vec::new(),
            functions: Vec::new(),
            globals: Vec::new(),
            data_segments: Vec::new(),
            tables: Vec::new(),
            memories: Vec::new(),
            import_table: Vec::new(),
            export_table: Vec::new(),
            tags: Vec::new(),
            stringref_literals: Vec::new(),
            elem_segments: Vec::new(),
            compilation_priorities: BTreeMap::new(),
            debug_symbols: [WasmDebugSymbols::default(); WasmDebugSymbols::K_NUM_TYPES as usize],
            build_id: WireBytesRef::empty(),
            signature_storage: WasmModuleSignatureStorage::new(
                4 * (std::mem::size_of::<FunctionSignature>() + 4),
            ),
            type_feedback: TypeFeedbackStorage::default(),
            lazily_generated_names: LazilyGeneratedNames::new(),
            marked_for_tierup: std::collections::HashSet::new(),
            feedback_slots_to_wire_byte_offsets: std::collections::HashMap::new(),
        }
    }

    /// Добавляет тип для тестов (AddTypeForTesting): глубина подтипизации
    /// от надтипа и недействительный канонический индекс.
    pub fn add_type_for_testing(&mut self, mut type_definition: TypeDefinition) {
        self.types.push(type_definition.clone());
        if type_definition.supertype.valid() {
            assert!(!self.types.is_empty(), "AddTypeForTesting: типы не пусты");
            assert!(
                (type_definition.supertype.index() as usize) < self.types.len() - 1,
                "AddTypeForTesting: надтип уже добавлен"
            );
            let depth = self.types[type_definition.supertype.index() as usize].subtyping_depth + 1;
            type_definition.subtyping_depth = depth;
            let last = self.types.len() - 1;
            self.types[last] = type_definition;
        }
        self.isorecursive_canonical_type_ids
            .push(CanonicalTypeIndex::invalid());
    }

    /// Есть ли тип с таким индексом (has_type).
    pub fn has_type(&self, index: ModuleTypeIndex) -> bool {
        (index.index() as usize) < self.types.len()
    }

    /// Определение типа по индексу (type; DCHECK границ как assert).
    pub fn type_of(&self, index: ModuleTypeIndex) -> &TypeDefinition {
        assert!(self.has_type(index), "WasmModule: тип в пределах");
        &self.types[index.index() as usize]
    }

    /// Heap-тип по индексу модуля (heap_type эталона).
    pub fn heap_type(&self, index: ModuleTypeIndex) -> ValueType {
        let definition = self.type_of(index);
        let shared = if matches!(definition.is_shared, SharedFlag::Shared) {
            K_IS_SHARED_MASK
        } else {
            0
        };
        let kind = definition.kind() as u32;
        ValueType::from_bits(
            K_TYPE_KIND_MASK | shared | (kind << K_REF_TYPE_KIND_SHIFT) | (index.index() << K_PAYLOAD_SHIFT),
        )
    }

    /// Канонический индекс типа (canonical_type_id).
    pub fn canonical_type_id(&self, index: ModuleTypeIndex) -> CanonicalTypeIndex {
        assert_eq!(
            self.isorecursive_canonical_type_ids.len(),
            self.types.len(),
            "WasmModule: канонические индексы по числу типов"
        );
        assert!(
            (index.index() as usize) < self.types.len(),
            "WasmModule: индекс в пределах"
        );
        self.isorecursive_canonical_type_ids[index.index() as usize]
    }

    /// Есть ли функциональная сигнатура (has_signature).
    pub fn has_signature(&self, index: ModuleTypeIndex) -> bool {
        (index.index() as usize) < self.types.len()
            && matches!(self.types[index.index() as usize].kind(), TypeDefinitionKind::Function)
    }

    /// Сигнатура по индексу (signature; DCHECK has_signature).
    pub fn signature(&self, index: ModuleTypeIndex) -> Option<&FunctionSignature> {
        assert!(self.has_signature(index), "WasmModule: сигнатура по индексу");
        self.types[index.index() as usize].as_function_sig()
    }

    /// Есть ли тип продолжения (has_cont_type).
    pub fn has_cont_type(&self, index: ModuleTypeIndex) -> bool {
        (index.index() as usize) < self.types.len()
            && matches!(self.types[index.index() as usize].kind(), TypeDefinitionKind::Cont)
    }

    /// Тип продолжения по индексу (cont_type; DCHECK has_cont_type).
    pub fn cont_type(&self, index: ModuleTypeIndex) -> Option<ModuleTypeIndex> {
        assert!(self.has_cont_type(index), "WasmModule: cont-тип по индексу");
        self.types[index.index() as usize].as_cont_type()
    }

    /// Есть ли структурный тип (has_struct).
    pub fn has_struct(&self, index: ModuleTypeIndex) -> bool {
        (index.index() as usize) < self.types.len()
            && matches!(self.types[index.index() as usize].kind(), TypeDefinitionKind::Struct)
    }

    /// Структурный тип по индексу (struct_type).
    pub fn struct_type(&self, index: ModuleTypeIndex) -> Option<ModuleTypeIndex> {
        assert!(self.has_struct(index), "WasmModule: struct-тип по индексу");
        self.types[index.index() as usize].as_struct_type()
    }

    /// Есть ли массивный тип (has_array).
    pub fn has_array(&self, index: ModuleTypeIndex) -> bool {
        (index.index() as usize) < self.types.len()
            && matches!(self.types[index.index() as usize].kind(), TypeDefinitionKind::Array)
    }

    /// Массивный тип по индексу (array_type).
    pub fn array_type(&self, index: ModuleTypeIndex) -> Option<ModuleTypeIndex> {
        assert!(self.has_array(index), "WasmModule: array-тип по индексу");
        self.types[index.index() as usize].as_array_type()
    }

    /// Надтип по индексу (supertype; индекс обязан быть в пределах).
    pub fn supertype(&self, index: ModuleTypeIndex) -> ModuleTypeIndex {
        assert!(
            (index.index() as usize) < self.types.len(),
            "WasmModule: индекс в пределах"
        );
        self.types[index.index() as usize].supertype
    }

    /// Канонический id сигнатуры (canonical_sig_id; DCHECK сигнатуры).
    pub fn canonical_sig_id(&self, index: ModuleTypeIndex) -> CanonicalTypeIndex {
        assert!(self.has_signature(index), "WasmModule: сигнатура по индексу");
        self.canonical_type_id(index)
    }

    /// Канонизирует тип значения (canonical_type): неиндексированные
    /// остаются, у индексированных payload заменяется каноническим индексом.
    pub fn canonical_type(&self, type_of: ValueType) -> ValueType {
        if !type_of.has_index() {
            return type_of;
        }
        let canonical = self.canonical_type_id(ModuleTypeIndex::from_index(type_of.payload()));
        ValueType::from_bits(
            (type_of.bits() & !K_PAYLOAD_MASK) | (canonical.index() << K_PAYLOAD_SHIFT),
        )
    }

    /// Максимальный канонический индекс типа (недействительный для пустого).
    pub fn max_canonical_type_index(&self) -> CanonicalTypeIndex {
        self.isorecursive_canonical_type_ids
            .iter()
            .max()
            .copied()
            .unwrap_or_else(CanonicalTypeIndex::invalid)
    }

    /// Оценка текущего потребления памяти (EstimateCurrentMemoryConsumption
    /// эталона): EstimateStoredSize, зарезервированное хранилище сигнатур,
    /// обратная связь типов, известные импорты, ленивые имена, tierup-множество
    /// и карта слотов. Мьютексы эталона остаются вызывающему.
    pub fn estimate_current_memory_consumption_of(&self, aggregate_size: usize) -> usize {
        let mut result = self.estimate_stored_size_of(aggregate_size);
        result += self.signature_storage.total_reserved_size();
        result += self.type_feedback.estimate_current_memory_consumption_of();
        result += self.num_imported_functions as usize
            * std::mem::size_of::<super::wasm_well_known_imports::WellKnownImport>();
        result += self.lazily_generated_names.estimate_current_memory_consumption_of();
        result += super::wasm_std_object_sizes::hash_set_content_size_of(&self.marked_for_tierup);
        result += super::wasm_std_object_sizes::hash_map_content_size_of(
            &self.feedback_slots_to_wire_byte_offsets,
        );
        result
    }

    /// Оценка памяти модуля (EstimateStoredSize эталона): размер агрегата
    /// (параметр, так как размеры структур порта отличаются) плюс содержимое
    /// смоделированных векторов и карты приоритетов. Поля branch_hints,
    /// instruction_frequencies, call_targets и inst_traces не смоделированы.
    pub fn estimate_stored_size_of(&self, aggregate_size: usize) -> usize {
        aggregate_size
            + super::wasm_std_object_sizes::vector_content_size_of(&self.types)
            + super::wasm_std_object_sizes::vector_content_size_of(
                &self.isorecursive_canonical_type_ids,
            )
            + super::wasm_std_object_sizes::vector_content_size_of(&self.functions)
            + super::wasm_std_object_sizes::vector_content_size_of(&self.globals)
            + super::wasm_std_object_sizes::vector_content_size_of(&self.data_segments)
            + super::wasm_std_object_sizes::vector_content_size_of(&self.tables)
            + super::wasm_std_object_sizes::vector_content_size_of(&self.memories)
            + super::wasm_std_object_sizes::vector_content_size_of(&self.import_table)
            + super::wasm_std_object_sizes::vector_content_size_of(&self.export_table)
            + super::wasm_std_object_sizes::vector_content_size_of(&self.tags)
            + super::wasm_std_object_sizes::vector_content_size_of(&self.stringref_literals)
            + super::wasm_std_object_sizes::vector_content_size_of(&self.elem_segments)
            + super::wasm_std_object_sizes::map_content_size_of(&self.compilation_priorities)
    }

    /// Хранилище сигнатур модуля.
    pub fn signature_storage(&self) -> &WasmModuleSignatureStorage {
        &self.signature_storage
    }

    /// Изменяемое хранилище сигнатур модуля.
    pub fn signature_storage_mut(&mut self) -> &mut WasmModuleSignatureStorage {
        &mut self.signature_storage
    }

    /// Объявленные (не импортированные) функции (declared_functions).
    pub fn declared_functions(&self) -> &[WasmFunction] {
        &self.functions[self.num_imported_functions as usize..]
    }

    /// Приоритет компиляции функции (GetCompilationPriority).
    pub fn get_compilation_priority(&self, function_index: u32) -> Option<CompilationPriority> {
        self.compilation_priorities.get(&function_index).copied()
    }
}

#[cfg(test)]
mod tests {
    use super::super::wasm_function_signature::FunctionSignature;
    use super::super::wasm_module::*;
    use super::super::wasm_module_entities::WasmFunction;
    use super::super::wasm_module_helpers::CompilationPriority;
    use super::super::wasm_module_primitives::{
        CanonicalTypeIndex, ModuleTypeIndex, K_NO_SUPER_TYPE,
    };
    use super::super::wasm_type_definition::{TypeDefinition, TypeDefinitionKind};
    use super::super::wasm_value_type::{NumericKind, RefTypeKind, SharedFlag, ValueType};

    /// Модуль с одной сигнатурой и её доступами.
    #[test]
    fn types_and_signatures() {
        let mut module = WasmModule::new();
        assert_eq!(module.start_function_index, -1);
        assert!(!module.has_type(ModuleTypeIndex::from_index(0)));
        let signature = FunctionSignature::new(1, 0, vec![ValueType::primitive(NumericKind::K_I32)]);
        module.add_type_for_testing(TypeDefinition::function(
            signature.clone(),
            K_NO_SUPER_TYPE,
            false,
            SharedFlag::Unshared,
        ));
        let index = ModuleTypeIndex::from_index(0);
        assert!(module.has_type(index));
        assert!(module.has_signature(index));
        assert_eq!(module.signature(index), Some(&signature));
        assert!(!module.has_struct(index));
        assert_eq!(module.supertype(index), K_NO_SUPER_TYPE);
        // Canonical id добавлен недействительным.
        assert_eq!(module.canonical_type_id(index), CanonicalTypeIndex::invalid());
        assert_eq!(module.max_canonical_type_index(), CanonicalTypeIndex::invalid());
        assert_eq!(module.type_of(index).kind(), TypeDefinitionKind::Function);
        // heap_type: индексированная ссылка с видом функции.
        let heap_type = module.heap_type(index);
        assert!(heap_type.has_index());
        assert_eq!(heap_type.ref_type_kind(), RefTypeKind::Function);
    }

    /// Модуль с типами struct/array/cont.
    #[test]
    fn struct_array_cont() {
        let mut module = WasmModule::new();
        module.add_type_for_testing(TypeDefinition::struct_type(ModuleTypeIndex::from_index(3)));
        module.add_type_for_testing(TypeDefinition::array_type(ModuleTypeIndex::from_index(4)));
        module.add_type_for_testing(TypeDefinition::cont_type(ModuleTypeIndex::from_index(5)));
        assert!(module.has_struct(ModuleTypeIndex::from_index(0)));
        assert_eq!(
            module.struct_type(ModuleTypeIndex::from_index(0)),
            Some(ModuleTypeIndex::from_index(3))
        );
        assert!(module.has_array(ModuleTypeIndex::from_index(1)));
        assert!(module.has_cont_type(ModuleTypeIndex::from_index(2)));
        assert_eq!(
            module.cont_type(ModuleTypeIndex::from_index(2)),
            Some(ModuleTypeIndex::from_index(5))
        );
    }

    /// Проверяет глубину подтипизации при добавлении типа.
    #[test]
    fn subtyping_depth() {
        let mut module = WasmModule::new();
        module.add_type_for_testing(TypeDefinition::function(
            FunctionSignature::new(0, 0, vec![]),
            K_NO_SUPER_TYPE,
            false,
            SharedFlag::Unshared,
        ));
        module.add_type_for_testing(TypeDefinition::function(
            FunctionSignature::new(0, 0, vec![]),
            ModuleTypeIndex::from_index(0),
            false,
            SharedFlag::Unshared,
        ));
        assert_eq!(
            module.type_of(ModuleTypeIndex::from_index(1)).subtyping_depth,
            1
        );
    }

    /// DCHECK: struct_type только для структурного типа.
    #[test]
    #[should_panic]
    fn struct_type_on_function_panics() {
        let mut module = WasmModule::new();
        module.add_type_for_testing(TypeDefinition::function(
            FunctionSignature::new(0, 0, vec![]),
            K_NO_SUPER_TYPE,
            false,
            SharedFlag::Unshared,
        ));
        let _ = module.struct_type(ModuleTypeIndex::from_index(0));
    }

    /// Проверяет границу типа.
    #[test]
    #[should_panic]
    fn type_out_of_bounds_panics() {
        let module = WasmModule::new();
        let _ = module.type_of(ModuleTypeIndex::from_index(0));
    }

    /// Оценка текущей памяти: хранилище сигнатур, импорты и tierup-множество
    /// добавляются к базовой.
    #[test]
    fn estimate_current_memory() {
        let mut module = WasmModule::new();
        let base = module.estimate_current_memory_consumption_of(100);
        assert_eq!(base, 100);
        let handle = module.signature_storage_mut().allocate(8, 8);
        assert_eq!(handle.length(), 8);
        let with_storage = module.estimate_current_memory_consumption_of(100);
        assert!(with_storage > base);
        module.num_imported_functions = 2;
        let with_imports = module.estimate_current_memory_consumption_of(100);
        assert_eq!(
            with_imports,
            with_storage
                + 2 * std::mem::size_of::<super::super::wasm_well_known_imports::WellKnownImport>()
        );
        module.marked_for_tierup.insert(1);
        assert!(module.estimate_current_memory_consumption_of(100) > with_imports);
    }

    /// Оценка памяти: размер агрегата плюс ёмкости векторов и карты.
    #[test]
    fn estimate_stored_size() {
        let mut module = WasmModule::new();
        assert_eq!(module.estimate_stored_size_of(100), 100);
        module.functions = Vec::with_capacity(2);
        module.functions.push(WasmFunction::default_fields());
        let functions_size = 2 * std::mem::size_of::<WasmFunction>();
        assert_eq!(module.estimate_stored_size_of(100), 100 + functions_size);
        module.compilation_priorities.insert(
            1,
            CompilationPriority {
                compilation_priority: 1,
                optimization_priority: 2,
            },
        );
        let map_size = std::mem::size_of::<u32>()
            + std::mem::size_of::<CompilationPriority>()
            + 2 * std::mem::size_of::<usize>();
        assert_eq!(
            module.estimate_stored_size_of(100),
            100 + functions_size + map_size
        );
    }

    /// Хранилище сигнатур модуля: пусто, выделение и устойчивый адрес.
    #[test]
    fn signature_storage() {
        let mut module = WasmModule::new();
        assert_eq!(module.signature_storage().chunk_count(), 0);
        let handle = module.signature_storage_mut().allocate(8, 8);
        assert_eq!(module.signature_storage().chunk_count(), 1);
        assert_eq!(module.signature_storage().get(handle).len(), 8);
        assert_eq!(module.signature_storage().address_of(handle) % 8, 0);
        assert!(
            module.signature_storage().total_reserved_size()
                >= 4 * (std::mem::size_of::<FunctionSignature>() + 4)
        );
    }

    /// Канонизация значения: неиндексированный тип не меняется,
    /// индексированный получает канонический индекс при сохранении прочих битов.
    #[test]
    fn canonical_type_of_value() {
        use super::super::wasm_value_type::{K_IS_EXACT_MASK, K_PAYLOAD_MASK};
        let mut module = WasmModule::new();
        module.add_type_for_testing(TypeDefinition::struct_type(ModuleTypeIndex::from_index(0)));
        module.isorecursive_canonical_type_ids[0] = CanonicalTypeIndex::from_index(9);
        let numeric = ValueType::primitive(NumericKind::K_I32);
        assert_eq!(module.canonical_type(numeric), numeric);
        let indexed = ValueType::from_bits(
            super::super::wasm_value_type::K_TYPE_KIND_MASK | K_IS_EXACT_MASK,
        );
        let canonical = module.canonical_type(indexed);
        assert_eq!(canonical.payload(), 9);
        assert!(canonical.is_exact());
        assert_eq!(canonical.bits() & !K_PAYLOAD_MASK, indexed.bits() & !K_PAYLOAD_MASK);
    }

    /// Канонический id сигнатуры совпадает с индексом в таблице.
    #[test]
    fn canonical_sig_id() {
        let mut module = WasmModule::new();
        module.add_type_for_testing(TypeDefinition::function(
            FunctionSignature::new(0, 0, vec![]),
            K_NO_SUPER_TYPE,
            false,
            SharedFlag::Unshared,
        ));
        module.isorecursive_canonical_type_ids[0] = CanonicalTypeIndex::from_index(3);
        assert_eq!(
            module.canonical_sig_id(ModuleTypeIndex::from_index(0)),
            CanonicalTypeIndex::from_index(3)
        );
        assert_eq!(module.max_canonical_type_index(), CanonicalTypeIndex::from_index(3));
    }

    /// Проверяет объявленные функции и приоритеты компиляции.
    #[test]
    fn functions_and_priorities() {
        let mut module = WasmModule::new();
        module.num_imported_functions = 1;
        module.functions = vec![WasmFunction::default_fields(), WasmFunction::default_fields()];
        assert_eq!(module.declared_functions().len(), 1);
        let priority = CompilationPriority {
            compilation_priority: 3,
            optimization_priority: 1,
        };
        module.compilation_priorities.insert(2, priority);
        assert_eq!(module.get_compilation_priority(2), Some(priority));
        assert_eq!(module.get_compilation_priority(1), None);
    }
}
