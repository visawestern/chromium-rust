//! Вспомогательные чистые функции `wasm-subtyping.cc` эталона R0:
//! эквивалентность индексов, приведение к StandardType, родовой вид,
//! пары подтипирования и сжатые индексы, отношение подтипирования, точность
//! объединения и проверка generic-подтипа индексированных типов.
//!
//! Вход: модуль с каноническими индексами, StandardType или ValueType.
//! Выход: булево значение, StandardType, `Option<u8>`, GenericKind или Exactness.
//! Зависимости: [`super::wasm_module`], [`super::wasm_module_primitives`],
//! [`super::wasm_standard_type`],
//! [`super::wasm_value_type`], [`super::wasm_value_type_encoding`].
//! Побочные эффекты: нет.
//! Безопасности: unsafe нет.

use super::wasm_module::WasmModule;
use super::wasm_module_primitives::ModuleTypeIndex;
use super::wasm_standard_type::StandardType;
use super::wasm_value_type::{Exactness, GenericKind, RefTypeKind, ValueType};
use super::wasm_value_type_encoding::{is_none_type_of, is_null_kind};

/// Эквивалентность индексов по равенству или каноническому id
/// (EquivalentIndices эталона).
///
/// Вход: модуль и два индекса типа. Выход: эквивалентны ли они.
/// Зависимости: [`WasmModule::canonical_type_id`]. Побочных эффектов нет.
pub fn equivalent_indices(
    module: &WasmModule,
    index1: ModuleTypeIndex,
    index2: ModuleTypeIndex,
) -> bool {
    if index1 == index2 {
        return true;
    }
    module.canonical_type_id(index1) == module.canonical_type_id(index2)
}

/// Пары «подтип, надтип» из FOREACH_SUBTYPING эталона (порядок сохранён).
pub const SUBTYPING_PAIRS: &[(StandardType, StandardType)] = &[
    (StandardType::K_EQ, StandardType::K_ANY),
    (StandardType::K_STRUCT, StandardType::K_EQ),
    (StandardType::K_NONE, StandardType::K_STRUCT),
    (StandardType::K_ARRAY, StandardType::K_EQ),
    (StandardType::K_NONE, StandardType::K_ARRAY),
    (StandardType::K_I31, StandardType::K_EQ),
    (StandardType::K_NONE, StandardType::K_I31),
    (StandardType::K_STRING, StandardType::K_ANY),
    (StandardType::K_NONE, StandardType::K_STRING),
    (StandardType::K_NO_FUNC, StandardType::K_FUNC),
    (StandardType::K_EXTERN_STRING, StandardType::K_EXTERN),
    (StandardType::K_NO_EXTERN, StandardType::K_EXTERN_STRING),
    (StandardType::K_NO_EXN, StandardType::K_EXN),
    (StandardType::K_NO_CONT, StandardType::K_CONT),
    (StandardType::K_NO_WAITQUEUE, StandardType::K_WAITQUEUE),
];

/// Все родовые StandardType в порядке FOREACH_GENERIC_TYPE.
const GENERIC_TYPES: [StandardType; 24] = [
    StandardType::K_VOID,
    StandardType::K_TOP,
    StandardType::K_BOTTOM,
    StandardType::K_EXTERN_STRING,
    StandardType::K_NO_CONT,
    StandardType::K_NO_EXN,
    StandardType::K_NO_EXTERN,
    StandardType::K_NO_FUNC,
    StandardType::K_NO_WAITQUEUE,
    StandardType::K_NONE,
    StandardType::K_FUNC,
    StandardType::K_ANY,
    StandardType::K_EXTERN,
    StandardType::K_EXN,
    StandardType::K_CONT,
    StandardType::K_WAITQUEUE,
    StandardType::K_EQ,
    StandardType::K_I31,
    StandardType::K_STRUCT,
    StandardType::K_ARRAY,
    StandardType::K_STRING,
    StandardType::K_STRING_VIEW_WTF8,
    StandardType::K_STRING_VIEW_WTF16,
    StandardType::K_STRING_VIEW_ITER,
];

/// Не участвует ли тип в отношении подтипирования (NotInSubtypeRelation
/// эталона, инвертированный в bool).
///
/// Вход: StandardType. Выход: true, если тип не встречается ни одним концом
/// пары [`SUBTYPING_PAIRS`]. Зависимости: [`SUBTYPING_PAIRS`].
/// Побочных эффектов нет.
pub fn not_in_subtype_relation(type_of: StandardType) -> bool {
    for (sub, sup) in SUBTYPING_PAIRS {
        if type_of == *sub || type_of == *sup {
            return false;
        }
    }
    true
}

/// Сжатый индекс типа (CondensedIndex/ComputeCondensedIndex эталона).
///
/// Вход: StandardType. Выход: `Some(индекс)` только для типов отношения,
/// иначе `None` (`kNotRelatedSentinel` эталона). Зависимости:
/// [`not_in_subtype_relation`]; порядок FOREACH_GENERIC_TYPE.
/// Побочных эффектов нет.
pub fn condensed_index(type_of: StandardType) -> Option<u8> {
    let mut next = 0u8;
    for candidate in GENERIC_TYPES {
        let in_relation = !not_in_subtype_relation(candidate);
        if candidate == type_of {
            return if in_relation { Some(next) } else { None };
        }
        if in_relation {
            next += 1;
        }
    }
    None
}

/// Тип по сжатому индексу (CondensedToStandard эталона).
///
/// Вход: сжатый индекс. Выход: StandardType. Зависимости:
/// [`not_in_subtype_relation`]; порядок FOREACH_GENERIC_TYPE.
/// Побочных эффектов нет; паникует на индексе вне пространства
/// (UNREACHABLE эталона).
pub fn condensed_to_standard(condensed: u8) -> StandardType {
    let mut next = 0u8;
    for candidate in GENERIC_TYPES {
        if !not_in_subtype_relation(candidate) {
            if next == condensed {
                return candidate;
            }
            next += 1;
        }
    }
    panic!("CondensedToStandard: индекс вне пространства");
}

/// Транзитивно ли `sub` является подтипом `super` в сжатом пространстве
/// (ComputeIsSubtype эталона).
///
/// Вход: сжатые индексы. Выход: true для равенства или цепочки пар
/// [`SUBTYPING_PAIRS`]. Зависимости: [`SUBTYPING_PAIRS`],
/// [`condensed_index`]. Побочных эффектов нет.
pub fn compute_is_subtype(sub: u8, sup: u8) -> bool {
    if sub == sup {
        return true;
    }
    for (pair_sub, pair_sup) in SUBTYPING_PAIRS {
        let raw_sub = condensed_index(*pair_sub).unwrap();
        let raw_sup = condensed_index(*pair_sup).unwrap();
        if sub == raw_sub {
            if sup == raw_sup {
                return true;
            }
            if compute_is_subtype(raw_sup, sup) {
                return true;
            }
        }
    }
    false
}

/// Является ли один StandardType подтипом другого (SubtypeLookup эталона).
///
/// Вход: тип и предполагаемый надтип. Выход: true для bottom, top-надтипа,
/// равенства или отношения из [`compute_is_subtype`].
/// Зависимости: [`condensed_index`], [`compute_is_subtype`].
/// Побочных эффектов нет.
pub fn subtype_lookup(sub: StandardType, sup: StandardType) -> bool {
    if sub == StandardType::K_BOTTOM {
        return true;
    }
    if sup == StandardType::K_TOP {
        return true;
    }
    let Some(sub_condensed) = condensed_index(sub) else {
        return sub == sup;
    };
    let Some(sup_condensed) = condensed_index(sup) else {
        return false;
    };
    compute_is_subtype(sub_condensed, sup_condensed)
}

/// Родовой GenericKind для StandardType (ToGenericKind эталона).
///
/// Вход: StandardType. Выход: GenericKind из таблицы kValueTypeLookupMap.
/// Зависимости: [`GenericKind`]. Побочные эффекты: нет; паникует для
/// числового типа (DCHECK эталона).
pub fn to_generic_kind(type_of: StandardType) -> GenericKind {
    const LOOKUP: [GenericKind; 24] = [
        GenericKind::K_VOID,
        GenericKind::K_TOP,
        GenericKind::K_BOTTOM,
        GenericKind::K_EXTERN_STRING,
        GenericKind::K_NO_CONT,
        GenericKind::K_NO_EXN,
        GenericKind::K_NO_EXTERN,
        GenericKind::K_NO_FUNC,
        GenericKind::K_NO_WAITQUEUE,
        GenericKind::K_NONE,
        GenericKind::K_FUNC,
        GenericKind::K_ANY,
        GenericKind::K_EXTERN,
        GenericKind::K_EXN,
        GenericKind::K_CONT,
        GenericKind::K_WAITQUEUE,
        GenericKind::K_EQ,
        GenericKind::K_I31,
        GenericKind::K_STRUCT,
        GenericKind::K_ARRAY,
        GenericKind::K_STRING,
        GenericKind::K_STRING_VIEW_WTF8,
        GenericKind::K_STRING_VIEW_WTF16,
        GenericKind::K_STRING_VIEW_ITER,
    ];
    assert!(
        (type_of.index() as usize) < LOOKUP.len(),
        "ToGenericKind: не числовой StandardType"
    );
    LOOKUP[type_of.index() as usize]
}

/// Точность объединения двух типов (UnionExactness эталона).
///
/// Вход: модуль и два ссылочных ValueType. Выход: Exact, если оба exact с
/// эквивалентным индексом или exact совместим с none-видом; иначе Inexact
/// (kAnySubtype). Зависимости: [`equivalent_indices`], [`is_none_type_of`].
/// Побочные эффекты: паникует на числовом типе (assert в is_none_type_of).
pub fn union_exactness(module: &WasmModule, type1: ValueType, type2: ValueType) -> Exactness {
    if type1.is_exact() {
        if type2.is_exact() {
            let index1 = ModuleTypeIndex::from_index(type1.payload());
            let index2 = ModuleTypeIndex::from_index(type2.payload());
            return if equivalent_indices(module, index1, index2) {
                Exactness::Exact
            } else {
                Exactness::Inexact
            };
        }
        if is_none_type_of(type2) {
            return Exactness::Exact;
        }
    } else if type2.is_exact() && is_none_type_of(type1) {
        return Exactness::Exact;
    }
    Exactness::Inexact
}

/// Приводит тип к StandardType, трактуя индексированные ссылки как родовые
/// (UpcastToStandardType эталона).
///
/// Вход: ValueType. Выход: StandardType. Зависимости:
/// [`ValueType::standard_type`], [`ValueType::ref_type_kind`].
/// Побочные эффекты: нет; паникует для индексированной ссылки прочего вида
/// (UNREACHABLE эталона).
pub fn upcast_to_standard_type(type_of: ValueType) -> StandardType {
    if !type_of.has_index() {
        return type_of.standard_type();
    }
    match type_of.ref_type_kind() {
        RefTypeKind::Struct => StandardType::K_STRUCT,
        RefTypeKind::Array => StandardType::K_ARRAY,
        RefTypeKind::Function => StandardType::K_FUNC,
        RefTypeKind::Cont => StandardType::K_CONT,
        RefTypeKind::Other => panic!("UpcastToStandardType: индекс без родового вида"),
    }
}

/// Является ли generic-тип подтипом индексированных типов
/// (IsGenericSubtypeOfIndexedTypes эталона).
///
/// Вход: generic ValueType. Выход: true для null-вида или bottom.
/// Зависимости: [`is_null_kind`]. Побочные эффекты: нет; паникует на
/// не-generic (DCHECK эталона).
pub fn is_generic_subtype_of_indexed_types(type_of: ValueType) -> bool {
    assert!(
        type_of.is_generic(),
        "IsGenericSubtypeOfIndexedTypes: тип generic"
    );
    let kind = type_of.generic_kind();
    is_null_kind(kind) || kind == GenericKind::K_BOTTOM
}

#[cfg(test)]
mod tests {
    use super::super::wasm_canonical_value_type::CanonicalValueType;
    use super::super::wasm_module::WasmModule;
    use super::super::wasm_module_primitives::{CanonicalTypeIndex, ModuleTypeIndex};
    use super::super::wasm_standard_type::StandardType;
    use super::super::wasm_subtyping_helpers::*;
    use super::super::wasm_type_definition::TypeDefinition;
    use super::super::wasm_value_type::{
        Exactness, GenericKind, Nullability, NumericKind, RefTypeKind, SharedFlag, ValueType,
    };

    /// Модуль из трёх типов с каноническими индексами 5, 5 и 6.
    fn module() -> WasmModule {
        let mut module = WasmModule::new();
        for _ in 0..3 {
            module.add_type_for_testing(TypeDefinition::invalid());
        }
        module.isorecursive_canonical_type_ids[0] = CanonicalTypeIndex::from_index(5);
        module.isorecursive_canonical_type_ids[1] = CanonicalTypeIndex::from_index(5);
        module.isorecursive_canonical_type_ids[2] = CanonicalTypeIndex::from_index(6);
        module
    }

    /// Равные индексы или одинаковые канонические id эквивалентны.
    #[test]
    fn index_equivalence() {
        let module = module();
        let first = ModuleTypeIndex::from_index(0);
        let second = ModuleTypeIndex::from_index(1);
        let third = ModuleTypeIndex::from_index(2);
        assert!(equivalent_indices(&module, first, first));
        assert!(equivalent_indices(&module, first, second));
        assert!(!equivalent_indices(&module, first, third));
    }

    /// Числовой тип остаётся своим StandardType, индексированные ссылки
    /// приводятся к родовому виду.
    #[test]
    fn upcast_variants() {
        assert_eq!(
            upcast_to_standard_type(ValueType::primitive(NumericKind::K_I32)),
            StandardType::K_I32
        );
        let struct_ref = CanonicalValueType::ref_(
            CanonicalTypeIndex::from_index(0),
            SharedFlag::Unshared,
            RefTypeKind::Struct,
        )
        .value_type();
        assert_eq!(upcast_to_standard_type(struct_ref), StandardType::K_STRUCT);
        let function_ref = CanonicalValueType::ref_null(
            CanonicalTypeIndex::from_index(0),
            SharedFlag::Unshared,
            RefTypeKind::Function,
        )
        .value_type();
        assert_eq!(upcast_to_standard_type(function_ref), StandardType::K_FUNC);
        let array_ref = CanonicalValueType::ref_(
            CanonicalTypeIndex::from_index(0),
            SharedFlag::Unshared,
            RefTypeKind::Array,
        )
        .value_type();
        assert_eq!(upcast_to_standard_type(array_ref), StandardType::K_ARRAY);
        let cont_ref = CanonicalValueType::ref_(
            CanonicalTypeIndex::from_index(0),
            SharedFlag::Unshared,
            RefTypeKind::Cont,
        )
        .value_type();
        assert_eq!(upcast_to_standard_type(cont_ref), StandardType::K_CONT);
    }

    /// Индексированная ссылка прочего вида не имеет StandardType.
    #[test]
    #[should_panic]
    fn upcast_other_indexed_panics() {
        let other = CanonicalValueType::ref_(
            CanonicalTypeIndex::from_index(0),
            SharedFlag::Unshared,
            RefTypeKind::Other,
        )
        .value_type();
        let _ = upcast_to_standard_type(other);
    }

    /// Пары подтипирования заданы, а членство в отношении определяется по
    /// любому концу пары.
    #[test]
    fn subtype_relation_membership() {
        assert_eq!(SUBTYPING_PAIRS.len(), 15);
        assert!(!not_in_subtype_relation(StandardType::K_EQ));
        assert!(!not_in_subtype_relation(StandardType::K_ANY));
        assert!(not_in_subtype_relation(StandardType::K_VOID));
        assert!(not_in_subtype_relation(StandardType::K_STRING_VIEW_WTF8));
        assert!(not_in_subtype_relation(StandardType::K_I32));
    }

    /// Сжатое пространство: все типы отношения получают уникальные индексы
    /// 0..18 и переводятся обратно; прочие дают None.
    #[test]
    fn condensed_index_space() {
        let mut types = Vec::new();
        for (sub, sup) in SUBTYPING_PAIRS {
            if !types.contains(sub) {
                types.push(*sub);
            }
            if !types.contains(sup) {
                types.push(*sup);
            }
        }
        let mut indices = Vec::new();
        for type_of in types {
            let condensed = condensed_index(type_of).unwrap();
            assert_eq!(condensed_to_standard(condensed), type_of);
            indices.push(condensed);
        }
        indices.sort_unstable();
        assert_eq!(indices, (0u8..18).collect::<Vec<_>>());
        assert_eq!(condensed_index(StandardType::K_VOID), None);
        assert_eq!(condensed_index(StandardType::K_I32), None);
    }

    /// Индекс вне сжатого пространства паникует (UNREACHABLE эталона).
    #[test]
    #[should_panic]
    fn condensed_out_of_range_panics() {
        let _ = condensed_to_standard(18);
    }

    /// Отношение подтипирования: прямые пары, транзитивность, bottom/top и
    /// несвязанные типы.
    #[test]
    fn subtype_lookup_transitive() {
        assert!(subtype_lookup(StandardType::K_BOTTOM, StandardType::K_FUNC));
        assert!(subtype_lookup(StandardType::K_FUNC, StandardType::K_TOP));
        assert!(subtype_lookup(StandardType::K_NONE, StandardType::K_ANY));
        assert!(subtype_lookup(StandardType::K_NONE, StandardType::K_STRING));
        assert!(subtype_lookup(StandardType::K_STRUCT, StandardType::K_EQ));
        assert!(subtype_lookup(StandardType::K_NO_FUNC, StandardType::K_FUNC));
        assert!(!subtype_lookup(StandardType::K_FUNC, StandardType::K_EXTERN));
        assert!(!subtype_lookup(StandardType::K_EQ, StandardType::K_STRUCT));
        assert!(subtype_lookup(
            StandardType::K_STRING_VIEW_WTF8,
            StandardType::K_STRING_VIEW_WTF8
        ));
        assert!(!subtype_lookup(
            StandardType::K_STRING_VIEW_WTF8,
            StandardType::K_ANY
        ));
    }

    /// ToGenericKind: каждый родовой StandardType даёт свой GenericKind.
    #[test]
    fn generic_kinds() {
        let cases = [
            (StandardType::K_VOID, GenericKind::K_VOID),
            (StandardType::K_TOP, GenericKind::K_TOP),
            (StandardType::K_BOTTOM, GenericKind::K_BOTTOM),
            (StandardType::K_EXTERN_STRING, GenericKind::K_EXTERN_STRING),
            (StandardType::K_NO_CONT, GenericKind::K_NO_CONT),
            (StandardType::K_NO_EXN, GenericKind::K_NO_EXN),
            (StandardType::K_NO_EXTERN, GenericKind::K_NO_EXTERN),
            (StandardType::K_NO_FUNC, GenericKind::K_NO_FUNC),
            (StandardType::K_NO_WAITQUEUE, GenericKind::K_NO_WAITQUEUE),
            (StandardType::K_NONE, GenericKind::K_NONE),
            (StandardType::K_FUNC, GenericKind::K_FUNC),
            (StandardType::K_ANY, GenericKind::K_ANY),
            (StandardType::K_EXTERN, GenericKind::K_EXTERN),
            (StandardType::K_EXN, GenericKind::K_EXN),
            (StandardType::K_CONT, GenericKind::K_CONT),
            (StandardType::K_WAITQUEUE, GenericKind::K_WAITQUEUE),
            (StandardType::K_EQ, GenericKind::K_EQ),
            (StandardType::K_I31, GenericKind::K_I31),
            (StandardType::K_STRUCT, GenericKind::K_STRUCT),
            (StandardType::K_ARRAY, GenericKind::K_ARRAY),
            (StandardType::K_STRING, GenericKind::K_STRING),
            (StandardType::K_STRING_VIEW_WTF8, GenericKind::K_STRING_VIEW_WTF8),
            (StandardType::K_STRING_VIEW_WTF16, GenericKind::K_STRING_VIEW_WTF16),
            (StandardType::K_STRING_VIEW_ITER, GenericKind::K_STRING_VIEW_ITER),
        ];
        for (standard, generic) in cases {
            assert_eq!(to_generic_kind(standard), generic);
        }
    }

    /// Числовой StandardType не имеет GenericKind (DCHECK эталона).
    #[test]
    #[should_panic]
    fn generic_kind_of_numeric_panics() {
        let _ = to_generic_kind(StandardType::K_I32);
    }

    /// UnionExactness: exact сохраняется только для одного индекса или
    /// exact + none-вида.
    #[test]
    fn union_exactness_cases() {
        let module = module();
        let exact0 = CanonicalValueType::ref_(
            CanonicalTypeIndex::from_index(0),
            SharedFlag::Unshared,
            RefTypeKind::Struct,
        )
        .as_exact(Exactness::Exact)
        .value_type();
        let exact1 = CanonicalValueType::ref_(
            CanonicalTypeIndex::from_index(1),
            SharedFlag::Unshared,
            RefTypeKind::Struct,
        )
        .as_exact(Exactness::Exact)
        .value_type();
        let exact2 = CanonicalValueType::ref_(
            CanonicalTypeIndex::from_index(2),
            SharedFlag::Unshared,
            RefTypeKind::Struct,
        )
        .as_exact(Exactness::Exact)
        .value_type();
        let plain = CanonicalValueType::ref_(
            CanonicalTypeIndex::from_index(0),
            SharedFlag::Unshared,
            RefTypeKind::Struct,
        )
        .value_type();
        let none = ValueType::generic(
            GenericKind::K_NONE,
            Nullability::Nullable,
            SharedFlag::Unshared,
        );
        assert_eq!(union_exactness(&module, exact0, exact0), Exactness::Exact);
        assert_eq!(union_exactness(&module, exact0, exact1), Exactness::Exact);
        assert_eq!(union_exactness(&module, exact0, exact2), Exactness::Inexact);
        assert_eq!(union_exactness(&module, exact0, none), Exactness::Exact);
        assert_eq!(union_exactness(&module, none, exact2), Exactness::Exact);
        assert_eq!(union_exactness(&module, exact0, plain), Exactness::Inexact);
        assert_eq!(union_exactness(&module, plain, exact0), Exactness::Inexact);
        assert_eq!(union_exactness(&module, plain, plain), Exactness::Inexact);
    }

    /// Nullable generic и bottom являются подтипами индексированных типов,
    /// обычный generic — нет.
    #[test]
    fn generic_subtype_of_indexed_types() {
        let none = ValueType::generic(
            GenericKind::K_NONE,
            Nullability::Nullable,
            SharedFlag::Unshared,
        );
        assert!(is_generic_subtype_of_indexed_types(none));
        let bottom = ValueType::generic(
            GenericKind::K_BOTTOM,
            Nullability::Nullable,
            SharedFlag::Unshared,
        );
        assert!(is_generic_subtype_of_indexed_types(bottom));
        let function = ValueType::generic(
            GenericKind::K_FUNC,
            Nullability::Nullable,
            SharedFlag::Unshared,
        );
        assert!(!is_generic_subtype_of_indexed_types(function));
    }
}
