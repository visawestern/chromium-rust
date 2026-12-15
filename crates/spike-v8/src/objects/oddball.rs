//! Порт `Oddball` из `v8/src/objects/oddball.h` и `oddball-inl.h` эталона
//! R0 для 64-битной цели, плюс kind-предикаты из `oddball-inl.h`.
//!
//! Соответствие имён: поля → аксессоры [`to_number_raw`]/[`set_to_number_raw`]/
//! [`set_to_number_raw_as_bits`], [`to_string`]/[`set_to_string`],
//! [`to_number`]/[`set_to_number`], [`type_of`]/[`set_type_of`],
//! [`kind`]/[`set_kind`]; константы kind → `K_FALSE_KIND` и др.;
//! `IsBoolean` → [`is_boolean`], `Boolean::ToBool` → [`to_bool`].
//! Раскладка: to_number_raw (UnalignedDouble) @8, to_string @16,
//! to_number @24, type_of @32, kind (TaggedMember<Smi>) @40, размер 48
//! (kOddballKindOffset = 4*8+8). Instance type всех oddball один и
//! зафиксирован в заголовке (V8_IT_FIXED_VALUE(0x83)) — [`is_oddball`]
//! проверяет его без генератора. Индивидуальные IsNull/IsUndefined в
//! эталоне сравнивают с корнями кучи (слой roots); здесь эквивалент по
//! уникальным kind-значениям (kind 3 только у null, 4 только у
//! undefined), что честно отмечено в именах через kind-предикаты.
//! Hole-предикаты против корней — слой roots, не переносится здесь.

use super::heap_object::map_word_relaxed;
use super::map::instance_type;
use super::smi::from_int;
use super::tagged::{Boolean, HeapObject, Number, Object, Oddball, Smi, String, Tagged, K_HEAP_OBJECT_TAG};
use super::tagged_field::{WriteBarrierHook, WriteBarrierMode};
use super::tagged_member::TaggedMember;

/// Смещение to_number_raw в Oddball.
pub const K_ODDBALL_TO_NUMBER_RAW_OFFSET: usize = 8;
/// Смещение to_string в Oddball.
pub const K_ODDBALL_TO_STRING_OFFSET: usize = 16;
/// Смещение to_number в Oddball.
pub const K_ODDBALL_TO_NUMBER_OFFSET: usize = 24;
/// Смещение type_of в Oddball.
pub const K_ODDBALL_TYPE_OF_OFFSET: usize = 32;
/// Смещение kind в Oddball (kOddballKindOffset эталона).
pub const K_ODDBALL_KIND_OFFSET: usize = 40;
/// Размер объекта Oddball в байтах.
pub const K_ODDBALL_SIZE: usize = 48;
/// Фиксированный instance type всех oddball (V8_IT_FIXED_VALUE(0x83)).
pub const K_ODDBALL_TYPE: u16 = 0x83;
/// Kind ложного булева значения.
pub const K_FALSE_KIND: u8 = 0;
/// Kind истинного булева значения.
pub const K_TRUE_KIND: u8 = 1;
/// Маска не-булевых kind (все биты кроме бита 0).
pub const K_NOT_BOOLEAN_MASK: u8 = !1;
/// Kind null.
pub const K_NULL_KIND: u8 = 3;
/// Kind undefined.
pub const K_UNDEFINED_KIND: u8 = 4;

/// Адрес объекта без тега.
///
/// Вход: `oddball`. Выход: адрес в куче. Зависимости: нет. Побочные эффекты: нет.
const fn oddball_address(oddball: Tagged<Oddball>) -> usize {
    oddball.ptr().wrapping_sub(K_HEAP_OBJECT_TAG)
}

/// Ссылка на TaggedMember-поле oddball по смещению.
///
/// Вход: `oddball`; `offset`. Выход: ссылка на член поля.
/// Зависимости: [`oddball_address`]. Побочные эффекты: нет.
///
/// # Safety
/// Смещение обязано указывать на валидное поле Oddball; требование безопасности.
unsafe fn member_at<'a, T>(oddball: Tagged<Oddball>, offset: usize) -> &'a TaggedMember<T> {
    // SAFETY: контракт помощника — валидное поле Oddball по смещению.
    unsafe {
        &*((oddball_address(oddball) + offset) as *const TaggedMember<T>)
    }
}

/// Читает кэшированное числовое значение double (to_number_raw в эталоне).
///
/// Вход: `oddball`. Выход: значение double.
/// Зависимости: нет. Побочные эффекты: нет.
///
/// # Safety
/// Объект обязан быть валидным Oddball; требование безопасности.
pub unsafe fn to_number_raw(oddball: Tagged<Oddball>) -> f64 {
    // SAFETY: контракт функции — валидный oddball, поле на 8 байтов внутри.
    unsafe {
        crate::base::memory::read_unaligned_value_at::<f64>(
            (oddball_address(oddball) + K_ODDBALL_TO_NUMBER_RAW_OFFSET) as *const u8,
        )
    }
}

/// Записывает кэшированное числовое значение double.
///
/// Вход: `oddball`; `value`. Выход: нет.
/// Зависимости: нет. Побочные эффекты: записывает 8 байтов поля.
///
/// # Safety
/// Объект обязан быть валидным изменяемым Oddball; требование безопасности.
pub unsafe fn set_to_number_raw(oddball: Tagged<Oddball>, value: f64) {
    // SAFETY: контракт функции — валидный изменяемый oddball.
    unsafe {
        crate::base::memory::write_unaligned_value_at::<f64>(
            (oddball_address(oddball) + K_ODDBALL_TO_NUMBER_RAW_OFFSET) as *mut u8,
            value,
        );
    }
}

/// Записывает биты кэшированного числового значения.
///
/// Вход: `oddball`; `bits`. Выход: нет.
/// Зависимости: нет. Побочные эффекты: записывает 8 байтов поля.
///
/// # Safety
/// Объект обязан быть валидным изменяемым Oddball; требование безопасности.
pub unsafe fn set_to_number_raw_as_bits(oddball: Tagged<Oddball>, bits: u64) {
    // SAFETY: контракт функции — валидный изменяемый oddball.
    unsafe {
        crate::base::memory::write_unaligned_value_at::<u64>(
            (oddball_address(oddball) + K_ODDBALL_TO_NUMBER_RAW_OFFSET) as *mut u8,
            bits,
        );
    }
}

/// Читает кэшированную строку преобразования (to_string в эталоне).
///
/// Вход: `oddball`. Выход: строка.
/// Зависимости: [`member_at`]. Побочные эффекты: нет.
///
/// # Safety
/// Объект обязан быть валидным Oddball; требование безопасности.
pub unsafe fn to_string(oddball: Tagged<Oddball>) -> Tagged<String> {
    // SAFETY: контракт функции — валидный oddball.
    unsafe {
        member_at::<String>(oddball, K_ODDBALL_TO_STRING_OFFSET).load()
    }
}

/// Записывает строку преобразования с барьером.
///
/// Вход: `oddball`; `value`; `mode`; `barrier`. Выход: нет.
/// Зависимости: [`member_at`]. Побочные эффекты: записывает поле и вызывает барьер.
///
/// # Safety
/// Объект обязан быть валидным Oddball; требование безопасности.
pub unsafe fn set_to_string<B: WriteBarrierHook>(
    oddball: Tagged<Oddball>,
    value: Tagged<String>,
    mode: WriteBarrierMode,
    barrier: &mut B,
) {
    // SAFETY: контракт функции — валидный oddball.
    unsafe {
        member_at::<String>(oddball, K_ODDBALL_TO_STRING_OFFSET)
            .store_with_barrier(oddball.unchecked_cast::<HeapObject>(), value, mode, barrier);
    }
}

/// Читает кэшированное числовое значение-объект (to_number в эталоне).
///
/// Вход: `oddball`. Выход: значение Number.
/// Зависимости: [`member_at`]. Побочные эффекты: нет.
///
/// # Safety
/// Объект обязан быть валидным Oddball; требование безопасности.
pub unsafe fn to_number(oddball: Tagged<Oddball>) -> Tagged<Number> {
    // SAFETY: контракт функции — валидный oddball.
    unsafe {
        member_at::<Number>(oddball, K_ODDBALL_TO_NUMBER_OFFSET).load()
    }
}

/// Записывает числовое значение-объект с барьером.
///
/// Вход: `oddball`; `value`; `mode`; `barrier`. Выход: нет.
/// Зависимости: [`member_at`]. Побочные эффекты: записывает поле и вызывает барьер.
///
/// # Safety
/// Объект обязан быть валидным Oddball; требование безопасности.
pub unsafe fn set_to_number<B: WriteBarrierHook>(
    oddball: Tagged<Oddball>,
    value: Tagged<Number>,
    mode: WriteBarrierMode,
    barrier: &mut B,
) {
    // SAFETY: контракт функции — валидный oddball.
    unsafe {
        member_at::<Number>(oddball, K_ODDBALL_TO_NUMBER_OFFSET)
            .store_with_barrier(oddball.unchecked_cast::<HeapObject>(), value, mode, barrier);
    }
}

/// Читает кэшированную строку typeof (type_of в эталоне).
///
/// Вход: `oddball`. Выход: строка.
/// Зависимости: [`member_at`]. Побочные эффекты: нет.
///
/// # Safety
/// Объект обязан быть валидным Oddball; требование безопасности.
pub unsafe fn type_of(oddball: Tagged<Oddball>) -> Tagged<String> {
    // SAFETY: контракт функции — валидный oddball.
    unsafe {
        member_at::<String>(oddball, K_ODDBALL_TYPE_OF_OFFSET).load()
    }
}

/// Записывает строку typeof с барьером.
///
/// Вход: `oddball`; `value`; `mode`; `barrier`. Выход: нет.
/// Зависимости: [`member_at`]. Побочные эффекты: записывает поле и вызывает барьер.
///
/// # Safety
/// Объект обязан быть валидным Oddball; требование безопасности.
pub unsafe fn set_type_of<B: WriteBarrierHook>(
    oddball: Tagged<Oddball>,
    value: Tagged<String>,
    mode: WriteBarrierMode,
    barrier: &mut B,
) {
    // SAFETY: контракт функции — валидный oddball.
    unsafe {
        member_at::<String>(oddball, K_ODDBALL_TYPE_OF_OFFSET)
            .store_with_barrier(oddball.unchecked_cast::<HeapObject>(), value, mode, barrier);
    }
}

/// Читает kind как значение Smi-поля (kind() в эталоне).
///
/// Вход: `oddball`. Выход: значение kind.
/// Зависимости: [`member_at`]. Побочные эффекты: нет.
///
/// # Safety
/// Объект обязан быть валидным Oddball; требование безопасности.
pub unsafe fn kind(oddball: Tagged<Oddball>) -> u8 {
    // SAFETY: контракт функции — валидный oddball.
    unsafe {
        member_at::<Smi>(oddball, K_ODDBALL_KIND_OFFSET).load().value() as u8
    }
}

/// Записывает kind как Smi с пропуском барьера (set_kind в эталоне).
///
/// Вход: `oddball`; `value`. Выход: нет.
/// Зависимости: [`member_at`], [`from_int`]. Побочные эффекты: записывает поле.
///
/// # Safety
/// Объект обязан быть валидным Oddball; требование безопасности.
pub unsafe fn set_kind(oddball: Tagged<Oddball>, value: u8) {
    // SAFETY: контракт функции — валидный oddball.
    unsafe {
        member_at::<Smi>(oddball, K_ODDBALL_KIND_OFFSET).store_no_write_barrier(from_int(i32::from(value)));
    }
}

/// Является ли значение oddball по фиксированному instance_type 0x83.
///
/// Вход: `obj`. Выход: true только для heap object с картой oddball-типа.
/// Зависимости: [`map_word_relaxed`], [`instance_type`]. Побочные эффекты: нет.
///
/// # Safety
/// Heap object обязан быть валидным объектом с читаемым map-словом; требование безопасности.
pub unsafe fn is_oddball(obj: Tagged<Object>) -> bool {
    if !obj.is_heap_object() {
        return false;
    }
    // SAFETY: контракт функции — валидный heap object.
    unsafe {
        instance_type(map_word_relaxed(obj.unchecked_cast()).to_map()) == K_ODDBALL_TYPE
    }
}

/// kind-предикат булева значения по маске (ядро IsBoolean эталона).
///
/// Вход: `kind_value`. Выход: true при (kind & ~1) == 0.
/// Зависимости: нет. Побочные эффекты: нет.
pub const fn is_boolean_kind(kind_value: u8) -> bool {
    (kind_value & K_NOT_BOOLEAN_MASK) == 0
}

/// Является ли значение булевым oddball (тип 0x83 и маска kind).
///
/// Вход: `obj`. Выход: обе проверки как в DEF_HEAP_OBJECT_PREDICATE оригинала.
/// Зависимости: [`is_oddball`], [`kind`]. Побочные эффекты: нет.
///
/// # Safety
/// Heap object обязан быть валидным объектом; требование безопасности.
pub unsafe fn is_boolean(obj: Tagged<Object>) -> bool {
    // SAFETY: контракт функции — валидный oddball-кандидат.
    unsafe {
        is_oddball(obj) && is_boolean_kind(kind(obj.unchecked_cast()))
    }
}

/// Является ли значение истиной (kind равен единице при типе oddball).
///
/// Вход: `obj`. Выход: сравнение kind с K_TRUE_KIND.
/// Зависимости: [`is_oddball`], [`kind`]. Побочные эффекты: нет.
///
/// # Safety
/// Heap object обязан быть валидным объектом; требование безопасности.
pub unsafe fn is_true(obj: Tagged<Object>) -> bool {
    // SAFETY: контракт функции — валидный oddball-кандидат.
    unsafe {
        is_oddball(obj) && kind(obj.unchecked_cast()) == K_TRUE_KIND
    }
}

/// Является ли значение ложью (kind равен нулю при типе oddball).
///
/// Вход: `obj`. Выход: сравнение kind с K_FALSE_KIND.
/// Зависимости: [`is_oddball`], [`kind`]. Побочные эффекты: нет.
///
/// # Safety
/// Heap object обязан быть валидным объектом; требование безопасности.
pub unsafe fn is_false(obj: Tagged<Object>) -> bool {
    // SAFETY: контракт функции — валидный oddball-кандидат.
    unsafe {
        is_oddball(obj) && kind(obj.unchecked_cast()) == K_FALSE_KIND
    }
}

/// Является ли значение null по уникальному kind (эквивалент корневого
/// IsNull оригинала: kind 3 бывает только у null).
///
/// Вход: `obj`. Выход: тип oddball и kind равен трём.
/// Зависимости: [`is_oddball`], [`kind`]. Побочные эффекты: нет.
///
/// # Safety
/// Heap object обязан быть валидным объектом; требование безопасности.
pub unsafe fn is_null(obj: Tagged<Object>) -> bool {
    // SAFETY: контракт функции — валидный oddball-кандидат.
    unsafe {
        is_oddball(obj) && kind(obj.unchecked_cast()) == K_NULL_KIND
    }
}

/// Является ли значение undefined по уникальному kind (kind равен четырём).
///
/// Вход: `obj`. Выход: тип oddball и kind равен четырём.
/// Зависимости: [`is_oddball`], [`kind`]. Побочные эффекты: нет.
///
/// # Safety
/// Heap object обязан быть валидным объектом; требование безопасности.
pub unsafe fn is_undefined(obj: Tagged<Object>) -> bool {
    // SAFETY: контракт функции — валидный oddball-кандидат.
    unsafe {
        is_oddball(obj) && kind(obj.unchecked_cast()) == K_UNDEFINED_KIND
    }
}

/// Null или undefined по kind (IsNullOrUndefined эталона).
///
/// Вход: `obj`. Выход: объединение двух kind-предикатов.
/// Зависимости: [`is_null`], [`is_undefined`]. Побочные эффекты: нет.
///
/// # Safety
/// Heap object обязан быть валидным объектом; требование безопасности.
pub unsafe fn is_null_or_undefined(obj: Tagged<Object>) -> bool {
    // SAFETY: контракт функции — валидный oddball-кандидат.
    unsafe {
        is_null(obj) || is_undefined(obj)
    }
}

/// Булево значение объекта Boolean по kind (ToBool эталона).
///
/// Вход: `boolean`. Выход: true при kind равном единице.
/// Зависимости: [`kind`]. Побочные эффекты: нет.
///
/// # Safety
/// Объект обязан быть валидным Boolean oddball; требование безопасности.
pub unsafe fn to_bool(boolean: Tagged<Boolean>) -> bool {
    // SAFETY: контракт функции — валидный boolean oddball.
    unsafe {
        kind(boolean.unchecked_cast()) == K_TRUE_KIND
    }
}

#[cfg(test)]
mod tests {
    use super::super::instance_type::SEQ_ONE_BYTE_STRING_TYPE;
    use super::super::map::set_instance_type;
    use super::super::oddball::*;
    use super::super::smi::from_int;
    use super::super::tagged::{Map, Number, Object, Oddball, String, Tagged};
    use super::super::tagged_field::{NoWriteBarrier, RecordingBarrier, WriteBarrierMode};

    /// Буферы oddball-объекта и его карты.
    #[repr(align(8))]
    struct OddballBuffer([u8; 48]);
    #[repr(align(8))]
    struct MapBuffer([u8; 72]);

    /// Проверяет поля Oddball и kind-предикаты по instance_type 0x83.
    #[test]
    fn oddball_fields_and_kind_predicates() {
        assert_eq!(K_ODDBALL_TO_NUMBER_RAW_OFFSET, 8);
        assert_eq!(K_ODDBALL_TO_STRING_OFFSET, 16);
        assert_eq!(K_ODDBALL_TO_NUMBER_OFFSET, 24);
        assert_eq!(K_ODDBALL_TYPE_OF_OFFSET, 32);
        assert_eq!(K_ODDBALL_KIND_OFFSET, 40);
        assert_eq!(K_ODDBALL_SIZE, 48);
        assert_eq!(K_ODDBALL_TYPE, 0x83);
        assert_eq!(K_FALSE_KIND, 0);
        assert_eq!(K_TRUE_KIND, 1);
        assert_eq!(K_NULL_KIND, 3);
        assert_eq!(K_UNDEFINED_KIND, 4);
        assert_eq!(K_NOT_BOOLEAN_MASK, 0xfe);
        let mut buf = OddballBuffer([0u8; 48]);
        let mut map_buf = MapBuffer([0u8; 72]);
        let base = std::ptr::addr_of_mut!(buf.0) as usize;
        let map = Tagged::<Map>::from_heap_address(std::ptr::addr_of_mut!(map_buf.0) as usize);
        let oddball = Tagged::<Oddball>::from_heap_address(base);
        let as_object = oddball.unchecked_cast::<Object>();
        let mut barrier = RecordingBarrier::default();
        // SAFETY: объект и карта внутри валидных выровненных буферов.
        unsafe {
            std::ptr::write(base as *mut usize, map.ptr());
            set_instance_type(map, K_ODDBALL_TYPE);
            set_to_number_raw(oddball, 2.5);
            assert_eq!(to_number_raw(oddball), 2.5);
            set_to_number_raw_as_bits(oddball, (-1.25f64).to_bits());
            assert_eq!(to_number_raw(oddball), -1.25);
            let text = Tagged::<String>::from_raw(from_int(11).ptr());
            set_to_string(oddball, text, WriteBarrierMode::UpdateWriteBarrier, &mut barrier);
            assert_eq!(barrier.calls, 1);
            assert_eq!(to_string(oddball), text);
            let num = Tagged::<Number>::from_raw(from_int(12).ptr());
            set_to_number(oddball, num, WriteBarrierMode::SkipWriteBarrier, &mut NoWriteBarrier);
            assert_eq!(to_number(oddball), num);
            set_type_of(oddball, text, WriteBarrierMode::SkipWriteBarrier, &mut NoWriteBarrier);
            assert_eq!(type_of(oddball), text);
            set_kind(oddball, K_TRUE_KIND);
            assert_eq!(std::ptr::read((base + 40) as *const usize), 1usize << 32);
            assert!(is_oddball(as_object));
            assert!(is_boolean(as_object));
            assert!(is_true(as_object));
            assert!(!is_false(as_object));
            assert!(to_bool(oddball.unchecked_cast()));
            set_kind(oddball, K_FALSE_KIND);
            assert!(is_false(as_object));
            assert!(!to_bool(oddball.unchecked_cast()));
            set_kind(oddball, K_NULL_KIND);
            assert!(is_null(as_object));
            assert!(is_null_or_undefined(as_object));
            assert!(!is_boolean(as_object));
            set_kind(oddball, K_UNDEFINED_KIND);
            assert!(is_undefined(as_object));
            set_kind(oddball, 99);
            assert!(is_oddball(as_object));
            assert!(!is_boolean(as_object));
            set_instance_type(map, SEQ_ONE_BYTE_STRING_TYPE);
            set_kind(oddball, K_TRUE_KIND);
            assert!(!is_oddball(as_object));
            assert!(!is_null(Tagged::<Object>::from_raw(from_int(3).ptr())));
            assert!(!is_oddball(Tagged::<Object>::from_raw(from_int(3).ptr())));
        }
    }
}
