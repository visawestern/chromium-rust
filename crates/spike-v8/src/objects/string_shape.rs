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


use super::heap_object::map_word_acquire;
use super::map::instance_type as map_instance_type;
use super::tagged::{String, Tagged};
use super::instance_type::{
    is_cons_string, is_direct_string, is_external_one_byte_string, is_external_string,
    is_external_two_byte_string, is_indirect_string, is_internalized_string, is_one_byte_string,
    is_seq_one_byte_string, is_seq_string, is_seq_two_byte_string, is_shared_string,
    is_sliced_string, is_string, is_thin_string, is_two_byte_string, is_uncached_external_string,
    K_CONS_STRING_TAG, K_EXTERNAL_STRING_TAG, K_NOT_INTERNALIZED_TAG, K_ONE_BYTE_STRING_TAG,
    K_SEQ_STRING_TAG, K_SHARED_STRING_TAG, K_SLICED_STRING_TAG, K_STRING_REPRESENTATION_AND_ENCODING_MASK,
    K_THIN_STRING_TAG, K_TWO_BYTE_STRING_TAG,
};

/// Конкретный тип строки для диспетчеризации (перегрузки TDispatcher
/// в DispatchToSpecificType).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SpecificStringType {
    /// SeqOneByteString.
    SeqOneByte,
    /// SeqTwoByteString.
    SeqTwoByte,
    /// ExternalOneByteString.
    ExternalOneByte,
    /// ExternalTwoByteString.
    ExternalTwoByte,
    /// ThinString.
    Thin,
    /// ConsString.
    Cons,
    /// SlicedString.
    Sliced,
}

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

    /// Конструктор по строке: acquire-чтение map-слова и DCHECK(IsString)
    /// (StringShape(const Tagged<String>) эталона).
    ///
    /// Вход: `string`. Выход: форма.
    /// Зависимости: [`map_word_acquire`], [`map_instance_type`].
    /// Побочные эффекты: паника для не-строки.
    ///
    /// # Safety
    /// Объект обязан быть валидной строкой; требование безопасности.
    pub unsafe fn new_from_string(string: Tagged<String>) -> Self {
        // SAFETY: контракт функции — валидная строка.
        let map = unsafe { map_word_acquire(string.unchecked_cast()) }.to_map();
        // SAFETY: карта валидной строки.
        let instance_type = unsafe { map_instance_type(map) };
        Self::new(instance_type)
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

    /// Выбор конкретного типа по представлению и кодировке
    /// (DispatchToSpecificType: switch(type_ &
    /// kStringRepresentationAndEncodingMask)); UNREACHABLE для прочих.
    ///
    /// Вход: форма. Выход: [`SpecificStringType`].
    /// Зависимости: константы instance_type.
    /// Побочные эффекты: паника для типа без case.
    pub fn specific_type(&self) -> SpecificStringType {
        match self.instance_type as u32 & K_STRING_REPRESENTATION_AND_ENCODING_MASK {
            masked if masked == (K_SEQ_STRING_TAG | K_ONE_BYTE_STRING_TAG) => {
                SpecificStringType::SeqOneByte
            }
            masked if masked == (K_SEQ_STRING_TAG | K_TWO_BYTE_STRING_TAG) => {
                SpecificStringType::SeqTwoByte
            }
            masked if masked == (K_CONS_STRING_TAG | K_ONE_BYTE_STRING_TAG)
                || masked == (K_CONS_STRING_TAG | K_TWO_BYTE_STRING_TAG) =>
            {
                SpecificStringType::Cons
            }
            masked if masked == (K_EXTERNAL_STRING_TAG | K_ONE_BYTE_STRING_TAG) => {
                SpecificStringType::ExternalOneByte
            }
            masked if masked == (K_EXTERNAL_STRING_TAG | K_TWO_BYTE_STRING_TAG) => {
                SpecificStringType::ExternalTwoByte
            }
            masked if masked == (K_SLICED_STRING_TAG | K_ONE_BYTE_STRING_TAG)
                || masked == (K_SLICED_STRING_TAG | K_TWO_BYTE_STRING_TAG) =>
            {
                SpecificStringType::Sliced
            }
            masked if masked == (K_THIN_STRING_TAG | K_ONE_BYTE_STRING_TAG)
                || masked == (K_THIN_STRING_TAG | K_TWO_BYTE_STRING_TAG) =>
            {
                SpecificStringType::Thin
            }
            _ => panic!("DispatchToSpecificType: UNREACHABLE"),
        }
    }

    /// IsValidFor по наблюдаемому InstanceType (в эталоне только под
    /// DEBUG, здесь всегда активен): равный тип; иначе при включённой
    /// общей таблице допустима только пара shared/internalized.
    ///
    /// Вход: форма; `observed_instance_type`; `shared_string_table`.
    /// Выход: совместима ли форма со строкой.
    /// Зависимости: константы instance_type.
    /// Побочные эффекты: нет.
    pub fn is_valid_for_of(&self, observed_instance_type: u16, shared_string_table: bool) -> bool {
        if self.instance_type == observed_instance_type {
            return true;
        }
        if !shared_string_table {
            return false;
        }
        (self.instance_type ^ observed_instance_type) as u32
            == (K_SHARED_STRING_TAG | K_NOT_INTERNALIZED_TAG)
    }

    /// IsValidFor по строке: acquire-чтение карты.
    ///
    /// Вход: форма; `string`; `shared_string_table`.
    /// Выход: совместима ли форма со строкой.
    /// Зависимости: [`map_word_acquire`], [`map_instance_type`],
    /// [`Self::is_valid_for_of`].
    /// Побочные эффекты: нет.
    ///
    /// # Safety
    /// Объект обязан быть валидной строкой; требование безопасности.
    pub unsafe fn is_valid_for_string_of(
        &self,
        string: Tagged<String>,
        shared_string_table: bool,
    ) -> bool {
        // SAFETY: контракт функции — валидная строка.
        let map = unsafe { map_word_acquire(string.unchecked_cast()) }.to_map();
        // SAFETY: карта валидной строки.
        let observed_instance_type = unsafe { map_instance_type(map) };
        self.is_valid_for_of(observed_instance_type, shared_string_table)
    }

    /// Разделяемая ли строка.
    pub const fn is_shared(&self) -> bool {
        is_shared_string(self.instance_type)
    }
}

#[cfg(test)]
mod tests {
    use super::super::instance_type::*;
    use super::super::map::set_instance_type;
    use super::super::map_word::MapWord;
    use super::super::string_shape::*;
    use super::super::tagged::{Map, String, Tagged};

    /// Выровненный буфер карты на 72 байта.
    #[repr(align(8))]
    struct MapBuffer([u8; 72]);

    /// Выровненный буфер строки на 32 байта.
    #[repr(align(8))]
    struct StringBuffer([u8; 32]);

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

    /// Проверяет конструктор по строке: acquire-чтение карты и предикаты.
    #[test]
    fn shape_from_string() {
        let mut map_buf = MapBuffer([0u8; 72]);
        let map = Tagged::<Map>::from_heap_address(std::ptr::addr_of_mut!(map_buf.0) as usize);
        let mut string_buf = StringBuffer([0u8; 32]);
        let string_base = std::ptr::addr_of_mut!(string_buf.0) as usize;
        let string = Tagged::<String>::from_heap_address(string_base);
        // SAFETY: карта и строка внутри валидных выровненных буферов.
        unsafe {
            set_instance_type(map, SEQ_ONE_BYTE_STRING_TYPE);
            std::ptr::write(string_base as *mut usize, MapWord::from_map(map).ptr());
            let shape = StringShape::new_from_string(string);
            assert!(shape.is_one_byte());
            assert!(shape.is_sequential());
            assert!(!shape.is_shared());
            assert!(shape.valid());
        }
    }

    /// Проверяет диспетчеризацию конкретного типа по маске представления
    /// и кодировки.
    #[test]
    fn dispatch_specific_type() {
        assert_eq!(
            StringShape::new(SEQ_ONE_BYTE_STRING_TYPE).specific_type(),
            SpecificStringType::SeqOneByte
        );
        assert_eq!(
            StringShape::new(SEQ_TWO_BYTE_STRING_TYPE).specific_type(),
            SpecificStringType::SeqTwoByte
        );
        assert_eq!(
            StringShape::new(CONS_TWO_BYTE_STRING_TYPE).specific_type(),
            SpecificStringType::Cons
        );
        assert_eq!(
            StringShape::new(EXTERNAL_ONE_BYTE_STRING_TYPE).specific_type(),
            SpecificStringType::ExternalOneByte
        );
        assert_eq!(
            StringShape::new(SHARED_EXTERNAL_TWO_BYTE_STRING_TYPE).specific_type(),
            SpecificStringType::ExternalTwoByte
        );
        assert_eq!(
            StringShape::new(SLICED_ONE_BYTE_STRING_TYPE).specific_type(),
            SpecificStringType::Sliced
        );
        assert_eq!(
            StringShape::new(THIN_TWO_BYTE_STRING_TYPE).specific_type(),
            SpecificStringType::Thin
        );
    }

    /// Проверяет, что интернализованная строка по маске представления
    /// диспетчеризуется как последовательная.
    #[test]
    fn dispatch_internalized_as_sequential() {
        assert_eq!(
            StringShape::new(INTERNALIZED_ONE_BYTE_STRING_TYPE).specific_type(),
            SpecificStringType::SeqOneByte
        );
    }

    /// Проверяет UNREACHABLE на синтетическом типе с незаданным
    /// представлением (реальные строки такой комбинации не дают).
    #[test]
    #[should_panic]
    fn dispatch_unreachable_panics() {
        let _ = StringShape::new(4).specific_type();
    }

    /// Проверяет IsValidFor: равенство типа, статический assert пары
    /// shared/internalized, флаг общей таблицы и несовместимые пары.
    #[test]
    fn valid_for() {
        assert_eq!(
            SHARED_SEQ_ONE_BYTE_STRING_TYPE ^ INTERNALIZED_ONE_BYTE_STRING_TYPE,
            (K_SHARED_STRING_TAG | K_NOT_INTERNALIZED_TAG) as u16
        );
        let shape = StringShape::new(SEQ_ONE_BYTE_STRING_TYPE);
        assert!(shape.is_valid_for_of(SEQ_ONE_BYTE_STRING_TYPE, false));
        assert!(!shape.is_valid_for_of(SEQ_TWO_BYTE_STRING_TYPE, false));
        let shared = StringShape::new(SHARED_SEQ_ONE_BYTE_STRING_TYPE);
        assert!(shared.is_valid_for_of(INTERNALIZED_ONE_BYTE_STRING_TYPE, true));
        assert!(!shared.is_valid_for_of(INTERNALIZED_ONE_BYTE_STRING_TYPE, false));
        let shared_external = StringShape::new(SHARED_EXTERNAL_ONE_BYTE_STRING_TYPE);
        assert!(!shared_external.is_valid_for_of(INTERNALIZED_ONE_BYTE_STRING_TYPE, true));
    }

    /// Проверяет IsValidFor по строке: acquire-чтение карты.
    #[test]
    fn valid_for_string() {
        let mut map_buf = MapBuffer([0u8; 72]);
        let map = Tagged::<Map>::from_heap_address(std::ptr::addr_of_mut!(map_buf.0) as usize);
        let mut string_buf = StringBuffer([0u8; 32]);
        let string_base = std::ptr::addr_of_mut!(string_buf.0) as usize;
        let string = Tagged::<String>::from_heap_address(string_base);
        // SAFETY: карта и строка внутри валидных выровненных буферов.
        unsafe {
            set_instance_type(map, SEQ_ONE_BYTE_STRING_TYPE);
            std::ptr::write(string_base as *mut usize, MapWord::from_map(map).ptr());
            let shape = StringShape::new(SEQ_ONE_BYTE_STRING_TYPE);
            assert!(shape.is_valid_for_string_of(string, false));
            set_instance_type(map, SEQ_TWO_BYTE_STRING_TYPE);
            assert!(!shape.is_valid_for_string_of(string, false));
        }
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
