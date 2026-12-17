//! `wasm::WasmInitExpr` (`wasm-init-expr.h`) эталона R0: константное
//! выражение инициализации с union Immediate и операндами.
//!
//! Вход: значения immediate и операнды.
//! Выход: оператор, immediate, операнды, heap-тип.
//! Зависимости: [`super::wasm_value_type`].
//! Побочные эффекты: нет.
//! Zone-аллокация операндов моделируется Vec; heap_type хранится как
//! сырые биты.
//! Безопасности: unsafe нет.


use super::wasm_value_type::{NumericKind, ValueType};

/// Оператор константного выражения (WasmInitExpr::Operator эталона).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum InitExprOperator {
    /// global.get
    GlobalGet,
    /// i32.const
    I32Const,
    /// i64.const
    I64Const,
    /// f32.const
    F32Const,
    /// f64.const
    F64Const,
    /// v128.const
    S128Const,
    /// i32.add
    I32Add,
    /// i32.sub
    I32Sub,
    /// i32.mul
    I32Mul,
    /// i64.add
    I64Add,
    /// i64.sub
    I64Sub,
    /// i64.mul
    I64Mul,
    /// ref.null
    RefNullConst,
    /// ref.func
    RefFuncConst,
    /// struct.new
    StructNew,
    /// struct.new_default
    StructNewDefault,
    /// struct.new_desc
    StructNewDesc,
    /// struct.new_default_desc
    StructNewDefaultDesc,
    /// array.new
    ArrayNew,
    /// array.new_default
    ArrayNewDefault,
    /// array.new_fixed
    ArrayNewFixed,
    /// ref.i31
    RefI31,
    /// string.const
    StringConst,
    /// any.convert_extern
    AnyConvertExtern,
    /// extern.convert_any
    ExternConvertAny,
}

/// Union Immediate эталона: 16-байтное хранилище с типизированным чтением.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct Immediate {
    bytes: [u8; 16],
}

impl Immediate {
    /// Значение из байтов размера типа в начале хранилища.
    fn from_bytes(bytes: &[u8]) -> Self {
        assert!(bytes.len() <= 16, "Immediate: значение помещается");
        let mut storage = [0u8; 16];
        storage[..bytes.len()].copy_from_slice(bytes);
        Self { bytes: storage }
    }

    /// i32-константа.
    pub fn from_i32(value: i32) -> Self {
        Self::from_bytes(&value.to_ne_bytes())
    }

    /// i64-константа.
    pub fn from_i64(value: i64) -> Self {
        Self::from_bytes(&value.to_ne_bytes())
    }

    /// f32-константа.
    pub fn from_f32(value: f32) -> Self {
        Self::from_bytes(&value.to_ne_bytes())
    }

    /// f64-константа.
    pub fn from_f64(value: f64) -> Self {
        Self::from_bytes(&value.to_ne_bytes())
    }

    /// 16 байт SIMD.
    pub fn from_s128(value: [u8; 16]) -> Self {
        Self { bytes: value }
    }

    /// Индекс или heap-тип.
    pub fn from_index(value: u32) -> Self {
        Self::from_bytes(&value.to_ne_bytes())
    }

    /// Чтение i32 из хранилища.
    pub fn i32_const(&self) -> i32 {
        let mut bytes = [0u8; 4];
        bytes.copy_from_slice(&self.bytes[..4]);
        i32::from_ne_bytes(bytes)
    }

    /// Чтение i64 из хранилища.
    pub fn i64_const(&self) -> i64 {
        let mut bytes = [0u8; 8];
        bytes.copy_from_slice(&self.bytes[..8]);
        i64::from_ne_bytes(bytes)
    }

    /// Чтение f32 из хранилища.
    pub fn f32_const(&self) -> f32 {
        let mut bytes = [0u8; 4];
        bytes.copy_from_slice(&self.bytes[..4]);
        f32::from_ne_bytes(bytes)
    }

    /// Чтение f64 из хранилища.
    pub fn f64_const(&self) -> f64 {
        let mut bytes = [0u8; 8];
        bytes.copy_from_slice(&self.bytes[..8]);
        f64::from_ne_bytes(bytes)
    }

    /// Чтение 16 байт SIMD.
    pub fn s128_const(&self) -> [u8; 16] {
        self.bytes
    }

    /// Чтение индекса.
    pub fn index(&self) -> u32 {
        let mut bytes = [0u8; 4];
        bytes.copy_from_slice(&self.bytes[..4]);
        u32::from_ne_bytes(bytes)
    }

    /// Чтение heap-типа (то же поле union, что индекс).
    pub fn heap_type(&self) -> u32 {
        self.index()
    }
}

/// Константное выражение инициализации.
#[derive(Debug, Clone, PartialEq)]
pub struct WasmInitExpr {
    kind: InitExprOperator,
    immediate: Immediate,
    operands: Vec<WasmInitExpr>,
}

impl WasmInitExpr {
    /// Выражение с immediate и операндами.
    fn with_immediate(kind: InitExprOperator, immediate: Immediate) -> Self {
        Self {
            kind,
            immediate,
            operands: Vec::new(),
        }
    }

    /// Оператор выражения.
    pub fn kind(&self) -> InitExprOperator {
        self.kind
    }

    /// Немедленное значение.
    pub fn immediate(&self) -> Immediate {
        self.immediate
    }

    /// Операнды.
    pub fn operands(&self) -> &[WasmInitExpr] {
        &self.operands
    }

    /// Heap-тип ref.null (чтение union как heap_type_).
    pub fn heap_type(&self) -> u32 {
        self.immediate.heap_type()
    }

    /// i32-константа.
    pub fn i32_const(value: i32) -> Self {
        Self::with_immediate(InitExprOperator::I32Const, Immediate::from_i32(value))
    }

    /// i64-константа.
    pub fn i64_const(value: i64) -> Self {
        Self::with_immediate(InitExprOperator::I64Const, Immediate::from_i64(value))
    }

    /// f32-константа.
    pub fn f32_const(value: f32) -> Self {
        Self::with_immediate(InitExprOperator::F32Const, Immediate::from_f32(value))
    }

    /// f64-константа.
    pub fn f64_const(value: f64) -> Self {
        Self::with_immediate(InitExprOperator::F64Const, Immediate::from_f64(value))
    }

    /// v128-константа.
    pub fn s128_const(value: [u8; 16]) -> Self {
        Self::with_immediate(InitExprOperator::S128Const, Immediate::from_s128(value))
    }

    /// global.get по индексу.
    pub fn global_get(index: u32) -> Self {
        Self::with_immediate(InitExprOperator::GlobalGet, Immediate::from_index(index))
    }

    /// ref.func по индексу.
    pub fn ref_func_const(index: u32) -> Self {
        Self::with_immediate(InitExprOperator::RefFuncConst, Immediate::from_index(index))
    }

    /// ref.null по сырым битам heap-типа.
    pub fn ref_null_const(heap_type_raw: u32) -> Self {
        Self::with_immediate(InitExprOperator::RefNullConst, Immediate::from_index(heap_type_raw))
    }

    /// string.const по индексу.
    pub fn string_const(index: u32) -> Self {
        Self::with_immediate(InitExprOperator::StringConst, Immediate::from_index(index))
    }

    /// Бинарная операция над двумя выражениями (DCHECK вида как assert).
    pub fn binop(op: InitExprOperator, lhs: WasmInitExpr, rhs: WasmInitExpr) -> Self {
        assert!(
            matches!(
                op,
                InitExprOperator::I32Add
                    | InitExprOperator::I32Sub
                    | InitExprOperator::I32Mul
                    | InitExprOperator::I64Add
                    | InitExprOperator::I64Sub
                    | InitExprOperator::I64Mul
            ),
            "WasmInitExpr::Binop: только числовые бинарные операции"
        );
        let mut expr = Self::with_immediate(op, Immediate::default());
        expr.operands = vec![lhs, rhs];
        expr
    }

    /// struct.new по индексу типа с элементами.
    pub fn struct_new(index: u32, elements: Vec<WasmInitExpr>) -> Self {
        let mut expr = Self::with_immediate(InitExprOperator::StructNew, Immediate::from_index(index));
        expr.operands = elements;
        expr
    }

    /// struct.new_desc по индексу типа с элементами.
    pub fn struct_new_desc(index: u32, elements: Vec<WasmInitExpr>) -> Self {
        let mut expr = Self::with_immediate(InitExprOperator::StructNewDesc, Immediate::from_index(index));
        expr.operands = elements;
        expr
    }

    /// struct.new_default по индексу типа.
    pub fn struct_new_default(index: u32) -> Self {
        Self::with_immediate(InitExprOperator::StructNewDefault, Immediate::from_index(index))
    }

    /// struct.new_default_desc с дескриптором.
    pub fn struct_new_default_desc(index: u32, descriptor: WasmInitExpr) -> Self {
        let mut expr = Self::with_immediate(
            InitExprOperator::StructNewDefaultDesc,
            Immediate::from_index(index),
        );
        expr.operands = vec![descriptor];
        expr
    }

    /// array.new: начальное значение и длина.
    pub fn array_new(index: u32, initial: WasmInitExpr, length: WasmInitExpr) -> Self {
        let mut expr = Self::with_immediate(InitExprOperator::ArrayNew, Immediate::from_index(index));
        expr.operands = vec![initial, length];
        expr
    }

    /// array.new_default с длиной.
    pub fn array_new_default(index: u32, length: WasmInitExpr) -> Self {
        let mut expr = Self::with_immediate(InitExprOperator::ArrayNewDefault, Immediate::from_index(index));
        expr.operands = vec![length];
        expr
    }

    /// array.new_fixed с элементами.
    pub fn array_new_fixed(index: u32, elements: Vec<WasmInitExpr>) -> Self {
        let mut expr = Self::with_immediate(InitExprOperator::ArrayNewFixed, Immediate::from_index(index));
        expr.operands = elements;
        expr
    }

    /// ref.i31 от значения.
    pub fn ref_i31(value: WasmInitExpr) -> Self {
        let mut expr = Self::with_immediate(InitExprOperator::RefI31, Immediate::default());
        expr.operands = vec![value];
        expr
    }

    /// any.convert_extern от аргумента.
    pub fn any_convert_extern(arg: WasmInitExpr) -> Self {
        let mut expr = Self::with_immediate(InitExprOperator::AnyConvertExtern, Immediate::default());
        expr.operands = vec![arg];
        expr
    }

    /// extern.convert_any от аргумента.
    pub fn extern_convert_any(arg: WasmInitExpr) -> Self {
        let mut expr = Self::with_immediate(InitExprOperator::ExternConvertAny, Immediate::default());
        expr.operands = vec![arg];
        expr
    }
}

/// Значение по умолчанию для типа (DefaultValue эталона): нули числовых
/// видов, ref.null для nullable-ссылки; для прочих UNREACHABLE.
pub fn default_value_of(type_of: ValueType) -> WasmInitExpr {
    if type_of.is_numeric() {
        let kind = type_of.numeric_kind();
        if kind.raw() == NumericKind::K_I8.raw()
            || kind.raw() == NumericKind::K_I16.raw()
            || kind.raw() == NumericKind::K_I32.raw()
        {
            return WasmInitExpr::i32_const(0);
        }
        if kind.raw() == NumericKind::K_I64.raw() {
            return WasmInitExpr::i64_const(0);
        }
        if kind.raw() == NumericKind::K_F16.raw() || kind.raw() == NumericKind::K_F32.raw() {
            return WasmInitExpr::f32_const(0.0);
        }
        if kind.raw() == NumericKind::K_F64.raw() {
            return WasmInitExpr::f64_const(0.0);
        }
        assert!(kind.raw() == NumericKind::K_S128.raw(), "DefaultValue: числовой вид");
        return WasmInitExpr::s128_const([0u8; 16]);
    }
    assert!(type_of.is_ref(), "DefaultValue: только числовой или ссылочный тип");
    assert!(type_of.is_nullable(), "DefaultValue: ref.null для nullable");
    assert!(!type_of.has_index(), "DefaultValue: индексированный heap-тип слоя типов");
    WasmInitExpr::ref_null_const(type_of.generic_kind().raw())
}

#[cfg(test)]
mod tests {
    use super::super::wasm_init_expr::*;
    use super::super::wasm_value_type::{GenericKind, Nullability, NumericKind, SharedFlag, ValueType};

    /// Числовые конструкторы и чтение immediate.
    #[test]
    fn numeric_values() {
        let i32_value = WasmInitExpr::i32_const(-7);
        assert_eq!(i32_value.kind(), InitExprOperator::I32Const);
        assert_eq!(i32_value.immediate().i32_const(), -7);
        assert!(i32_value.operands().is_empty());
        let i64_value = WasmInitExpr::i64_const(i64::MIN);
        assert_eq!(i64_value.immediate().i64_const(), i64::MIN);
        let f32_value = WasmInitExpr::f32_const(1.5);
        assert_eq!(f32_value.immediate().f32_const(), 1.5);
        let f64_value = WasmInitExpr::f64_const(-2.25);
        assert_eq!(f64_value.immediate().f64_const(), -2.25);
        let s128_value = WasmInitExpr::s128_const([7u8; 16]);
        assert_eq!(s128_value.immediate().s128_const(), [7u8; 16]);
    }

    /// Индексные конструкторы и чтение heap-типа из union.
    #[test]
    fn index_values() {
        assert_eq!(WasmInitExpr::global_get(3).immediate().index(), 3);
        assert_eq!(WasmInitExpr::ref_func_const(4).immediate().index(), 4);
        assert_eq!(WasmInitExpr::string_const(5).immediate().index(), 5);
        let null = WasmInitExpr::ref_null_const(GenericKind::K_ANY.raw());
        assert_eq!(null.kind(), InitExprOperator::RefNullConst);
        assert_eq!(null.heap_type(), GenericKind::K_ANY.raw());
        assert_eq!(null.immediate().heap_type(), null.immediate().index());
    }

    /// Бинарные операции: два операнда и DCHECK вида.
    #[test]
    fn binops() {
        let sum = WasmInitExpr::binop(
            InitExprOperator::I32Add,
            WasmInitExpr::i32_const(1),
            WasmInitExpr::i32_const(2),
        );
        assert_eq!(sum.kind(), InitExprOperator::I32Add);
        assert_eq!(sum.operands().len(), 2);
        assert_eq!(sum.operands()[0].immediate().i32_const(), 1);
    }

    /// Недопустимый оператор бинарной операции паникует.
    #[test]
    #[should_panic]
    fn binop_wrong_operator_panics() {
        let _ = WasmInitExpr::binop(
            InitExprOperator::GlobalGet,
            WasmInitExpr::i32_const(1),
            WasmInitExpr::i32_const(2),
        );
    }

    /// Агрегатные конструкторы: элементы и индексы типов.
    #[test]
    fn aggregate_values() {
        let fields = vec![WasmInitExpr::i32_const(1), WasmInitExpr::f64_const(2.0)];
        let new = WasmInitExpr::struct_new(9, fields.clone());
        assert_eq!(new.kind(), InitExprOperator::StructNew);
        assert_eq!(new.immediate().index(), 9);
        assert_eq!(new.operands(), fields.as_slice());
        let array = WasmInitExpr::array_new(3, WasmInitExpr::i32_const(5), WasmInitExpr::i32_const(2));
        assert_eq!(array.kind(), InitExprOperator::ArrayNew);
        assert_eq!(array.operands().len(), 2);
        let fixed = WasmInitExpr::array_new_fixed(4, vec![WasmInitExpr::i64_const(7)]);
        assert_eq!(fixed.immediate().index(), 4);
        assert_eq!(fixed.operands().len(), 1);
        let with_desc = WasmInitExpr::struct_new_default_desc(
            2,
            WasmInitExpr::ref_func_const(1),
        );
        assert_eq!(with_desc.kind(), InitExprOperator::StructNewDefaultDesc);
        assert_eq!(with_desc.operands().len(), 1);
    }

    /// Значение по умолчанию для числовых типов и nullable-ссылки.
    #[test]
    fn default_values() {
        let i32_default = default_value_of(ValueType::primitive(NumericKind::K_I32));
        assert_eq!(i32_default.immediate().i32_const(), 0);
        let i64_default = default_value_of(ValueType::primitive(NumericKind::K_I64));
        assert_eq!(i64_default.immediate().i64_const(), 0);
        let f32_default = default_value_of(ValueType::primitive(NumericKind::K_F32));
        assert_eq!(f32_default.immediate().f32_const(), 0.0);
        let f64_default = default_value_of(ValueType::primitive(NumericKind::K_F64));
        assert_eq!(f64_default.immediate().f64_const(), 0.0);
        let s128_default = default_value_of(ValueType::primitive(NumericKind::K_S128));
        assert_eq!(s128_default.immediate().s128_const(), [0u8; 16]);
        let ref_default = default_value_of(ValueType::generic(
            GenericKind::K_ANY,
            Nullability::Nullable,
            SharedFlag::Unshared,
        ));
        assert_eq!(ref_default.kind(), InitExprOperator::RefNullConst);
        assert_eq!(ref_default.heap_type(), GenericKind::K_ANY.raw());
    }

    /// Не-nullable ссылка не имеет значения по умолчанию (UNREACHABLE).
    #[test]
    #[should_panic]
    fn default_value_non_nullable_ref_panics() {
        let _ = default_value_of(ValueType::generic(
            GenericKind::K_ANY,
            Nullability::NonNullable,
            SharedFlag::Unshared,
        ));
    }
}
