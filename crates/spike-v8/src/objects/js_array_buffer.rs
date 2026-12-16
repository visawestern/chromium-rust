//! Порт `JSArrayBuffer`, `JSArrayBufferView`, `JSTypedArray` и
//! `JSDataView` из `objects/js-array-buffer.h`, `.tq` и
//! `js-array-buffer-inl.h` эталона R0 для 64-битной цели.
//!
//! JSArrayBuffer поверх JSAPIObjectWithEmbedderSlots (заголовок
//! 24): views_or_detach_key @24, raw_byte_length usize @32,
//! raw_max_byte_length @40, backing_store raw pointer @48,
//! extension external pointer @56 — оба сырыми словами без
//! разрешения таблицами sandbox, bit_field u32 @64 atomic relaxed
//! в эталоне, padding @68; заголовок 72. Флаги битового поля:
//! external @0, detachable @1, was_detached @2, shared @3,
//! resizable_by_js @4, immutable @5 (kFlagCount 6; SharedFlag/
//! ResizableFlag/ImmutableFlag — StrongAlias<bool> эталона).
//! JSArrayBufferView поверх той же базы: buffer @24, bit_field
//! @32, padding @36, raw_byte_offset @40, raw_byte_length @48;
//! заголовок 56, флаги length_tracking @0 и backed_by_rab @1.
//! JSTypedArray: raw_length @56, external_pointer сырым словом
//! @64, base_pointer ByteArray|Smi Object-слотом @72; заголовок 80.
//! JSDataViewOrRabGsabDataView: data_pointer сырым словом @56;
//! заголовок 64. BoundedSize без sandbox — plain usize доступы;
//! Setup/Detach/AttachView с BackingStore-трекером — слои кучи.


pub use super::js_array_buffer_view::*;

use super::tagged::{HeapObject, JSArrayBuffer, JSArrayBufferView, JSDataView, JSTypedArray, MaybeObject, Object, Tagged, K_HEAP_OBJECT_TAG};
use super::tagged_field::{WriteBarrierHook, WriteBarrierMode};
use super::tagged_member::TaggedMember;
use crate::base::bit_field::{BitField, BitFieldValue};
use std::sync::atomic::{AtomicU32, Ordering};

/// Смещение views_or_detach_key_ в JSArrayBuffer.
pub const K_JAB_VIEWS_OR_DETACH_KEY_OFFSET: usize = 24;
/// Смещение raw_byte_length_ в JSArrayBuffer.
pub const K_JAB_RAW_BYTE_LENGTH_OFFSET: usize = 32;
/// Смещение raw_max_byte_length_ в JSArrayBuffer.
pub const K_JAB_RAW_MAX_BYTE_LENGTH_OFFSET: usize = 40;
/// Смещение backing_store_ в JSArrayBuffer.
pub const K_JAB_BACKING_STORE_OFFSET: usize = 48;
/// Смещение extension_ в JSArrayBuffer.
pub const K_JAB_EXTENSION_OFFSET: usize = 56;
/// Смещение bit_field_ в JSArrayBuffer.
pub const K_JAB_BIT_FIELD_OFFSET: usize = 64;
/// Смещение optional_padding_ в JSArrayBuffer.
pub const K_JAB_PADDING_OFFSET: usize = 68;
/// Размер заголовка JSArrayBuffer (sizeof в эталоне).
pub const K_JS_ARRAY_BUFFER_HEADER_SIZE: usize = 72;
/// Число флагов bit_field JSArrayBuffer (kFlagCount в эталоне).
pub const K_FLAG_COUNT: u32 = 6;
/// Сентинел отсутствия видов (kNoView = Smi 0 в эталоне).
pub const K_NO_VIEW: i32 = 0;
/// Сентинел многих видов (kManyViews = Smi 1 в эталоне).
pub const K_MANY_VIEWS: i32 = 1;
/// Смещение buffer_ в JSArrayBufferView.
pub const K_JABV_BUFFER_OFFSET: usize = 24;
/// Смещение bit_field_ в JSArrayBufferView.
pub const K_JABV_BIT_FIELD_OFFSET: usize = 32;
/// Смещение optional_padding_ в JSArrayBufferView.
pub const K_JABV_PADDING_OFFSET: usize = 36;
/// Смещение raw_byte_offset_ в JSArrayBufferView.
pub const K_JABV_RAW_BYTE_OFFSET_OFFSET: usize = 40;
/// Смещение raw_byte_length_ в JSArrayBufferView.
pub const K_JABV_RAW_BYTE_LENGTH_OFFSET: usize = 48;
/// Размер заголовка JSArrayBufferView (sizeof в эталоне).
pub const K_JS_ARRAY_BUFFER_VIEW_HEADER_SIZE: usize = 56;
/// Смещение raw_length_ в JSTypedArray.
pub const K_JTA_RAW_LENGTH_OFFSET: usize = 56;
/// Смещение external_pointer_ в JSTypedArray.
pub const K_JTA_EXTERNAL_POINTER_OFFSET: usize = 64;
/// Смещение base_pointer_ в JSTypedArray.
pub const K_JTA_BASE_POINTER_OFFSET: usize = 72;
/// Размер заголовка JSTypedArray (sizeof в эталоне).
pub const K_JS_TYPED_ARRAY_HEADER_SIZE: usize = 80;
/// Смещение data_pointer_ в JSDataView.
pub const K_JDV_DATA_POINTER_OFFSET: usize = 56;
/// Размер заголовка JSDataView (sizeof в эталоне).
pub const K_JS_DATA_VIEW_HEADER_SIZE: usize = 64;

/// SharedFlag эталона (StrongAlias<bool>: false — не shared).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SharedFlag {
    /// Не разделяемый буфер.
    NotShared,
    /// Разделяемый буфер.
    Shared,
}

impl SharedFlag {
    /// Булево значение флага.
    pub const fn value(self) -> bool {
        matches!(self, SharedFlag::Shared)
    }
}

impl BitFieldValue<u32> for SharedFlag {
    /// Преобразует флаг в базовое слово.
    fn to_base(self) -> u32 {
        u32::from(self.value())
    }

    /// Преобразует слово обратно.
    fn from_base(value: u32) -> Self {
        if value != 0 {
            SharedFlag::Shared
        } else {
            SharedFlag::NotShared
        }
    }
}

/// ResizableFlag эталона (StrongAlias<bool>).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ResizableFlag {
    /// Не расширяемый JS-кодом.
    NotResizable,
    /// Расширяемый JS-кодом.
    Resizable,
}

impl ResizableFlag {
    /// Булево значение флага.
    pub const fn value(self) -> bool {
        matches!(self, ResizableFlag::Resizable)
    }
}

impl BitFieldValue<u32> for ResizableFlag {
    /// Преобразует флаг в базовое слово.
    fn to_base(self) -> u32 {
        u32::from(self.value())
    }

    /// Преобразует слово обратно.
    fn from_base(value: u32) -> Self {
        if value != 0 {
            ResizableFlag::Resizable
        } else {
            ResizableFlag::NotResizable
        }
    }
}

/// ImmutableFlag эталона (StrongAlias<bool>).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ImmutableFlag {
    /// Изменяемый буфер.
    NotImmutable,
    /// Неизменяемый буфер.
    Immutable,
}

impl ImmutableFlag {
    /// Булево значение флага.
    pub const fn value(self) -> bool {
        matches!(self, ImmutableFlag::Immutable)
    }
}

impl BitFieldValue<u32> for ImmutableFlag {
    /// Преобразует флаг в базовое слово.
    fn to_base(self) -> u32 {
        u32::from(self.value())
    }

    /// Преобразует слово обратно.
    fn from_base(value: u32) -> Self {
        if value != 0 {
            ImmutableFlag::Immutable
        } else {
            ImmutableFlag::NotImmutable
        }
    }
}

/// Бит is_external в bit_field JSArrayBuffer (сдвиг 0).
pub type IsExternalBit = BitField<bool, u32, 0, 1>;
/// Бит is_detachable (сдвиг 1).
pub type IsDetachableBit = BitField<bool, u32, 1, 1>;
/// Бит was_detached (сдвиг 2).
pub type WasDetachedBit = BitField<bool, u32, 2, 1>;
/// Бит is_shared (сдвиг 3).
pub type IsSharedBit = BitField<SharedFlag, u32, 3, 1>;
/// Бит is_resizable_by_js (сдвиг 4).
pub type IsResizableByJsBit = BitField<ResizableFlag, u32, 4, 1>;
/// Бит is_immutable (сдвиг 5).
pub type IsImmutableBit = BitField<ImmutableFlag, u32, 5, 1>;
/// Бит is_length_tracking в bit_field вида (сдвиг 0).
pub type IsLengthTrackingBit = BitField<bool, u32, 0, 1>;
/// Бит is_backed_by_rab в bit_field вида (сдвиг 1).
pub type IsBackedByRabBit = BitField<bool, u32, 1, 1>;

/// Адрес объекта без тега по тегированному значению.
///
/// Вход: `ptr`. Выход: адрес в куче. Зависимости: нет. Побочные эффекты: нет.
pub(super) const fn untagged(ptr: usize) -> usize {
    ptr.wrapping_sub(K_HEAP_OBJECT_TAG)
}

/// Ссылка на TaggedMember-слот по адресу объекта и смещению.
///
/// Вход: `address`; `offset`. Выход: ссылка на член поля.
/// Зависимости: нет. Побочные эффекты: нет.
///
/// # Safety
/// Смещение обязано указывать на валидный слот; требование безопасности.
pub(super) unsafe fn member_at<'a, T>(address: usize, offset: usize) -> &'a TaggedMember<T> {
    // SAFETY: контракт помощника — валидный слот объекта по смещению.
    unsafe {
        &*((address + offset) as *const TaggedMember<T>)
    }
}

macro_rules! jab_slot {
    ($getter:ident, $setter:ident, $host:ty, $ty:ty, $offset:ident) => {
        /// Читает слот обычной загрузкой.
        ///
        /// Вход: `info`. Выход: значение слота. Зависимости: [`member_at`]. Побочные эффекты: нет.
        ///
        /// # Safety
        /// Объект обязан быть валидным владельцем слота; требование безопасности.
        pub unsafe fn $getter(info: Tagged<$host>) -> Tagged<$ty> {
            // SAFETY: контракт аксессора — валидный владелец слота.
            unsafe {
                member_at::<$ty>(untagged(info.ptr()), $offset).load()
            }
        }

        /// Записывает слот с барьером.
        ///
        /// Вход: `info`; `value`; `mode`; `barrier`. Выход: нет.
        /// Зависимости: [`member_at`]. Побочные эффекты: записывает слот и вызывает барьер.
        ///
        /// # Safety
        /// Объект обязан быть валидным владельцем слота; требование безопасности.
        pub unsafe fn $setter<B: WriteBarrierHook>(
            info: Tagged<$host>,
            value: Tagged<$ty>,
            mode: WriteBarrierMode,
            barrier: &mut B,
        ) {
            // SAFETY: контракт аксессора — валидный владелец слота.
            unsafe {
                member_at::<$ty>(untagged(info.ptr()), $offset)
                    .store_with_barrier(info.unchecked_cast::<HeapObject>(), value, mode, barrier);
            }
        }
    };
}

jab_slot!(views_or_detach_key_of, set_views_or_detach_key, JSArrayBuffer, MaybeObject, K_JAB_VIEWS_OR_DETACH_KEY_OFFSET);
jab_slot!(buffer_of_view, set_buffer_of_view, JSArrayBufferView, JSArrayBuffer, K_JABV_BUFFER_OFFSET);
jab_slot!(base_pointer_of, set_base_pointer, JSTypedArray, Object, K_JTA_BASE_POINTER_OFFSET);

macro_rules! jab_usize {
    ($getter:ident, $setter:ident, $host:ty, $offset:ident) => {
        /// Читает plain usize-поле объекта.
        ///
        /// Вход: `info`. Выход: значение поля. Зависимости: [`untagged`]. Побочные эффекты: нет.
        ///
        /// # Safety
        /// Объект обязан быть валидным владельцем поля; требование безопасности.
        pub unsafe fn $getter(info: Tagged<$host>) -> usize {
            // SAFETY: контракт аксессора — валидный владелец поля.
            unsafe {
                std::ptr::read((untagged(info.ptr()) + $offset) as *const usize)
            }
        }

        /// Записывает plain usize-поле объекта.
        ///
        /// Вход: `info`; `value`. Выход: нет. Зависимости: [`untagged`]. Побочные эффекты: записывает поле.
        ///
        /// # Safety
        /// Объект обязан быть валидным изменяемым владельцем поля; требование безопасности.
        pub unsafe fn $setter(info: Tagged<$host>, value: usize) {
            // SAFETY: контракт аксессора — валидный изменяемый владелец поля.
            unsafe {
                std::ptr::write((untagged(info.ptr()) + $offset) as *mut usize, value);
            }
        }
    };
}

jab_usize!(byte_length_of, set_byte_length, JSArrayBuffer, K_JAB_RAW_BYTE_LENGTH_OFFSET);
jab_usize!(max_byte_length_of, set_max_byte_length, JSArrayBuffer, K_JAB_RAW_MAX_BYTE_LENGTH_OFFSET);
jab_usize!(backing_store_word, set_backing_store_word, JSArrayBuffer, K_JAB_BACKING_STORE_OFFSET);
jab_usize!(extension_word, set_extension_word, JSArrayBuffer, K_JAB_EXTENSION_OFFSET);
jab_usize!(byte_offset_of, set_byte_offset, JSArrayBufferView, K_JABV_RAW_BYTE_OFFSET_OFFSET);
jab_usize!(byte_length_of_view, set_byte_length_of_view, JSArrayBufferView, K_JABV_RAW_BYTE_LENGTH_OFFSET);
jab_usize!(length_of_typed_array, set_length_of_typed_array, JSTypedArray, K_JTA_RAW_LENGTH_OFFSET);
jab_usize!(external_pointer_word, set_external_pointer_word, JSTypedArray, K_JTA_EXTERNAL_POINTER_OFFSET);
jab_usize!(data_pointer_word, set_data_pointer_word, JSDataView, K_JDV_DATA_POINTER_OFFSET);

macro_rules! jab_u32 {
    ($getter:ident, $setter:ident, $host:ty, $offset:ident) => {
        /// Читает plain u32-поле объекта.
        ///
        /// Вход: `info`. Выход: значение поля. Зависимости: [`untagged`]. Побочные эффекты: нет.
        ///
        /// # Safety
        /// Объект обязан быть валидным владельцем поля; требование безопасности.
        pub unsafe fn $getter(info: Tagged<$host>) -> u32 {
            // SAFETY: контракт аксессора — валидный владелец поля.
            unsafe {
                std::ptr::read((untagged(info.ptr()) + $offset) as *const u32)
            }
        }

        /// Записывает plain u32-поле объекта.
        ///
        /// Вход: `info`; `value`. Выход: нет. Зависимости: [`untagged`]. Побочные эффекты: записывает поле.
        ///
        /// # Safety
        /// Объект обязан быть валидным изменяемым владельцем поля; требование безопасности.
        pub unsafe fn $setter(info: Tagged<$host>, value: u32) {
            // SAFETY: контракт аксессора — валидный изменяемый владелец поля.
            unsafe {
                std::ptr::write((untagged(info.ptr()) + $offset) as *mut u32, value);
            }
        }
    };
}

jab_u32!(padding_of, set_padding, JSArrayBuffer, K_JAB_PADDING_OFFSET);
jab_u32!(padding_of_view, set_padding_of_view, JSArrayBufferView, K_JABV_PADDING_OFFSET);

/// Атомарное представление bit_field_ JSArrayBuffer.
///
/// Вход: `buffer`. Выход: ссылка на AtomicU32 флага.
/// Зависимости: [`untagged`]. Побочные эффекты: нет.
///
/// # Safety
/// Объект обязан быть валидным JSArrayBuffer; требование безопасности.
unsafe fn jab_atomic<'a>(buffer: Tagged<JSArrayBuffer>) -> &'a AtomicU32 {
    // SAFETY: контракт помощника — валидное выровненное поле флагов.
    unsafe {
        &*((untagged(buffer.ptr()) + K_JAB_BIT_FIELD_OFFSET) as *const AtomicU32)
    }
}

/// Relaxed-чтение bit_field_ JSArrayBuffer (bit_field() эталона relaxed).
///
/// Вход: `buffer`. Выход: слово флагов.
/// Зависимости: [`jab_atomic`]. Побочные эффекты: нет.
///
/// # Safety
/// Объект обязан быть валидным JSArrayBuffer; требование безопасности.
pub unsafe fn bit_field_of(buffer: Tagged<JSArrayBuffer>) -> u32 {
    // SAFETY: контракт функции — валидный JSArrayBuffer.
    unsafe {
        jab_atomic(buffer).load(Ordering::Relaxed)
    }
}

/// Relaxed-запись bit_field_ JSArrayBuffer.
///
/// Вход: `buffer`; `value`. Выход: нет.
/// Зависимости: [`jab_atomic`]. Побочные эффекты: записывает поле.
///
/// # Safety
/// Объект обязан быть валидным изменяемым JSArrayBuffer; требование безопасности.
pub unsafe fn set_bit_field(buffer: Tagged<JSArrayBuffer>, value: u32) {
    // SAFETY: контракт функции — валидный изменяемый JSArrayBuffer.
    unsafe {
        jab_atomic(buffer).store(value, Ordering::Relaxed);
    }
}

macro_rules! jab_flag {
    ($getter:ident, $setter:ident, $ty:ty, $bit:ty) => {
        /// Читает бит bit_field_ JSArrayBuffer relaxed-чтением.
        ///
        /// Вход: `buffer`. Выход: значение бита. Зависимости: [`bit_field_of`]. Побочные эффекты: нет.
        ///
        /// # Safety
        /// Объект обязан быть валидным JSArrayBuffer; требование безопасности.
        pub unsafe fn $getter(buffer: Tagged<JSArrayBuffer>) -> $ty {
            // SAFETY: контракт аксессора — валидный JSArrayBuffer.
            unsafe {
                <$bit>::decode(bit_field_of(buffer))
            }
        }

        /// Записывает бит bit_field_ сохранением остальных битов relaxed-записью.
        ///
        /// Вход: `buffer`; `value`. Выход: нет.
        /// Зависимости: [`bit_field_of`], [`set_bit_field`]. Побочные эффекты: записывает флаги.
        ///
        /// # Safety
        /// Объект обязан быть валидным изменяемым JSArrayBuffer; требование безопасности.
        pub unsafe fn $setter(buffer: Tagged<JSArrayBuffer>, value: $ty) {
            // SAFETY: контракт аксессора — валидный изменяемый JSArrayBuffer.
            unsafe {
                set_bit_field(buffer, <$bit>::update(bit_field_of(buffer), value));
            }
        }
    };
}

jab_flag!(is_external_of, set_is_external, bool, IsExternalBit);
jab_flag!(is_detachable_of, set_is_detachable, bool, IsDetachableBit);
jab_flag!(was_detached_of, set_was_detached, bool, WasDetachedBit);
jab_flag!(is_shared_of, set_is_shared, SharedFlag, IsSharedBit);
jab_flag!(is_resizable_by_js_of, set_is_resizable_by_js, ResizableFlag, IsResizableByJsBit);


/// Неизменяем ли буфер как bool (is_immutable эталона возвращает bool).
///
/// Вход: `buffer`. Выход: признак бита immutable.
/// Зависимости: [`bit_field_of`]. Побочные эффекты: нет.
///
/// # Safety
/// Объект обязан быть валидным JSArrayBuffer; требование безопасности.
pub unsafe fn is_immutable_of(buffer: Tagged<JSArrayBuffer>) -> bool {
    // SAFETY: контракт функции — валидный JSArrayBuffer.
    unsafe {
        IsImmutableBit::decode(bit_field_of(buffer)).value()
    }
}

/// Записывает флаг immutable через ImmutableFlag-значение.
///
/// Вход: `buffer`; `value`. Выход: нет.
/// Зависимости: [`bit_field_of`], [`set_bit_field`]. Побочные эффекты: записывает флаги.
///
/// # Safety
/// Объект обязан быть валидным изменяемым JSArrayBuffer; требование безопасности.
pub unsafe fn set_is_immutable(buffer: Tagged<JSArrayBuffer>, value: ImmutableFlag) {
    // SAFETY: контракт функции — валидный изменяемый JSArrayBuffer.
    unsafe {
        set_bit_field(buffer, IsImmutableBit::update(bit_field_of(buffer), value));
    }
}

#[cfg(test)]
mod tests {
    use super::super::js_array_buffer::*;
    use super::super::tagged::{JSArrayBuffer, JSArrayBufferView, JSDataView, JSTypedArray, MaybeObject, Object, Tagged};
    use super::super::tagged_field::{NoWriteBarrier, RecordingBarrier, WriteBarrierMode};

    /// Буферы JSArrayBuffer (72), View (56), TypedArray (80), DataView (64).
    #[repr(align(8))]
    struct Buffer72([u8; 72]);
    #[repr(align(8))]
    struct Buffer56([u8; 56]);
    #[repr(align(8))]
    struct Buffer80([u8; 80]);
    #[repr(align(8))]
    struct Buffer64([u8; 64]);

    /// Проверяет поля JSArrayBuffer и флаги.
    #[test]
    fn js_array_buffer_fields() {
        assert_eq!(K_JAB_VIEWS_OR_DETACH_KEY_OFFSET, 24);
        assert_eq!(K_JAB_RAW_BYTE_LENGTH_OFFSET, 32);
        assert_eq!(K_JAB_RAW_MAX_BYTE_LENGTH_OFFSET, 40);
        assert_eq!(K_JAB_BACKING_STORE_OFFSET, 48);
        assert_eq!(K_JAB_EXTENSION_OFFSET, 56);
        assert_eq!(K_JAB_BIT_FIELD_OFFSET, 64);
        assert_eq!(K_JAB_PADDING_OFFSET, 68);
        assert_eq!(K_JS_ARRAY_BUFFER_HEADER_SIZE, 72);
        assert_eq!(K_FLAG_COUNT, 6);
        assert_eq!(K_NO_VIEW, 0);
        assert_eq!(K_MANY_VIEWS, 1);
        let mut buf = Buffer72([0u8; 72]);
        let base = std::ptr::addr_of_mut!(buf.0) as usize;
        let buffer = Tagged::<JSArrayBuffer>::from_heap_address(base);
        let mut barrier = RecordingBarrier::default();
        // SAFETY: объект внутри валидного выровненного буфера.
        unsafe {
            let views = Tagged::<MaybeObject>::from_raw(0x4001);
            set_views_or_detach_key(buffer, views, WriteBarrierMode::UpdateWriteBarrier, &mut barrier);
            assert_eq!(barrier.calls, 1);
            assert_eq!(views_or_detach_key_of(buffer), views);
            set_byte_length(buffer, 4096);
            assert_eq!(byte_length_of(buffer), 4096);
            set_max_byte_length(buffer, 8192);
            assert_eq!(max_byte_length_of(buffer), 8192);
            set_backing_store_word(buffer, 0x5000_0000);
            assert_eq!(backing_store_word(buffer), 0x5000_0000);
            set_extension_word(buffer, 0x6000_0000);
            assert_eq!(extension_word(buffer), 0x6000_0000);
            set_padding(buffer, 0x7777);
            assert_eq!(padding_of(buffer), 0x7777);
            assert!(!is_external_of(buffer));
            assert!(!is_detachable_of(buffer));
            assert!(!was_detached_of(buffer));
            assert_eq!(is_shared_of(buffer), SharedFlag::NotShared);
            assert_eq!(is_resizable_by_js_of(buffer), ResizableFlag::NotResizable);
            assert!(!is_immutable_of(buffer));
            set_is_external(buffer, true);
            set_is_detachable(buffer, true);
            set_was_detached(buffer, true);
            set_is_shared(buffer, SharedFlag::Shared);
            set_is_resizable_by_js(buffer, ResizableFlag::Resizable);
            set_is_immutable(buffer, ImmutableFlag::Immutable);
            assert_eq!(bit_field_of(buffer), 0b111111);
            assert!(is_external_of(buffer));
            assert!(is_detachable_of(buffer));
            assert!(was_detached_of(buffer));
            assert_eq!(is_shared_of(buffer), SharedFlag::Shared);
            assert_eq!(is_resizable_by_js_of(buffer), ResizableFlag::Resizable);
            assert!(is_immutable_of(buffer));
            set_bit_field(buffer, 0);
            assert!(!was_detached_of(buffer));
        }
    }

    /// Проверяет JSArrayBufferView, JSTypedArray и JSDataView.
    #[test]
    fn js_array_buffer_view_and_typed_array() {
        assert_eq!(K_JABV_BUFFER_OFFSET, 24);
        assert_eq!(K_JABV_BIT_FIELD_OFFSET, 32);
        assert_eq!(K_JABV_PADDING_OFFSET, 36);
        assert_eq!(K_JABV_RAW_BYTE_OFFSET_OFFSET, 40);
        assert_eq!(K_JABV_RAW_BYTE_LENGTH_OFFSET, 48);
        assert_eq!(K_JS_ARRAY_BUFFER_VIEW_HEADER_SIZE, 56);
        assert_eq!(K_JTA_RAW_LENGTH_OFFSET, 56);
        assert_eq!(K_JTA_EXTERNAL_POINTER_OFFSET, 64);
        assert_eq!(K_JTA_BASE_POINTER_OFFSET, 72);
        assert_eq!(K_JS_TYPED_ARRAY_HEADER_SIZE, 80);
        assert_eq!(K_JDV_DATA_POINTER_OFFSET, 56);
        assert_eq!(K_JS_DATA_VIEW_HEADER_SIZE, 64);
        let mut view_buf = Buffer56([0u8; 56]);
        let mut typed_buf = Buffer80([0u8; 80]);
        let mut data_buf = Buffer64([0u8; 64]);
        let view_base = std::ptr::addr_of_mut!(view_buf.0) as usize;
        let typed_base = std::ptr::addr_of_mut!(typed_buf.0) as usize;
        let data_base = std::ptr::addr_of_mut!(data_buf.0) as usize;
        let view = Tagged::<JSArrayBufferView>::from_heap_address(view_base);
        let typed = Tagged::<JSTypedArray>::from_heap_address(typed_base);
        let data_view = Tagged::<JSDataView>::from_heap_address(data_base);
        let buffer = Tagged::<JSArrayBuffer>::from_raw(0x4003);
        let mut barrier = RecordingBarrier::default();
        // SAFETY: объекты внутри валидных выровненных буферов.
        unsafe {
            set_buffer_of_view(view, buffer, WriteBarrierMode::UpdateWriteBarrier, &mut barrier);
            assert_eq!(barrier.calls, 1);
            assert_eq!(buffer_of_view(view), buffer);
            set_byte_offset(view, 16);
            assert_eq!(byte_offset_of(view), 16);
            set_byte_length_of_view(view, 128);
            assert_eq!(byte_length_of_view(view), 128);
            set_padding_of_view(view, 0x1234);
            assert_eq!(padding_of_view(view), 0x1234);
            assert!(!is_length_tracking_of(view));
            assert!(!is_backed_by_rab_of(view));
            assert!(!is_variable_length_of(view));
            set_is_length_tracking(view, true);
            assert!(is_length_tracking_of(view));
            assert!(is_variable_length_of(view));
            set_is_backed_by_rab(view, true);
            assert!(is_backed_by_rab_of(view));
            set_view_bit_field(view, 0);
            assert!(!is_variable_length_of(view));
            set_length_of_typed_array(typed, 64);
            assert_eq!(length_of_typed_array(typed), 64);
            set_external_pointer_word(typed, 0x7000_0000);
            assert_eq!(external_pointer_word(typed), 0x7000_0000);
            let base_pointer = Tagged::<Object>::from_raw(0x4005);
            set_base_pointer(typed, base_pointer, WriteBarrierMode::SkipWriteBarrier, &mut NoWriteBarrier);
            assert_eq!(base_pointer_of(typed), base_pointer);
            assert!(is_on_heap_of(typed));
            set_base_pointer(typed, Tagged::<Object>::from_raw(0), WriteBarrierMode::SkipWriteBarrier, &mut NoWriteBarrier);
            assert!(!is_on_heap_of(typed));
            set_data_pointer_word(data_view, 0x8000_0000);
            assert_eq!(data_pointer_word(data_view), 0x8000_0000);
        }
    }
}
