//! Порт ядра `ConsString` из `v8/src/objects/string.h` и `string-inl.h`
//! эталона R0 для 64-битной цели.
//!
//! Соответствие имён: `first()`/`set_first` → [`first`]/[`set_first`],
//! `second()`/`set_second` → [`second`]/[`set_second`],
//! `unchecked_first()`/`unchecked_second()` → [`unchecked_first`]/
//! [`unchecked_second`], `IsFlat()` → [`is_flat`] (длина второй части
//! равна нулю), `kMinLength` → [`K_CONS_STRING_MIN_LENGTH`]. Раскладка:
//! заголовок String 16 байтов, first_ @16, second_ @24, размер 32.
//! Доступы к полям — plain load как TaggedMember::load оригинала; запись
//! с барьером через хук слоя кучи (WriteBarrierHook).

use super::string::length;
use super::tagged::{ConsString, HeapObject, Object, String, Tagged, K_HEAP_OBJECT_TAG};
use super::tagged_field::{WriteBarrierHook, WriteBarrierMode};
use super::tagged_member::TaggedMember;

/// Смещение first_ в ConsString.
pub const K_CONS_STRING_FIRST_OFFSET: usize = 16;
/// Смещение second_ в ConsString.
pub const K_CONS_STRING_SECOND_OFFSET: usize = 24;
/// Размер объекта ConsString в байтах.
pub const K_CONS_STRING_SIZE: usize = 32;
/// Минимальная длина cons-строки (kMinLength эталона).
pub const K_CONS_STRING_MIN_LENGTH: u32 = 13;

/// Адрес объекта без тега.
///
/// Вход: `cons`. Выход: адрес в куче. Зависимости: нет. Побочные эффекты: нет.
const fn cons_address(cons: Tagged<ConsString>) -> usize {
    cons.ptr().wrapping_sub(K_HEAP_OBJECT_TAG)
}

/// Ссылка на TaggedMember-поле cons-строки по смещению.
///
/// Вход: `cons`; `offset`. Выход: ссылка на член поля.
/// Зависимости: [`cons_address`]. Побочные эффекты: нет.
///
/// # Safety
/// Смещение обязано указывать на валидное поле ConsString; требование безопасности.
unsafe fn member_at<'a, T>(cons: Tagged<ConsString>, offset: usize) -> &'a TaggedMember<T> {
    // SAFETY: контракт помощника — валидное поле ConsString по смещению.
    unsafe {
        &*((cons_address(cons) + offset) as *const TaggedMember<T>)
    }
}

/// Читает первую часть cons-строки (first() в эталоне).
///
/// Вход: `cons`. Выход: левая часть.
/// Зависимости: [`member_at`]. Побочные эффекты: нет.
///
/// # Safety
/// Объект обязан быть валидным ConsString; требование безопасности.
pub unsafe fn first(cons: Tagged<ConsString>) -> Tagged<String> {
    // SAFETY: контракт функции — валидная cons-строка.
    unsafe {
        member_at::<String>(cons, K_CONS_STRING_FIRST_OFFSET).load()
    }
}

/// Записывает первую часть с барьером после записи.
///
/// Вход: `cons`; `value`; `mode`; `barrier`. Выход: нет.
/// Зависимости: [`member_at`]. Побочные эффекты: записывает поле и вызывает барьер.
///
/// # Safety
/// Объект обязан быть валидным ConsString; требование безопасности.
pub unsafe fn set_first<B: WriteBarrierHook>(
    cons: Tagged<ConsString>,
    value: Tagged<String>,
    mode: WriteBarrierMode,
    barrier: &mut B,
) {
    // SAFETY: контракт функции — валидная cons-строка.
    unsafe {
        member_at::<String>(cons, K_CONS_STRING_FIRST_OFFSET)
            .store_with_barrier(cons.unchecked_cast::<HeapObject>(), value, mode, barrier);
    }
}

/// Читает вторую часть cons-строки (second() в эталоне).
///
/// Вход: `cons`. Выход: правая часть.
/// Зависимости: [`member_at`]. Побочные эффекты: нет.
///
/// # Safety
/// Объект обязан быть валидным ConsString; требование безопасности.
pub unsafe fn second(cons: Tagged<ConsString>) -> Tagged<String> {
    // SAFETY: контракт функции — валидная cons-строка.
    unsafe {
        member_at::<String>(cons, K_CONS_STRING_SECOND_OFFSET).load()
    }
}

/// Записывает вторую часть с барьером после записи.
///
/// Вход: `cons`; `value`; `mode`; `barrier`. Выход: нет.
/// Зависимости: [`member_at`]. Побочные эффекты: записывает поле и вызывает барьер.
///
/// # Safety
/// Объект обязан быть валидным ConsString; требование безопасности.
pub unsafe fn set_second<B: WriteBarrierHook>(
    cons: Tagged<ConsString>,
    value: Tagged<String>,
    mode: WriteBarrierMode,
    barrier: &mut B,
) {
    // SAFETY: контракт функции — валидная cons-строка.
    unsafe {
        member_at::<String>(cons, K_CONS_STRING_SECOND_OFFSET)
            .store_with_barrier(cons.unchecked_cast::<HeapObject>(), value, mode, barrier);
    }
}

/// Читает первую часть без проверки типа (unchecked_first эталона, GC-контекст).
///
/// Вход: `cons`. Выход: значение поля как Object.
/// Зависимости: [`first`]. Побочные эффекты: нет.
///
/// # Safety
/// Объект обязан быть валидным ConsString; требование безопасности.
pub unsafe fn unchecked_first(cons: Tagged<ConsString>) -> Tagged<Object> {
    // SAFETY: контракт функции — валидная cons-строка.
    unsafe {
        first(cons).unchecked_cast()
    }
}

/// Читает вторую часть relaxed-доступом без проверки типа (unchecked_second).
///
/// Вход: `cons`. Выход: значение поля как Object.
/// Зависимости: [`member_at`]. Побочные эффекты: нет.
///
/// # Safety
/// Объект обязан быть валидным ConsString; требование безопасности.
pub unsafe fn unchecked_second(cons: Tagged<ConsString>) -> Tagged<Object> {
    // SAFETY: контракт функции — валидная cons-строка.
    unsafe {
        member_at::<String>(cons, K_CONS_STRING_SECOND_OFFSET).relaxed_load().unchecked_cast()
    }
}

/// Плоская ли cons-строка: длина второй части равна нулю (IsFlat эталона).
///
/// Вход: `cons`. Выход: сравнение длины второй части с нулём.
/// Зависимости: [`second`], [`length`]. Побочные эффекты: нет.
///
/// # Safety
/// Объект обязан быть валидным ConsString; требование безопасности.
pub unsafe fn is_flat(cons: Tagged<ConsString>) -> bool {
    // SAFETY: контракт функции — валидная cons-строка.
    unsafe {
        length(second(cons)) == 0
    }
}

#[cfg(test)]
mod tests {
    use super::super::cons_string::*;
    use super::super::instance_type::{CONS_ONE_BYTE_STRING_TYPE, SEQ_ONE_BYTE_STRING_TYPE, SEQ_TWO_BYTE_STRING_TYPE};
    use super::super::map::set_instance_type;
    use super::super::seq_one_byte_string::seq_set_chars;
    use super::super::seq_two_byte_string::seq_set;
    use super::super::string::{get_char_at, set_length};
    use super::super::tagged::{ConsString, Map, SeqOneByteString, SeqTwoByteString, String, Tagged};
    use super::super::tagged_field::{NoWriteBarrier, RecordingBarrier, WriteBarrierMode};

    /// Буферы левой и правой строк, cons-объекта и трёх карт.
    #[repr(align(8))]
    struct LeftBuffer([u8; 32]);
    #[repr(align(8))]
    struct RightBuffer([u8; 32]);
    #[repr(align(8))]
    struct ConsBuffer([u8; 32]);
    #[repr(align(8))]
    struct MapBuffer([u8; 72]);

    /// Проверяет поля ConsString, барьер записи и диспетчер символов.
    #[test]
    fn cons_fields_and_dispatch() {
        assert_eq!(K_CONS_STRING_FIRST_OFFSET, 16);
        assert_eq!(K_CONS_STRING_SECOND_OFFSET, 24);
        assert_eq!(K_CONS_STRING_SIZE, 32);
        assert_eq!(K_CONS_STRING_MIN_LENGTH, 13);
        let mut left_buf = LeftBuffer([0u8; 32]);
        let mut right_buf = RightBuffer([0u8; 32]);
        let mut cons_buf = ConsBuffer([0u8; 32]);
        let mut left_map_buf = MapBuffer([0u8; 72]);
        let mut right_map_buf = MapBuffer([0u8; 72]);
        let mut cons_map_buf = MapBuffer([0u8; 72]);
        let left_base = std::ptr::addr_of_mut!(left_buf.0) as usize;
        let right_base = std::ptr::addr_of_mut!(right_buf.0) as usize;
        let cons_base = std::ptr::addr_of_mut!(cons_buf.0) as usize;
        let left_map = Tagged::<Map>::from_heap_address(std::ptr::addr_of_mut!(left_map_buf.0) as usize);
        let right_map = Tagged::<Map>::from_heap_address(std::ptr::addr_of_mut!(right_map_buf.0) as usize);
        let cons_map = Tagged::<Map>::from_heap_address(std::ptr::addr_of_mut!(cons_map_buf.0) as usize);
        let left = Tagged::<SeqOneByteString>::from_heap_address(left_base);
        let right = Tagged::<SeqTwoByteString>::from_heap_address(right_base);
        let cons = Tagged::<ConsString>::from_heap_address(cons_base);
        let mut barrier = RecordingBarrier::default();
        // SAFETY: все буферы валидны, строки и карты выровнены, карты у объектов разные.
        unsafe {
            std::ptr::write(left_base as *mut usize, left_map.ptr());
            std::ptr::write(right_base as *mut usize, right_map.ptr());
            std::ptr::write(cons_base as *mut usize, cons_map.ptr());
            set_instance_type(left_map, SEQ_ONE_BYTE_STRING_TYPE);
            set_instance_type(right_map, SEQ_TWO_BYTE_STRING_TYPE);
            set_instance_type(cons_map, CONS_ONE_BYTE_STRING_TYPE);
            set_length(left.unchecked_cast(), 2);
            seq_set_chars(left, 0, b"AB");
            set_length(right.unchecked_cast(), 2);
            seq_set(right, 0, 0x4f60);
            seq_set(right, 1, 0x597d);
            set_length(cons.unchecked_cast(), 4);
            set_first(cons, left.unchecked_cast(), WriteBarrierMode::UpdateWriteBarrier, &mut barrier);
            assert_eq!(barrier.calls, 1);
            assert_eq!(barrier.last_mode, Some(WriteBarrierMode::UpdateWriteBarrier));
            set_second(cons, right.unchecked_cast(), WriteBarrierMode::SkipWriteBarrier, &mut NoWriteBarrier);
            assert_eq!(first(cons).ptr(), left.ptr());
            assert_eq!(second(cons).ptr(), right.ptr());
            assert_eq!(std::ptr::read((cons_base + 16) as *const usize), left.ptr());
            assert!(!is_flat(cons));
            assert_eq!(get_char_at(cons.unchecked_cast(), 0), u16::from(b'A'));
            assert_eq!(get_char_at(cons.unchecked_cast(), 2), 0x4f60);
            assert_eq!(get_char_at(cons.unchecked_cast(), 3), 0x597d);
            assert_eq!(get_char_at(right.unchecked_cast::<String>(), 1), 0x597d);
        }
    }
}
