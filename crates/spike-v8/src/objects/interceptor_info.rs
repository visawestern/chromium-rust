//! Порт `InterceptorInfo` из `v8/src/objects/api-callbacks.h` и
//! `api-callbacks-inl.h` эталона R0 для 64-битной цели.
//!
//! Соответствие имён: [`interceptor_data`]/[`set_interceptor_data`],
//! [`flags`]/[`set_flags`], битовые аксессоры
//! [`can_intercept_symbols`] и др., слоты колбэков как сырые слова
//! [`named_getter_slot_word`] и аналоги (разрешение таблицей песочницы
//! с isolate честно отложено слою sandbox; named/indexed виды одного
//! слота читают одно слово, как общий ExternalPointerMember оригинала).
//! Раскладка InterceptorInfo: data @8, flags u32 @16, padding @20,
//! слоты getter..iterable_to_list с @24 шагом 8, размер 96.

use super::tagged::{HeapObject, InterceptorInfo, Object, Tagged, K_HEAP_OBJECT_TAG};
use super::tagged_field::{WriteBarrierHook, WriteBarrierMode};
use super::tagged_member::TaggedMember;
use crate::base::bit_field::BitField;

/// Читает data_ InterceptorInfo обычной загрузкой.
///
/// Вход: `info`. Выход: значение поля.
/// Зависимости: [`interceptor_member_at`]. Побочные эффекты: нет.
///
/// # Safety
/// Объект обязан быть валидным InterceptorInfo; требование безопасности.
pub unsafe fn interceptor_data(info: Tagged<InterceptorInfo>) -> Tagged<Object> {
    // SAFETY: контракт функции — валидный interceptor info.
    unsafe {
        interceptor_member_at::<Object>(info, K_INTERCEPTOR_DATA_OFFSET).load()
    }
}

/// Записывает data_ InterceptorInfo с барьером.
///
/// Вход: `info`; `value`; `mode`; `barrier`. Выход: нет.
/// Зависимости: [`interceptor_member_at`]. Побочные эффекты: записывает поле и вызывает барьер.
///
/// # Safety
/// Объект обязан быть валидным InterceptorInfo; требование безопасности.
pub unsafe fn set_interceptor_data<B: WriteBarrierHook>(
    info: Tagged<InterceptorInfo>,
    value: Tagged<Object>,
    mode: WriteBarrierMode,
    barrier: &mut B,
) {
    // SAFETY: контракт функции — валидный interceptor info.
    unsafe {
        interceptor_member_at::<Object>(info, K_INTERCEPTOR_DATA_OFFSET)
            .store_with_barrier(info.unchecked_cast::<HeapObject>(), value, mode, barrier);
    }
}

/// Флаги InterceptorInfo (enum Flag в эталоне: маски битовых полей).
#[repr(u32)]
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Flag {
    /// Нет флагов.
    None = 0,
    /// Перехват символов включён (бит 0).
    CanInterceptSymbols = 1 << 0,
    /// Не маскирующий перехватчик (бит 1).
    NonMasking = 1 << 1,
    /// Именованный перехватчик (бит 2).
    Named = 1 << 2,
    /// Без побочных эффектов (бит 3).
    HasNoSideEffect = 1 << 3,
    /// Новая сигнатура колбэков (бит 4).
    HasNewCallbacksSignature = 1 << 4,
    /// Свойство не удаляется (бит 5).
    HasDontDeleteProperty = 1 << 5,
}

impl Flag {
    /// Числовая маска флага.
    pub const fn value(self) -> u32 {
        self as u32
    }
}

/// Бит can_intercept_symbols (сдвиг 0).
pub type CanInterceptSymbolsBit = BitField<bool, u32, 0, 1>;
/// Бит non_masking (сдвиг 1).
pub type NonMaskingBit = BitField<bool, u32, 1, 1>;
/// Бит named (сдвиг 2).
pub type NamedBit = BitField<bool, u32, 2, 1>;
/// Бит has_no_side_effect (сдвиг 3).
pub type HasNoSideEffectBit = BitField<bool, u32, 3, 1>;
/// Бит has_new_callbacks_signature (сдвиг 4).
pub type HasNewCallbacksSignatureBit = BitField<bool, u32, 4, 1>;
/// Бит has_dont_delete_property (сдвиг 5).
pub type HasDontDeletePropertyBit = BitField<bool, u32, 5, 1>;

/// Смещение data_ в InterceptorInfo.
pub const K_INTERCEPTOR_DATA_OFFSET: usize = 8;
/// Смещение flags_ в InterceptorInfo.
pub const K_INTERCEPTOR_FLAGS_OFFSET: usize = 16;
/// Смещение optional_padding_ в InterceptorInfo.
pub const K_INTERCEPTOR_PADDING_OFFSET: usize = 20;
/// Смещение getter-слота в InterceptorInfo.
pub const K_INTERCEPTOR_GETTER_OFFSET: usize = 24;
/// Смещение setter-слота в InterceptorInfo.
pub const K_INTERCEPTOR_SETTER_OFFSET: usize = 32;
/// Смещение query-слота в InterceptorInfo.
pub const K_INTERCEPTOR_QUERY_OFFSET: usize = 40;
/// Смещение descriptor-слота в InterceptorInfo.
pub const K_INTERCEPTOR_DESCRIPTOR_OFFSET: usize = 48;
/// Смещение deleter-слота в InterceptorInfo.
pub const K_INTERCEPTOR_DELETER_OFFSET: usize = 56;
/// Смещение enumerator-слота в InterceptorInfo.
pub const K_INTERCEPTOR_ENUMERATOR_OFFSET: usize = 64;
/// Смещение definer-слота в InterceptorInfo.
pub const K_INTERCEPTOR_DEFINER_OFFSET: usize = 72;
/// Смещение index_of-слота в InterceptorInfo.
pub const K_INTERCEPTOR_INDEX_OF_OFFSET: usize = 80;
/// Смещение iterable_to_list-слота в InterceptorInfo.
pub const K_INTERCEPTOR_ITERABLE_TO_LIST_OFFSET: usize = 88;
/// Размер объекта InterceptorInfo в байтах.
pub const K_INTERCEPTOR_SIZE: usize = 96;

/// Адрес interceptor объекта без тега.
///
/// Вход: `info`. Выход: адрес в куче. Зависимости: нет. Побочные эффекты: нет.
const fn interceptor_address(info: Tagged<InterceptorInfo>) -> usize {
    info.ptr().wrapping_sub(K_HEAP_OBJECT_TAG)
}

/// Ссылка на поле InterceptorInfo по смещению.
///
/// Вход: `info`; `offset`. Выход: ссылка на член поля.
/// Зависимости: [`interceptor_address`]. Побочные эффекты: нет.
///
/// # Safety
/// Смещение обязано указывать на валидное поле InterceptorInfo; требование безопасности.
unsafe fn interceptor_member_at<'a, T>(info: Tagged<InterceptorInfo>, offset: usize) -> &'a TaggedMember<T> {
    // SAFETY: контракт помощника — валидное поле InterceptorInfo по смещению.
    unsafe {
        &*((interceptor_address(info) + offset) as *const TaggedMember<T>)
    }
}

/// Сырой указатель на поле flags InterceptorInfo.
///
/// Вход: `info`. Выход: указатель на u32 флагов.
/// Зависимости: [`interceptor_address`]. Побочные эффекты: нет.
///
/// # Safety
/// Объект обязан быть валидным InterceptorInfo; требование безопасности.
unsafe fn flags_ptr(info: Tagged<InterceptorInfo>) -> *mut u32 {
    (interceptor_address(info) + K_INTERCEPTOR_FLAGS_OFFSET) as *mut u32
}

/// Читает флаги InterceptorInfo обычной загрузкой.
///
/// Вход: `info`. Выход: значение флагов.
/// Зависимости: [`flags_ptr`]. Побочные эффекты: нет.
///
/// # Safety
/// Объект обязан быть валидным InterceptorInfo; требование безопасности.
pub unsafe fn flags(info: Tagged<InterceptorInfo>) -> u32 {
    // SAFETY: контракт функции — валидный interceptor info.
    unsafe {
        std::ptr::read(flags_ptr(info))
    }
}

/// Записывает флаги InterceptorInfo обычной записью.
///
/// Вход: `info`; `value`. Выход: нет.
/// Зависимости: [`flags_ptr`]. Побочные эффекты: записывает флаги.
///
/// # Safety
/// Объект обязан быть валидным изменяемым InterceptorInfo; требование безопасности.
pub unsafe fn set_flags(info: Tagged<InterceptorInfo>, value: u32) {
    // SAFETY: контракт функции — валидный изменяемый interceptor info.
    unsafe {
        std::ptr::write(flags_ptr(info), value);
    }
}

/// Обнуляет поле optional_padding_ (clear_padding в эталоне).
///
/// Вход: `info`. Выход: нет.
/// Зависимости: [`interceptor_address`]. Побочные эффекты: записывает ноль в padding.
///
/// # Safety
/// Объект обязан быть валидным изменяемым InterceptorInfo; требование безопасности.
pub unsafe fn clear_padding(info: Tagged<InterceptorInfo>) {
    // SAFETY: контракт функции — валидный изменяемый interceptor info.
    unsafe {
        std::ptr::write(
            (interceptor_address(info) + K_INTERCEPTOR_PADDING_OFFSET) as *mut u32,
            0,
        );
    }
}

macro_rules! flag_bool_accessor {
    ($getter:ident, $setter:ident, $bit:ty) => {
        /// Читает булев флаг из flags_ InterceptorInfo.
        ///
        /// Вход: `info`. Выход: значение бита. Зависимости: [`flags`]. Побочные эффекты: нет.
        ///
        /// # Safety
        /// Объект обязан быть валидным InterceptorInfo; требование безопасности.
        pub unsafe fn $getter(info: Tagged<InterceptorInfo>) -> bool {
            // SAFETY: контракт аксессора — валидный interceptor info.
            unsafe {
                <$bit>::decode(flags(info))
            }
        }

        /// Записывает булев флаг сохранением остальных флагов.
        ///
        /// Вход: `info`; `value`. Выход: нет. Зависимости: [`flags`], [`set_flags`]. Побочные эффекты: записывает флаги.
        ///
        /// # Safety
        /// Объект обязан быть валидным изменяемым InterceptorInfo; требование безопасности.
        pub unsafe fn $setter(info: Tagged<InterceptorInfo>, value: bool) {
            // SAFETY: контракт аксессора — валидный изменяемый interceptor info.
            unsafe {
                set_flags(info, <$bit>::update(flags(info), value));
            }
        }
    };
}

flag_bool_accessor!(can_intercept_symbols, set_can_intercept_symbols, CanInterceptSymbolsBit);
flag_bool_accessor!(non_masking, set_non_masking, NonMaskingBit);
flag_bool_accessor!(is_named, set_named, NamedBit);
flag_bool_accessor!(has_no_side_effect, set_has_no_side_effect, HasNoSideEffectBit);
flag_bool_accessor!(has_new_callbacks_signature, set_has_new_callbacks_signature, HasNewCallbacksSignatureBit);
flag_bool_accessor!(has_dont_delete_property, set_has_dont_delete_property, HasDontDeletePropertyBit);

macro_rules! callback_slot_words {
    ($named_get:ident, $named_set:ident, $indexed_get:ident, $indexed_set:ident, $offset:ident) => {
        /// Читает сырое слово named-слота колбэка (без разрешения таблицей песочницы).
        ///
        /// Вход: `info`. Выход: слово слота. Зависимости: нет. Побочные эффекты: нет.
        ///
        /// # Safety
        /// Объект обязан быть валидным InterceptorInfo; требование безопасности.
        pub unsafe fn $named_get(info: Tagged<InterceptorInfo>) -> u64 {
            // SAFETY: контракт слота — валидный interceptor info, слот на 8 байтов внутри.
            unsafe {
                std::ptr::read((interceptor_address(info) + $offset) as *const u64)
            }
        }

        /// Записывает сырое слово named-слота колбэка.
        ///
        /// Вход: `info`; `word`. Выход: нет. Зависимости: нет. Побочные эффекты: записывает слот.
        ///
        /// # Safety
        /// Объект обязан быть валидным изменяемым InterceptorInfo; требование безопасности.
        pub unsafe fn $named_set(info: Tagged<InterceptorInfo>, word: u64) {
            // SAFETY: контракт слота — валидный изменяемый interceptor info.
            unsafe {
                std::ptr::write((interceptor_address(info) + $offset) as *mut u64, word);
            }
        }

        /// Читает то же слово как indexed-слот (общий слот оригинала).
        ///
        /// Вход: `info`. Выход: слово слота. Зависимости: нет. Побочные эффекты: нет.
        ///
        /// # Safety
        /// Объект обязан быть валидным InterceptorInfo; требование безопасности.
        pub unsafe fn $indexed_get(info: Tagged<InterceptorInfo>) -> u64 {
            // SAFETY: контракт слота — валидный interceptor info.
            unsafe {
                $named_get(info)
            }
        }

        /// Записывает то же слово как indexed-слот.
        ///
        /// Вход: `info`; `word`. Выход: нет. Зависимости: нет. Побочные эффекты: записывает слот.
        ///
        /// # Safety
        /// Объект обязан быть валидным изменяемым InterceptorInfo; требование безопасности.
        pub unsafe fn $indexed_set(info: Tagged<InterceptorInfo>, word: u64) {
            // SAFETY: контракт слота — валидный изменяемый interceptor info.
            unsafe {
                $named_set(info, word);
            }
        }
    };
}

callback_slot_words!(named_getter_slot_word, set_named_getter_slot_word, indexed_getter_slot_word, set_indexed_getter_slot_word, K_INTERCEPTOR_GETTER_OFFSET);
callback_slot_words!(named_setter_slot_word, set_named_setter_slot_word, indexed_setter_slot_word, set_indexed_setter_slot_word, K_INTERCEPTOR_SETTER_OFFSET);
callback_slot_words!(named_query_slot_word, set_named_query_slot_word, indexed_query_slot_word, set_indexed_query_slot_word, K_INTERCEPTOR_QUERY_OFFSET);
callback_slot_words!(named_descriptor_slot_word, set_named_descriptor_slot_word, indexed_descriptor_slot_word, set_indexed_descriptor_slot_word, K_INTERCEPTOR_DESCRIPTOR_OFFSET);
callback_slot_words!(named_deleter_slot_word, set_named_deleter_slot_word, indexed_deleter_slot_word, set_indexed_deleter_slot_word, K_INTERCEPTOR_DELETER_OFFSET);
callback_slot_words!(named_enumerator_slot_word, set_named_enumerator_slot_word, indexed_enumerator_slot_word, set_indexed_enumerator_slot_word, K_INTERCEPTOR_ENUMERATOR_OFFSET);
callback_slot_words!(named_definer_slot_word, set_named_definer_slot_word, indexed_definer_slot_word, set_indexed_definer_slot_word, K_INTERCEPTOR_DEFINER_OFFSET);

/// Читает сырое слово indexed index_of-слота.
///
/// Вход: `info`. Выход: слово слота. Зависимости: нет. Побочные эффекты: нет.
///
/// # Safety
/// Объект обязан быть валидным InterceptorInfo; требование безопасности.
pub unsafe fn indexed_index_of_slot_word(info: Tagged<InterceptorInfo>) -> u64 {
    // SAFETY: контракт слота — валидный interceptor info.
    unsafe {
        std::ptr::read((interceptor_address(info) + K_INTERCEPTOR_INDEX_OF_OFFSET) as *const u64)
    }
}

/// Записывает сырое слово indexed index_of-слота.
///
/// Вход: `info`; `word`. Выход: нет. Зависимости: нет. Побочные эффекты: записывает слот.
///
/// # Safety
/// Объект обязан быть валидным изменяемым InterceptorInfo; требование безопасности.
pub unsafe fn set_indexed_index_of_slot_word(info: Tagged<InterceptorInfo>, word: u64) {
    // SAFETY: контракт слота — валидный изменяемый interceptor info.
    unsafe {
        std::ptr::write((interceptor_address(info) + K_INTERCEPTOR_INDEX_OF_OFFSET) as *mut u64, word);
    }
}

/// Читает сырое слово indexed iterable_to_list-слота.
///
/// Вход: `info`. Выход: слово слота. Зависимости: нет. Побочные эффекты: нет.
///
/// # Safety
/// Объект обязан быть валидным InterceptorInfo; требование безопасности.
pub unsafe fn indexed_iterable_to_list_slot_word(info: Tagged<InterceptorInfo>) -> u64 {
    // SAFETY: контракт слота — валидный interceptor info.
    unsafe {
        std::ptr::read((interceptor_address(info) + K_INTERCEPTOR_ITERABLE_TO_LIST_OFFSET) as *const u64)
    }
}

/// Записывает сырое слово indexed iterable_to_list-слота.
///
/// Вход: `info`; `word`. Выход: нет. Зависимости: нет. Побочные эффекты: записывает слот.
///
/// # Safety
/// Объект обязан быть валидным изменяемым InterceptorInfo; требование безопасности.
pub unsafe fn set_indexed_iterable_to_list_slot_word(info: Tagged<InterceptorInfo>, word: u64) {
    // SAFETY: контракт слота — валидный изменяемый interceptor info.
    unsafe {
        std::ptr::write(
            (interceptor_address(info) + K_INTERCEPTOR_ITERABLE_TO_LIST_OFFSET) as *mut u64,
            word,
        );
    }
}

macro_rules! has_slot_predicate {
    ($pred:ident, $getter:ident) => {
        /// Есть ли колбэк по ненулевому сырому слоту (has_* оригинала через
        /// разрешение таблицей даёт тот же критерий ненулевого слота).
        ///
        /// Вход: `info`. Выход: слово слота не равно нулю.
        /// Зависимости: [`$getter`]. Побочные эффекты: нет.
        ///
        /// # Safety
        /// Объект обязан быть валидным InterceptorInfo; требование безопасности.
        pub unsafe fn $pred(info: Tagged<InterceptorInfo>) -> bool {
            // SAFETY: контракт слота — валидный interceptor info.
            unsafe {
                $getter(info) != 0
            }
        }
    };
}

has_slot_predicate!(has_getter, named_getter_slot_word);
has_slot_predicate!(has_setter, named_setter_slot_word);
has_slot_predicate!(has_query, named_query_slot_word);
has_slot_predicate!(has_descriptor, named_descriptor_slot_word);
has_slot_predicate!(has_deleter, named_deleter_slot_word);
has_slot_predicate!(has_enumerator, named_enumerator_slot_word);
has_slot_predicate!(has_definer, named_definer_slot_word);
has_slot_predicate!(has_index_of, indexed_index_of_slot_word);
has_slot_predicate!(has_iterable_to_list, indexed_iterable_to_list_slot_word);

#[cfg(test)]
mod tests {
    use super::super::interceptor_info::*;
    use super::super::tagged::{InterceptorInfo, Object, Tagged};
    use super::super::tagged_field::{RecordingBarrier, WriteBarrierMode};

    /// Выровненный буфер interceptor объекта на 96 байтов.
    #[repr(align(8))]
    struct InterceptorBuffer([u8; 96]);

    /// Проверяет InterceptorInfo: флаги, слоты колбэков и предикаты has_*.
    #[test]
    fn interceptor_info_fields_and_flags() {
        assert_eq!(K_INTERCEPTOR_DATA_OFFSET, 8);
        assert_eq!(K_INTERCEPTOR_FLAGS_OFFSET, 16);
        assert_eq!(K_INTERCEPTOR_PADDING_OFFSET, 20);
        assert_eq!(K_INTERCEPTOR_GETTER_OFFSET, 24);
        assert_eq!(K_INTERCEPTOR_SETTER_OFFSET, 32);
        assert_eq!(K_INTERCEPTOR_QUERY_OFFSET, 40);
        assert_eq!(K_INTERCEPTOR_DESCRIPTOR_OFFSET, 48);
        assert_eq!(K_INTERCEPTOR_DELETER_OFFSET, 56);
        assert_eq!(K_INTERCEPTOR_ENUMERATOR_OFFSET, 64);
        assert_eq!(K_INTERCEPTOR_DEFINER_OFFSET, 72);
        assert_eq!(K_INTERCEPTOR_INDEX_OF_OFFSET, 80);
        assert_eq!(K_INTERCEPTOR_ITERABLE_TO_LIST_OFFSET, 88);
        assert_eq!(K_INTERCEPTOR_SIZE, 96);
        assert_eq!(Flag::CanInterceptSymbols.value(), 1 << 0);
        assert_eq!(Flag::NonMasking.value(), 1 << 1);
        assert_eq!(Flag::Named.value(), 1 << 2);
        assert_eq!(Flag::HasNoSideEffect.value(), 1 << 3);
        assert_eq!(Flag::HasNewCallbacksSignature.value(), 1 << 4);
        assert_eq!(Flag::HasDontDeleteProperty.value(), 1 << 5);
        let mut buf = InterceptorBuffer([0xffu8; 96]);
        let base = std::ptr::addr_of_mut!(buf.0) as usize;
        let info = Tagged::<InterceptorInfo>::from_heap_address(base);
        let mut barrier = RecordingBarrier::default();
        // SAFETY: объект внутри валидного выровненного буфера.
        unsafe {
            let data = Tagged::<Object>::from_raw(0x5001);
            set_interceptor_data(info, data, WriteBarrierMode::UpdateWriteBarrier, &mut barrier);
            assert_eq!(barrier.calls, 1);
            assert_eq!(interceptor_data(info), data);
            set_flags(info, 0);
            assert!(!can_intercept_symbols(info));
            assert!(!is_named(info));
            set_can_intercept_symbols(info, true);
            set_non_masking(info, true);
            set_named(info, true);
            set_has_no_side_effect(info, true);
            set_has_new_callbacks_signature(info, true);
            set_has_dont_delete_property(info, true);
            assert_eq!(flags(info), 0b11_1111);
            assert!(can_intercept_symbols(info));
            assert!(non_masking(info));
            assert!(is_named(info));
            assert!(has_no_side_effect(info));
            assert!(has_new_callbacks_signature(info));
            assert!(has_dont_delete_property(info));
            assert_eq!(std::ptr::read((base + 20) as *const u32), 0xffff_ffff);
            clear_padding(info);
            assert_eq!(std::ptr::read((base + 20) as *const u32), 0);
            set_named_getter_slot_word(info, 0xaaaa);
            set_indexed_setter_slot_word(info, 0xbbbb);
            assert_eq!(named_getter_slot_word(info), 0xaaaa);
            assert_eq!(indexed_getter_slot_word(info), 0xaaaa);
            assert_eq!(indexed_setter_slot_word(info), 0xbbbb);
            assert!(has_getter(info));
            assert!(has_setter(info));
            set_named_query_slot_word(info, 0);
            assert!(!has_query(info));
            set_indexed_index_of_slot_word(info, 0);
            assert!(!has_index_of(info));
            set_indexed_index_of_slot_word(info, 0xcccc);
            assert!(has_index_of(info));
            set_indexed_iterable_to_list_slot_word(info, 0);
            assert!(!has_iterable_to_list(info));
        }
    }
}
