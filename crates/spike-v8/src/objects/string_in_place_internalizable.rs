//! `String::IsInPlaceInternalizable` и
//! `IsInPlaceInternalizableExcludingExternal` (string-inl.h) эталона R0
//! по InstanceType.
//!
//! Вход: числовой InstanceType вызывающего слоя.
//! Выход: предикаты внутренней размещаемости.
//! Зависимости: [`super::instance_type`].
//! Побочные эффекты: нет.
//! Перегрузка по `Tagged<String>` (чтение карты объекта) остаётся слою
//! кучи/хэндлов.
//! Безопасности: unsafe нет.


use super::heap_object::map_word_relaxed;
use super::map::instance_type as map_instance_type;
use super::tagged::{String, Tagged};
use super::instance_type::{
    is_external_string, EXTERNAL_ONE_BYTE_STRING_TYPE, EXTERNAL_TWO_BYTE_STRING_TYPE,
    SEQ_ONE_BYTE_STRING_TYPE, SEQ_TWO_BYTE_STRING_TYPE, SHARED_EXTERNAL_ONE_BYTE_STRING_TYPE,
    SHARED_EXTERNAL_TWO_BYTE_STRING_TYPE, SHARED_SEQ_ONE_BYTE_STRING_TYPE,
    SHARED_SEQ_TWO_BYTE_STRING_TYPE,
};

/// IsInPlaceInternalizable по InstanceType: последовательные и внешние
/// строки обоих видов, обычные и shared.
///
/// Вход: `instance_type`. Выход: размещаема ли на месте.
/// Зависимости: константы instance_type. Побочные эффекты: нет.
pub const fn is_in_place_internalizable_of(instance_type: u16) -> bool {
    matches!(
        instance_type,
        SEQ_TWO_BYTE_STRING_TYPE
            | SEQ_ONE_BYTE_STRING_TYPE
            | SHARED_SEQ_TWO_BYTE_STRING_TYPE
            | SHARED_SEQ_ONE_BYTE_STRING_TYPE
            | EXTERNAL_TWO_BYTE_STRING_TYPE
            | EXTERNAL_ONE_BYTE_STRING_TYPE
            | SHARED_EXTERNAL_TWO_BYTE_STRING_TYPE
            | SHARED_EXTERNAL_ONE_BYTE_STRING_TYPE
    )
}

/// IsInPlaceInternalizable по строке: InstanceType из карты
/// (HeapObject::map в эталоне — relaxed-чтение).
///
/// Вход: `string`. Выход: размещаема ли на месте.
/// Зависимости: [`map_word_relaxed`], [`map_instance_type`],
/// [`is_in_place_internalizable_of`]. Побочные эффекты: нет.
///
/// # Safety
/// Объект обязан быть валидной строкой; требование безопасности.
pub unsafe fn is_in_place_internalizable_string_of(string: Tagged<String>) -> bool {
    // SAFETY: контракт функции — валидная строка.
    let map = unsafe { map_word_relaxed(string.unchecked_cast()) }.to_map();
    // SAFETY: карта валидной строки.
    is_in_place_internalizable_of(unsafe { map_instance_type(map) })
}

/// IsInPlaceInternalizableExcludingExternal: размещаема и не внешняя.
///
/// Вход: `instance_type`. Выход: размещаема ли на месте без внешних.
/// Зависимости: [`is_in_place_internalizable_of`], [`is_external_string`].
/// Побочные эффекты: нет.
pub const fn is_in_place_internalizable_excluding_external_of(instance_type: u16) -> bool {
    is_in_place_internalizable_of(instance_type) && !is_external_string(instance_type)
}

#[cfg(test)]
mod tests {
    use super::super::instance_type::*;
    use super::super::map::set_instance_type;
    use super::super::map_word::MapWord;
    use super::super::string_in_place_internalizable::*;
    use super::super::tagged::{Map, String, Tagged};

    /// Выровненный буфер карты на 72 байта.
    #[repr(align(8))]
    struct MapBuffer([u8; 72]);

    /// Выровненный буфер строки на 32 байта.
    #[repr(align(8))]
    struct StringBuffer([u8; 32]);

    /// Проверяет точный набор типов IsInPlaceInternalizable: обычные,
    /// shared и внешние последовательные строки обоих видов, но не
    /// остальные.
    #[test]
    fn internalizable_types() {
        for instance_type in [
            SEQ_TWO_BYTE_STRING_TYPE,
            SEQ_ONE_BYTE_STRING_TYPE,
            SHARED_SEQ_TWO_BYTE_STRING_TYPE,
            SHARED_SEQ_ONE_BYTE_STRING_TYPE,
            EXTERNAL_TWO_BYTE_STRING_TYPE,
            EXTERNAL_ONE_BYTE_STRING_TYPE,
            SHARED_EXTERNAL_TWO_BYTE_STRING_TYPE,
            SHARED_EXTERNAL_ONE_BYTE_STRING_TYPE,
        ] {
            assert!(is_in_place_internalizable_of(instance_type), "тип {instance_type}");
        }
        for instance_type in [
            CONS_TWO_BYTE_STRING_TYPE,
            SLICED_ONE_BYTE_STRING_TYPE,
            THIN_TWO_BYTE_STRING_TYPE,
            INTERNALIZED_ONE_BYTE_STRING_TYPE,
            UNCACHED_EXTERNAL_TWO_BYTE_STRING_TYPE,
            SHARED_UNCACHED_EXTERNAL_ONE_BYTE_STRING_TYPE,
            0,
        ] {
            assert!(!is_in_place_internalizable_of(instance_type), "тип {instance_type}");
        }
    }

    /// Проверяет перегрузку по строке: тип берётся из карты (relaxed).
    #[test]
    fn string_overload() {
        let mut map_buf = MapBuffer([0u8; 72]);
        let map = Tagged::<Map>::from_heap_address(std::ptr::addr_of_mut!(map_buf.0) as usize);
        let mut string_buf = StringBuffer([0u8; 32]);
        let string_base = std::ptr::addr_of_mut!(string_buf.0) as usize;
        let string = Tagged::<String>::from_heap_address(string_base);
        // SAFETY: карта и строка внутри валидных выровненных буферов.
        unsafe {
            set_instance_type(map, SEQ_TWO_BYTE_STRING_TYPE);
            std::ptr::write(string_base as *mut usize, MapWord::from_map(map).ptr());
            assert!(is_in_place_internalizable_string_of(string));
            set_instance_type(map, CONS_TWO_BYTE_STRING_TYPE);
            assert!(!is_in_place_internalizable_string_of(string));
        }
    }

    /// Проверяет вариант без внешних строк.
    #[test]
    fn excluding_external() {
        assert!(is_in_place_internalizable_excluding_external_of(SEQ_ONE_BYTE_STRING_TYPE));
        assert!(is_in_place_internalizable_excluding_external_of(SHARED_SEQ_TWO_BYTE_STRING_TYPE));
        assert!(!is_in_place_internalizable_excluding_external_of(EXTERNAL_ONE_BYTE_STRING_TYPE));
        assert!(!is_in_place_internalizable_excluding_external_of(SHARED_EXTERNAL_TWO_BYTE_STRING_TYPE));
        assert!(!is_in_place_internalizable_excluding_external_of(CONS_ONE_BYTE_STRING_TYPE));
    }
}
