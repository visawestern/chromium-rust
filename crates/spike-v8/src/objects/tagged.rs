//! Порт `v8/src/objects/tagged.h` и ядра `tagged-impl.h` эталона R0:
//! тегированные значения без сжатия указателей на 64-битной цели.
//!
//! Схема тегов (`v8/include/v8-internal.h` эталона): Smi — младший бит 0,
//! сильный heap object — младшие биты `01`, слабый — `11`, null — адрес 0,
//! который одновременно является Smi-нулём (особенность оригинала).
use std::marker::PhantomData;
use super::tagged_field::FieldTypeKind;
/// Адрес в смысле `typedef uintptr_t Address` эталона.
pub type Address = usize;
/// Нулевой адрес (`kNullAddress` эталона).
pub const K_NULL_ADDRESS: Address = 0;
/// Тег Smi (`kSmiTag`): значение 0.
pub const K_SMI_TAG: Address = 0;
/// Ширина тега Smi в битах (`kSmiTagSize`).
pub const K_SMI_TAG_SIZE: u32 = 1;
/// Маска тега Smi (`kSmiTagMask`).
pub const K_SMI_TAG_MASK: Address = 0b1;
/// Тег heap object (`kHeapObjectTag`).
pub const K_HEAP_OBJECT_TAG: Address = 0b01;
/// Тег слабого heap object (`kWeakHeapObjectTag`).
pub const K_WEAK_HEAP_OBJECT_TAG: Address = 0b11;
/// Ширина тега heap object в битах (`kHeapObjectTagSize`).
pub const K_HEAP_OBJECT_TAG_SIZE: u32 = 2;
/// Маска тега heap object (`kHeapObjectTagMask`).
pub const K_HEAP_OBJECT_TAG_MASK: Address = 0b11;
/// Бит различия сильной и слабой ссылок (`kHeapObjectReferenceTagMask`).
pub const K_HEAP_OBJECT_REFERENCE_TAG_MASK: Address = 0b10;
/// Тег forwarding-указателя в заголовке объекта (`kForwardingTag`).
pub const K_FORWARDING_TAG: Address = 0;
/// Ширина forwarding-тега (`kForwardingTagSize`).
pub const K_FORWARDING_TAG_SIZE: u32 = 2;
/// Маска forwarding-тега (`kForwardingTagMask` в эталоне).
pub const K_FORWARDING_TAG_MASK: Address = 0b11;
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)] #[doc = "Маркёр типа Object: ещё неизвестно, Smi это или heap object."] pub struct Object; #[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)] #[doc = "Маркёр типа HeapObject: значение обязано быть heap object или null."] pub struct HeapObject; #[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)] #[doc = "Маркёр типа Map: метаописание объектов кучи (класс — отдельный слой)."] pub struct Map; #[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)] #[doc = "Маркёр типа Smi: немедленное малое целое."] pub struct Smi; #[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)] #[doc = "Маркёр типа MaybeObject: значение может быть Smi или (weak) heap object."] pub struct MaybeObject; #[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)] #[doc = "Маркёр типа TaggedIndex: целое со сдвигом тега Smi (см. tagged_index)."] pub struct TaggedIndex; #[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)] #[doc = "Маркёр типа JSPrototype: прототип объектов (класс — отдельный слой)."] pub struct JSPrototype; #[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)] #[doc = "Маркёр типа DescriptorArray: массив дескрипторов карты (класс — отдельный слой)."] pub struct DescriptorArray;
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)] #[doc = "Маркёр типа DependentCode: зависимый код карты (класс — отдельный слой)."] pub struct DependentCode; #[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)] #[doc = "Маркёр типа Cell: ячейка контекста (класс — отдельный слой)."] pub struct Cell; #[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)] #[doc = "Маркёр типа TransitionArray: массив переходов карты (класс — отдельный слой)."] pub struct TransitionArray; #[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)] #[doc = "Маркёр типа PrototypeInfo: метаданные прототипа (класс — отдельный слой)."] pub struct PrototypeInfo;
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)] #[doc = "Маркёр типа PrototypeSharedClosureInfo: общее замыкание прототипа (класс — отдельный слой)."] pub struct PrototypeSharedClosureInfo; #[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)] #[doc = "Маркёр объединения prototype_validity_cell (UnionOf<Smi, Cell> в эталоне)."] pub struct PrototypeValidityCell; #[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)] #[doc = "Маркёр объединения transitions_or_prototype_info оригинала (Smi, MaybeWeak<Map>, TransitionArray, PrototypeInfo, PrototypeSharedClosureInfo)."] pub struct TransitionsOrPrototypeInfo; #[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)] #[doc = "Маркёр типа FixedArrayBase: абстрактная база фиксированных массивов (класс — отдельный слой)."] pub struct FixedArrayBase;
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)] #[doc = "Маркёр типа FixedArray: массив тегированных элементов Object (класс — отдельный слой)."] pub struct FixedArray; #[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)] #[doc = "Маркёр типа FixedArrayExact: точный FixedArray без канонизации (класс — отдельный слой)."] pub struct FixedArrayExact;
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)] #[doc = "Маркёр типа EmptyFixedArray: пустой FixedArray корней (корневой объект — слой корней)."] pub struct EmptyFixedArray; #[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)] #[doc = "Маркёр типа FixedDoubleArray: массив double (класс — отдельный слой)."] pub struct FixedDoubleArray;
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)] #[doc = "Маркёр типа ByteArray: массив байтов без сканирования GC (класс — отдельный слой)."] pub struct ByteArray; #[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)] #[doc = "Маркёр типа Name: имя с полем хеша (класс — отдельный слой)."] pub struct Name;
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)] #[doc = "Маркёр типа String: строковое значение с длиной (класс — отдельный слой)."] pub struct String; #[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)] #[doc = "Маркёр типа SeqString: последовательная строка (класс — отдельный слой)."] pub struct SeqString;
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)] #[doc = "Маркёр типа SeqOneByteString: плоская однобайтовая строка (класс — отдельный слой)."] pub struct SeqOneByteString;
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)] #[doc = "Маркёр типа SeqTwoByteString: плоская двухбайтовая строка (класс — отдельный слой)."] pub struct SeqTwoByteString;
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)] #[doc = "Маркёр типа ConsString: склеенная строка из двух частей (класс — отдельный слой)."] pub struct ConsString;
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)] #[doc = "Маркёр типа InternalizedString: интернализованная строка (класс — отдельный слой)."] pub struct InternalizedString;
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)] #[doc = "Маркёр типа ThinString: ссылка на фактическую строку (класс — отдельный слой)."] pub struct ThinString;
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)] #[doc = "Маркёр типа SlicedString: подстрока последовательной строки (класс — отдельный слой)."] pub struct SlicedString;
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)] #[doc = "Маркёр типа HeapNumber: число в куче (класс — отдельный слой)."] pub struct HeapNumber;
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)] #[doc = "Маркёр объединения Number (Union<Smi, HeapNumber> в эталоне)."] pub struct Number;
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)] #[doc = "Маркёр типа Oddball: примитивный объект с kind (класс — отдельный слой)."] pub struct Oddball;
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)] #[doc = "Маркёр типа Null: oddball-значение null (класс — отдельный слой)."] pub struct Null;
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)] #[doc = "Маркёр типа Undefined: oddball-значение undefined (класс — отдельный слой)."] pub struct Undefined;
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)] #[doc = "Маркёр типа Boolean: oddball-булево значение (класс — отдельный слой)."] pub struct Boolean;
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)] #[doc = "Маркёр типа True: oddball-истина (класс — отдельный слой)."] pub struct True;
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)] #[doc = "Маркёр типа False: oddball-ложь (класс — отдельный слой)."] pub struct False;
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)] #[doc = "Маркёр типа PropertyCell: ячейка глобального свойства (класс — отдельный слой)."] pub struct PropertyCell;
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)] #[doc = "Маркёр типа EnumCache: пара кэша перечисления (класс — отдельный слой)."] pub struct EnumCache;
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)] #[doc = "Маркёр типа AccessorInfo: API-аксессор с колбэками (класс — отдельный слой)."] pub struct AccessorInfo;
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)] #[doc = "Маркёр типа AccessorPair: пара getter/setter (класс — отдельный слой)."] pub struct AccessorPair;
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)] #[doc = "Маркёр типа WeakArrayList: слабый растущий список (класс — отдельный слой)."] pub struct WeakArrayList;
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)] #[doc = "Маркёр типа LoadHandler: обработчик загрузки несуществующих свойств (класс — отдельный слой)."] pub struct LoadHandler;
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)] #[doc = "Маркёр типа ObjectBoilerplateDescription: описание литерального объекта (класс — отдельный слой)."] pub struct ObjectBoilerplateDescription;
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)] #[doc = "Маркёр типа ArrayBoilerplateDescription: описание литерального массива (класс — отдельный слой)."] pub struct ArrayBoilerplateDescription;
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)] #[doc = "Маркёр типа RegExpBoilerplateDescription: описание литерала регулярки (класс — отдельный слой)."] pub struct RegExpBoilerplateDescription;
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)] #[doc = "Маркёр типа ClassBoilerplate: шаблон класса литерала (класс — отдельный слой)."] pub struct ClassBoilerplate;
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)] #[doc = "Маркёр объединения WeakArrayListOrZero (UnionOf<WeakArrayList, Zero> в эталоне)."] pub struct WeakArrayListOrZero;
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)] #[doc = "Маркёр объединения FixedArrayOrZeroOrUndefined (UnionOf<FixedArray, Zero, Undefined> в эталоне)."] pub struct FixedArrayOrZeroOrUndefined;
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)] #[doc = "Маркёр объединения WeakArrayListOrUndefined (UnionOf<WeakArrayList, Undefined> в эталоне)."] pub struct WeakArrayListOrUndefined;
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)] #[doc = "Маркёр объединения PrototypeSharedClosureInfoOrUndefined (UnionOf<PrototypeSharedClosureInfo, Undefined> в эталоне)."] pub struct PrototypeSharedClosureInfoOrUndefined;
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)] #[doc = "Маркёр объединения LoadHandlerOrZero (UnionOf<LoadHandler, Zero> в эталоне)."] pub struct LoadHandlerOrZero;
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)] #[doc = "Маркёр типа WasmTypeInfo: метаданные канонического типа Wasm (класс — отдельный слой)."] pub struct WasmTypeInfo;
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)] #[doc = "Маркёр типа WasmNull: null-представитель Wasm GC типов (класс — отдельный слой)."] pub struct WasmNull;
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)] #[doc = "Маркёр типа WasmCapiFunctionData: данные C-API функции Wasm (класс — отдельный слой)."] pub struct WasmCapiFunctionData;
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)] #[doc = "Маркёр типа WasmSuspenderObject: объект подвески стека Wasm (класс — отдельный слой)."] pub struct WasmSuspenderObject;
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)] #[doc = "Маркёр типа WasmResumeData: данные возобновления стека Wasm (класс — отдельный слой)."] pub struct WasmResumeData;
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)] #[doc = "Маркёр типа WasmSuspendingObject: JS-обёртка приостанавливаемого вызова (класс — отдельный слой)."] pub struct WasmSuspendingObject;
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)] #[doc = "Маркёр типа WasmContinuationObject: токен продолжения стека Wasm (класс — отдельный слой)."] pub struct WasmContinuationObject;
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)] #[doc = "Маркёр типа WasmStackObject: объект стека Wasm (класс — отдельный слой)."] pub struct WasmStackObject;
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)] #[doc = "Маркёр типа WasmFastApiCallData: данные быстрого API-вызова Wasm (класс — отдельный слой)."] pub struct WasmFastApiCallData;
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)] #[doc = "Маркёр типа WasmStringViewIter: итератор строкового представления Wasm (класс — отдельный слой)."] pub struct WasmStringViewIter;
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)] #[doc = "Маркёр типа WasmMemoryObject: JS-представление Wasm-памяти (класс — отдельный слой)."] pub struct WasmMemoryObject;
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)] #[doc = "Маркёр типа WasmGlobalObject: JS-представление Wasm-глобала (класс — отдельный слой)."] pub struct WasmGlobalObject;
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)] #[doc = "Маркёр типа WasmInstanceObject: JS-представление экземпляра Wasm (класс — отдельный слой)."] pub struct WasmInstanceObject;
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)] #[doc = "Маркёр типа WasmTrustedInstanceData: доверенные данные экземпляра Wasm (класс — отдельный слой)."] pub struct WasmTrustedInstanceData;
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)] #[doc = "Маркёр типа WasmTagObject: JS-представление Wasm-тега исключений (класс — отдельный слой)."] pub struct WasmTagObject;
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)] #[doc = "Маркёр типа WasmExceptionTag: маркер тега исключения в Struct (класс — отдельный слой)."] pub struct WasmExceptionTag;
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)] #[doc = "Маркёр типа WasmStruct: GC-структура Wasm поверх JSReceiver (класс — отдельный слой)."] pub struct WasmStruct;
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)] #[doc = "Маркёр типа WasmArray: GC-массив Wasm поверх JSReceiver (класс — отдельный слой)."] pub struct WasmArray;
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)] #[doc = "Маркёр типа WasmCustomMap: кастомная карта Wasm-структуры поверх Map (класс — отдельный слой)."] pub struct WasmCustomMap;
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)] #[doc = "Маркёр типа WasmCustomMapWrapper: JS-обёртка кастомной карты Wasm (класс — отдельный слой)."] pub struct WasmCustomMapWrapper;
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)] #[doc = "Маркёр типа WasmDispatchTable: таблица диспетчеризации вызовов Wasm (класс — отдельный слой)."] pub struct WasmDispatchTable;
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)] #[doc = "Маркёр типа WasmInternalFunction: внутренняя функция Wasm (класс — отдельный слой)."] pub struct WasmInternalFunction;
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)] #[doc = "Маркёр типа WasmFuncRef: ссылка на внутреннюю функцию Wasm (класс — отдельный слой)."] pub struct WasmFuncRef;
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)] #[doc = "Маркёр типа WasmFunctionData: база данных Wasm-функций (класс — отдельный слой)."] pub struct WasmFunctionData;
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)] #[doc = "Маркёр типа WasmExportedFunctionData: данные экспортированной функции Wasm (класс — отдельный слой)."] pub struct WasmExportedFunctionData;
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)] #[doc = "Маркёр типа WasmImportData: данные импорта Wasm-функции (класс — отдельный слой)."] pub struct WasmImportData;
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)] #[doc = "Маркёр типа WasmModuleObject: JS-представление Wasm-модуля (класс — отдельный слой)."] pub struct WasmModuleObject;
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)] #[doc = "Маркёр типа WasmTableObject: JS-представление Wasm-таблицы (класс — отдельный слой)."] pub struct WasmTableObject;
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)] #[doc = "Маркёр типа Struct: абстрактная база структурных объектов (класс — отдельный слой)."] pub struct Struct;
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)] #[doc = "Маркёр типа Tuple2: пара значений (класс — отдельный слой)."] pub struct Tuple2;
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)] #[doc = "Маркёр типа ClassPositions: позиции начала и конца класса (класс — отдельный слой)."] pub struct ClassPositions;
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)] #[doc = "Маркёр типа TrustedForeign: внешний адрес в доверенном пространстве (класс — отдельный слой)."] pub struct TrustedForeign;
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)] #[doc = "Маркёр типа SharedFunctionInfo: общая информация функции (класс — отдельный слой)."] pub struct SharedFunctionInfo;
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)] #[doc = "Маркёр объединения NameOrScopeInfo (UnionOf<Smi, String, ScopeInfo> в эталоне)."] pub struct NameOrScopeInfo;
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)] #[doc = "Маркёр объединения outer scope/feedback (UnionOf<ScopeInfo, FeedbackMetadata, TheHole> в эталоне)."] pub struct OuterScopeInfoOrFeedbackMetadata;
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)] #[doc = "Маркёр типа TemplateInfo: база API-шаблонов с серийным номером (класс — отдельный слой)."] pub struct TemplateInfo;
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)] #[doc = "Маркёр типа TemplateInfoWithProperties: база шаблонов со свойствами (класс — отдельный слой)."] pub struct TemplateInfoWithProperties;
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)] #[doc = "Маркёр типа FunctionTemplateInfo: шаблон функции API (класс — отдельный слой)."] pub struct FunctionTemplateInfo;
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)] #[doc = "Маркёр типа FunctionTemplateRareData: редкие поля шаблона функции (класс — отдельный слой)."] pub struct FunctionTemplateRareData;
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)] #[doc = "Маркёр типа ObjectTemplateInfo: шаблон объекта API (класс — отдельный слой)."] pub struct ObjectTemplateInfo;
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)] #[doc = "Маркёр типа DictionaryTemplateInfo: шаблон словаря API (класс — отдельный слой)."] pub struct DictionaryTemplateInfo;
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)] #[doc = "Маркёр типа ArrayList: список API-коллекций (класс — отдельный слой)."] pub struct ArrayList;
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)] #[doc = "Маркёр объединения ArrayListOrUndefined (UnionOf<ArrayList, Undefined> в эталоне)."] pub struct ArrayListOrUndefined;
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)] #[doc = "Маркёр объединения StringOrUndefined (UnionOf<String, Undefined> в эталоне)."] pub struct StringOrUndefined;
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)] #[doc = "Маркёр объединения UndefinedOrObjectTemplateInfo (UnionOf<Undefined, ObjectTemplateInfo> в эталоне)."] pub struct UndefinedOrObjectTemplateInfo;
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)] #[doc = "Маркёр объединения UndefinedOrFunctionTemplateInfo (UnionOf<Undefined, FunctionTemplateInfo> в эталоне)."] pub struct UndefinedOrFunctionTemplateInfo;
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)] #[doc = "Маркёр объединения UndefinedOrInterceptorInfo (UnionOf<Undefined, InterceptorInfo> в эталоне)."] pub struct UndefinedOrInterceptorInfo;
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)] #[doc = "Маркёр объединения UndefinedOrAccessCheckInfo (UnionOf<Undefined, AccessCheckInfo> в эталоне)."] pub struct UndefinedOrAccessCheckInfo;
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)] #[doc = "Маркёр объединения FunctionTemplateRareDataOrUndefined (UnionOf<FunctionTemplateRareData, Undefined> в эталоне)."] pub struct FunctionTemplateRareDataOrUndefined;
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)] #[doc = "Маркёр объединения SharedFunctionInfoOrUndefined (UnionOf<SharedFunctionInfo, Undefined> в эталоне)."] pub struct SharedFunctionInfoOrUndefined;
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)] #[doc = "Маркёр типа JSFunction: функция JS с SFI и FeedbackCell (класс — отдельный слой)."] pub struct JSFunction;
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)] #[doc = "Маркёр типа JSFunctionWithPrototype: JSFunction с prototype_or_initial_map (класс — отдельный слой)."] pub struct JSFunctionWithPrototype;
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)] #[doc = "Маркёр типа JSBoundFunction: связанная функция JS (класс — отдельный слой)."] pub struct JSBoundFunction;
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)] #[doc = "Маркёр типа JSWrappedFunction: обёрнутая функция (класс — отдельный слой)."] pub struct JSWrappedFunction;
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)] #[doc = "Маркёр типа FeedbackCell: ячейка обратной связи функции (класс — отдельный слой)."] pub struct FeedbackCell;
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)] #[doc = "Маркёр типа FeedbackVector: вектор обратной связи (класс — отдельный слой)."] pub struct FeedbackVector;
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)] #[doc = "Маркёр типа ClosureFeedbackCellArray: массив ячеек замыкания (класс — отдельный слой)."] pub struct ClosureFeedbackCellArray;
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)] #[doc = "Маркёр типа Context: контекст выполнения (класс — отдельный слой)."] pub struct Context;
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)] #[doc = "Маркёр типа NativeContext: нативный контекст (класс — отдельный слой)."] pub struct NativeContext;
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)] #[doc = "Маркёр объединения JSCallable (Union<JSBoundFunction, JSFunction, JSObject, JSProxy, JSWrappedFunction> в эталоне)."] pub struct JSCallable;
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)] #[doc = "Маркёр объединения FeedbackCellValue (Union<Undefined, FeedbackVector, ClosureFeedbackCellArray> в эталоне)."] pub struct FeedbackCellValue;
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)] #[doc = "Маркёр объединения PrototypeOrInitialMap (UnionOf<JSReceiver, Map, Tuple2, TheHole> в эталоне)."] pub struct PrototypeOrInitialMap;
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)] #[doc = "Маркёр типа Code: объект кода с метаданными инструкций (класс — отдельный слой)."] pub struct Code;
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)] #[doc = "Маркёр типа CodeWrapper: обёртка Code внутри песочницы (класс — отдельный слой)."] pub struct CodeWrapper;
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)] #[doc = "Маркёр типа InstructionStream: поток инструкций с метаданными (класс — отдельный слой)."] pub struct InstructionStream;
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)] #[doc = "Маркёр типа BytecodeArray: массив байткода с таблицами (класс — отдельный слой)."] pub struct BytecodeArray;
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)] #[doc = "Маркёр типа BytecodeWrapper: обёртка BytecodeArray внутри песочницы (класс — отдельный слой)."] pub struct BytecodeWrapper;
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)] #[doc = "Маркёр типа TrustedFixedArrayBase: база доверенных фиксированных массивов (класс — отдельный слой)."] pub struct TrustedFixedArrayBase;
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)] #[doc = "Маркёр типа TrustedFixedArray: доверенный массив объектов (класс — отдельный слой)."] pub struct TrustedFixedArray;
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)] #[doc = "Маркёр типа TrustedByteArray: доверенный массив байтов (класс — отдельный слой)."] pub struct TrustedByteArray;
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)] #[doc = "Маркёр типа ProtectedFixedArray: защищённый массив доверенных объектов (класс — отдельный слой)."] pub struct ProtectedFixedArray;
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)] #[doc = "Маркёр типа FeedbackMetadata: метаданные слотов обратной связи (класс — отдельный слой)."] pub struct FeedbackMetadata;
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)] #[doc = "Маркёр типа DeoptimizationData: данные деоптимизации поверх ProtectedFixedArray (класс — отдельный слой)."] pub struct DeoptimizationData;
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)] #[doc = "Маркёр типа InterpreterData: данные интерпретатора функции (класс — отдельный слой)."] pub struct InterpreterData;
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)] #[doc = "Маркёр типа JSReceiver: база JS-объектов с полем свойств (класс — отдельный слой)."] pub struct JSReceiver;
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)] #[doc = "Маркёр типа JSObject: JS-объект с elements (класс — отдельный слой)."] pub struct JSObject;
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)] #[doc = "Маркёр типа JSArray: JS-массив с length Number (класс — отдельный слой)."] pub struct JSArray;
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)] #[doc = "Маркёр типа JSGeneratorObject: объект генератора JS (класс — отдельный слой)."] pub struct JSGeneratorObject;
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)] #[doc = "Маркёр типа JSAsyncFunctionObject: объект асинхронной функции (класс — отдельный слой)."] pub struct JSAsyncFunctionObject;
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)] #[doc = "Маркёр типа JSAsyncGeneratorObject: объект асинхронного генератора (класс — отдельный слой)."] pub struct JSAsyncGeneratorObject;
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)] #[doc = "Маркёр типа AsyncGeneratorRequest: запрос очереди асинхронного генератора (класс — отдельный слой)."] pub struct AsyncGeneratorRequest;
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)] #[doc = "Маркёр типа JSPromise: объект промис JS (класс — отдельный слой)."] pub struct JSPromise;
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)] #[doc = "Маркёр типа PromiseReaction: реакция промиса (класс — отдельный слой)."] pub struct PromiseReaction;
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)] #[doc = "Маркёр типа PromiseCapability: capability промиса (класс — отдельный слой)."] pub struct PromiseCapability;
/// Маркёр типа Microtask: база микрозадач очереди (класс — отдельный слой).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)] pub struct Microtask;
/// Маркёр типа CallbackTask: C++ callback микрозадача (класс — отдельный слой).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)] pub struct CallbackTask;
/// Маркёр типа CallableTask: вызываемая микрозадача (класс — отдельный слой).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)] pub struct CallableTask;
/// Маркёр типа AsyncResumeTask: микрозадача возобновления async (класс — отдельный слой).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)] pub struct AsyncResumeTask;
/// Маркёр типа PromiseReactionJobTask: задача реакции промиса (класс — отдельный слой).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)] pub struct PromiseReactionJobTask;
/// Маркёр типа PromiseFulfillReactionJobTask: задача исполнения реакции (класс — отдельный слой).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)] pub struct PromiseFulfillReactionJobTask;
/// Маркёр типа PromiseRejectReactionJobTask: задача отклонения реакции (класс — отдельный слой).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)] pub struct PromiseRejectReactionJobTask;
/// Маркёр типа PromiseResolveThenableJobTask: задача resolve thenable (класс — отдельный слой).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)] pub struct PromiseResolveThenableJobTask;
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)] #[doc = "Маркёр типа JSArrayIterator: итератор JS-массива (класс — отдельный слой)."] pub struct JSArrayIterator;
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)] #[doc = "Маркёр типа TemplateLiteralObject: объект шаблонного литерала (класс — отдельный слой)."] pub struct TemplateLiteralObject;
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)] #[doc = "Маркёр типа JSCollectionIterator: итератор коллекции Map/Set (класс — отдельный слой)."] pub struct JSCollectionIterator;
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)] #[doc = "Маркёр типа JSArrayBuffer: JS-представление ArrayBuffer (класс — отдельный слой)."] pub struct JSArrayBuffer;
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)] #[doc = "Маркёр типа JSArrayBufferView: представление вида ArrayBuffer (класс — отдельный слой)."] pub struct JSArrayBufferView;
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)] #[doc = "Маркёр типа JSTypedArray: типизированный массив поверх вида (класс — отдельный слой)."] pub struct JSTypedArray;
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)] #[doc = "Маркёр типа JSDataView: DataView поверх вида буфера (класс — отдельный слой)."] pub struct JSDataView;
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)] #[doc = "Маркёр объединения PropertiesOrHash (UnionOf<SwissNameDictionary, FixedArrayBase, PropertyArray, Smi, GlobalDictionary> в эталоне)."] pub struct PropertiesOrHash;
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)] #[doc = "Маркёр типа PropertyArray: spillover-массив свойств JSObject (класс — отдельный слой)."] pub struct PropertyArray;
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)] #[doc = "Маркёр объединения AbstractCode (Union<Code, BytecodeArray> в эталоне, не настоящий объект)."] pub struct AbstractCode;
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)] #[doc = "Маркёр типа WeakFixedArray: массив слабых ссылок (класс — отдельный слой)."] pub struct WeakFixedArray;
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)] #[doc = "Маркёр типа WeakHomomorphicFixedArray: гомоморфный слабый кеш Wasm (класс — отдельный слой)."] pub struct WeakHomomorphicFixedArray;
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)] #[doc = "Маркёр типа TrustedWeakFixedArray: слабый массив в доверенном пространстве (класс — отдельный слой)."] pub struct TrustedWeakFixedArray;
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)] #[doc = "Маркёр типа ProtectedWeakFixedArray: защищённый слабый массив доверенных объектов (класс — отдельный слой)."] pub struct ProtectedWeakFixedArray;
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)] #[doc = "Маркёр типа NameToIndexHashTable: хэш-таблица имён в индекс (класс — отдельный слой)."] pub struct NameToIndexHashTable;
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)] #[doc = "Маркёр типа ScopeInfo: информация области видимости (класс — отдельный слой)."] pub struct ScopeInfo;
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)] #[doc = "Маркёр типа Foreign: внешний объект API (класс — отдельный слой)."] pub struct Foreign;
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)] #[doc = "Маркёр типа AccessCheckInfo: информация проверки доступа API (класс — отдельный слой)."] pub struct AccessCheckInfo;
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)] #[doc = "Маркёр типа InterceptorInfo: перехватчик API (класс — отдельный слой)."] pub struct InterceptorInfo;
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)] #[doc = "Маркёр объединения callback поля AccessCheckInfo (UnionOf<Foreign, Smi, Undefined> в эталоне)."] pub struct AccessCheckCallback;
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)] #[doc = "Маркёр объединения interceptor полей AccessCheckInfo (UnionOf<InterceptorInfo, Smi, Undefined> в эталоне)."] pub struct AccessCheckInterceptor;
impl FieldTypeKind for String { const IS_SMI: bool = false; const IS_HEAP_OBJECT: bool = true; }
impl FieldTypeKind for InternalizedString { const IS_SMI: bool = false; const IS_HEAP_OBJECT: bool = true; }
impl FieldTypeKind for Number { const IS_SMI: bool = false; const IS_HEAP_OBJECT: bool = false; }
impl FieldTypeKind for MaybeObject { const IS_SMI: bool = false; const IS_HEAP_OBJECT: bool = false; }
impl FieldTypeKind for Name { const IS_SMI: bool = false; const IS_HEAP_OBJECT: bool = true; }
impl FieldTypeKind for DependentCode { const IS_SMI: bool = false; const IS_HEAP_OBJECT: bool = true; }
impl FieldTypeKind for AccessCheckCallback { const IS_SMI: bool = false; const IS_HEAP_OBJECT: bool = false; }
impl FieldTypeKind for AccessCheckInterceptor { const IS_SMI: bool = false; const IS_HEAP_OBJECT: bool = false; }
impl FieldTypeKind for NameOrScopeInfo { const IS_SMI: bool = false; const IS_HEAP_OBJECT: bool = false; }
impl FieldTypeKind for OuterScopeInfoOrFeedbackMetadata { const IS_SMI: bool = false; const IS_HEAP_OBJECT: bool = false; }
impl FieldTypeKind for TemplateInfo { const IS_SMI: bool = false; const IS_HEAP_OBJECT: bool = true; }
impl FieldTypeKind for TemplateInfoWithProperties { const IS_SMI: bool = false; const IS_HEAP_OBJECT: bool = true; }
impl FieldTypeKind for FunctionTemplateInfo { const IS_SMI: bool = false; const IS_HEAP_OBJECT: bool = true; }
impl FieldTypeKind for FunctionTemplateRareData { const IS_SMI: bool = false; const IS_HEAP_OBJECT: bool = true; }
impl FieldTypeKind for ObjectTemplateInfo { const IS_SMI: bool = false; const IS_HEAP_OBJECT: bool = true; }
impl FieldTypeKind for DictionaryTemplateInfo { const IS_SMI: bool = false; const IS_HEAP_OBJECT: bool = true; }
impl FieldTypeKind for ArrayList { const IS_SMI: bool = false; const IS_HEAP_OBJECT: bool = true; }
impl FieldTypeKind for ArrayListOrUndefined { const IS_SMI: bool = false; const IS_HEAP_OBJECT: bool = false; }
impl FieldTypeKind for StringOrUndefined { const IS_SMI: bool = false; const IS_HEAP_OBJECT: bool = false; }
impl FieldTypeKind for UndefinedOrObjectTemplateInfo { const IS_SMI: bool = false; const IS_HEAP_OBJECT: bool = false; }
impl FieldTypeKind for UndefinedOrFunctionTemplateInfo { const IS_SMI: bool = false; const IS_HEAP_OBJECT: bool = false; }
impl FieldTypeKind for UndefinedOrInterceptorInfo { const IS_SMI: bool = false; const IS_HEAP_OBJECT: bool = false; }
impl FieldTypeKind for UndefinedOrAccessCheckInfo { const IS_SMI: bool = false; const IS_HEAP_OBJECT: bool = false; }
impl FieldTypeKind for FunctionTemplateRareDataOrUndefined { const IS_SMI: bool = false; const IS_HEAP_OBJECT: bool = false; }
impl FieldTypeKind for SharedFunctionInfoOrUndefined { const IS_SMI: bool = false; const IS_HEAP_OBJECT: bool = false; }
impl FieldTypeKind for SharedFunctionInfo { const IS_SMI: bool = false; const IS_HEAP_OBJECT: bool = true; }
impl FieldTypeKind for JSFunction { const IS_SMI: bool = false; const IS_HEAP_OBJECT: bool = true; }
impl FieldTypeKind for JSFunctionWithPrototype { const IS_SMI: bool = false; const IS_HEAP_OBJECT: bool = true; }
impl FieldTypeKind for JSBoundFunction { const IS_SMI: bool = false; const IS_HEAP_OBJECT: bool = true; }
impl FieldTypeKind for JSWrappedFunction { const IS_SMI: bool = false; const IS_HEAP_OBJECT: bool = true; }
impl FieldTypeKind for FeedbackCell { const IS_SMI: bool = false; const IS_HEAP_OBJECT: bool = true; }
impl FieldTypeKind for FeedbackVector { const IS_SMI: bool = false; const IS_HEAP_OBJECT: bool = true; }
impl FieldTypeKind for ClosureFeedbackCellArray { const IS_SMI: bool = false; const IS_HEAP_OBJECT: bool = true; }
impl FieldTypeKind for Context { const IS_SMI: bool = false; const IS_HEAP_OBJECT: bool = true; }
impl FieldTypeKind for NativeContext { const IS_SMI: bool = false; const IS_HEAP_OBJECT: bool = true; }
impl FieldTypeKind for JSCallable { const IS_SMI: bool = false; const IS_HEAP_OBJECT: bool = false; }
impl FieldTypeKind for FeedbackCellValue { const IS_SMI: bool = false; const IS_HEAP_OBJECT: bool = false; }
impl FieldTypeKind for PrototypeOrInitialMap { const IS_SMI: bool = false; const IS_HEAP_OBJECT: bool = false; }
impl FieldTypeKind for LoadHandler { const IS_SMI: bool = false; const IS_HEAP_OBJECT: bool = true; }
impl FieldTypeKind for ObjectBoilerplateDescription { const IS_SMI: bool = false; const IS_HEAP_OBJECT: bool = true; }
impl FieldTypeKind for ArrayBoilerplateDescription { const IS_SMI: bool = false; const IS_HEAP_OBJECT: bool = true; }
impl FieldTypeKind for RegExpBoilerplateDescription { const IS_SMI: bool = false; const IS_HEAP_OBJECT: bool = true; }
impl FieldTypeKind for ClassBoilerplate { const IS_SMI: bool = false; const IS_HEAP_OBJECT: bool = true; }
impl FieldTypeKind for WeakArrayListOrZero { const IS_SMI: bool = false; const IS_HEAP_OBJECT: bool = false; }
impl FieldTypeKind for FixedArrayOrZeroOrUndefined { const IS_SMI: bool = false; const IS_HEAP_OBJECT: bool = false; }
impl FieldTypeKind for WeakArrayListOrUndefined { const IS_SMI: bool = false; const IS_HEAP_OBJECT: bool = false; }
impl FieldTypeKind for PrototypeSharedClosureInfoOrUndefined { const IS_SMI: bool = false; const IS_HEAP_OBJECT: bool = false; }
impl FieldTypeKind for LoadHandlerOrZero { const IS_SMI: bool = false; const IS_HEAP_OBJECT: bool = false; }
impl FieldTypeKind for WasmTypeInfo { const IS_SMI: bool = false; const IS_HEAP_OBJECT: bool = true; }
impl FieldTypeKind for WasmNull { const IS_SMI: bool = false; const IS_HEAP_OBJECT: bool = true; }
impl FieldTypeKind for WasmCapiFunctionData { const IS_SMI: bool = false; const IS_HEAP_OBJECT: bool = true; }
impl FieldTypeKind for WasmSuspenderObject { const IS_SMI: bool = false; const IS_HEAP_OBJECT: bool = true; }
impl FieldTypeKind for WasmResumeData { const IS_SMI: bool = false; const IS_HEAP_OBJECT: bool = true; }
impl FieldTypeKind for WasmSuspendingObject { const IS_SMI: bool = false; const IS_HEAP_OBJECT: bool = true; }
impl FieldTypeKind for WasmContinuationObject { const IS_SMI: bool = false; const IS_HEAP_OBJECT: bool = true; }
impl FieldTypeKind for WasmStackObject { const IS_SMI: bool = false; const IS_HEAP_OBJECT: bool = true; }
impl FieldTypeKind for WasmFastApiCallData { const IS_SMI: bool = false; const IS_HEAP_OBJECT: bool = true; }
impl FieldTypeKind for WasmStringViewIter { const IS_SMI: bool = false; const IS_HEAP_OBJECT: bool = true; }
impl FieldTypeKind for WasmModuleObject { const IS_SMI: bool = false; const IS_HEAP_OBJECT: bool = true; }
impl FieldTypeKind for WasmMemoryObject { const IS_SMI: bool = false; const IS_HEAP_OBJECT: bool = true; }
impl FieldTypeKind for WasmGlobalObject { const IS_SMI: bool = false; const IS_HEAP_OBJECT: bool = true; }
impl FieldTypeKind for WasmInstanceObject { const IS_SMI: bool = false; const IS_HEAP_OBJECT: bool = true; }
impl FieldTypeKind for WasmTrustedInstanceData { const IS_SMI: bool = false; const IS_HEAP_OBJECT: bool = true; }
impl FieldTypeKind for WasmTagObject { const IS_SMI: bool = false; const IS_HEAP_OBJECT: bool = true; }
impl FieldTypeKind for WasmStruct { const IS_SMI: bool = false; const IS_HEAP_OBJECT: bool = true; }
impl FieldTypeKind for WasmArray { const IS_SMI: bool = false; const IS_HEAP_OBJECT: bool = true; }
impl FieldTypeKind for WasmCustomMap { const IS_SMI: bool = false; const IS_HEAP_OBJECT: bool = true; }
impl FieldTypeKind for WasmCustomMapWrapper { const IS_SMI: bool = false; const IS_HEAP_OBJECT: bool = true; }
impl FieldTypeKind for WasmDispatchTable { const IS_SMI: bool = false; const IS_HEAP_OBJECT: bool = true; }
impl FieldTypeKind for WasmInternalFunction { const IS_SMI: bool = false; const IS_HEAP_OBJECT: bool = true; }
impl FieldTypeKind for WasmFuncRef { const IS_SMI: bool = false; const IS_HEAP_OBJECT: bool = true; }
impl FieldTypeKind for WasmFunctionData { const IS_SMI: bool = false; const IS_HEAP_OBJECT: bool = true; }
impl FieldTypeKind for WasmExportedFunctionData { const IS_SMI: bool = false; const IS_HEAP_OBJECT: bool = true; }
impl FieldTypeKind for WasmImportData { const IS_SMI: bool = false; const IS_HEAP_OBJECT: bool = true; }
impl FieldTypeKind for Cell { const IS_SMI: bool = false; const IS_HEAP_OBJECT: bool = true; }
impl FieldTypeKind for Map { const IS_SMI: bool = false; const IS_HEAP_OBJECT: bool = true; }
impl FieldTypeKind for WasmExceptionTag { const IS_SMI: bool = false; const IS_HEAP_OBJECT: bool = true; }
impl FieldTypeKind for ByteArray { const IS_SMI: bool = false; const IS_HEAP_OBJECT: bool = true; }
impl FieldTypeKind for WeakArrayList { const IS_SMI: bool = false; const IS_HEAP_OBJECT: bool = true; }
impl FieldTypeKind for WasmTableObject { const IS_SMI: bool = false; const IS_HEAP_OBJECT: bool = true; }
impl FieldTypeKind for Code { const IS_SMI: bool = false; const IS_HEAP_OBJECT: bool = true; }
impl FieldTypeKind for CodeWrapper { const IS_SMI: bool = false; const IS_HEAP_OBJECT: bool = true; }
impl FieldTypeKind for InstructionStream { const IS_SMI: bool = false; const IS_HEAP_OBJECT: bool = true; }
impl FieldTypeKind for BytecodeArray { const IS_SMI: bool = false; const IS_HEAP_OBJECT: bool = true; }
impl FieldTypeKind for BytecodeWrapper { const IS_SMI: bool = false; const IS_HEAP_OBJECT: bool = true; }
impl FieldTypeKind for TrustedFixedArrayBase { const IS_SMI: bool = false; const IS_HEAP_OBJECT: bool = true; }
impl FieldTypeKind for TrustedFixedArray { const IS_SMI: bool = false; const IS_HEAP_OBJECT: bool = true; }
impl FieldTypeKind for TrustedByteArray { const IS_SMI: bool = false; const IS_HEAP_OBJECT: bool = true; }
impl FieldTypeKind for ProtectedFixedArray { const IS_SMI: bool = false; const IS_HEAP_OBJECT: bool = true; }
impl FieldTypeKind for FeedbackMetadata { const IS_SMI: bool = false; const IS_HEAP_OBJECT: bool = true; }
impl FieldTypeKind for DeoptimizationData { const IS_SMI: bool = false; const IS_HEAP_OBJECT: bool = true; }
impl FieldTypeKind for InterpreterData { const IS_SMI: bool = false; const IS_HEAP_OBJECT: bool = true; }
impl FieldTypeKind for JSReceiver { const IS_SMI: bool = false; const IS_HEAP_OBJECT: bool = true; }
impl FieldTypeKind for JSObject { const IS_SMI: bool = false; const IS_HEAP_OBJECT: bool = true; }
impl FieldTypeKind for JSArray { const IS_SMI: bool = false; const IS_HEAP_OBJECT: bool = true; }
impl FieldTypeKind for JSGeneratorObject { const IS_SMI: bool = false; const IS_HEAP_OBJECT: bool = true; }
impl FieldTypeKind for JSAsyncFunctionObject { const IS_SMI: bool = false; const IS_HEAP_OBJECT: bool = true; }
impl FieldTypeKind for JSAsyncGeneratorObject { const IS_SMI: bool = false; const IS_HEAP_OBJECT: bool = true; }
impl FieldTypeKind for AsyncGeneratorRequest { const IS_SMI: bool = false; const IS_HEAP_OBJECT: bool = true; }
impl FieldTypeKind for JSPromise { const IS_SMI: bool = false; const IS_HEAP_OBJECT: bool = true; }
impl FieldTypeKind for PromiseReaction { const IS_SMI: bool = false; const IS_HEAP_OBJECT: bool = true; }
impl FieldTypeKind for PromiseCapability { const IS_SMI: bool = false; const IS_HEAP_OBJECT: bool = true; }
impl FieldTypeKind for Microtask { const IS_SMI: bool = false; const IS_HEAP_OBJECT: bool = true; }
impl FieldTypeKind for CallbackTask { const IS_SMI: bool = false; const IS_HEAP_OBJECT: bool = true; }
impl FieldTypeKind for CallableTask { const IS_SMI: bool = false; const IS_HEAP_OBJECT: bool = true; }
impl FieldTypeKind for AsyncResumeTask { const IS_SMI: bool = false; const IS_HEAP_OBJECT: bool = true; }
impl FieldTypeKind for PromiseReactionJobTask { const IS_SMI: bool = false; const IS_HEAP_OBJECT: bool = true; }
impl FieldTypeKind for PromiseFulfillReactionJobTask { const IS_SMI: bool = false; const IS_HEAP_OBJECT: bool = true; }
impl FieldTypeKind for PromiseRejectReactionJobTask { const IS_SMI: bool = false; const IS_HEAP_OBJECT: bool = true; }
impl FieldTypeKind for PromiseResolveThenableJobTask { const IS_SMI: bool = false; const IS_HEAP_OBJECT: bool = true; }
impl FieldTypeKind for Foreign { const IS_SMI: bool = false; const IS_HEAP_OBJECT: bool = true; }
impl FieldTypeKind for JSArrayIterator { const IS_SMI: bool = false; const IS_HEAP_OBJECT: bool = true; }
impl FieldTypeKind for TemplateLiteralObject { const IS_SMI: bool = false; const IS_HEAP_OBJECT: bool = true; }
impl FieldTypeKind for JSCollectionIterator { const IS_SMI: bool = false; const IS_HEAP_OBJECT: bool = true; }
impl FieldTypeKind for JSArrayBuffer { const IS_SMI: bool = false; const IS_HEAP_OBJECT: bool = true; }
impl FieldTypeKind for JSArrayBufferView { const IS_SMI: bool = false; const IS_HEAP_OBJECT: bool = true; }
impl FieldTypeKind for JSTypedArray { const IS_SMI: bool = false; const IS_HEAP_OBJECT: bool = true; }
impl FieldTypeKind for JSDataView { const IS_SMI: bool = false; const IS_HEAP_OBJECT: bool = true; }
impl FieldTypeKind for PropertiesOrHash { const IS_SMI: bool = false; const IS_HEAP_OBJECT: bool = false; }
impl FieldTypeKind for PropertyArray { const IS_SMI: bool = false; const IS_HEAP_OBJECT: bool = true; }
impl FieldTypeKind for AbstractCode { const IS_SMI: bool = false; const IS_HEAP_OBJECT: bool = false; }
impl FieldTypeKind for WeakFixedArray { const IS_SMI: bool = false; const IS_HEAP_OBJECT: bool = true; }
impl FieldTypeKind for WeakHomomorphicFixedArray { const IS_SMI: bool = false; const IS_HEAP_OBJECT: bool = true; }
impl FieldTypeKind for TrustedWeakFixedArray { const IS_SMI: bool = false; const IS_HEAP_OBJECT: bool = true; }
impl FieldTypeKind for ProtectedWeakFixedArray { const IS_SMI: bool = false; const IS_HEAP_OBJECT: bool = true; }
impl FieldTypeKind for TransitionArray { const IS_SMI: bool = false; const IS_HEAP_OBJECT: bool = true; }
impl FieldTypeKind for EnumCache { const IS_SMI: bool = false; const IS_HEAP_OBJECT: bool = true; }
impl FieldTypeKind for FixedArray { const IS_SMI: bool = false; const IS_HEAP_OBJECT: bool = true; }
impl FieldTypeKind for FixedArrayExact { const IS_SMI: bool = false; const IS_HEAP_OBJECT: bool = true; }
impl FieldTypeKind for EmptyFixedArray { const IS_SMI: bool = false; const IS_HEAP_OBJECT: bool = true; }
impl FieldTypeKind for FixedArrayBase { const IS_SMI: bool = false; const IS_HEAP_OBJECT: bool = true; }
/// Тегированное значение типа `T` (Tagged<T> в эталоне).
pub struct Tagged<T> {
    ptr_: Address,
    _marker: PhantomData<T>,
}
impl<T> Tagged<T> {
    /// Создаёт значение из сырого адреса с тегом.
    ///
    /// Вход: `ptr` — адрес вместе с младшими теговыми битами.
    /// Выход: тегированное значение.
    /// Зависимости: нет. Побочные эффекты: нет.
    pub const fn from_raw(ptr_: Address) -> Self {
        Tagged { ptr_, _marker: PhantomData }
    }
    /// Сырой адрес с тегом (`ptr()` в эталоне).
    ///
    /// Вход: нет.
    /// Выход: адрес с младшими теговыми битами.
    /// Зависимости: нет. Побочные эффекты: нет.
    pub const fn ptr(&self) -> Address {
        self.ptr_
    }
    /// Создаёт значение из адреса объекта без тега (прибавление `kHeapObjectTag`).
    ///
    /// Вход: `address` — адрес объекта в куче без теговых битов.
    /// Выход: тегированное значение типа `T`.
    /// Зависимости: нет. Побочные эффекты: нет.
    pub const fn from_heap_address(address: Address) -> Self {
        Tagged { ptr_: address.wrapping_add(K_HEAP_OBJECT_TAG), _marker: PhantomData }
    }
    /// Переинтерпретирует биты в другой тегированный тип без проверок
    /// (UncheckedCast в эталоне; вызывающий отвечает за корректность типа).
    ///
    /// Вход: нет.
    /// Выход: значение типа `U` с теми же битами.
    /// Зависимости: нет. Побочные эффекты: нет.
    pub const fn unchecked_cast<U>(self) -> Tagged<U> {
        Tagged { ptr_: self.ptr_, _marker: PhantomData }
    }
}
impl<T> Default for Tagged<T> {
    /// Нулевой адрес, как `TaggedImpl() : ptr_{}` в эталоне.
    fn default() -> Self {
        Tagged { ptr_: K_NULL_ADDRESS, _marker: PhantomData }
    }
}
impl<T> Clone for Tagged<T> {
    /// Копирует биты тегированного значения.
    fn clone(&self) -> Self {
        *self
    }
}
impl<T> Copy for Tagged<T> {}
impl<T> PartialEq for Tagged<T> {
    /// Сравнивает только биты адреса, как `operator==` TaggedImpl в эталоне.
    fn eq(&self, other: &Self) -> bool {
        self.ptr_ == other.ptr_
    }
}
impl<T> Eq for Tagged<T> {}
impl<T> PartialOrd for Tagged<T> {
    /// Упорядочивает по битам сырого адреса.
    fn partial_cmp(&self, other: &Self) -> Option<std::cmp::Ordering> {
        Some(self.cmp(other))
    }
}
impl<T> Ord for Tagged<T> {
    /// Упорядочивает по битам сырого адреса, как `operator<` в эталоне.
    fn cmp(&self, other: &Self) -> std::cmp::Ordering {
        self.ptr_.cmp(&other.ptr_)
    }
}
impl<T> std::hash::Hash for Tagged<T> {
    /// Хеширует биты сырого адреса.
    fn hash<H: std::hash::Hasher>(&self, state: &mut H) {
        self.ptr_.hash(state);
    }
}
impl<T> std::fmt::Debug for Tagged<T> {
    /// Форматирует сырой адрес с тегом.
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "Tagged({:#x})", self.ptr_)
    }
}
impl Tagged<Object> {
    /// Является ли значение Smi по младшему биту (HAS_SMI_TAG в эталоне).
    ///
    /// Вход: нет.
    /// Выход: true, когда младший бит равен `kSmiTag`.
    /// Зависимости: нет. Побочные эффекты: нет.
    pub const fn is_smi(&self) -> bool {
        (self.ptr_ & K_SMI_TAG_MASK) == K_SMI_TAG
    }
    /// Является ли значение сильным heap object (младшие биты `01`).
    ///
    /// Вход: нет.
    /// Выход: true для сильного heap object; слабый и Smi дают false.
    /// Зависимости: нет. Побочные эффекты: нет.
    pub const fn is_heap_object(&self) -> bool {
        (self.ptr_ & K_HEAP_OBJECT_TAG_MASK) == K_HEAP_OBJECT_TAG
    }
}
impl Tagged<HeapObject> {
    /// Поднимает значение до общего Object (неявное преобразование эталона).
    ///
    /// Вход: нет.
    /// Выход: то же значение как Object.
    /// Зависимости: нет. Побочные эффекты: нет.
    pub const fn into_object(self) -> Tagged<Object> {
        Tagged { ptr_: self.ptr_, _marker: PhantomData }
    }
    /// Нулевое ли значение (`is_null` эталона: ptr равен `kNullAddress`).
    ///
    /// Вход: нет.
    /// Выход: true при нулевом адресе.
    /// Зависимости: нет. Побочные эффекты: нет.
    pub const fn is_null(&self) -> bool {
        self.ptr_ == K_NULL_ADDRESS
    }
    /// Является ли значение heap object: в эталоне это `!is_null()`.
    ///
    /// Вход: нет.
    /// Выход: true для ненулевого значения.
    /// Зависимости: нет. Побочные эффекты: нет.
    pub const fn is_heap_object(&self) -> bool {
        !self.is_null()
    }
    /// В эталоне для HeapObject `IsSmi()` возвращает `is_null()`, потому что
    /// null перекрывается с Smi-нулём; особенность повторена как есть.
    ///
    /// Вход: нет.
    /// Выход: true только для null.
    /// Зависимости: нет. Побочные эффекты: нет.
    pub const fn is_smi(&self) -> bool {
        self.is_null()
    }
    /// Адрес объекта без тега (`ptr() - kHeapObjectTag` в эталоне).
    ///
    /// Вход: нет.
    /// Выход: адрес в куче без младших теговых битов.
    /// Зависимости: нет. Побочные эффекты: нет.
    pub const fn address(&self) -> Address {
        self.ptr_.wrapping_sub(K_HEAP_OBJECT_TAG)
    }
}
impl Tagged<Smi> {
    /// Поднимает значение до общего Object (неявное преобразование эталона).
    ///
    /// Вход: нет.
    /// Выход: то же значение как Object.
    /// Зависимости: нет. Побочные эффекты: нет.
    pub const fn into_object(self) -> Tagged<Object> {
        Tagged { ptr_: self.ptr_, _marker: PhantomData }
    }
    /// Всегда true: значение по построению является Smi.
    ///
    /// Вход: нет.
    /// Выход: true.
    /// Зависимости: нет. Побочные эффекты: нет.
    pub const fn is_smi(&self) -> bool {
        true
    }
    /// Всегда false: значение по построению не является heap object.
    ///
    /// Вход: нет.
    /// Выход: false.
    /// Зависимости: нет. Побочные эффекты: нет.
    pub const fn is_heap_object(&self) -> bool {
        false
    }
    /// Целое значение Smi (`Internals::SmiValue` в эталоне).
    ///
    /// Вход: нет.
    /// Выход: знаковое 32-битное значение.
    /// Зависимости: `super::smi::smi_value`. Побочные эффекты: нет.
    pub const fn value(&self) -> i32 {
        super::smi::smi_value(self.ptr_)
    }
}
impl Tagged<TaggedIndex> {
    /// Поднимает значение до общего Object (TaggedIndex — подтип Object).
    ///
    /// Вход: нет.
    /// Выход: то же значение как Object.
    /// Зависимости: нет. Побочные эффекты: нет.
    pub const fn into_object(self) -> Tagged<Object> {
        Tagged { ptr_: self.ptr_, _marker: PhantomData }
    }
    /// Всегда true: значение по построению является Smi по тегу.
    ///
    /// Вход: нет.
    /// Выход: true.
    /// Зависимости: нет. Побочные эффекты: нет.
    pub const fn is_smi(&self) -> bool {
        true
    }
    /// Всегда false: значение по построению не является heap object.
    ///
    /// Вход: нет.
    /// Выход: false.
    /// Зависимости: нет. Побочные эффекты: нет.
    pub const fn is_heap_object(&self) -> bool {
        false
    }
    /// Целое значение: арифметический сдвиг на `kSmiTagSize` (1).
    ///
    /// Вход: нет.
    /// Выход: знаковое значение TaggedIndex.
    /// Зависимости: нет. Побочные эффекты: нет.
    pub const fn value(&self) -> i64 {
        (self.ptr_ as i64) >> K_SMI_TAG_SIZE
    }
}
/// Есть ли у сырого адреса тег Smi (HAS_SMI_TAG в эталоне).
///
/// Вход: `ptr` — адрес с младшими битами.
/// Выход: true при младшем бите 0.
/// Зависимости: нет. Побочные эффекты: нет.
pub const fn has_smi_tag(ptr: Address) -> bool {
    (ptr & K_SMI_TAG_MASK) == K_SMI_TAG
}
/// Есть ли у сырого адреса тег heap object (`Internals::HasHeapObjectTag`
/// в эталоне: младшие биты `01`, то есть сильная форма).
///
/// Вход: `ptr` — адрес с младшими битами.
/// Выход: true при младших битах `01`.
/// Зависимости: нет. Побочные эффекты: нет.
pub const fn has_heap_object_tag(ptr: Address) -> bool {
    (ptr & K_HEAP_OBJECT_TAG_MASK) == K_HEAP_OBJECT_TAG
}
/// Есть ли у сырого адреса тег сильного heap object (`01`).
///
/// Вход: `ptr` — адрес с младшими битами.
/// Выход: true при младших битах `01`.
/// Зависимости: нет. Побочные эффекты: нет.
pub const fn has_strong_heap_object_tag(ptr: Address) -> bool {
    (ptr & K_HEAP_OBJECT_TAG_MASK) == K_HEAP_OBJECT_TAG
}
/// Есть ли у сырого адреса тег слабого heap object (`11`).
///
/// Вход: `ptr` — адрес с младшими битами.
/// Выход: true при младших битах `11`.
/// Зависимости: нет. Побочные эффекты: нет.
pub const fn has_weak_heap_object_tag(ptr: Address) -> bool {
    (ptr & K_HEAP_OBJECT_TAG_MASK) == K_WEAK_HEAP_OBJECT_TAG
}
#[cfg(test)]
mod tests {
    use super::super::tagged::{Address, HeapObject, Object, Tagged, K_HEAP_OBJECT_TAG};
    /// Проверяет распознавание Smi и heap object по младшим битам.
    #[test]
    fn object_tag_predicates() {
        let zero = Tagged::<Object>::default();
        assert_eq!(zero.ptr(), 0);
        assert!(zero.is_smi());
        assert!(!zero.is_heap_object());
        let heap = Tagged::<Object>::from_raw(0x1000 + K_HEAP_OBJECT_TAG as Address);
        assert!(heap.is_heap_object());
        assert!(!heap.is_smi());
        let weak = Tagged::<Object>::from_raw(0x1003);
        assert!(!weak.is_heap_object());
        assert!(!weak.is_smi());
    }
    /// Проверяет адрес heap object и особенность null как Smi-нуля.
    #[test]
    fn heap_object_address_and_null() {
        let obj = Tagged::<HeapObject>::from_heap_address(0x1000);
        assert_eq!(obj.address(), 0x1000);
        assert_eq!(obj.ptr(), 0x1001);
        assert!(!obj.is_null());
        assert!(obj.is_heap_object());
        assert!(!obj.is_smi());
        let null = Tagged::<HeapObject>::default();
        assert!(null.is_null());
        assert!(!null.is_heap_object());
        assert!(null.is_smi());
    }
}