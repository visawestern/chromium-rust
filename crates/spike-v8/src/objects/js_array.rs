//! Порт `JSArray`, `TemplateLiteralObject`, `JSArrayIterator` и
//! `JSCollectionIterator` из `objects/js-array.h`, `js-array.tq`,
//! `js-array-inl.h` и `js-collection-iterator.tq` эталона R0.
//!
//! JSArray поверх JSObject (24): length Number @24 plain/relaxed
//! чтение, relaxed запись с барьером и Smi-перегрузка без барьера
//! (acquire/release семантика оригинала запрещена deleted overloads).
//! Заголовок 32. TemplateLiteralObject продолжает JSArray: raw
//! JSArray @32, function_literal_id Smi @40, slot_id Smi @48;
//! размер 56. JSArrayIterator поверх JSObject: iterated_object
//! JSReceiver @24, next_index Number @32, kind SmiTagged<IterationKind>
//! @40 (Keys 0, Values 1, Entries 2 из Torque enum u31); размер 48.
//! JSCollectionIterator: table Object @24, index Object @32; размер 40.
//! SetLength/DefineOwnProperty/итерация next — слои исполнения.


use super::smi::from_int;
use super::tagged::{
    HeapObject, JSArray, JSArrayIterator, JSCollectionIterator, JSReceiver, Number, Object, Smi, Tagged,
    TemplateLiteralObject, K_HEAP_OBJECT_TAG,
};
use super::tagged_field::{WriteBarrierHook, WriteBarrierMode};
use super::tagged_member::TaggedMember;

/// Смещение length_ в JSArray.
pub const K_JS_ARRAY_LENGTH_OFFSET: usize = 24;
/// Размер заголовка JSArray (sizeof в эталоне).
pub const K_JS_ARRAY_HEADER_SIZE: usize = 32;
/// Смещение raw_ в TemplateLiteralObject.
pub const K_TLO_RAW_OFFSET: usize = 32;
/// Смещение function_literal_id_ в TemplateLiteralObject.
pub const K_TLO_FUNCTION_LITERAL_ID_OFFSET: usize = 40;
/// Смещение slot_id_ в TemplateLiteralObject.
pub const K_TLO_SLOT_ID_OFFSET: usize = 48;
/// Размер объекта TemplateLiteralObject.
pub const K_TEMPLATE_LITERAL_OBJECT_SIZE: usize = 56;
/// Смещение iterated_object_ в JSArrayIterator.
pub const K_JAI_ITERATED_OBJECT_OFFSET: usize = 24;
/// Смещение next_index_ в JSArrayIterator.
pub const K_JAI_NEXT_INDEX_OFFSET: usize = 32;
/// Смещение kind_ в JSArrayIterator.
pub const K_JAI_KIND_OFFSET: usize = 40;
/// Размер объекта JSArrayIterator.
pub const K_JS_ARRAY_ITERATOR_SIZE: usize = 48;
/// Смещение table_ в JSCollectionIterator.
pub const K_JCI_TABLE_OFFSET: usize = 24;
/// Смещение index_ в JSCollectionIterator.
pub const K_JCI_INDEX_OFFSET: usize = 32;
/// Размер объекта JSCollectionIterator.
pub const K_JS_COLLECTION_ITERATOR_SIZE: usize = 40;
/// Число предвыделяемых элементов пустого массива (kPreallocatedArrayElements).
pub const K_PREALLOCATED_ARRAY_ELEMENTS: i32 = 4;
/// Индекс дескриптора length (kLengthDescriptorIndex в эталоне).
pub const K_LENGTH_DESCRIPTOR_INDEX: i32 = 0;
/// Максимум копируемых элементов builtin-ами (kMaxCopyElements в эталоне).
pub const K_MAX_COPY_ELEMENTS: i32 = 100;
/// Максимум inline insertion sort длины (kMaxInlineSortLength в эталоне).
pub const K_MAX_INLINE_SORT_LENGTH: i32 = 16;
/// Максимальная длина JSArray (kMaxArrayLength = kMaxUInt32).
pub const K_MAX_ARRAY_LENGTH: u32 = u32::MAX;
/// Максимальный индекс JSArray (kMaxArrayIndex = kMaxUInt32 − 1).
pub const K_MAX_ARRAY_INDEX: u32 = u32::MAX - 1;
/// Максимум быстрой длины массива (kMaxFastArrayLength без lower-limits).
pub const K_MAX_FAST_ARRAY_LENGTH: u32 = 32 * 1024 * 1024;
/// Минимум стека Array.prototype.join (kMinJoinStackSize в эталоне).
pub const K_MIN_JOIN_STACK_SIZE: u32 = 2;

/// Вид итерации массива (extern enum IterationKind Torque эталона).
#[repr(i32)]
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum IterationKind {
    /// Только ключи.
    Keys = 0,
    /// Только значения.
    Values = 1,
    /// Пары ключ-значение.
    Entries = 2,
}

impl IterationKind {
    /// Числовое значение вида.
    pub const fn value(self) -> i32 {
        self as i32
    }

    /// Преобразует сырое значение; недопустимые паникуют.
    ///
    /// Вход: `bits`. Выход: вид итерации. Зависимости: нет. Побочные эффекты: паника вне 0..=2.
    pub const fn from_bits(bits: i32) -> Self {
        match bits {
            0 => IterationKind::Keys,
            1 => IterationKind::Values,
            2 => IterationKind::Entries,
            _ => panic!("недопустимый IterationKind из поля итератора"),
        }
    }
}

/// Адрес объекта без тега по тегированному значению.
///
/// Вход: `ptr`. Выход: адрес в куче. Зависимости: нет. Побочные эффекты: нет.
const fn untagged(ptr: usize) -> usize {
    ptr.wrapping_sub(K_HEAP_OBJECT_TAG)
}

/// Ссылка на TaggedMember-слот по адресу объекта и смещению.
///
/// Вход: `address`; `offset`. Выход: ссылка на член поля.
/// Зависимости: нет. Побочные эффекты: нет.
///
/// # Safety
/// Смещение обязано указывать на валидный слот; требование безопасности.
unsafe fn member_at<'a, T>(address: usize, offset: usize) -> &'a TaggedMember<T> {
    // SAFETY: контракт помощника — валидный слот объекта по смещению.
    unsafe {
        &*((address + offset) as *const TaggedMember<T>)
    }
}

macro_rules! ja_slot {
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

ja_slot!(raw_of, set_raw, TemplateLiteralObject, JSArray, K_TLO_RAW_OFFSET);
ja_slot!(iterated_object_of, set_iterated_object, JSArrayIterator, JSReceiver, K_JAI_ITERATED_OBJECT_OFFSET);
ja_slot!(next_index_of, set_next_index, JSArrayIterator, Number, K_JAI_NEXT_INDEX_OFFSET);
ja_slot!(table_of, set_table, JSCollectionIterator, Object, K_JCI_TABLE_OFFSET);
ja_slot!(index_of, set_index, JSCollectionIterator, Object, K_JCI_INDEX_OFFSET);

/// Читает length_ обычной загрузкой (length() эталона).
///
/// Вход: `array`. Выход: длина Number объединением.
/// Зависимости: [`member_at`]. Побочные эффекты: нет.
///
/// # Safety
/// Объект обязан быть валидным JSArray; требование безопасности.
pub unsafe fn length_of(array: Tagged<JSArray>) -> Tagged<Number> {
    // SAFETY: контракт функции — валидный JSArray.
    unsafe {
        member_at::<Number>(untagged(array.ptr()), K_JS_ARRAY_LENGTH_OFFSET).load()
    }
}

/// Читает length_ с relaxed (length(RelaxedLoadTag) эталона).
///
/// Вход: `array`. Выход: длина Number объединением.
/// Зависимости: [`member_at`]. Побочные эффекты: нет.
///
/// # Safety
/// Объект обязан быть валидным JSArray; требование безопасности.
pub unsafe fn length_relaxed_of(array: Tagged<JSArray>) -> Tagged<Number> {
    // SAFETY: контракт функции — валидный JSArray.
    unsafe {
        member_at::<Number>(untagged(array.ptr()), K_JS_ARRAY_LENGTH_OFFSET).relaxed_load()
    }
}

/// Записывает length_ relaxed-записью с барьером
/// (set_length эталона; acquire/release overloads оригинала deleted).
///
/// Вход: `array`; `value`; `mode`; `barrier`. Выход: нет.
/// Зависимости: [`member_at`]. Побочные эффекты: записывает слот и вызывает барьер.
///
/// # Safety
/// Объект обязан быть валидным JSArray; требование безопасности.
pub unsafe fn set_length<B: WriteBarrierHook>(
    array: Tagged<JSArray>,
    value: Tagged<Number>,
    mode: WriteBarrierMode,
    barrier: &mut B,
) {
    // SAFETY: контракт функции — валидный JSArray.
    unsafe {
        member_at::<Number>(untagged(array.ptr()), K_JS_ARRAY_LENGTH_OFFSET)
            .relaxed_store_with_barrier(array.unchecked_cast::<HeapObject>(), value, mode, barrier);
    }
}

/// Записывает length_ Smi-значением без барьера
/// (set_length(Tagged<Smi>) эталона со SKIP_WRITE_BARRIER).
///
/// Вход: `array`; `value`. Выход: нет.
/// Зависимости: [`member_at`]. Побочные эффекты: записывает слот.
///
/// # Safety
/// Объект обязан быть валидным изменяемым JSArray; требование безопасности.
pub unsafe fn set_length_smi(array: Tagged<JSArray>, value: Tagged<Smi>) {
    // SAFETY: контракт функции — валидный изменяемый JSArray.
    unsafe {
        member_at::<Number>(untagged(array.ptr()), K_JS_ARRAY_LENGTH_OFFSET)
            .relaxed_store_no_write_barrier(value.unchecked_cast::<Number>());
    }
}

/// Пуст ли массив: length равен Smi-нулю по значению Number
/// (Torque IsEmpty эталона сравнивает Number с 0; здесь Smi-форма).
///
/// Вход: `array`. Выход: признак пустого массива.
/// Зависимости: [`length_of`]. Побочные эффекты: нет.
///
/// # Safety
/// Объект обязан быть валидным JSArray; требование безопасности.
pub unsafe fn is_empty_of(array: Tagged<JSArray>) -> bool {
    // SAFETY: контракт функции — валидный JSArray.
    unsafe {
        length_of(array).ptr() == from_int(0).ptr()
    }
}

/// Нормализует ли новая длина массив: больше kMaxFastArrayLength
/// (SetLengthWouldNormalize эталона без heap-инварианта).
///
/// Вход: `new_length`. Выход: признак нормализации.
/// Зависимости: нет. Побочные эффекты: нет.
pub const fn set_length_would_normalize_of(new_length: u32) -> bool {
    new_length > K_MAX_FAST_ARRAY_LENGTH
}

/// Валиден ли индекс массива: меньше kMaxArrayLength (2^32−1 допустим как индекс? нет: max index = max−1).
///
/// Вход: `index`. Выход: признак валидности.
/// Зависимости: нет. Побочные эффекты: нет.
pub const fn is_valid_array_index_of(index: u32) -> bool {
    index <= K_MAX_ARRAY_INDEX
}

/// Читает Smi-поле по смещению.
///
/// Вход: `address`; `offset`. Выход: значение Smi.
/// Зависимости: [`member_at`]. Побочные эффекты: нет.
///
/// # Safety
/// Смещение обязано указывать на валидный Smi-слот; требование безопасности.
unsafe fn smi_at(address: usize, offset: usize) -> i32 {
    // SAFETY: контракт помощника — валидный Smi-слот.
    unsafe {
        member_at::<Smi>(address, offset).load().value()
    }
}

/// Записывает Smi-поле без барьера.
///
/// Вход: `address`; `offset`; `value`. Выход: нет.
/// Зависимости: [`member_at`]. Побочные эффекты: записывает слот.
///
/// # Safety
/// Смещение обязано указывать на валидный изменяемый Smi-слот; требование безопасности.
unsafe fn set_smi_at(address: usize, offset: usize, value: i32) {
    // SAFETY: контракт помощника — валидный изменяемый Smi-слот.
    unsafe {
        member_at::<Smi>(address, offset).store_no_write_barrier(from_int(value));
    }
}

/// Читает function_literal_id_ как Smi int.
///
/// Вход: `template`. Выход: id литерала функции.
/// Зависимости: [`smi_at`]. Побочные эффекты: нет.
///
/// # Safety
/// Объект обязан быть валидным TemplateLiteralObject; требование безопасности.
pub unsafe fn function_literal_id_of(template: Tagged<TemplateLiteralObject>) -> i32 {
    // SAFETY: контракт функции — валидный TemplateLiteralObject.
    unsafe {
        smi_at(untagged(template.ptr()), K_TLO_FUNCTION_LITERAL_ID_OFFSET)
    }
}

/// Записывает function_literal_id_ без барьера.
///
/// Вход: `template`; `value`. Выход: нет.
/// Зависимости: [`set_smi_at`]. Побочные эффекты: записывает слот.
///
/// # Safety
/// Объект обязан быть валидным изменяемым TemplateLiteralObject; требование безопасности.
pub unsafe fn set_function_literal_id(template: Tagged<TemplateLiteralObject>, value: i32) {
    // SAFETY: контракт функции — валидный изменяемый TemplateLiteralObject.
    unsafe {
        set_smi_at(untagged(template.ptr()), K_TLO_FUNCTION_LITERAL_ID_OFFSET, value);
    }
}

/// Читает slot_id_ как Smi int.
///
/// Вход: `template`. Выход: id слота.
/// Зависимости: [`smi_at`]. Побочные эффекты: нет.
///
/// # Safety
/// Объект обязан быть валидным TemplateLiteralObject; требование безопасности.
pub unsafe fn slot_id_of(template: Tagged<TemplateLiteralObject>) -> i32 {
    // SAFETY: контракт функции — валидный TemplateLiteralObject.
    unsafe {
        smi_at(untagged(template.ptr()), K_TLO_SLOT_ID_OFFSET)
    }
}

/// Записывает slot_id_ без барьера.
///
/// Вход: `template`; `value`. Выход: нет.
/// Зависимости: [`set_smi_at`]. Побочные эффекты: записывает слот.
///
/// # Safety
/// Объект обязан быть валидным изменяемым TemplateLiteralObject; требование безопасности.
pub unsafe fn set_slot_id(template: Tagged<TemplateLiteralObject>, value: i32) {
    // SAFETY: контракт функции — валидный изменяемый TemplateLiteralObject.
    unsafe {
        set_smi_at(untagged(template.ptr()), K_TLO_SLOT_ID_OFFSET, value);
    }
}

/// Читает raw_kind_ как Smi int.
///
/// Вход: `iterator`. Выход: сырое значение вида.
/// Зависимости: [`smi_at`]. Побочные эффекты: нет.
///
/// # Safety
/// Объект обязан быть валидным JSArrayIterator; требование безопасности.
pub unsafe fn raw_kind_of(iterator: Tagged<JSArrayIterator>) -> i32 {
    // SAFETY: контракт функции — валидный JSArrayIterator.
    unsafe {
        smi_at(untagged(iterator.ptr()), K_JAI_KIND_OFFSET)
    }
}

/// Записывает raw_kind_ без барьера.
///
/// Вход: `iterator`; `value`. Выход: нет.
/// Зависимости: [`set_smi_at`]. Побочные эффекты: записывает слот.
///
/// # Safety
/// Объект обязан быть валидным изменяемым JSArrayIterator; требование безопасности.
pub unsafe fn set_raw_kind(iterator: Tagged<JSArrayIterator>, value: i32) {
    // SAFETY: контракт функции — валидный изменяемый JSArrayIterator.
    unsafe {
        set_smi_at(untagged(iterator.ptr()), K_JAI_KIND_OFFSET, value);
    }
}

/// Вид итерации из raw_kind (kind() эталона с преобразованием).
///
/// Вход: `iterator`. Выход: IterationKind.
/// Зависимости: [`raw_kind_of`]. Побочные эффекты: паника при недопустимом значении.
///
/// # Safety
/// Объект обязан быть валидным JSArrayIterator; требование безопасности.
pub unsafe fn kind_of(iterator: Tagged<JSArrayIterator>) -> IterationKind {
    // SAFETY: контракт функции — валидный JSArrayIterator.
    unsafe {
        IterationKind::from_bits(raw_kind_of(iterator))
    }
}

/// Записывает вид итерации через raw_kind (set_kind эталона).
///
/// Вход: `iterator`; `kind`. Выход: нет.
/// Зависимости: [`set_raw_kind`]. Побочные эффекты: записывает слот.
///
/// # Safety
/// Объект обязан быть валидным изменяемым JSArrayIterator; требование безопасности.
pub unsafe fn set_kind(iterator: Tagged<JSArrayIterator>, kind: IterationKind) {
    // SAFETY: контракт функции — валидный изменяемый JSArrayIterator.
    unsafe {
        set_raw_kind(iterator, kind.value());
    }
}

#[cfg(test)]
mod tests {
    use super::super::js_array::*;
    use super::super::smi::from_int;
    use super::super::tagged::{
        JSArray, JSArrayIterator, JSCollectionIterator, JSReceiver, Number, Object, Smi, Tagged, TemplateLiteralObject,
    };
    use super::super::tagged_field::{NoWriteBarrier, RecordingBarrier, WriteBarrierMode};

    /// Буферы JSArray (32), TemplateLiteralObject (56), JSArrayIterator (48), JSCollectionIterator (40).
    #[repr(align(8))]
    struct ArrayBuffer([u8; 32]);
    #[repr(align(8))]
    struct TemplateBuffer([u8; 56]);
    #[repr(align(8))]
    struct IteratorBuffer([u8; 48]);
    #[repr(align(8))]
    struct CollectionBuffer([u8; 40]);

    /// Проверяет JSArray length и константы лимитов.
    #[test]
    fn js_array_length_and_limits() {
        assert_eq!(K_JS_ARRAY_LENGTH_OFFSET, 24);
        assert_eq!(K_JS_ARRAY_HEADER_SIZE, 32);
        assert_eq!(K_PREALLOCATED_ARRAY_ELEMENTS, 4);
        assert_eq!(K_LENGTH_DESCRIPTOR_INDEX, 0);
        assert_eq!(K_MAX_COPY_ELEMENTS, 100);
        assert_eq!(K_MAX_INLINE_SORT_LENGTH, 16);
        assert_eq!(K_MAX_ARRAY_LENGTH, u32::MAX);
        assert_eq!(K_MAX_ARRAY_INDEX, u32::MAX - 1);
        assert_eq!(K_MAX_FAST_ARRAY_LENGTH, 32 * 1024 * 1024);
        assert_eq!(K_MIN_JOIN_STACK_SIZE, 2);
        let mut buf = ArrayBuffer([0u8; 32]);
        let array = Tagged::<JSArray>::from_heap_address(std::ptr::addr_of_mut!(buf.0) as usize);
        let mut barrier = RecordingBarrier::default();
        // SAFETY: объект внутри валидного выровненного буфера.
        unsafe {
            let length = Tagged::<Number>::from_raw(from_int(7).ptr());
            set_length(array, length, WriteBarrierMode::UpdateWriteBarrier, &mut barrier);
            assert_eq!(barrier.calls, 1);
            assert_eq!(length_of(array), length);
            assert_eq!(length_relaxed_of(array), length);
            set_length_smi(array, from_int(3));
            assert_eq!(length_of(array).ptr(), from_int(3).ptr());
            assert!(!is_empty_of(array));
            set_length_smi(array, from_int(0));
            assert!(is_empty_of(array));
            assert!(!set_length_would_normalize_of(100));
            assert!(set_length_would_normalize_of(K_MAX_FAST_ARRAY_LENGTH + 1));
            assert!(is_valid_array_index_of(0));
            assert!(is_valid_array_index_of(K_MAX_ARRAY_INDEX));
            assert!(!is_valid_array_index_of(K_MAX_ARRAY_LENGTH));
        }
    }

    /// Проверяет TemplateLiteralObject.
    #[test]
    fn template_literal_object_fields() {
        assert_eq!(K_TLO_RAW_OFFSET, 32);
        assert_eq!(K_TLO_FUNCTION_LITERAL_ID_OFFSET, 40);
        assert_eq!(K_TLO_SLOT_ID_OFFSET, 48);
        assert_eq!(K_TEMPLATE_LITERAL_OBJECT_SIZE, 56);
        let mut buf = TemplateBuffer([0u8; 56]);
        let template = Tagged::<TemplateLiteralObject>::from_heap_address(std::ptr::addr_of_mut!(buf.0) as usize);
        let raw_array = Tagged::<JSArray>::from_raw(0x4101);
        let mut barrier = RecordingBarrier::default();
        // SAFETY: объект внутри валидного выровненного буфера.
        unsafe {
            set_raw(template, raw_array, WriteBarrierMode::UpdateWriteBarrier, &mut barrier);
            assert_eq!(barrier.calls, 1);
            assert_eq!(raw_of(template), raw_array);
            set_function_literal_id(template, 42);
            assert_eq!(function_literal_id_of(template), 42);
            set_slot_id(template, 7);
            assert_eq!(slot_id_of(template), 7);
            // length наследует слот базы JSArray @24.
            set_length(template.unchecked_cast::<JSArray>(), Tagged::<Number>::from_raw(from_int(2).ptr()), WriteBarrierMode::SkipWriteBarrier, &mut NoWriteBarrier);
            assert_eq!(length_of(template.unchecked_cast::<JSArray>()).ptr(), from_int(2).ptr());
        }
    }

    /// Проверяет JSArrayIterator и IterationKind.
    #[test]
    fn js_array_iterator_fields() {
        assert_eq!(K_JAI_ITERATED_OBJECT_OFFSET, 24);
        assert_eq!(K_JAI_NEXT_INDEX_OFFSET, 32);
        assert_eq!(K_JAI_KIND_OFFSET, 40);
        assert_eq!(K_JS_ARRAY_ITERATOR_SIZE, 48);
        assert_eq!(IterationKind::Keys.value(), 0);
        assert_eq!(IterationKind::Values.value(), 1);
        assert_eq!(IterationKind::Entries.value(), 2);
        let mut buf = IteratorBuffer([0u8; 48]);
        let iterator = Tagged::<JSArrayIterator>::from_heap_address(std::ptr::addr_of_mut!(buf.0) as usize);
        let mut barrier = RecordingBarrier::default();
        // SAFETY: объект внутри валидного выровненного буфера.
        unsafe {
            let iterated = Tagged::<JSReceiver>::from_raw(0x4201);
            set_iterated_object(iterator, iterated, WriteBarrierMode::UpdateWriteBarrier, &mut barrier);
            assert_eq!(barrier.calls, 1);
            assert_eq!(iterated_object_of(iterator), iterated);
            let next = Tagged::<Number>::from_raw(from_int(5).ptr());
            set_next_index(iterator, next, WriteBarrierMode::SkipWriteBarrier, &mut NoWriteBarrier);
            assert_eq!(next_index_of(iterator), next);
            set_kind(iterator, IterationKind::Entries);
            assert_eq!(kind_of(iterator), IterationKind::Entries);
            assert_eq!(raw_kind_of(iterator), 2);
            set_raw_kind(iterator, 0);
            assert_eq!(kind_of(iterator), IterationKind::Keys);
        }
    }

    /// Проверяет JSCollectionIterator.
    #[test]
    fn js_collection_iterator_fields() {
        assert_eq!(K_JCI_TABLE_OFFSET, 24);
        assert_eq!(K_JCI_INDEX_OFFSET, 32);
        assert_eq!(K_JS_COLLECTION_ITERATOR_SIZE, 40);
        let mut buf = CollectionBuffer([0u8; 40]);
        let iterator = Tagged::<JSCollectionIterator>::from_heap_address(std::ptr::addr_of_mut!(buf.0) as usize);
        let mut barrier = RecordingBarrier::default();
        // SAFETY: объект внутри валидного выровненного буфера.
        unsafe {
            let table = Tagged::<Object>::from_raw(0x4301);
            set_table(iterator, table, WriteBarrierMode::UpdateWriteBarrier, &mut barrier);
            assert_eq!(barrier.calls, 1);
            assert_eq!(table_of(iterator), table);
            let index = Tagged::<Object>::from_raw(from_int(3).ptr());
            set_index(iterator, index, WriteBarrierMode::SkipWriteBarrier, &mut NoWriteBarrier);
            assert_eq!(index_of(iterator), index);
            let _smi: Tagged<Smi> = Tagged::from_raw(0);
        }
    }

    /// Проверяет панику IterationKind вне диапазона.
    #[test]
    #[should_panic]
    fn iteration_kind_from_bits_out_of_range_panics() {
        let _ = IterationKind::from_bits(3);
    }
}
