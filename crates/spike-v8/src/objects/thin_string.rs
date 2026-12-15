//! Порт ядра `ThinString` из `v8/src/objects/string.h` и `string-inl.h`
//! эталона R0 для 64-битной цели.
//!
//! Соответствие имён: `actual()`/`set_actual` → [`actual`]/[`set_actual`],
//! `unchecked_actual()` → [`unchecked_actual`]. Раскладка: заголовок
//! String 16 байтов, actual_ @16, размер 24. Запись с барьером через хук
//! слоя кучи; диспетчер символов идёт через actual в String.

use super::tagged::{HeapObject, InternalizedString, Tagged, ThinString, K_HEAP_OBJECT_TAG};
use super::tagged_field::{WriteBarrierHook, WriteBarrierMode};
use super::tagged_member::TaggedMember;

/// Смещение actual_ в ThinString.
pub const K_THIN_STRING_ACTUAL_OFFSET: usize = 16;
/// Размер объекта ThinString в байтах.
pub const K_THIN_STRING_SIZE: usize = 24;

/// Адрес объекта без тега.
///
/// Вход: `thin`. Выход: адрес в куче. Зависимости: нет. Побочные эффекты: нет.
const fn thin_address(thin: Tagged<ThinString>) -> usize {
    thin.ptr().wrapping_sub(K_HEAP_OBJECT_TAG)
}

/// Ссылка на поле actual_ thin-строки.
///
/// Вход: `thin`. Выход: ссылка на член поля.
/// Зависимости: [`thin_address`]. Побочные эффекты: нет.
///
/// # Safety
/// Объект обязан быть валидным ThinString; требование безопасности.
unsafe fn actual_member<'a>(thin: Tagged<ThinString>) -> &'a TaggedMember<InternalizedString> {
    // SAFETY: контракт помощника — валидное поле ThinString по смещению 16.
    unsafe {
        &*((thin_address(thin) + K_THIN_STRING_ACTUAL_OFFSET) as *const TaggedMember<InternalizedString>)
    }
}

/// Читает фактическую строку (actual() в эталоне).
///
/// Вход: `thin`. Выход: интернализованная строка.
/// Зависимости: [`actual_member`]. Побочные эффекты: нет.
///
/// # Safety
/// Объект обязан быть валидным ThinString; требование безопасности.
pub unsafe fn actual(thin: Tagged<ThinString>) -> Tagged<InternalizedString> {
    // SAFETY: контракт функции — валидная thin-строка.
    unsafe {
        actual_member(thin).load()
    }
}

/// Записывает фактическую строку с барьером после записи.
///
/// Вход: `thin`; `value`; `mode`; `barrier`. Выход: нет.
/// Зависимости: [`actual_member`]. Побочные эффекты: записывает поле и вызывает барьер.
///
/// # Safety
/// Объект обязан быть валидным ThinString; требование безопасности.
pub unsafe fn set_actual<B: WriteBarrierHook>(
    thin: Tagged<ThinString>,
    value: Tagged<InternalizedString>,
    mode: WriteBarrierMode,
    barrier: &mut B,
) {
    // SAFETY: контракт функции — валидная thin-строка.
    unsafe {
        actual_member(thin).store_with_barrier(thin.unchecked_cast::<HeapObject>(), value, mode, barrier);
    }
}

/// Читает фактическую строку без проверки типа (unchecked_actual эталона).
///
/// Вход: `thin`. Выход: значение поля как HeapObject.
/// Зависимости: [`actual`]. Побочные эффекты: нет.
///
/// # Safety
/// Объект обязан быть валидным ThinString; требование безопасности.
pub unsafe fn unchecked_actual(thin: Tagged<ThinString>) -> Tagged<HeapObject> {
    // SAFETY: контракт функции — валидная thin-строка.
    unsafe {
        actual(thin).unchecked_cast()
    }
}

#[cfg(test)]
mod tests {
    use super::super::tagged::{InternalizedString, SeqOneByteString, String, Tagged, ThinString};
    use super::super::tagged_field::{NoWriteBarrier, RecordingBarrier, WriteBarrierMode};
    use super::super::thin_string::*;

    /// Буферы целевой строки и thin-объекта.
    #[repr(align(8))]
    struct TargetBuffer([u8; 32]);
    #[repr(align(8))]
    struct ThinBuffer([u8; 24]);

    /// Проверяет поле actual ThinString и барьер записи.
    #[test]
    fn thin_actual_field() {
        assert_eq!(K_THIN_STRING_ACTUAL_OFFSET, 16);
        assert_eq!(K_THIN_STRING_SIZE, 24);
        let mut target_buf = TargetBuffer([0u8; 32]);
        let mut thin_buf = ThinBuffer([0u8; 24]);
        let target_base = std::ptr::addr_of_mut!(target_buf.0) as usize;
        let thin_base = std::ptr::addr_of_mut!(thin_buf.0) as usize;
        let target_seq = Tagged::<SeqOneByteString>::from_heap_address(target_base);
        let thin = Tagged::<ThinString>::from_heap_address(thin_base);
        let mut barrier = RecordingBarrier::default();
        // SAFETY: буферы валидны и выровнены.
        unsafe {
            set_actual(thin, target_seq.unchecked_cast(), WriteBarrierMode::UpdateWriteBarrier, &mut barrier);
            assert_eq!(barrier.calls, 1);
            assert_eq!(actual(thin).ptr(), target_seq.ptr());
            assert_eq!(std::ptr::read((thin_base + 16) as *const usize), target_seq.ptr());
            set_actual(thin, target_seq.unchecked_cast(), WriteBarrierMode::SkipWriteBarrier, &mut NoWriteBarrier);
            let _ = std::marker::PhantomData::<(InternalizedString, String)>;
        }
    }
}
