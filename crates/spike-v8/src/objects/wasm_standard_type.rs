//! `wasm::StandardType` (`value-type.h`) эталона R0: номер стандартного
//! типа в payload ValueType.
//!
//! Вход: нет (константы).
//! Выход: индекс стандартного типа.
//! Зависимости: нет.
//! Побочные эффекты: нет.
//! Порядок: сначала обобщённые виды (FOREACH_GENERIC_TYPE), затем числовые
//! (FOREACH_NUMERIC_VALUE_TYPE); значения совпадают с payload
//! соответствующих ValueType.
//! Безопасности: unsafe нет.


/// Номер стандартного типа в payload ValueType (StandardType эталона).
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub struct StandardType(u8);

impl StandardType {
    /// Значение индекса.
    pub const fn index(self) -> u8 {
        self.0
    }

    /// Значение из индекса payload.
    pub const fn from_index(index: u8) -> Self {
        Self(index)
    }

    /// void.
    pub const K_VOID: Self = Self(0);
    /// top.
    pub const K_TOP: Self = Self(1);
    /// bottom.
    pub const K_BOTTOM: Self = Self(2);
    /// extern string.
    pub const K_EXTERN_STRING: Self = Self(3);
    /// nocont.
    pub const K_NO_CONT: Self = Self(4);
    /// noexn.
    pub const K_NO_EXN: Self = Self(5);
    /// noextern.
    pub const K_NO_EXTERN: Self = Self(6);
    /// nofunc.
    pub const K_NO_FUNC: Self = Self(7);
    /// nowaitqueue.
    pub const K_NO_WAITQUEUE: Self = Self(8);
    /// none.
    pub const K_NONE: Self = Self(9);
    /// func.
    pub const K_FUNC: Self = Self(10);
    /// any.
    pub const K_ANY: Self = Self(11);
    /// extern.
    pub const K_EXTERN: Self = Self(12);
    /// exn.
    pub const K_EXN: Self = Self(13);
    /// cont.
    pub const K_CONT: Self = Self(14);
    /// waitqueue.
    pub const K_WAITQUEUE: Self = Self(15);
    /// eq.
    pub const K_EQ: Self = Self(16);
    /// i31.
    pub const K_I31: Self = Self(17);
    /// struct.
    pub const K_STRUCT: Self = Self(18);
    /// array.
    pub const K_ARRAY: Self = Self(19);
    /// string.
    pub const K_STRING: Self = Self(20);
    /// stringview_wtf8.
    pub const K_STRING_VIEW_WTF8: Self = Self(21);
    /// stringview_wtf16.
    pub const K_STRING_VIEW_WTF16: Self = Self(22);
    /// stringview_iter.
    pub const K_STRING_VIEW_ITER: Self = Self(23);
    /// i32.
    pub const K_I32: Self = Self(24);
    /// i64.
    pub const K_I64: Self = Self(25);
    /// f32.
    pub const K_F32: Self = Self(26);
    /// f64.
    pub const K_F64: Self = Self(27);
    /// v128.
    pub const K_S128: Self = Self(28);
    /// i8.
    pub const K_I8: Self = Self(29);
    /// i16.
    pub const K_I16: Self = Self(30);
    /// f16.
    pub const K_F16: Self = Self(31);
}

#[cfg(test)]
mod tests {
    use super::super::wasm_standard_type::*;

    /// Проверяет порядок StandardType: обобщённые виды, затем числовые,
    /// и уникальность значений.
    #[test]
    fn standard_type_order() {
        assert_eq!(StandardType::K_VOID.index(), 0);
        assert_eq!(StandardType::K_TOP.index(), 1);
        assert_eq!(StandardType::K_EXTERN_STRING.index(), 3);
        assert_eq!(StandardType::K_STRUCT.index(), 18);
        assert_eq!(StandardType::K_STRING_VIEW_ITER.index(), 23);
        assert_eq!(StandardType::K_I32.index(), 24);
        assert_eq!(StandardType::K_I8.index(), 29);
        assert_eq!(StandardType::K_F16.index(), 31);
        let all = [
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
            StandardType::K_I32,
            StandardType::K_I64,
            StandardType::K_F32,
            StandardType::K_F64,
            StandardType::K_S128,
            StandardType::K_I8,
            StandardType::K_I16,
            StandardType::K_F16,
        ];
        for (index, value) in all.iter().enumerate() {
            assert_eq!(value.index() as usize, index);
            assert!(!all[..index].contains(value));
        }
    }
}
