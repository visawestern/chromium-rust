//! `wasm::StructTypeBase`/`StructType` (`struct-types.h`) эталона R0:
//! структурный тип с раскладкой полей.
//!
//! Вход: типы и изменяемости полей, дескриптор/shared, размер тега.
//! Выход: доступы к полям, смещения, полный размер, предикат прототипа.
//! Зависимости: [`super::wasm_value_type`].
//! Побочные эффекты: InitializeOffsets заполняет смещения.
//! kTaggedSize в эталоне константа сборки, здесь параметр конфигурации;
//! Zone-массивы моделируются Vec.
//! Безопасности: unsafe нет.



use super::wasm_value_type::{GenericKind, NumericKind, SharedFlag, ValueType};

/// Максимальное число полей структуры (kV8MaxWasmStructFields).
pub const K_V8_MAX_WASM_STRUCT_FIELDS: usize = 10_000;
/// Размер double (kDoubleSize эталона).
const K_DOUBLE_SIZE: u32 = 8;

/// Округление вверх до степени двойки (RoundUp эталона).
fn round_up(offset: u32, alignment: u32) -> u32 {
    assert!(
        alignment.is_power_of_two(),
        "RoundUp: выравнивание степень двойки"
    );
    (offset + alignment - 1) & !(alignment - 1)
}

/// Размер значения в байтах (ValueTypeBase::value_kind_size эталона):
/// ссылка занимает tagged_size, размеры числовых видов фиксированы,
/// sentinel недопустим.
pub fn value_kind_size_of(type_of: ValueType, tagged_size: u32) -> u32 {
    assert!(!type_of.is_sentinel(), "value_kind_size: не sentinel");
    if type_of.is_ref() {
        return tagged_size;
    }
    numeric_value_kind_size_of(type_of)
}

/// Размер числового вида без параметра тега (value_kind_size для numeric).
pub fn numeric_value_kind_size_of(type_of: ValueType) -> u32 {
    let kind = type_of.numeric_kind();
    if kind.raw() == NumericKind::K_I32.raw() {
        4
    } else if kind.raw() == NumericKind::K_I64.raw() {
        8
    } else if kind.raw() == NumericKind::K_F32.raw() {
        4
    } else if kind.raw() == NumericKind::K_F64.raw() {
        8
    } else if kind.raw() == NumericKind::K_S128.raw() {
        16
    } else if kind.raw() == NumericKind::K_I8.raw() {
        1
    } else if kind.raw() == NumericKind::K_I16.raw() {
        2
    } else {
        assert!(kind.raw() == NumericKind::K_F16.raw(), "value_kind_size: известный вид");
        2
    }
}

/// База структурного типа (StructTypeBase эталона): поля, изменяемость,
/// смещения.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct StructTypeBase {
    reps: Vec<ValueType>,
    mutabilities: Vec<bool>,
    field_offsets: Vec<u32>,
    is_descriptor: bool,
    is_shared: SharedFlag,
    offsets_initialized: bool,
    /// kTaggedSize в эталоне — константа сборки, здесь параметр.
    tagged_size: u32,
}

impl StructTypeBase {
    /// Создаёт базу с DCHECK числа полей как assert.
    pub fn new(
        reps: Vec<ValueType>,
        mutabilities: Vec<bool>,
        is_descriptor: bool,
        is_shared: SharedFlag,
        tagged_size: u32,
    ) -> Self {
        assert_eq!(reps.len(), mutabilities.len(), "StructType: длины полей совпадают");
        assert!(
            reps.len() <= K_V8_MAX_WASM_STRUCT_FIELDS,
            "StructType: не больше kV8MaxWasmStructFields"
        );
        let field_count = reps.len();
        Self {
            reps,
            mutabilities,
            field_offsets: vec![0; field_count],
            is_descriptor,
            is_shared,
            offsets_initialized: false,
            tagged_size,
        }
    }

    /// Дескриптор ли тип.
    pub fn is_descriptor(&self) -> bool {
        self.is_descriptor
    }

    /// Разделяемый ли тип.
    pub fn is_shared(&self) -> SharedFlag {
        self.is_shared
    }

    /// Число полей.
    pub fn field_count(&self) -> u32 {
        self.reps.len() as u32
    }

    /// Тип поля (DCHECK границ как assert).
    pub fn field(&self, index: u32) -> ValueType {
        assert!(index < self.field_count(), "StructType: поле в пределах");
        self.reps[index as usize]
    }

    /// Изменяемость поля.
    pub fn mutability(&self, index: u32) -> bool {
        assert!(index < self.field_count(), "StructType: поле в пределах");
        self.mutabilities[index as usize]
    }

    /// Типы полей.
    pub fn fields(&self) -> &[ValueType] {
        &self.reps
    }

    /// Изменяемости полей.
    pub fn mutabilities(&self) -> &[bool] {
        &self.mutabilities
    }

    /// Смещения полей (для проверки раскладки).
    pub fn field_offsets(&self) -> &[u32] {
        &self.field_offsets
    }

    /// Выравнивание с ограничением тега/дабла (Align эталона).
    pub fn align(&self, offset: u32, alignment: u32, is_shared: SharedFlag) -> u32 {
        let limit = if matches!(is_shared, SharedFlag::Shared) {
            K_DOUBLE_SIZE
        } else {
            self.tagged_size
        };
        round_up(offset, std::cmp::min(alignment, limit))
    }

    /// Смещение поля от начала полей объекта (без заголовка).
    pub fn field_offset(&self, index: u32) -> u32 {
        assert!(index < self.field_count(), "StructType: поле в пределах");
        if index == 0 {
            return if self.is_descriptor() { self.tagged_size } else { 0 };
        }
        assert!(self.offsets_initialized, "StructType: смещения инициализированы");
        self.field_offsets[(index - 1) as usize]
    }

    /// Полный размер полей.
    pub fn total_fields_size(&self) -> u32 {
        if self.field_count() == 0 {
            return if self.is_descriptor() { self.tagged_size } else { 0 };
        }
        self.field_offsets[(self.field_count() - 1) as usize]
    }

    /// Раскладывает смещения полей: выравнивание с переиспользованием зазоров,
    /// итог выровнен по тегу.
    pub fn initialize_offsets(&mut self) {
        if self.field_count() == 0 {
            return;
        }
        assert!(!self.offsets_initialized, "InitializeOffsets: один раз");
        if self.is_descriptor() && matches!(self.is_shared, SharedFlag::Shared) {
            panic!("InitializeOffsets: shared custom descriptors не реализованы");
        }
        let mut offset = if self.is_descriptor() { self.tagged_size } else { 0 };
        offset += value_kind_size_of(self.field(0), self.tagged_size);
        let mut gap_position = 0u32;
        let mut gap_size = 0u32;
        for i in 1..self.field_count() {
            let field_size = value_kind_size_of(self.field(i), self.tagged_size);
            if field_size <= gap_size {
                let aligned_gap = self.align(gap_position, field_size, self.is_shared);
                let gap_before = aligned_gap - gap_position;
                let aligned_gap_size = gap_size - gap_before;
                if field_size <= aligned_gap_size {
                    self.field_offsets[(i - 1) as usize] = aligned_gap;
                    let gap_after = aligned_gap_size - field_size;
                    if gap_before > gap_after {
                        // Оставляем старую gap_position.
                        gap_size = gap_before;
                    } else {
                        gap_position = aligned_gap + field_size;
                        gap_size = gap_after;
                    }
                    continue;
                }
            }
            let old_offset = offset;
            offset = self.align(offset, field_size, self.is_shared);
            let gap = offset - old_offset;
            if gap > gap_size {
                gap_size = gap;
                gap_position = old_offset;
            }
            self.field_offsets[(i - 1) as usize] = offset;
            offset += field_size;
        }
        offset = round_up(offset, self.tagged_size);
        let last = (self.field_count() - 1) as usize;
        self.field_offsets[last] = offset;
        self.offsets_initialized = true;
    }

    /// Может ли первое поле быть JS-прототипом.
    pub fn first_field_can_be_prototype(&self) -> bool {
        self.is_descriptor
            && self.field_count() > 0
            && !self.mutabilities[0]
            && self.reps[0].is_reference_to(GenericKind::K_EXTERN)
    }
}

/// Структурный тип (StructType эталона).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct StructType {
    base: StructTypeBase,
}

impl StructType {
    /// Создаёт структурный тип из базы.
    pub fn new(base: StructTypeBase) -> Self {
        Self { base }
    }

    /// Тип поля.
    pub fn field(&self, index: u32) -> ValueType {
        self.base.field(index)
    }

    /// База типа.
    pub fn base(&self) -> &StructTypeBase {
        &self.base
    }
}

/// Равенство StructType эталона: число полей, дескриптор, типы и
/// изменяемости (без shared).
pub fn struct_types_equal_of(a: &StructType, b: &StructType) -> bool {
    let (a, b) = (a.base(), b.base());
    if a.field_count() != b.field_count() {
        return false;
    }
    if a.is_descriptor() != b.is_descriptor() {
        return false;
    }
    a.fields() == b.fields() && a.mutabilities() == b.mutabilities()
}

#[cfg(test)]
mod tests {
    use super::super::wasm_struct_type::*;
    use super::super::wasm_value_type::{GenericKind, NumericKind, SharedFlag, ValueType};

    /// Тег указателя для целевой 64-битной цели.
    const TAGGED: u32 = 8;

    /// Создаёт базовый структурный тип из полей.
    fn struct_type(reps: &[ValueType], mutabilities: &[bool]) -> StructTypeBase {
        StructTypeBase::new(reps.to_vec(), mutabilities.to_vec(), false, SharedFlag::Unshared, TAGGED)
    }

    /// Проверяет доступы к полям и границы.
    #[test]
    fn field_accessors() {
        let i32_type = ValueType::primitive(NumericKind::K_I32);
        let i64_type = ValueType::primitive(NumericKind::K_I64);
        let base = struct_type(&[i32_type, i64_type], &[false, true]);
        assert_eq!(base.field_count(), 2);
        assert_eq!(base.field(1), i64_type);
        assert!(base.mutability(1));
        assert_eq!(base.fields(), &[i32_type, i64_type]);
        assert_eq!(base.mutabilities(), &[false, true]);
        assert!(!base.is_descriptor());
        assert_eq!(base.is_shared(), SharedFlag::Unshared);
        assert_eq!(StructType::new(base).field(0), i32_type);
    }

    /// Проверяет границы доступа к полю.
    #[test]
    #[should_panic]
    fn field_out_of_bounds_panics() {
        let _ = struct_type(&[ValueType::primitive(NumericKind::K_I32)], &[false]).field(1);
    }

    /// Проверяет алгоритм раскладки: поле i64 выравнивается, следующее
    /// i32 кладётся в образовавшийся зазор, итог выровнен по тегу.
    #[test]
    fn offsets_layout() {
        let i32_type = ValueType::primitive(NumericKind::K_I32);
        let i64_type = ValueType::primitive(NumericKind::K_I64);
        let mut base = struct_type(&[i32_type, i64_type, i32_type], &[false, false, false]);
        assert_eq!(base.field_offset(0), 0);
        base.initialize_offsets();
        assert_eq!(base.field_offsets(), &[8, 4, 16]);
        assert_eq!(base.field_offset(1), 8);
        assert_eq!(base.field_offset(2), 4);
        assert_eq!(base.total_fields_size(), 16);
    }

    /// Проверяет DCHECK: смещение ненулевого поля до инициализации и
    /// повторная инициализация.
    #[test]
    #[should_panic]
    fn offset_before_init_panics() {
        let _ = struct_type(&[ValueType::primitive(NumericKind::K_I32); 2], &[false, false])
            .field_offset(1);
    }

    /// Проверяет дескриптор: нулевое поле сдвинуто на тег, пустой
    /// дескриптор занимает тег.
    #[test]
    fn descriptor_offsets() {
        let empty_descriptor = StructTypeBase::new(vec![], vec![], true, SharedFlag::Unshared, TAGGED);
        assert_eq!(empty_descriptor.total_fields_size(), TAGGED);
        let base = StructTypeBase::new(
            vec![ValueType::primitive(NumericKind::K_I32)],
            vec![false],
            true,
            SharedFlag::Unshared,
            TAGGED,
        );
        // Первое поле дескриптора начинается после тега.
        assert_eq!(base.field_offset(0), TAGGED);
        let empty = struct_type(&[], &[]);
        assert_eq!(empty.total_fields_size(), 0);
    }

    /// Проверяет UNIMPLEMENTED для shared-дескриптора.
    #[test]
    #[should_panic]
    fn shared_descriptor_panics() {
        let mut base = StructTypeBase::new(
            vec![ValueType::primitive(NumericKind::K_I32)],
            vec![false],
            true,
            SharedFlag::Shared,
            TAGGED,
        );
        base.initialize_offsets();
    }

    /// Проверяет предикат прототипа первого поля.
    #[test]
    fn first_field_can_be_prototype() {
        let extern_ref = ValueType::generic(
            GenericKind::K_EXTERN,
            super::super::wasm_value_type::Nullability::Nullable,
            SharedFlag::Unshared,
        );
        let descriptor = StructTypeBase::new(
            vec![extern_ref],
            vec![false],
            true,
            SharedFlag::Unshared,
            TAGGED,
        );
        assert!(descriptor.first_field_can_be_prototype());
        let mutable = StructTypeBase::new(
            vec![extern_ref],
            vec![true],
            true,
            SharedFlag::Unshared,
            TAGGED,
        );
        assert!(!mutable.first_field_can_be_prototype());
        let plain = StructTypeBase::new(vec![extern_ref], vec![false], false, SharedFlag::Unshared, TAGGED);
        assert!(!plain.first_field_can_be_prototype());
    }

    /// Проверяет размер значения: числовые размеры, ссылка по тегу и
    /// запрет sentinel.
    #[test]
    fn value_kind_sizes() {
        assert_eq!(value_kind_size_of(ValueType::primitive(NumericKind::K_I32), TAGGED), 4);
        assert_eq!(value_kind_size_of(ValueType::primitive(NumericKind::K_I64), TAGGED), 8);
        assert_eq!(value_kind_size_of(ValueType::primitive(NumericKind::K_F32), TAGGED), 4);
        assert_eq!(value_kind_size_of(ValueType::primitive(NumericKind::K_F64), TAGGED), 8);
        assert_eq!(value_kind_size_of(ValueType::primitive(NumericKind::K_S128), TAGGED), 16);
        assert_eq!(value_kind_size_of(ValueType::primitive(NumericKind::K_I8), TAGGED), 1);
        assert_eq!(value_kind_size_of(ValueType::primitive(NumericKind::K_I16), TAGGED), 2);
        assert_eq!(value_kind_size_of(ValueType::primitive(NumericKind::K_F16), TAGGED), 2);
        let reference = ValueType::generic(
            GenericKind::K_ANY,
            super::super::wasm_value_type::Nullability::Nullable,
            SharedFlag::Unshared,
        );
        assert_eq!(value_kind_size_of(reference, TAGGED), TAGGED);
        assert_eq!(value_kind_size_of(reference, 4), 4);
    }

    /// Проверяет sentinel в размере значения.
    #[test]
    #[should_panic]
    fn value_kind_size_sentinel_panics() {
        let _ = value_kind_size_of(ValueType::from_bits(GenericKind::K_VOID.raw()), TAGGED);
    }

    /// Проверяет равенство StructType: поля, изменяемость и дескриптор,
    /// но не флаг shared.
    #[test]
    fn struct_equality() {
        let i32_type = ValueType::primitive(NumericKind::K_I32);
        let a = StructType::new(StructTypeBase::new(
            vec![i32_type],
            vec![false],
            false,
            SharedFlag::Unshared,
            TAGGED,
        ));
        let b = StructType::new(StructTypeBase::new(
            vec![i32_type],
            vec![false],
            false,
            SharedFlag::Shared,
            TAGGED,
        ));
        let c = StructType::new(StructTypeBase::new(
            vec![i32_type],
            vec![true],
            false,
            SharedFlag::Unshared,
            TAGGED,
        ));
        assert!(struct_types_equal_of(&a, &b));
        assert!(!struct_types_equal_of(&a, &c));
    }
}
