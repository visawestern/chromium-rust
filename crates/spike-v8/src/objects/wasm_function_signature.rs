//! `wasm::FunctionSig` = `Signature<ValueType>` (`signature.h`) эталона
//! R0: счётчики, доступ к возвратам и параметрам, срезы, равенство и хеш.
//!
//! Вход: числа возвратов/параметров и их представления ValueType.
//! Выход: сигнатура функции с доступом и хешем.
//! Зависимости: [`super::wasm_value_type`], [`crate::base::hashing`].
//! Побочные эффекты: нет; паника при неверном числе reps и границах.
//! В эталоне reps живут во внешнем хранилище/зоне; в Rust сигнатура
//! владеет вектором.
//! Безопасности: unsafe нет.


use super::wasm_value_type::ValueType;
use crate::base::hashing::{hash32, Hasher, V8Hash};

impl V8Hash for ValueType {
    /// Хеш значения по сырому 32-битному полю.
    fn v8_hash(&self) -> usize {
        hash32(self.bits()) as usize
    }
}

/// Сигнатура функции wasm: возвраты затем параметры в одном векторе.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct FunctionSignature {
    return_count: usize,
    parameter_count: usize,
    reps: Vec<ValueType>,
}

impl FunctionSignature {
    /// Конструктор с DCHECK длины reps (число возвратов и параметров).
    pub fn new(return_count: usize, parameter_count: usize, reps: Vec<ValueType>) -> Self {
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

    /// Число возвратов.
    pub const fn return_count(&self) -> usize {
        self.return_count
    }

    /// Число параметров.
    pub const fn parameter_count(&self) -> usize {
        self.parameter_count
    }

    /// Параметр по индексу (SBXCHECK границ как assert).
    pub fn get_param(&self, index: usize) -> ValueType {
        assert!(index < self.parameter_count, "Signature: параметр в пределах");
        self.reps[self.return_count + index]
    }

    /// Возврат по индексу (SBXCHECK границ как assert).
    pub fn get_return(&self, index: usize) -> ValueType {
        assert!(index < self.return_count, "Signature: возврат в пределах");
        self.reps[index]
    }

    /// Есть ли элемент среди reps.
    pub fn contains(&self, element: ValueType) -> bool {
        self.all().contains(&element)
    }

    /// Параметры срезом.
    pub fn parameters(&self) -> &[ValueType] {
        &self.reps[self.return_count..]
    }

    /// Возвраты срезом.
    pub fn returns(&self) -> &[ValueType] {
        &self.reps[..self.return_count]
    }

    /// Все reps: возвраты затем параметры.
    pub fn all(&self) -> &[ValueType] {
        &self.reps
    }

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

    /// Проверяет DCHECK числа reps конструктора.
    #[test]
    #[should_panic]
    fn signature_wrong_rep_count_panics() {
        let _ = FunctionSignature::new(1, 2, vec![i32()]);
    }
}
