//! Порт полей `AccessorInfo` из `v8/src/objects/api-callbacks.h` и
//! `api-callbacks-inl.h` эталона R0 для 64-битной цели.
//!
//! Соответствие имён: `data()`/`set_data` → [`data`]/[`set_data`],
//! `name()`/`set_name` → [`name_of`]/[`set_name`], `flags()`/`set_flags` →
//! [`flags`]/[`set_flags`], битовые аксессоры → [`is_sloppy`] и др.,
//! `SideEffectType` → [`SideEffectType`]. Раскладка: data @8, name @16,
//! getter-слот @24, setter-слот @32, flags u32 @40, padding @44, размер
//! 48. Слоты getter/setter здесь представлены сырым словом памяти:
//! разрешение в C-указатель идёт через таблицу внешних указателей
//! песочницы с isolate и честно отложено слою sandbox (has_getter/
//! has_setter в оригинале требуют isolate).

use super::tagged::{AccessorInfo, HeapObject, Name, Object, Tagged, K_HEAP_OBJECT_TAG};
use super::tagged_field::{WriteBarrierHook, WriteBarrierMode};
use super::tagged_member::TaggedMember;
use crate::base::bit_field::{BitField, BitFieldValue};

/// Смещение data_ в AccessorInfo.
pub const K_ACCESSOR_INFO_DATA_OFFSET: usize = 8;
/// Смещение name_ в AccessorInfo.
pub const K_ACCESSOR_INFO_NAME_OFFSET: usize = 16;
/// Смещение getter-слота в AccessorInfo.
pub const K_ACCESSOR_INFO_GETTER_OFFSET: usize = 24;
/// Смещение setter-слота в AccessorInfo.
pub const K_ACCESSOR_INFO_SETTER_OFFSET: usize = 32;
/// Смещение flags в AccessorInfo.
pub const K_ACCESSOR_INFO_FLAGS_OFFSET: usize = 40;
/// Размер объекта AccessorInfo в байтах.
pub const K_ACCESSOR_INFO_SIZE: usize = 48;

/// Тип побочных эффектов колбэка (SideEffectType в публичном заголовке эталона).
#[repr(u32)]
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum SideEffectType {
    /// Имеет побочные эффекты.
    HasSideEffect = 0,
    /// Не имеет побочных эффектов.
    HasNoSideEffect = 1,
    /// Имеет побочные эффекты только для приёмника.
    HasSideEffectToReceiver = 2,
}

impl SideEffectType {
    /// Числовое значение типа.
    pub const fn value(self) -> u32 {
        self as u32
    }
}

impl BitFieldValue<u32> for SideEffectType {
    /// Преобразует тип в базовое слово приведением.
    fn to_base(self) -> u32 {
        self.value()
    }

    /// Преобразует слово обратно в тип; недопустимые значения паникуют.
    fn from_base(value: u32) -> Self {
        match value {
            0 => SideEffectType::HasSideEffect,
            1 => SideEffectType::HasNoSideEffect,
            2 => SideEffectType::HasSideEffectToReceiver,
            _ => panic!("недопустимый SideEffectType из битового поля: {value}"),
        }
    }
}

/// Бит is_sloppy поля flags (сдвиг 0 размер 1).
pub type IsSloppyBit = BitField<bool, u32, 0, 1>;
/// Бит replace_on_access поля flags (сдвиг 1 размер 1).
pub type ReplaceOnAccessBit = BitField<bool, u32, 1, 1>;
/// Биты типа побочных эффектов геттера (сдвиг 2 размер 2).
pub type GetterSideEffectTypeBits = BitField<SideEffectType, u32, 2, 2>;
/// Биты типа побочных эффектов сеттера (сдвиг 4 размер 2).
pub type SetterSideEffectTypeBits = BitField<SideEffectType, u32, 4, 2>;
/// Биты начальных атрибутов свойства (сдвиг 6 размер 3).
pub type InitialAttributesBits = BitField<u32, u32, 6, 3>;

/// Адрес объекта без тега.
///
/// Вход: `info`. Выход: адрес в куче. Зависимости: нет. Побочные эффекты: нет.
const fn info_address(info: Tagged<AccessorInfo>) -> usize {
    info.ptr().wrapping_sub(K_HEAP_OBJECT_TAG)
}

/// Ссылка на TaggedMember-поле по смещению.
///
/// Вход: `info`; `offset`. Выход: ссылка на член поля.
/// Зависимости: [`info_address`]. Побочные эффекты: нет.
///
/// # Safety
/// Смещение обязано указывать на валидное поле AccessorInfo; требование безопасности.
unsafe fn member_at<'a, T>(info: Tagged<AccessorInfo>, offset: usize) -> &'a TaggedMember<T> {
    // SAFETY: контракт помощника — валидное поле AccessorInfo по смещению.
    unsafe {
        &*((info_address(info) + offset) as *const TaggedMember<T>)
    }
}

/// Сырой указатель на поле flags.
///
/// Вход: `info`. Выход: указатель на u32 флагов.
/// Зависимости: [`info_address`]. Побочные эффекты: нет.
///
/// # Safety
/// Объект обязан быть валидным AccessorInfo; требование безопасности.
unsafe fn flags_ptr(info: Tagged<AccessorInfo>) -> *mut u32 {
    (info_address(info) + K_ACCESSOR_INFO_FLAGS_OFFSET) as *mut u32
}

/// Читает data_ обычной загрузкой (data() в эталоне).
///
/// Вход: `info`. Выход: значение data.
/// Зависимости: [`member_at`]. Побочные эффекты: нет.
///
/// # Safety
/// Объект обязан быть валидным AccessorInfo; требование безопасности.
pub unsafe fn data(info: Tagged<AccessorInfo>) -> Tagged<Object> {
    // SAFETY: контракт функции — валидный accessor info.
    unsafe {
        member_at::<Object>(info, K_ACCESSOR_INFO_DATA_OFFSET).load()
    }
}

/// Записывает data_ с барьером.
///
/// Вход: `info`; `value`; `mode`; `barrier`. Выход: нет.
/// Зависимости: [`member_at`]. Побочные эффекты: записывает поле и вызывает барьер.
///
/// # Safety
/// Объект обязан быть валидным AccessorInfo; требование безопасности.
pub unsafe fn set_data<B: WriteBarrierHook>(
    info: Tagged<AccessorInfo>,
    value: Tagged<Object>,
    mode: WriteBarrierMode,
    barrier: &mut B,
) {
    // SAFETY: контракт функции — валидный accessor info.
    unsafe {
        member_at::<Object>(info, K_ACCESSOR_INFO_DATA_OFFSET)
            .store_with_barrier(info.unchecked_cast::<HeapObject>(), value, mode, barrier);
    }
}

/// Читает name_ обычной загрузкой (name() в эталоне).
///
/// Вход: `info`. Выход: имя.
/// Зависимости: [`member_at`]. Побочные эффекты: нет.
///
/// # Safety
/// Объект обязан быть валидным AccessorInfo; требование безопасности.
pub unsafe fn name_of(info: Tagged<AccessorInfo>) -> Tagged<Name> {
    // SAFETY: контракт функции — валидный accessor info.
    unsafe {
        member_at::<Name>(info, K_ACCESSOR_INFO_NAME_OFFSET).load()
    }
}

/// Записывает name_ с барьером.
///
/// Вход: `info`; `value`; `mode`; `barrier`. Выход: нет.
/// Зависимости: [`member_at`]. Побочные эффекты: записывает поле и вызывает барьер.
///
/// # Safety
/// Объект обязан быть валидным AccessorInfo; требование безопасности.
pub unsafe fn set_name<B: WriteBarrierHook>(
    info: Tagged<AccessorInfo>,
    value: Tagged<Name>,
    mode: WriteBarrierMode,
    barrier: &mut B,
) {
    // SAFETY: контракт функции — валидный accessor info.
    unsafe {
        member_at::<Name>(info, K_ACCESSOR_INFO_NAME_OFFSET)
            .store_with_barrier(info.unchecked_cast::<HeapObject>(), value, mode, barrier);
    }
}

/// Читает сырое слово getter-слота (без разрешения таблицей песочницы).
///
/// Вход: `info`. Выход: слово слота.
/// Зависимости: [`info_address`]. Побочные эффекты: нет.
///
/// # Safety
/// Объект обязан быть валидным AccessorInfo; требование безопасности.
pub unsafe fn getter_slot_word(info: Tagged<AccessorInfo>) -> u64 {
    // SAFETY: контракт функции — валидный accessor info, слот на 8 байтов внутри.
    unsafe {
        std::ptr::read((info_address(info) + K_ACCESSOR_INFO_GETTER_OFFSET) as *const u64)
    }
}

/// Записывает сырое слово getter-слота.
///
/// Вход: `info`; `word`. Выход: нет.
/// Зависимости: [`info_address`]. Побочные эффекты: записывает слот.
///
/// # Safety
/// Объект обязан быть валидным изменяемым AccessorInfo; требование безопасности.
pub unsafe fn set_getter_slot_word(info: Tagged<AccessorInfo>, word: u64) {
    // SAFETY: контракт функции — валидный изменяемый accessor info.
    unsafe {
        std::ptr::write((info_address(info) + K_ACCESSOR_INFO_GETTER_OFFSET) as *mut u64, word);
    }
}

/// Читает сырое слово setter-слота (без разрешения таблицей песочницы).
///
/// Вход: `info`. Выход: слово слота.
/// Зависимости: [`info_address`]. Побочные эффекты: нет.
///
/// # Safety
/// Объект обязан быть валидным AccessorInfo; требование безопасности.
pub unsafe fn setter_slot_word(info: Tagged<AccessorInfo>) -> u64 {
    // SAFETY: контракт функции — валидный accessor info, слот на 8 байтов внутри.
    unsafe {
        std::ptr::read((info_address(info) + K_ACCESSOR_INFO_SETTER_OFFSET) as *const u64)
    }
}

/// Записывает сырое слово setter-слота.
///
/// Вход: `info`; `word`. Выход: нет.
/// Зависимости: [`info_address`]. Побочные эффекты: записывает слот.
///
/// # Safety
/// Объект обязан быть валидным изменяемым AccessorInfo; требование безопасности.
pub unsafe fn set_setter_slot_word(info: Tagged<AccessorInfo>, word: u64) {
    // SAFETY: контракт функции — валидный изменяемый accessor info.
    unsafe {
        std::ptr::write((info_address(info) + K_ACCESSOR_INFO_SETTER_OFFSET) as *mut u64, word);
    }
}

/// Читает флаги обычной загрузкой (flags() в эталоне).
///
/// Вход: `info`. Выход: значение флагов.
/// Зависимости: [`flags_ptr`]. Побочные эффекты: нет.
///
/// # Safety
/// Объект обязан быть валидным AccessorInfo; требование безопасности.
pub unsafe fn flags(info: Tagged<AccessorInfo>) -> u32 {
    // SAFETY: контракт функции — валидный accessor info.
    unsafe {
        std::ptr::read(flags_ptr(info))
    }
}

/// Записывает флаги обычной записью.
///
/// Вход: `info`; `value`. Выход: нет.
/// Зависимости: [`flags_ptr`]. Побочные эффекты: записывает флаги.
///
/// # Safety
/// Объект обязан быть валидным изменяемым AccessorInfo; требование безопасности.
pub unsafe fn set_flags(info: Tagged<AccessorInfo>, value: u32) {
    // SAFETY: контракт функции — валидный изменяемый accessor info.
    unsafe {
        std::ptr::write(flags_ptr(info), value);
    }
}

/// Бит is_sloppy из флагов.
///
/// Вход: `info`. Выход: значение бита.
/// Зависимости: [`flags`]. Побочные эффекты: нет.
///
/// # Safety
/// Объект обязан быть валидным AccessorInfo; требование безопасности.
pub unsafe fn is_sloppy(info: Tagged<AccessorInfo>) -> bool {
    // SAFETY: контракт функции — валидный accessor info.
    unsafe {
        IsSloppyBit::decode(flags(info))
    }
}

/// Записывает бит is_sloppy сохранением остальных флагов.
///
/// Вход: `info`; `value`. Выход: нет.
/// Зависимости: [`flags`], [`set_flags`]. Побочные эффекты: записывает флаги.
///
/// # Safety
/// Объект обязан быть валидным изменяемым AccessorInfo; требование безопасности.
pub unsafe fn set_is_sloppy(info: Tagged<AccessorInfo>, value: bool) {
    // SAFETY: контракт функции — валидный изменяемый accessor info.
    unsafe {
        set_flags(info, IsSloppyBit::update(flags(info), value));
    }
}

/// Бит replace_on_access из флагов.
///
/// Вход: `info`. Выход: значение бита.
/// Зависимости: [`flags`]. Побочные эффекты: нет.
///
/// # Safety
/// Объект обязан быть валидным AccessorInfo; требование безопасности.
pub unsafe fn replace_on_access(info: Tagged<AccessorInfo>) -> bool {
    // SAFETY: контракт функции — валидный accessor info.
    unsafe {
        ReplaceOnAccessBit::decode(flags(info))
    }
}

/// Записывает бит replace_on_access сохранением остальных флагов.
///
/// Вход: `info`; `value`. Выход: нет.
/// Зависимости: [`flags`], [`set_flags`]. Побочные эффекты: записывает флаги.
///
/// # Safety
/// Объект обязан быть валидным изменяемым AccessorInfo; требование безопасности.
pub unsafe fn set_replace_on_access(info: Tagged<AccessorInfo>, value: bool) {
    // SAFETY: контракт функции — валидный изменяемый accessor info.
    unsafe {
        set_flags(info, ReplaceOnAccessBit::update(flags(info), value));
    }
}

/// Тип побочных эффектов геттера из флагов.
///
/// Вход: `info`. Выход: SideEffectType геттера.
/// Зависимости: [`flags`]. Побочные эффекты: нет.
///
/// # Safety
/// Объект обязан быть валидным AccessorInfo; требование безопасности.
pub unsafe fn getter_side_effect_type(info: Tagged<AccessorInfo>) -> SideEffectType {
    // SAFETY: контракт функции — валидный accessor info.
    unsafe {
        GetterSideEffectTypeBits::decode(flags(info))
    }
}

/// Записывает тип побочных эффектов геттера.
///
/// Вход: `info`; `value`. Выход: нет.
/// Зависимости: [`flags`], [`set_flags`]. Побочные эффекты: записывает флаги.
///
/// # Safety
/// Объект обязан быть валидным изменяемым AccessorInfo; требование безопасности.
pub unsafe fn set_getter_side_effect_type(info: Tagged<AccessorInfo>, value: SideEffectType) {
    // SAFETY: контракт функции — валидный изменяемый accessor info.
    unsafe {
        set_flags(info, GetterSideEffectTypeBits::update(flags(info), value));
    }
}

/// Тип побочных эффектов сеттера из флагов.
///
/// Вход: `info`. Выход: SideEffectType сеттера.
/// Зависимости: [`flags`]. Побочные эффекты: нет.
///
/// # Safety
/// Объект обязан быть валидным AccessorInfo; требование безопасности.
pub unsafe fn setter_side_effect_type(info: Tagged<AccessorInfo>) -> SideEffectType {
    // SAFETY: контракт функции — валидный accessor info.
    unsafe {
        SetterSideEffectTypeBits::decode(flags(info))
    }
}

/// Записывает тип побочных эффектов сеттера; отсутствие эффектов запрещено
/// CHECK-ом оригинала (сеттер обязан проходить через store bytecode).
///
/// Вход: `info`; `value` не HasNoSideEffect. Выход: нет.
/// Зависимости: [`flags`], [`set_flags`]. Побочные эффекты: записывает флаги; паника при запрете.
///
/// # Safety
/// Объект обязан быть валидным изменяемым AccessorInfo; требование безопасности.
pub unsafe fn set_setter_side_effect_type(info: Tagged<AccessorInfo>, value: SideEffectType) {
    assert!(
        !matches!(value, SideEffectType::HasNoSideEffect),
        "set_setter_side_effect_type: сеттер не может быть без побочных эффектов"
    );
    // SAFETY: контракт функции — валидный изменяемый accessor info.
    unsafe {
        set_flags(info, SetterSideEffectTypeBits::update(flags(info), value));
    }
}

/// Начальные атрибуты свойства из флагов.
///
/// Вход: `info`. Выход: маска атрибутов (PropertyAttributes).
/// Зависимости: [`flags`]. Побочные эффекты: нет.
///
/// # Safety
/// Объект обязан быть валидным AccessorInfo; требование безопасности.
pub unsafe fn initial_property_attributes(info: Tagged<AccessorInfo>) -> u32 {
    // SAFETY: контракт функции — валидный accessor info.
    unsafe {
        InitialAttributesBits::decode(flags(info))
    }
}

/// Записывает начальные атрибуты свойства.
///
/// Вход: `info`; `value` — маска атрибутов. Выход: нет.
/// Зависимости: [`flags`], [`set_flags`]. Побочные эффекты: записывает флаги.
///
/// # Safety
/// Объект обязан быть валидным изменяемым AccessorInfo; требование безопасности.
pub unsafe fn set_initial_property_attributes(info: Tagged<AccessorInfo>, value: u32) {
    // SAFETY: контракт функции — валидный изменяемый accessor info.
    unsafe {
        set_flags(info, InitialAttributesBits::update(flags(info), value));
    }
}

#[cfg(test)]
mod tests {
    use super::super::accessor_info::*;
    use super::super::property_details::{DONT_ENUM, READ_ONLY};
    use super::super::tagged::{AccessorInfo, Name, Object, Tagged};
    use super::super::tagged_field::{RecordingBarrier, WriteBarrierMode};

    /// Выровненный буфер accessor info на 48 байтов.
    #[repr(align(8))]
    struct InfoBuffer([u8; 48]);

    /// Проверяет поля AccessorInfo, флаги и слоты колбэков.
    #[test]
    fn accessor_info_fields_and_flags() {
        assert_eq!(K_ACCESSOR_INFO_DATA_OFFSET, 8);
        assert_eq!(K_ACCESSOR_INFO_NAME_OFFSET, 16);
        assert_eq!(K_ACCESSOR_INFO_GETTER_OFFSET, 24);
        assert_eq!(K_ACCESSOR_INFO_SETTER_OFFSET, 32);
        assert_eq!(K_ACCESSOR_INFO_FLAGS_OFFSET, 40);
        assert_eq!(K_ACCESSOR_INFO_SIZE, 48);
        let mut buf = InfoBuffer([0u8; 48]);
        let base = std::ptr::addr_of_mut!(buf.0) as usize;
        let info = Tagged::<AccessorInfo>::from_heap_address(base);
        let mut barrier = RecordingBarrier::default();
        // SAFETY: объект внутри валидного выровненного буфера.
        unsafe {
            set_data(info, Tagged::<Object>::from_raw(0x9001), WriteBarrierMode::UpdateWriteBarrier, &mut barrier);
            assert_eq!(barrier.calls, 1);
            assert_eq!(data(info).ptr(), 0x9001);
            let name = Tagged::<Name>::from_raw(0x2001);
            set_name(info, name, WriteBarrierMode::SkipWriteBarrier, &mut crate::objects::tagged_field::NoWriteBarrier);
            assert_eq!(name_of(info), name);
            set_getter_slot_word(info, 0xdead_beef);
            set_setter_slot_word(info, 0x1234_5678);
            assert_eq!(getter_slot_word(info), 0xdead_beef);
            assert_eq!(setter_slot_word(info), 0x1234_5678);
            assert_eq!(std::ptr::read((base + 40) as *const u32), 0);
            set_is_sloppy(info, true);
            set_replace_on_access(info, true);
            set_getter_side_effect_type(info, SideEffectType::HasNoSideEffect);
            set_setter_side_effect_type(info, SideEffectType::HasSideEffectToReceiver);
            set_initial_property_attributes(info, READ_ONLY | DONT_ENUM);
            assert!(is_sloppy(info));
            assert!(replace_on_access(info));
            assert_eq!(getter_side_effect_type(info), SideEffectType::HasNoSideEffect);
            assert_eq!(setter_side_effect_type(info), SideEffectType::HasSideEffectToReceiver);
            assert_eq!(initial_property_attributes(info), READ_ONLY | DONT_ENUM);
            assert_eq!(flags(info), 0b11 | (1 << 2) | (2 << 4) | (3 << 6));
            set_flags(info, 0);
            assert_eq!(flags(info), 0);
            assert_eq!(getter_side_effect_type(info), SideEffectType::HasSideEffect);
        }
    }

    /// Проверяет запрет описания сеттера без побочных эффектов.
    #[test]
    #[should_panic]
    fn setter_no_side_effect_panics() {
        let mut buf = InfoBuffer([0u8; 48]);
        let info = Tagged::<AccessorInfo>::from_heap_address(std::ptr::addr_of_mut!(buf.0) as usize);
        // SAFETY: объект валиден, паника ожидаема по CHECK оригинала.
        unsafe {
            set_setter_side_effect_type(info, SideEffectType::HasNoSideEffect);
        }
    }
}
