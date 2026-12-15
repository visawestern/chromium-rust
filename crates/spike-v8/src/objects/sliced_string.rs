//! Порт ядра `SlicedString` из `v8/src/objects/string.h` и `string-inl.h`
//! эталона R0 для 64-битной цели.
//!
//! Соответствие имён: `parent()`/`set_parent` → [`parent`]/[`set_parent`],
//! `offset()`/`set_offset` → [`offset`]/[`set_offset`] (значение Smi),
//! `kMinLength` → [`K_SLICED_STRING_MIN_LENGTH`]. Раскладка: заголовок
//! String 16 байтов, parent_ @16, offset_ (TaggedMember<Smi>) @24,
//! размер 32. Get диспетчеризуется родителем со сдвигом в String.

use super::smi::from_int;
use super::tagged::{HeapObject, SlicedString, Smi, String, Tagged, K_HEAP_OBJECT_TAG};
use super::tagged_field::{WriteBarrierHook, WriteBarrierMode};
use super::tagged_member::TaggedMember;

/// Смещение parent_ в SlicedString.
pub const K_SLICED_STRING_PARENT_OFFSET: usize = 16;
/// Смещение offset_ в SlicedString.
pub const K_SLICED_STRING_OFFSET_OFFSET: usize = 24;
/// Размер объекта SlicedString в байтах.
pub const K_SLICED_STRING_SIZE: usize = 32;
/// Минимальная длина sliced-строки (kMinLength эталона).
pub const K_SLICED_STRING_MIN_LENGTH: u32 = 13;

/// Адрес объекта без тега.
///
/// Вход: `sliced`. Выход: адрес в куче. Зависимости: нет. Побочные эффекты: нет.
const fn sliced_address(sliced: Tagged<SlicedString>) -> usize {
    sliced.ptr().wrapping_sub(K_HEAP_OBJECT_TAG)
}

/// Ссылка на TaggedMember-поле sliced-строки по смещению.
///
/// Вход: `sliced`; `offset`. Выход: ссылка на член поля.
/// Зависимости: [`sliced_address`]. Побочные эффекты: нет.
///
/// # Safety
/// Смещение обязано указывать на валидное поле SlicedString; требование безопасности.
unsafe fn member_at<'a, T>(sliced: Tagged<SlicedString>, offset: usize) -> &'a TaggedMember<T> {
    // SAFETY: контракт помощника — валидное поле SlicedString по смещению.
    unsafe {
        &*((sliced_address(sliced) + offset) as *const TaggedMember<T>)
    }
}

/// Читает родительскую строку (parent() в эталоне).
///
/// Вход: `sliced`. Выход: родительская строка.
/// Зависимости: [`member_at`]. Побочные эффекты: нет.
///
/// # Safety
/// Объект обязан быть валидным SlicedString; требование безопасности.
pub unsafe fn parent(sliced: Tagged<SlicedString>) -> Tagged<String> {
    // SAFETY: контракт функции — валидная sliced-строка.
    unsafe {
        member_at::<String>(sliced, K_SLICED_STRING_PARENT_OFFSET).load()
    }
}

/// Записывает родительскую строку с барьером после записи.
///
/// Вход: `sliced`; `value`; `mode`; `barrier`. Выход: нет.
/// Зависимости: [`member_at`]. Побочные эффекты: записывает поле и вызывает барьер.
///
/// # Safety
/// Объект обязан быть валидным SlicedString; требование безопасности.
pub unsafe fn set_parent<B: WriteBarrierHook>(
    sliced: Tagged<SlicedString>,
    value: Tagged<String>,
    mode: WriteBarrierMode,
    barrier: &mut B,
) {
    // SAFETY: контракт функции — валидная sliced-строка.
    unsafe {
        member_at::<String>(sliced, K_SLICED_STRING_PARENT_OFFSET)
            .store_with_barrier(sliced.unchecked_cast::<HeapObject>(), value, mode, barrier);
    }
}

/// Читает смещение начала подстроки как значение Smi (offset() в эталоне).
///
/// Вход: `sliced`. Выход: значение смещения.
/// Зависимости: [`member_at`]. Побочные эффекты: нет.
///
/// # Safety
/// Объект обязан быть валидным SlicedString; требование безопасности.
pub unsafe fn offset(sliced: Tagged<SlicedString>) -> i32 {
    // SAFETY: контракт функции — валидная sliced-строка.
    unsafe {
        member_at::<Smi>(sliced, K_SLICED_STRING_OFFSET_OFFSET).load().value()
    }
}

/// Записывает смещение как Smi без барьера (set_offset с SKIP_WRITE_BARRIER).
///
/// Вход: `sliced`; `value`. Выход: нет.
/// Зависимости: [`member_at`], [`from_int`]. Побочные эффекты: записывает поле.
///
/// # Safety
/// Объект обязан быть валидным SlicedString; требование безопасности.
pub unsafe fn set_offset(sliced: Tagged<SlicedString>, value: i32) {
    // SAFETY: контракт функции — валидная sliced-строка.
    unsafe {
        member_at::<Smi>(sliced, K_SLICED_STRING_OFFSET_OFFSET)
            .store_no_write_barrier(from_int(value));
    }
}

#[cfg(test)]
mod tests {
    use super::super::instance_type::{SEQ_ONE_BYTE_STRING_TYPE, SLICED_ONE_BYTE_STRING_TYPE};
    use super::super::map::set_instance_type;
    use super::super::seq_one_byte_string::seq_set_chars;
    use super::super::sliced_string::*;
    use super::super::string::{get_char_at, set_length};
    use super::super::tagged::{Map, SeqOneByteString, SlicedString, Tagged};
    use super::super::tagged_field::{NoWriteBarrier, RecordingBarrier, WriteBarrierMode};

    /// Буферы родителя, sliced-объекта и двух карт.
    #[repr(align(8))]
    struct ParentBuffer([u8; 32]);
    #[repr(align(8))]
    struct SlicedBuffer([u8; 32]);
    #[repr(align(8))]
    struct MapBuffer([u8; 72]);

    /// Проверяет parent/offset поля SlicedString и диспетчер символов.
    #[test]
    fn sliced_parent_offset_and_dispatch() {
        assert_eq!(K_SLICED_STRING_PARENT_OFFSET, 16);
        assert_eq!(K_SLICED_STRING_OFFSET_OFFSET, 24);
        assert_eq!(K_SLICED_STRING_SIZE, 32);
        assert_eq!(K_SLICED_STRING_MIN_LENGTH, 13);
        let mut parent_buf = ParentBuffer([0u8; 32]);
        let mut sliced_buf = SlicedBuffer([0u8; 32]);
        let mut parent_map_buf = MapBuffer([0u8; 72]);
        let mut sliced_map_buf = MapBuffer([0u8; 72]);
        let parent_base = std::ptr::addr_of_mut!(parent_buf.0) as usize;
        let sliced_base = std::ptr::addr_of_mut!(sliced_buf.0) as usize;
        let parent_map = Tagged::<Map>::from_heap_address(std::ptr::addr_of_mut!(parent_map_buf.0) as usize);
        let sliced_map = Tagged::<Map>::from_heap_address(std::ptr::addr_of_mut!(sliced_map_buf.0) as usize);
        let parent_string = Tagged::<SeqOneByteString>::from_heap_address(parent_base);
        let sliced = Tagged::<SlicedString>::from_heap_address(sliced_base);
        let mut barrier = RecordingBarrier::default();
        // SAFETY: все буферы валидны и выровнены, карты у объектов разные.
        unsafe {
            std::ptr::write(parent_base as *mut usize, parent_map.ptr());
            std::ptr::write(sliced_base as *mut usize, sliced_map.ptr());
            set_instance_type(parent_map, SEQ_ONE_BYTE_STRING_TYPE);
            set_instance_type(sliced_map, SLICED_ONE_BYTE_STRING_TYPE);
            set_length(parent_string.unchecked_cast(), 5);
            seq_set_chars(parent_string, 0, b"hello");
            set_length(sliced.unchecked_cast(), 3);
            set_parent(sliced, parent_string.unchecked_cast(), WriteBarrierMode::UpdateWriteBarrier, &mut barrier);
            assert_eq!(barrier.calls, 1);
            set_offset(sliced, 2);
            assert_eq!(parent(sliced).ptr(), parent_string.ptr());
            assert_eq!(offset(sliced), 2);
            assert_eq!(std::ptr::read((sliced_base + 24) as *const usize), 2usize << 32);
            assert_eq!(get_char_at(sliced.unchecked_cast(), 0), u16::from(b'l'));
            assert_eq!(get_char_at(sliced.unchecked_cast(), 2), u16::from(b'o'));
            set_offset(sliced, 1);
            assert_eq!(get_char_at(sliced.unchecked_cast(), 0), u16::from(b'e'));
            set_parent(sliced, parent_string.unchecked_cast(), WriteBarrierMode::SkipWriteBarrier, &mut NoWriteBarrier);
        }
    }
}
