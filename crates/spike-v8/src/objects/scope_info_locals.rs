//! Порт метаданных локальных переменных `ScopeInfo` из
//! `scope-info-inl.h` и `scope-info.cc` эталона R0: инлайн-имена,
//! хеш-таблица имён при 75+ локалов и упакованное слово свойств
//! переменной (VariableProperties из scope-info.tq).
//!
//! Соответствие имён: `context_local_names` → [`context_local_names`]/
//! [`set_context_local_names`], `context_local_names_hashtable` →
//! одноимённые функции, `context_local_infos` → [`context_local_infos`]/
//! [`set_context_local_infos`], декодеры → [`context_local_mode`] и др.,
//! `VariableMode`/`InitializationFlag`/`MaybeAssignedFlag`/`IsStaticFlag`
//! → одноимённые перечисления. Упаковка слова свойств компонуется
//! encode-ами битовых полей заголовка (mode @0(4), init @4, maybe @5,
//! is_parameter @6, number_or_position @7(16), is_static @23).
//! Проверки границ оригинала (DCHECK) здесь всегда активны.

use super::scope_info::{
    context_local_count, context_local_infos_offset, context_local_names_hashtable_offset, context_local_names_offset,
    convert_offset_to_index, start_position,
};
use super::smi::from31_bit_pattern;
use super::tagged::{HeapObject, NameToIndexHashTable, ScopeInfo, Smi, String, Tagged};
use super::tagged_field::{WriteBarrierHook, WriteBarrierMode};
use crate::base::bit_field::{BitField, BitFieldValue};

/// Режим переменной (VariableMode в scope-info.tq, значения по порядку).
#[repr(u32)]
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum VariableMode {
    /// let-переменная.
    Let = 0,
    /// const-переменная.
    Const = 1,
    /// using-переменная.
    Using = 2,
    /// await using-переменная.
    AwaitUsing = 3,
    /// var-переменная.
    Var = 4,
    /// Временная переменная.
    Temporary = 5,
    /// Динамическая переменная.
    Dynamic = 6,
    /// Динамическая глобальная переменная.
    DynamicGlobal = 7,
    /// Динамическая локальная переменная.
    DynamicLocal = 8,
    /// Приватный метод.
    PrivateMethod = 9,
    /// Приватный только сеттер.
    PrivateSetterOnly = 10,
    /// Приватный только геттер.
    PrivateGetterOnly = 11,
    /// Приватные геттер и сеттер.
    PrivateGetterAndSetter = 12,
}

/// Флаг инициализации переменной (InitializationFlag в эталоне).
#[repr(u32)]
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum InitializationFlag {
    /// Требуется инициализация.
    NeedsInitialization = 0,
    /// Уже инициализирована при создании.
    CreatedInitialized = 1,
}

/// Флаг возможного присвоения (MaybeAssignedFlag в эталоне).
#[repr(u32)]
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum MaybeAssignedFlag {
    /// Присвоение не предполагается.
    NotAssigned = 0,
    /// Возможно присвоение.
    MaybeAssigned = 1,
}

/// Статичность переменной (IsStaticFlag в эталоне).
#[repr(u32)]
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum IsStaticFlag {
    /// Не статическая.
    NotStatic = 0,
    /// Статическая.
    Static = 1,
}

macro_rules! impl_enum_bitfield {
    ($name:ident, $(($variant:ident, $val:expr)),+) => {
        impl $name {
            /// Числовое значение перечисления.
            pub const fn value(self) -> u32 {
                self as u32
            }
        }

        impl BitFieldValue<u32> for $name {
            /// Преобразует перечисление в базовое слово приведением.
            fn to_base(self) -> u32 {
                self.value()
            }

            /// Преобразует слово обратно в перечисление; недопустимые паникуют.
            fn from_base(value: u32) -> Self {
                match value {
                    $($val => $name::$variant,)+
                    _ => panic!("недопустимое значение перечисления переменной"),
                }
            }
        }
    };
}

impl_enum_bitfield!(
    VariableMode,
    (Let, 0),
    (Const, 1),
    (Using, 2),
    (AwaitUsing, 3),
    (Var, 4),
    (Temporary, 5),
    (Dynamic, 6),
    (DynamicGlobal, 7),
    (DynamicLocal, 8),
    (PrivateMethod, 9),
    (PrivateSetterOnly, 10),
    (PrivateGetterOnly, 11),
    (PrivateGetterAndSetter, 12)
);
impl_enum_bitfield!(InitializationFlag, (NeedsInitialization, 0), (CreatedInitialized, 1));
impl_enum_bitfield!(MaybeAssignedFlag, (NotAssigned, 0), (MaybeAssigned, 1));
impl_enum_bitfield!(IsStaticFlag, (NotStatic, 0), (Static, 1));

/// Поле режима переменной (сдвиг 0 размер 4).
pub type VariableModeBits = BitField<VariableMode, u32, 0, 4>;
/// Поле флага инициализации (сдвиг 4 размер 1).
pub type InitFlagBit = BitField<InitializationFlag, u32, 4, 1>;
/// Поле флага возможного присвоения (сдвиг 5 размер 1).
pub type MaybeAssignedFlagBit = BitField<MaybeAssignedFlag, u32, 5, 1>;
/// Поле флага параметра (сдвиг 6 размер 1).
pub type IsParameterBit = BitField<bool, u32, 6, 1>;
/// Поле номера параметра или позиции инициализации (сдвиг 7 размер 16).
pub type ParameterNumberOrPositionBits = BitField<u32, u32, 7, 16>;
/// Поле флага статичности (сдвиг 23 размер 1).
pub type IsStaticFlagBit = BitField<IsStaticFlag, u32, 23, 1>;

/// Проверяет индекс локала для инлайн-имён (DCHECK оригинала как assert).
///
/// Вход: `info`; `i`. Выход: нет; паника при нарушении границ/лимита инлайна.
/// Зависимости: [`context_local_count`]. Побочные эффекты: паника при нарушении.
///
/// # Safety
/// Объект обязан быть валидным ScopeInfo; требование безопасности.
unsafe fn assert_inlined_local(info: Tagged<ScopeInfo>, i: i32) {
    // SAFETY: контракт помощника — валидный scope info.
    unsafe {
        let count = context_local_count(info);
        assert!(i >= 0 && i < count, "индекс локала за пределами счёта");
        assert!(count < 75, "инлайн-имена только при менее 75 локалов");
    }
}

/// Проверяет индекс локала для метаданных (DCHECK оригинала как assert).
///
/// Вход: `info`; `i`. Выход: нет; паника при выходе за счёт.
/// Зависимости: [`context_local_count`]. Побочные эффекты: паника при нарушении.
///
/// # Safety
/// Объект обязан быть валидным ScopeInfo; требование безопасности.
unsafe fn assert_local_index(info: Tagged<ScopeInfo>, i: i32) {
    // SAFETY: контракт помощника — валидный scope info.
    unsafe {
        assert!(i >= 0 && i < context_local_count(info), "индекс локала за пределами счёта");
    }
}

/// Читает инлайн-имя локала по его индексу.
///
/// Вход: `info`; `i` в пределах инлайн-счёта (<75). Выход: имя строки.
/// Зависимости: [`context_local_names_offset`], [`convert_offset_to_index`],
/// [`super::scope_info::tail_member_at`]. Побочные эффекты: нет.
///
/// # Safety
/// Объект обязан быть валидным ScopeInfo; требование безопасности.
pub unsafe fn context_local_names(info: Tagged<ScopeInfo>, i: i32) -> Tagged<String> {
    // SAFETY: контракт функции — валидный scope info, индекс в инлайн-диапазоне.
    unsafe {
        assert_inlined_local(info, i);
        // SAFETY: слот внутри хвоста по вычисленной длине.
        let slot = convert_offset_to_index(context_local_names_offset(info) + i * 8);
        super::scope_info::tail_member_at(info, slot).load().unchecked_cast()
    }
}

/// Записывает инлайн-имя локала с барьером.
///
/// Вход: `info`; `i`; `value`; `mode`; `barrier`. Выход: нет.
/// Зависимости: [`context_local_names_offset`], [`super::scope_info::tail_member_at`].
/// Побочные эффекты: записывает слот и вызывает барьер.
///
/// # Safety
/// Объект обязан быть валидным изменяемым ScopeInfo; требование безопасности.
pub unsafe fn set_context_local_names<B: WriteBarrierHook>(
    info: Tagged<ScopeInfo>,
    i: i32,
    value: Tagged<String>,
    mode: WriteBarrierMode,
    barrier: &mut B,
) {
    // SAFETY: контракт функции — валидный изменяемый scope info.
    unsafe {
        assert_inlined_local(info, i);
        let slot = convert_offset_to_index(context_local_names_offset(info) + i * 8);
        super::scope_info::tail_member_at(info, slot)
            .store_with_barrier(info.unchecked_cast::<HeapObject>(), value.unchecked_cast(), mode, barrier);
    }
}

/// Читает хеш-таблицу имён локалов (только при счёте не менее 75).
///
/// Вход: `info`. Выход: таблица имён.
/// Зависимости: [`context_local_names_hashtable_offset`], [`super::scope_info::tail_member_at`]. Побочные эффекты: нет.
///
/// # Safety
/// Объект обязан быть валидным ScopeInfo со счётом не менее 75; требование безопасности.
pub unsafe fn context_local_names_hashtable(info: Tagged<ScopeInfo>) -> Tagged<NameToIndexHashTable> {
    // SAFETY: контракт функции — счёт не менее лимита инлайна.
    unsafe {
        assert!(context_local_count(info) >= 75, "hashtable имён только при 75+ локалов");
        let slot = convert_offset_to_index(context_local_names_hashtable_offset(info));
        super::scope_info::tail_member_at(info, slot).load().unchecked_cast()
    }
}

/// Записывает хеш-таблицу имён локалов с барьером.
///
/// Вход: `info`; `value`; `mode`; `barrier`. Выход: нет.
/// Зависимости: [`context_local_names_hashtable_offset`], [`super::scope_info::tail_member_at`].
/// Побочные эффекты: записывает слот и вызывает барьер.
///
/// # Safety
/// Объект обязан быть валидным изменяемым ScopeInfo; требование безопасности.
pub unsafe fn set_context_local_names_hashtable<B: WriteBarrierHook>(
    info: Tagged<ScopeInfo>,
    value: Tagged<NameToIndexHashTable>,
    mode: WriteBarrierMode,
    barrier: &mut B,
) {
    // SAFETY: контракт функции — счёт не менее лимита инлайна.
    unsafe {
        assert!(context_local_count(info) >= 75, "hashtable имён только при 75+ локалов");
        let slot = convert_offset_to_index(context_local_names_hashtable_offset(info));
        super::scope_info::tail_member_at(info, slot)
            .store_with_barrier(info.unchecked_cast::<HeapObject>(), value.unchecked_cast(), mode, barrier);
    }
}

/// Читает упакованное целое свойств локала из Smi-слота.
///
/// Вход: `info`; `i` в пределах счёта. Выход: сырое целое свойств.
/// Зависимости: [`context_local_infos_offset`], [`convert_offset_to_index`],
/// [`super::scope_info::tail_member_at`]. Побочные эффекты: нет.
///
/// # Safety
/// Объект обязан быть валидным ScopeInfo; требование безопасности.
pub unsafe fn context_local_infos(info: Tagged<ScopeInfo>, i: i32) -> i32 {
    // SAFETY: контракт функции — валидный scope info, индекс в счёте.
    unsafe {
        assert_local_index(info, i);
        let slot = convert_offset_to_index(context_local_infos_offset(info) + i * 8);
        super::scope_info::tail_member_at(info, slot).load().unchecked_cast::<Smi>().value()
    }
}

/// Записывает упакованное целое свойств локала через From31BitPattern.
///
/// Вход: `info`; `i`; `value`. Выход: нет.
/// Зависимости: [`context_local_infos_offset`], [`convert_offset_to_index`],
/// [`super::scope_info::tail_member_at`], [`from31_bit_pattern`]. Побочные эффекты: записывает слот.
///
/// # Safety
/// Объект обязан быть валидным изменяемым ScopeInfo; требование безопасности.
pub unsafe fn set_context_local_infos(info: Tagged<ScopeInfo>, i: i32, value: i32) {
    // SAFETY: контракт функции — валидный изменяемый scope info.
    unsafe {
        assert_local_index(info, i);
        let slot = convert_offset_to_index(context_local_infos_offset(info) + i * 8);
        super::scope_info::tail_member_at(info, slot)
            .store_no_write_barrier(from31_bit_pattern(value).unchecked_cast());
    }
}

/// Упаковывает свойства переменной в целое композицией encode-ов полей.
///
/// Вход: `mode`; `init_flag`; `maybe_assigned`; `is_parameter`;
/// `parameter_number_or_position`; `is_static`.
/// Выход: упакованное 31-битное целое свойств.
/// Зависимости: битовые поля VariableProperties. Побочные эффекты: нет.
pub fn pack_variable_properties(
    mode: VariableMode,
    init_flag: InitializationFlag,
    maybe_assigned: MaybeAssignedFlag,
    is_parameter: bool,
    parameter_number_or_position: u32,
    is_static: IsStaticFlag,
) -> i32 {
    (VariableModeBits::encode(mode)
        | InitFlagBit::encode(init_flag)
        | MaybeAssignedFlagBit::encode(maybe_assigned)
        | IsParameterBit::encode(is_parameter)
        | ParameterNumberOrPositionBits::encode(parameter_number_or_position)
        | IsStaticFlagBit::encode(is_static)) as i32
}

/// Режим переменной локала из упакованного целого.
///
/// Вход: `info`; `var`. Выход: VariableMode.
/// Зависимости: [`context_local_infos`]. Побочные эффекты: нет.
///
/// # Safety
/// Объект обязан быть валидным ScopeInfo; требование безопасности.
pub unsafe fn context_local_mode(info: Tagged<ScopeInfo>, var: i32) -> VariableMode {
    // SAFETY: контракт функции — валидный scope info.
    unsafe {
        VariableModeBits::decode(context_local_infos(info, var) as u32)
    }
}

/// Флаг инициализации локала.
///
/// Вход: `info`; `var`. Выход: InitializationFlag.
/// Зависимости: [`context_local_infos`]. Побочные эффекты: нет.
///
/// # Safety
/// Объект обязан быть валидным ScopeInfo; требование безопасности.
pub unsafe fn context_local_init_flag(info: Tagged<ScopeInfo>, var: i32) -> InitializationFlag {
    // SAFETY: контракт функции — валидный scope info.
    unsafe {
        InitFlagBit::decode(context_local_infos(info, var) as u32)
    }
}

/// Флаг возможного присвоения локала.
///
/// Вход: `info`; `var`. Выход: MaybeAssignedFlag.
/// Зависимости: [`context_local_infos`]. Побочные эффекты: нет.
///
/// # Safety
/// Объект обязан быть валидным ScopeInfo; требование безопасности.
pub unsafe fn context_local_maybe_assigned_flag(info: Tagged<ScopeInfo>, var: i32) -> MaybeAssignedFlag {
    // SAFETY: контракт функции — валидный scope info.
    unsafe {
        MaybeAssignedFlagBit::decode(context_local_infos(info, var) as u32)
    }
}

/// Является ли локал параметром.
///
/// Вход: `info`; `var`. Выход: бит is_parameter.
/// Зависимости: [`context_local_infos`]. Побочные эффекты: нет.
///
/// # Safety
/// Объект обязан быть валидным ScopeInfo; требование безопасности.
pub unsafe fn context_local_is_parameter(info: Tagged<ScopeInfo>, var: i32) -> bool {
    // SAFETY: контракт функции — валидный scope info.
    unsafe {
        IsParameterBit::decode(context_local_infos(info, var) as u32)
    }
}

/// Номер параметра локала (только для параметров).
///
/// Вход: `info`; `var` обязан быть параметром. Выход: номер параметра.
/// Зависимости: [`context_local_infos`], [`context_local_is_parameter`]. Побочные эффекты: паника для не-параметра.
///
/// # Safety
/// Объект обязан быть валидным ScopeInfo; требование безопасности.
pub unsafe fn context_local_parameter_number(info: Tagged<ScopeInfo>, var: i32) -> u32 {
    // SAFETY: контракт функции — валидный scope info и параметр.
    unsafe {
        assert!(context_local_is_parameter(info, var), "ContextLocalParameterNumber требует параметр");
        ParameterNumberOrPositionBits::decode(context_local_infos(info, var) as u32)
    }
}

/// Позиция инициализации локала: старт области плюс смещение, сентинел максимума в kMaxInt.
///
/// Вход: `info`; `var` обязан не быть параметром. Выход: позиция в скрипте.
/// Зависимости: [`context_local_infos`], [`context_local_is_parameter`], [`start_position`].
/// Побочные эффекты: паника для параметра.
///
/// # Safety
/// Объект обязан быть валидным ScopeInfo; требование безопасности.
pub unsafe fn context_local_initializer_position(info: Tagged<ScopeInfo>, var: i32) -> i32 {
    // SAFETY: контракт функции — валидный scope info и не-параметр.
    unsafe {
        assert!(!context_local_is_parameter(info, var), "initializer position только для не-параметров");
        let position = ParameterNumberOrPositionBits::decode(context_local_infos(info, var) as u32);
        if position == ParameterNumberOrPositionBits::MAX {
            return i32::MAX;
        }
        start_position(info) + position as i32
    }
}

/// Флаг статичности локала.
///
/// Вход: `info`; `var`. Выход: IsStaticFlag.
/// Зависимости: [`context_local_infos`]. Побочные эффекты: нет.
///
/// # Safety
/// Объект обязан быть валидным ScopeInfo; требование безопасности.
pub unsafe fn context_local_is_static_flag(info: Tagged<ScopeInfo>, var: i32) -> IsStaticFlag {
    // SAFETY: контракт функции — валидный scope info.
    unsafe {
        IsStaticFlagBit::decode(context_local_infos(info, var) as u32)
    }
}

#[cfg(test)]
mod tests {
    use super::super::scope_info::*;
    use super::super::scope_info_locals::*;
    use super::super::tagged::{NameToIndexHashTable, ScopeInfo, String, Tagged};
    use super::super::tagged_field::{NoWriteBarrier, RecordingBarrier, WriteBarrierMode};

    /// Буфер scope info на 120 байтов для двух локалов.
    #[repr(align(8))]
    struct ScopeBuffer([u8; 120]);

    /// Проверяет имена и упакованные метаданные контекстных локалов.
    #[test]
    fn context_local_names_and_infos() {
        assert_eq!(VariableMode::Let.value(), 0);
        assert_eq!(VariableMode::Const.value(), 1);
        assert_eq!(VariableMode::Var.value(), 4);
        assert_eq!(VariableMode::PrivateGetterAndSetter.value(), 12);
        assert_eq!(InitializationFlag::NeedsInitialization.value(), 0);
        assert_eq!(InitializationFlag::CreatedInitialized.value(), 1);
        assert_eq!(MaybeAssignedFlag::NotAssigned.value(), 0);
        assert_eq!(MaybeAssignedFlag::MaybeAssigned.value(), 1);
        assert_eq!(IsStaticFlag::NotStatic.value(), 0);
        assert_eq!(IsStaticFlag::Static.value(), 1);
        let mut buf = ScopeBuffer([0u8; 120]);
        let base = std::ptr::addr_of_mut!(buf.0) as usize;
        let info = Tagged::<ScopeInfo>::from_heap_address(base);
        let mut barrier = RecordingBarrier::default();
        // SAFETY: объект внутри валидного выровненного буфера.
        unsafe {
            set_flags(info, 0);
            set_scope_type(info, ScopeType::Function);
            set_context_local_count(info, 2);
            set_position_info(info, 100, 200);
            let name0 = Tagged::<String>::from_heap_address(0x6000);
            let name1 = Tagged::<String>::from_heap_address(0x6100);
            set_context_local_names(info, 0, name0, WriteBarrierMode::UpdateWriteBarrier, &mut barrier);
            assert_eq!(barrier.calls, 1);
            set_context_local_names(info, 1, name1, WriteBarrierMode::SkipWriteBarrier, &mut NoWriteBarrier);
            assert_eq!(context_local_names(info, 0), name0);
            assert_eq!(context_local_names(info, 1), name1);
            assert_eq!(std::ptr::read((base + 48) as *const usize), name0.ptr());
            let packed0 = pack_variable_properties(
                VariableMode::Const,
                InitializationFlag::CreatedInitialized,
                MaybeAssignedFlag::MaybeAssigned,
                false,
                5,
                IsStaticFlag::Static,
            );
            assert_eq!(packed0, 8_389_297);
            set_context_local_infos(info, 0, packed0);
            assert_eq!(context_local_infos(info, 0), packed0);
            assert_eq!(context_local_mode(info, 0), VariableMode::Const);
            assert_eq!(context_local_init_flag(info, 0), InitializationFlag::CreatedInitialized);
            assert_eq!(context_local_maybe_assigned_flag(info, 0), MaybeAssignedFlag::MaybeAssigned);
            assert!(!context_local_is_parameter(info, 0));
            assert_eq!(context_local_is_static_flag(info, 0), IsStaticFlag::Static);
            assert_eq!(context_local_initializer_position(info, 0), 105);
            let packed1 = pack_variable_properties(
                VariableMode::Var,
                InitializationFlag::NeedsInitialization,
                MaybeAssignedFlag::NotAssigned,
                true,
                3,
                IsStaticFlag::NotStatic,
            );
            assert_eq!(packed1, 452);
            set_context_local_infos(info, 1, packed1);
            assert_eq!(context_local_mode(info, 1), VariableMode::Var);
            assert!(context_local_is_parameter(info, 1));
            assert_eq!(context_local_parameter_number(info, 1), 3);
            assert_eq!(std::ptr::read((base + 64) as *const usize), usize::wrapping_shl(packed0 as usize, 32));
            assert_eq!(std::ptr::read((base + 72) as *const usize), usize::wrapping_shl(packed1 as usize, 32));
        }
    }

    /// Проверяет панику initializer position для параметра.
    #[test]
    #[should_panic]
    fn initializer_position_of_parameter_panics() {
        let mut buf = ScopeBuffer([0u8; 120]);
        let info = Tagged::<ScopeInfo>::from_heap_address(std::ptr::addr_of_mut!(buf.0) as usize);
        // SAFETY: объект валиден; паника ожидаема по контракту параметра.
        unsafe {
            set_flags(info, 0);
            set_scope_type(info, ScopeType::Function);
            set_context_local_count(info, 1);
            set_context_local_infos(
                info,
                0,
                pack_variable_properties(
                    VariableMode::Let,
                    InitializationFlag::NeedsInitialization,
                    MaybeAssignedFlag::NotAssigned,
                    true,
                    0,
                    IsStaticFlag::NotStatic,
                ),
            );
            let _ = context_local_initializer_position(info, 0);
        }
    }

    /// Проверяет hashtable-ветку при 75 локальных переменных.
    #[test]
    fn context_local_names_hashtable_branch() {
        let mut words = vec![0u64; 100];
        let base = words.as_mut_ptr() as usize;
        let info = Tagged::<ScopeInfo>::from_heap_address(base);
        // SAFETY: буфер на 800 байтов внутри валидного куска памяти.
        unsafe {
            set_flags(info, 0);
            set_scope_type(info, ScopeType::Function);
            set_context_local_count(info, 75);
            assert_eq!(context_local_names_hashtable_offset(info), 48);
            assert_eq!(context_local_infos_offset(info), 56);
            let table = Tagged::<NameToIndexHashTable>::from_heap_address(0x7000);
            let mut barrier = RecordingBarrier::default();
            set_context_local_names_hashtable(info, table, WriteBarrierMode::UpdateWriteBarrier, &mut barrier);
            assert_eq!(barrier.calls, 1);
            assert_eq!(context_local_names_hashtable(info), table);
            assert_eq!(std::ptr::read((base + 48) as *const usize), table.ptr());
            set_context_local_infos(info, 0, 42);
            assert_eq!(context_local_infos(info, 0), 42);
            assert_eq!(std::ptr::read((base + 56) as *const usize), 42usize << 32);
        }
    }
}
