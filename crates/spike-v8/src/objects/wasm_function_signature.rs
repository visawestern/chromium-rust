//! `wasm::FunctionSig` = `Signature<ValueType>` (`signature.h`) эталона
//! R0: счётчики, доступ к возвратам и параметрам, срезы, равенство и хеш.
//!
//! Вход: числа возвратов/параметров и их представления ValueType.
//! Выход: сигнатура функции с доступом, хешем, возвращаемым видом и
//! числовой эквивалентностью.
//! Зависимости: [`super::wasm_canonical_value_type`],
//! [`super::wasm_value_kind`], [`super::wasm_value_type`],
//! [`crate::base::hashing`].
//! Побочные эффекты: нет; паника при неверном числе reps и границах.
//! В эталоне reps живут во внешнем хранилище/зоне; в Rust сигнатура
//! владеет вектором.
//! Безопасности: unsafe нет.

use super::wasm_canonical_value_type::CanonicalValueType;
use super::wasm_value_kind::{value_kind_of, ValueKind};
use super::wasm_value_type::{NumericKind, ValueType};
use crate::base::hashing::{hash32, Hasher, V8Hash};

impl V8Hash for ValueType {
    /// Хеш значения по сырому 32-битному полю.
    fn v8_hash(&self) -> usize {
        hash32(self.bits()) as usize
    }
}

impl V8Hash for CanonicalValueType {
    /// Хеш канонического типа по сырому 32-битному полю.
    fn v8_hash(&self) -> usize {
        hash32(self.value_type().bits()) as usize
    }
}

/// Построитель сигнатуры (SignatureBuilder эталона): буфер на число
/// возвратов и параметров, курсоры заполнения.
#[derive(Debug, Clone)]
pub struct SignatureBuilderOf<T> {
    return_count: usize,
    parameter_count: usize,
    returns: Vec<Option<T>>,
    parameters: Vec<Option<T>>,
    rcursor: usize,
    pcursor: usize,
}

/// Построитель сигнатуры wasm-функции.
pub type SignatureBuilder = SignatureBuilderOf<ValueType>;

impl<T: Copy> SignatureBuilderOf<T> {
    /// Создаёт буфер под заданное число возвратов и параметров.
    pub fn new(return_count: usize, parameter_count: usize) -> Self {
        Self {
            return_count,
            parameter_count,
            returns: vec![None; return_count],
            parameters: vec![None; parameter_count],
            rcursor: 0,
            pcursor: 0,
        }
    }

    /// Добавляет возврат в текущую позицию (DCHECK курсора как assert).
    pub fn add_return(&mut self, value: T) {
        assert!(
            self.rcursor < self.return_count,
            "SignatureBuilder: возврат в пределах"
        );
        self.returns[self.rcursor] = Some(value);
        self.rcursor += 1;
    }

    /// Добавляет возврат по индексу, продвигая курсор до максимума.
    pub fn add_return_at(&mut self, index: usize, value: T) {
        assert!(
            index < self.return_count,
            "SignatureBuilder: индекс возврата в пределах"
        );
        self.returns[index] = Some(value);
        self.rcursor = self.rcursor.max(index + 1);
    }

    /// Добавляет параметр в текущую позицию.
    pub fn add_param(&mut self, value: T) {
        assert!(
            self.pcursor < self.parameter_count,
            "SignatureBuilder: параметр в пределах"
        );
        self.parameters[self.pcursor] = Some(value);
        self.pcursor += 1;
    }

    /// Добавляет параметр по индексу, продвигая курсор до максимума.
    pub fn add_param_at(&mut self, index: usize, value: T) {
        assert!(
            index < self.parameter_count,
            "SignatureBuilder: индекс параметра в пределах"
        );
        self.parameters[index] = Some(value);
        self.pcursor = self.pcursor.max(index + 1);
    }

    /// Завершает построение: все позиции заполнены (DCHECK эталона).
    pub fn get(self) -> SignatureOf<T> {
        assert_eq!(
            self.rcursor, self.return_count,
            "SignatureBuilder: все возвраты заданы"
        );
        assert_eq!(
            self.pcursor, self.parameter_count,
            "SignatureBuilder: все параметры заданы"
        );
        let mut reps = Vec::with_capacity(self.return_count + self.parameter_count);
        for value in self.returns {
            reps.push(value.expect("SignatureBuilder: возврат заполнен"));
        }
        for value in self.parameters {
            reps.push(value.expect("SignatureBuilder: параметр заполнен"));
        }
        SignatureOf::new(self.return_count, self.parameter_count, reps)
    }
}

/// Сигнатура: возвраты затем параметры в одном векторе (Signature<T>
/// эталона).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SignatureOf<T> {
    return_count: usize,
    parameter_count: usize,
    reps: Vec<T>,
}

/// Сигнатура wasm-функции (FunctionSig).
pub type FunctionSignature = SignatureOf<ValueType>;
/// Каноническая сигнатура (CanonicalSig).
pub type CanonicalSignature = SignatureOf<CanonicalValueType>;

/// Возвращаемый вид сигнатуры (WasmReturnTypeFromSignature эталона).
///
/// Вход: каноническая сигнатура. Выход: None без возвратов, иначе вид
/// единственного возврата (DCHECK одного возврата как assert).
/// Зависимости: [`value_kind_of`]. Побочных эффектов нет.
pub fn wasm_return_type_from_signature(signature: &CanonicalSignature) -> Option<ValueKind> {
    if signature.return_count() == 0 {
        return None;
    }
    assert_eq!(
        signature.return_count(),
        1,
        "WasmReturnTypeFromSignature: один возврат"
    );
    Some(value_kind_of(signature.get_return(0).value_type()))
}

/// Совпадают ли числовые типы канонической и обычной сигнатур
/// (EquivalentNumericSig эталона).
///
/// Вход: каноническая и обычная сигнатуры. Выход: true, если счётчики
/// совпадают, все канонические reps числовые и виды равны. Зависимости:
/// [`value_kind_of`]. Побочных эффектов нет.
pub fn equivalent_numeric_sig(
    canonical: &CanonicalSignature,
    function: &FunctionSignature,
) -> bool {
    if canonical.parameter_count() != function.parameter_count()
        || canonical.return_count() != function.return_count()
    {
        return false;
    }
    for (canonical_rep, function_rep) in canonical.all().iter().zip(function.all()) {
        let canonical_type = canonical_rep.value_type();
        if !canonical_type.is_numeric() {
            return false;
        }
        if value_kind_of(canonical_type) != value_kind_of(*function_rep) {
            return false;
        }
    }
    true
}

/// Заменяет вхождения типа в сигнатуре (ReplaceTypeInSig эталона).
///
/// Вход: сигнатура, заменяемый и новый типы, число замен на вхождение.
/// Выход: та же сигнатура (копия), если вхождений нет, иначе новая с
/// размноженными заменами. Зависимости: [`SignatureBuilderOf`].
/// Побочных эффектов нет; паникует при нулевом числе замен, если вхождения
/// есть.
pub fn replace_type_in_sig(
    signature: &FunctionSignature,
    from: ValueType,
    to: ValueType,
    num_replacements: usize,
) -> FunctionSignature {
    let param_occurrences = signature
        .parameters()
        .iter()
        .filter(|type_of| **type_of == from)
        .count();
    let return_occurrences = signature
        .returns()
        .iter()
        .filter(|type_of| **type_of == from)
        .count();
    if param_occurrences == 0 && return_occurrences == 0 {
        return signature.clone();
    }
    assert!(num_replacements > 0, "ReplaceTypeInSig: замены больше нуля");
    let mut builder = SignatureBuilderOf::new(
        signature.return_count() + return_occurrences * (num_replacements - 1),
        signature.parameter_count() + param_occurrences * (num_replacements - 1),
    );
    for result in signature.returns() {
        if *result == from {
            for _ in 0..num_replacements {
                builder.add_return(to);
            }
        } else {
            builder.add_return(*result);
        }
    }
    for parameter in signature.parameters() {
        if *parameter == from {
            for _ in 0..num_replacements {
                builder.add_param(to);
            }
        } else {
            builder.add_param(*parameter);
        }
    }
    builder.get()
}

/// Сигнатура с i64, размноженным в два i32 (GetI32Sig эталона).
///
/// Вход: сигнатура. Выход: сигнатура с заменой i64 → два i32.
/// Зависимости: [`replace_type_in_sig`]. Побочных эффектов нет.
pub fn get_i32_sig(signature: &FunctionSignature) -> FunctionSignature {
    replace_type_in_sig(
        signature,
        ValueType::primitive(NumericKind::K_I64),
        ValueType::primitive(NumericKind::K_I32),
        2,
    )
}

impl<T: Copy> SignatureOf<T> {
    /// Конструктор с DCHECK длины reps (число возвратов и параметров).
    pub fn new(return_count: usize, parameter_count: usize, reps: Vec<T>) -> Self {
        assert_eq!(
            reps.len(),
            return_count + parameter_count,
            "Signature: число reps равно сумме возвратов и параметров"
        );
        Self {
            return_count,
            parameter_count,
            reps,
        }
    }

    /// Строит сигнатуру из списков возвратов и параметров (Build эталона).
    pub fn build(returns: &[T], parameters: &[T]) -> Self {
        let mut builder = SignatureBuilderOf::new(returns.len(), parameters.len());
        for value in returns {
            builder.add_return(*value);
        }
        for value in parameters {
            builder.add_param(*value);
        }
        builder.get()
    }

    /// Число возвратов.
    pub const fn return_count(&self) -> usize {
        self.return_count
    }

    /// Число параметров.
    pub const fn parameter_count(&self) -> usize {
        self.parameter_count
    }

    /// Параметр по индексу (SBXCHECK границ как assert).
    pub fn get_param(&self, index: usize) -> T {
        assert!(
            index < self.parameter_count,
            "Signature: параметр в пределах"
        );
        self.reps[self.return_count + index]
    }

    /// Возврат по индексу (SBXCHECK границ как assert).
    pub fn get_return(&self, index: usize) -> T {
        assert!(index < self.return_count, "Signature: возврат в пределах");
        self.reps[index]
    }

    /// Параметры срезом.
    pub fn parameters(&self) -> &[T] {
        &self.reps[self.return_count..]
    }

    /// Возвраты срезом.
    pub fn returns(&self) -> &[T] {
        &self.reps[..self.return_count]
    }

}

impl<T> SignatureOf<T> {
    /// Все reps: возвраты затем параметры.
    pub fn all(&self) -> &[T] {
        &self.reps
    }
}

impl<T: PartialEq> SignatureOf<T> {
    /// Есть ли элемент среди reps.
    pub fn contains(&self, element: T) -> bool {
        self.all().contains(&element)
    }
}

impl<T: V8Hash> SignatureOf<T> {
    /// hash_value эталона: хеш по числу параметров и всем reps.
    pub fn hash_value(&self) -> usize {
        let mut hasher = Hasher::new();
        hasher.add(&self.parameter_count);
        hasher.add_range(self.all().iter());
        hasher.hash()
    }
}

#[cfg(test)]
mod tests {
    use super::super::wasm_function_signature::*;
    use super::super::wasm_value_type::{GenericKind, NumericKind, ValueType};

    /// Числовой i32.
    fn i32() -> ValueType {
        ValueType::primitive(NumericKind::K_I32)
    }

    /// Абстрактная ссылка anyref.
    fn anyref() -> ValueType {
        ValueType::from_bits(GenericKind::K_ANY.raw())
    }

    /// Возвращаемый вид и числовая эквивалентность канонической и обычной
    /// сигнатур.
    #[test]
    fn return_type_and_numeric_equivalence() {
        use super::super::wasm_canonical_value_type::CanonicalValueType;
        use super::super::wasm_value_kind::ValueKind;

        let canonical = CanonicalSignature::build(
            &[CanonicalValueType::primitive(NumericKind::K_I32)],
            &[
                CanonicalValueType::primitive(NumericKind::K_I32),
                CanonicalValueType::primitive(NumericKind::K_F64),
            ],
        );
        assert_eq!(
            wasm_return_type_from_signature(&canonical),
            Some(ValueKind::I32)
        );
        let empty = CanonicalSignature::build(&[], &[]);
        assert_eq!(wasm_return_type_from_signature(&empty), None);

        let function = FunctionSignature::build(
            &[i32()],
            &[i32(), ValueType::primitive(NumericKind::K_F64)],
        );
        assert!(equivalent_numeric_sig(&canonical, &function));
        let fewer_params = FunctionSignature::build(&[i32()], &[i32()]);
        assert!(!equivalent_numeric_sig(&canonical, &fewer_params));
        let different_kind = FunctionSignature::build(
            &[i32()],
            &[i32(), ValueType::primitive(NumericKind::K_F32)],
        );
        assert!(!equivalent_numeric_sig(&canonical, &different_kind));
        let reference = CanonicalSignature::build(
            &[CanonicalValueType::primitive(NumericKind::K_I32)],
            &[
                CanonicalValueType::ref_null(
                    super::super::wasm_module_primitives::CanonicalTypeIndex::from_index(0),
                    super::super::wasm_value_type::SharedFlag::Unshared,
                    super::super::wasm_value_type::RefTypeKind::Other,
                ),
                CanonicalValueType::primitive(NumericKind::K_F64),
            ],
        );
        assert!(!equivalent_numeric_sig(&reference, &function));
        let different_returns = FunctionSignature::build(
            &[],
            &[i32(), ValueType::primitive(NumericKind::K_F64)],
        );
        assert!(!equivalent_numeric_sig(&canonical, &different_returns));
    }

    /// Замена типа размножает вхождения, отсутствие вхождений возвращает
    /// копию, GetI32Sig заменяет i64 на два i32.
    #[test]
    fn replace_type_and_get_i32() {
        let i64_type = ValueType::primitive(NumericKind::K_I64);
        let f64_type = ValueType::primitive(NumericKind::K_F64);
        let signature = FunctionSignature::build(&[i64_type], &[i64_type, f64_type]);
        let replaced = replace_type_in_sig(&signature, i64_type, i32(), 2);
        assert_eq!(replaced.returns(), &[i32(), i32()]);
        assert_eq!(replaced.parameters(), &[i32(), i32(), f64_type]);
        let unchanged = replace_type_in_sig(&signature, anyref(), i32(), 2);
        assert_eq!(unchanged, signature);
        assert_eq!(get_i32_sig(&signature), replaced);
    }

    /// Нулевое число замен при наличии вхождений паникует.
    #[test]
    #[should_panic]
    fn zero_replacements_panics() {
        let i64_type = ValueType::primitive(NumericKind::K_I64);
        let signature = FunctionSignature::build(&[i64_type], &[]);
        let _ = replace_type_in_sig(&signature, i64_type, i32(), 0);
    }

    /// Более одного возврата нарушает DCHECK эталона.
    #[test]
    #[should_panic]
    fn multiple_returns_panic() {
        use super::super::wasm_canonical_value_type::CanonicalValueType;
        let signature = CanonicalSignature::build(
            &[
                CanonicalValueType::primitive(NumericKind::K_I32),
                CanonicalValueType::primitive(NumericKind::K_I32),
            ],
            &[],
        );
        let _ = wasm_return_type_from_signature(&signature);
    }

    /// Проверяет счётчики, доступ и срезы.
    #[test]
    fn signature_accessors() {
        let sig = FunctionSignature::new(1, 2, vec![i32(), anyref(), i32()]);
        assert_eq!(sig.return_count(), 1);
        assert_eq!(sig.parameter_count(), 2);
        assert_eq!(sig.get_return(0), i32());
        assert_eq!(sig.get_param(0), anyref());
        assert_eq!(sig.get_param(1), i32());
        assert_eq!(sig.returns(), &[i32()]);
        assert_eq!(sig.parameters(), &[anyref(), i32()]);
        assert_eq!(sig.all().len(), 3);
        assert!(sig.contains(anyref()));
        assert!(!sig.contains(ValueType::primitive(NumericKind::K_F64)));
    }

    /// Проверяет SBXCHECK границ параметра.
    #[test]
    #[should_panic]
    fn signature_param_out_of_bounds_panics() {
        let sig = FunctionSignature::new(1, 1, vec![i32(), i32()]);
        let _ = sig.get_param(1);
    }

    /// Проверяет равенство и хеш (хеш включает число параметров).
    #[test]
    fn signature_equality_and_hash() {
        let a = FunctionSignature::new(1, 1, vec![i32(), anyref()]);
        let b = FunctionSignature::new(1, 1, vec![i32(), anyref()]);
        let c = FunctionSignature::new(1, 1, vec![i32(), i32()]);
        let d = FunctionSignature::new(2, 0, vec![i32(), anyref()]);
        assert_eq!(a, b);
        assert_ne!(a, c);
        assert_ne!(a, d);
        assert_eq!(a.hash_value(), b.hash_value());
        assert_ne!(a.hash_value(), d.hash_value());
    }

    /// Проверяет построитель: последовательное добавление и Get.
    #[test]
    fn builder_sequential() {
        let mut builder = SignatureBuilder::new(1, 2);
        builder.add_return(i32());
        builder.add_param(anyref());
        builder.add_param(i32());
        assert_eq!(
            builder.get(),
            FunctionSignature::new(1, 2, vec![i32(), anyref(), i32()])
        );
    }

    /// Проверяет добавление по индексу с продвижением курсора до
    /// максимума.
    #[test]
    fn builder_at_index() {
        let mut builder = SignatureBuilder::new(2, 1);
        builder.add_return_at(1, ValueType::primitive(NumericKind::K_F64));
        builder.add_return_at(0, i32());
        builder.add_param_at(0, anyref());
        assert_eq!(
            builder.get(),
            FunctionSignature::new(
                2,
                1,
                vec![
                    i32(),
                    ValueType::primitive(NumericKind::K_F64),
                    anyref()
                ]
            )
        );
    }

    /// Проверяет статический Build.
    #[test]
    fn build_signature() {
        assert_eq!(
            FunctionSignature::build(&[i32()], &[anyref(), i32()]),
            FunctionSignature::new(1, 2, vec![i32(), anyref(), i32()])
        );
    }

    /// Проверяет DCHECK незаполненности в Get.
    #[test]
    #[should_panic]
    fn builder_incomplete_panics() {
        let mut builder = SignatureBuilder::new(1, 1);
        builder.add_return(i32());
        let _ = builder.get();
    }

    /// Проверяет DCHECK границ добавления.
    #[test]
    #[should_panic]
    fn builder_overflow_panics() {
        let mut builder = SignatureBuilder::new(1, 0);
        builder.add_return(i32());
        builder.add_return(i32());
    }

    /// Каноническая сигнатура: та же Signature<T> с CanonicalValueType.
    #[test]
    fn canonical_signature() {
        use super::super::wasm_canonical_value_type::CanonicalValueType;
        use super::super::wasm_module_primitives::CanonicalTypeIndex;
        use super::super::wasm_value_type::{RefTypeKind, SharedFlag};
        let any_ref = CanonicalValueType::ref_null(
            CanonicalTypeIndex::from_index(2),
            SharedFlag::Unshared,
            RefTypeKind::Other,
        );
        let signature = CanonicalSignature::new(0, 1, vec![any_ref]);
        assert_eq!(signature.return_count(), 0);
        assert_eq!(signature.parameter_count(), 1);
        assert_eq!(signature.get_param(0), any_ref);
        assert_eq!(signature.parameters(), &[any_ref]);
        let mut builder = SignatureBuilderOf::<CanonicalValueType>::new(0, 1);
        builder.add_param(any_ref);
        assert_eq!(builder.get(), signature);
        let _hash = signature.hash_value();
    }

    /// Проверяет DCHECK числа reps конструктора.
    #[test]
    #[should_panic]
    fn signature_wrong_rep_count_panics() {
        let _ = FunctionSignature::new(1, 2, vec![i32()]);
    }
}
