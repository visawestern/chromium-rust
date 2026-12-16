//! `StringShape` (string.h, string-inl.h) эталона R0 по InstanceType:
//! предикаты формы строки и debug-флаг валидности.
//!
//! Вход: числовой InstanceType вызывающего слоя.
//! Выход: предикаты формы.
//! Зависимости: [`super::instance_type`].
//! Побочные эффекты: [`StringShape::invalidate`] снимает валидность.
//! Конструктор по `Tagged<String>`/`Tagged<Map>`, `DispatchToSpecificType`
//! и `IsValidFor` (чтение карты и хэндлы) остаются слою кучи.
//! Безопасности: unsafe нет.


use super::instance_type::{
    is_cons_string, is_direct_string, is_external_one_byte_string, is_external_string,
    is_external_two_byte_string, is_indirect_string, is_internalized_string, is_one_byte_string,
    is_seq_one_byte_string, is_seq_string, is_seq_two_byte_string, is_shared_string,
    is_sliced_string, is_string, is_thin_string, is_two_byte_string, is_uncached_external_string,
};

/// Форма строки по InstanceType (StringShape эталона).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct StringShape {
    instance_type: u16,
    valid: bool,
}

impl StringShape {
    /// Конструктор по InstanceType с DCHECK(IsString).
    ///
    /// Вход: `instance_type`. Выход: форма.
    /// Зависимости: [`is_string`]. Побочные эффекты: паника для не-строки.
    pub fn new(instance_type: u16) -> Self {
        assert!(is_string(instance_type), "StringShape: тип обязан быть строкой");
        Self {
            instance_type,
            valid: true,
        }
    }

    /// Снимает валидность (debug-метод invalidate эталона; здесь всегда
    /// активен).
    ///
    /// Вход: форма. Выход: нет. Зависимости: нет.
    /// Побочные эффекты: меняет флаг валидности.
    pub fn invalidate(&mut self) {
        self.valid = false;
    }

    /// Валидна ли форма.
    ///
    /// Вход: форма. Выход: флаг. Зависимости: нет. Побочные эффекты: нет.
    pub const fn valid(&self) -> bool {
        self.valid
    }

    /// Однобайтная ли строка.
    pub const fn is_one_byte(&self) -> bool {
        is_one_byte_string(self.instance_type)
    }

    /// Двухбайтная ли строка.
    pub const fn is_two_byte(&self) -> bool {
        is_two_byte_string(self.instance_type)
    }

    /// Последовательная ли строка.
    pub const fn is_sequential(&self) -> bool {
        is_seq_string(self.instance_type)
    }

    /// Внешняя ли строка.
    pub const fn is_external(&self) -> bool {
        is_external_string(self.instance_type)
    }

    /// Склеенная ли строка.
    pub const fn is_cons(&self) -> bool {
        is_cons_string(self.instance_type)
    }

    /// Нарезанная ли строка.
    pub const fn is_sliced(&self) -> bool {
        is_sliced_string(self.instance_type)
    }

    /// Тонкая ли строка.
    pub const fn is_thin(&self) -> bool {
        is_thin_string(self.instance_type)
    }

    /// Прямая ли строка.
    pub const fn is_direct(&self) -> bool {
        is_direct_string(self.instance_type)
    }

    /// Косвенная ли строка.
    pub const fn is_indirect(&self) -> bool {
        is_indirect_string(self.instance_type)
    }

    /// Некэшируемая внешняя ли строка.
    pub const fn is_uncached_external(&self) -> bool {
        is_uncached_external_string(self.instance_type)
    }

    /// Внешняя однобайтная ли строка.
    pub const fn is_external_one_byte(&self) -> bool {
        is_external_one_byte_string(self.instance_type)
    }

    /// Внешняя двухбайтная ли строка.
    pub const fn is_external_two_byte(&self) -> bool {
        is_external_two_byte_string(self.instance_type)
    }

    /// Последовательная однобайтная ли строка.
    pub const fn is_sequential_one_byte(&self) -> bool {
        is_seq_one_byte_string(self.instance_type)
    }

    /// Последовательная двухбайтная ли строка.
    pub const fn is_sequential_two_byte(&self) -> bool {
        is_seq_two_byte_string(self.instance_type)
    }

    /// Интернализованная ли строка (DCHECK(valid()) эталона).
    ///
    /// Вход: форма. Выход: предикат.
    /// Зависимости: [`is_internalized_string`].
    /// Побочные эффекты: паника для невалидной формы.
    pub fn is_internalized(&self) -> bool {
        assert!(self.valid, "StringShape: форма валидна");
        is_internalized_string(self.instance_type)
    }

    /// Разделяемая ли строка.
    pub const fn is_shared(&self) -> bool {
        is_shared_string(self.instance_type)
    }
}

#[cfg(test)]
mod tests {
    use super::super::instance_type::*;
    use super::super::string_shape::*;

    /// Проверяет предикаты формы для последовательной однобайтной строки.
    #[test]
    fn shape_predicates() {
        let seq = StringShape::new(SEQ_ONE_BYTE_STRING_TYPE);
        assert!(seq.is_one_byte());
        assert!(!seq.is_two_byte());
        assert!(seq.is_sequential());
        assert!(!seq.is_external());
        assert!(!seq.is_cons());
        assert!(!seq.is_sliced());
        assert!(!seq.is_thin());
        assert!(!seq.is_indirect());
        assert!(seq.is_direct());
        assert!(!seq.is_uncached_external());
        assert!(!seq.is_external_one_byte());
        assert!(!seq.is_external_two_byte());
        assert!(seq.is_sequential_one_byte());
        assert!(!seq.is_sequential_two_byte());
        assert!(!seq.is_internalized());
        assert!(!seq.is_shared());
    }

    /// Проверяет косвенность cons и shared-внешний вид.
    #[test]
    fn shape_cons_and_shared() {
        let cons = StringShape::new(CONS_TWO_BYTE_STRING_TYPE);
        assert!(cons.is_cons());
        assert!(cons.is_indirect());
        assert!(!cons.is_direct());
        let shared = StringShape::new(SHARED_EXTERNAL_ONE_BYTE_STRING_TYPE);
        assert!(shared.is_shared());
        assert!(shared.is_external());
        assert!(shared.is_external_one_byte());
        assert!(!shared.is_external_two_byte());
        let thin = StringShape::new(THIN_TWO_BYTE_STRING_TYPE);
        assert!(thin.is_thin());
        assert!(thin.is_indirect());
    }

    /// Проверяет DCHECK(valid()) у IsInternalized после invalidate.
    #[test]
    #[should_panic]
    fn shape_invalidated_internalized_panics() {
        let mut shape = StringShape::new(SEQ_ONE_BYTE_STRING_TYPE);
        shape.invalidate();
        assert!(!shape.valid());
        let _ = shape.is_internalized();
    }

    /// Проверяет DCHECK(IsString) конструктора.
    #[test]
    #[should_panic]
    fn shape_non_string_panics() {
        let _ = StringShape::new(0x8000);
    }
}
