//! `String::SupportsExternalization` (string.cc) эталона R0: решение о
//! возможности внешнелизации строки.
//!
//! Вход: строка, требуемая кодировка и состояние кучи/конфигурации
//! вызывающего слоя.
//! Выход: можно ли внешнелизовать.
//! Зависимости: [`super::string_shape`], [`super::thin_string`],
//! [`super::instance_type`], [`super::map`], [`super::heap_object`].
//! Побочные эффекты: паника при нарушении DCHECK.
//! Проверки HeapLayout и флагов передаются полями [`ExternalizationState`].
//! Безопасности: функция unsafe требует валидную строку и части.


use super::instance_type::is_thin_string;
use super::string_shape::StringShape;
use super::tagged::{String, Tagged};
use super::thin_string::actual as thin_actual;

/// Кодировка внешней строки (v8::String::Encoding эталона).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ExternalStringEncoding {
    /// ONE_BYTE_ENCODING = 1 << 3.
    OneByte = 1 << 3,
    /// TWO_BYTE_ENCODING = 0.
    TwoByte = 0,
}

/// Состояние кучи и конфигурации для решения SupportsExternalization,
/// которое в эталоне читается через HeapLayout и флаги.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct ExternalizationState {
    /// Строка в read-only пространстве.
    pub in_read_only_space: bool,
    /// Строка в молодом поколении.
    pub in_young_generation: bool,
    /// Строка в разделяемом пространстве.
    pub in_any_shared_space: bool,
    /// Включена общая таблица строк.
    pub shared_string_table: bool,
    /// Size() строки.
    pub size: i32,
    /// sizeof(UncachedExternalString).
    pub uncached_external_string_size: i32,
    /// V8_COMPRESS_POINTERS && !V8_ENABLE_SANDBOX.
    pub compress_pointers_without_sandbox: bool,
}

/// InstanceType строки через карту.
///
/// # Safety
/// Строка обязана быть валидной String; требование безопасности.
unsafe fn instance_type_of(string: Tagged<String>) -> u16 {
    // SAFETY: контракт функции.
    let map = unsafe { super::heap_object::map_word_relaxed(string.unchecked_cast()) }.to_map();
    // SAFETY: карта валидной строки.
    unsafe { super::map::instance_type(map) }
}

/// SupportsExternalization эталона: thin разыменовывается; readonly,
/// уже внешняя, молодая строка, shared без общей таблицы и несовпадение
/// кодировки запрещают; при сжатых указателях без песочницы нужен
/// достаточный размер.
///
/// Вход: `string`; `encoding`; `state`.
/// Выход: можно ли внешнелизовать строку.
/// Зависимости: [`instance_type_of`], [`is_thin_string`], [`thin_actual`],
/// [`StringShape`].
/// Побочные эффекты: паника при размере меньше sizeof(UncachedExternalString)
/// в конфигурации без сжатия.
///
/// # Safety
/// Строка и достижимые части обязаны быть валидными String; требование
/// безопасности.
pub unsafe fn supports_externalization_of(
    string: Tagged<String>,
    encoding: ExternalStringEncoding,
    state: &ExternalizationState,
) -> bool {
    // SAFETY: контракт функции.
    unsafe {
        if is_thin_string(instance_type_of(string)) {
            let actual: Tagged<String> = thin_actual(string.unchecked_cast()).unchecked_cast();
            return supports_externalization_of(actual, encoding, state);
        }
        if state.in_read_only_space {
            return false;
        }
        if state.compress_pointers_without_sandbox {
            if state.size < state.uncached_external_string_size {
                return false;
            }
        } else {
            assert!(
                state.uncached_external_string_size <= state.size,
                "SupportsExternalization: размер не меньше UncachedExternalString"
            );
        }
        let shape = StringShape::new_from_string(string);
        if shape.is_external() {
            return false;
        }
        if state.in_young_generation {
            return false;
        }
        if state.in_any_shared_space && !state.shared_string_table {
            return false;
        }
        ((shape.is_one_byte() as u32) << 3) == encoding as u32
    }
}

#[cfg(test)]
mod tests {
    use super::super::instance_type::{EXTERNAL_ONE_BYTE_STRING_TYPE, SEQ_ONE_BYTE_STRING_TYPE, THIN_TWO_BYTE_STRING_TYPE};
    use super::super::map::set_instance_type;
    use super::super::map_word::MapWord;
    use super::super::string::set_length;
    use super::super::string_supports_externalization::*;
    use super::super::tagged::{Map, String, Tagged};
    use super::super::thin_string::K_THIN_STRING_ACTUAL_OFFSET;

    /// Выровненный буфер строки на 48 байт.
    #[repr(align(8))]
    struct StringBuffer([u8; 48]);

    /// Выровненный буфер карты на 72 байта.
    #[repr(align(8))]
    struct MapBytes([u8; 72]);

    /// Состояние кучи без ограничений: старое пространство, место есть,
    /// общая таблица включена.
    fn free_state() -> ExternalizationState {
        ExternalizationState {
            in_read_only_space: false,
            in_young_generation: false,
            in_any_shared_space: false,
            shared_string_table: true,
            size: 64,
            uncached_external_string_size: 32,
            compress_pointers_without_sandbox: false,
        }
    }

    /// Создаёт карту заданного типа и отдаёт замыканию.
    fn with_map<R>(instance_type: u16, f: impl FnOnce(Tagged<Map>) -> R) -> R {
        let mut buf = MapBytes([0u8; 72]);
        let map = Tagged::<Map>::from_heap_address(std::ptr::addr_of_mut!(buf.0) as usize);
        // SAFETY: карта внутри валидного выровненного буфера.
        unsafe { set_instance_type(map, instance_type) };
        f(map)
    }

    /// Создаёт строку в буфере и отдаёт замыканию её и адрес буфера.
    fn with_string<R>(f: impl FnOnce(Tagged<String>, usize) -> R) -> R {
        let mut buf = StringBuffer([0u8; 48]);
        let base = std::ptr::addr_of_mut!(buf.0) as usize;
        let string = Tagged::<String>::from_heap_address(base);
        f(string, base)
    }

    /// Проверяет совпадение кодировки и запрет для внешней строки.
    #[test]
    fn encoding_and_already_external() {
        with_map(SEQ_ONE_BYTE_STRING_TYPE, |map| {
            with_string(|string, base| {
                // SAFETY: карта и строка в валидных буферах.
                unsafe {
                    std::ptr::write(base as *mut usize, MapWord::from_map(map).ptr());
                    assert!(supports_externalization_of(string, ExternalStringEncoding::OneByte, &free_state()));
                    assert!(!supports_externalization_of(string, ExternalStringEncoding::TwoByte, &free_state()));
                    set_instance_type(map, EXTERNAL_ONE_BYTE_STRING_TYPE);
                    assert!(!supports_externalization_of(string, ExternalStringEncoding::OneByte, &free_state()));
                }
            })
        });
    }

    /// Проверяет запреты раскладки кучи: readonly, young, shared без
    /// таблицы, малый размер при сжатых указателях.
    #[test]
    fn heap_placement_restrictions() {
        with_map(SEQ_ONE_BYTE_STRING_TYPE, |map| {
            with_string(|string, base| {
                // SAFETY: карта и строка в валидных буферах.
                unsafe {
                    std::ptr::write(base as *mut usize, MapWord::from_map(map).ptr());
                    let one_byte = ExternalStringEncoding::OneByte;
                    let mut state = free_state();
                    state.in_read_only_space = true;
                    assert!(!supports_externalization_of(string, one_byte, &state));
                    let mut state = free_state();
                    state.in_young_generation = true;
                    assert!(!supports_externalization_of(string, one_byte, &state));
                    let mut state = free_state();
                    state.in_any_shared_space = true;
                    state.shared_string_table = false;
                    assert!(!supports_externalization_of(string, one_byte, &state));
                    let mut state = free_state();
                    state.in_any_shared_space = true;
                    state.shared_string_table = true;
                    assert!(supports_externalization_of(string, one_byte, &state));
                    let mut state = free_state();
                    state.compress_pointers_without_sandbox = true;
                    state.size = 16;
                    assert!(!supports_externalization_of(string, one_byte, &state));
                    state.size = 32;
                    assert!(supports_externalization_of(string, one_byte, &state));
                }
            })
        });
    }

    /// Проверяет рекурсию через thin к actual.
    #[test]
    fn thin_dereferences() {
        with_map(THIN_TWO_BYTE_STRING_TYPE, |thin_map| {
            with_map(SEQ_ONE_BYTE_STRING_TYPE, |actual_map| {
                with_string(|actual, actual_base| {
                    with_string(|thin, thin_base| {
                        // SAFETY: карты и строки в валидных буферах.
                        unsafe {
                            std::ptr::write(actual_base as *mut usize, MapWord::from_map(actual_map).ptr());
                            std::ptr::write(thin_base as *mut usize, MapWord::from_map(thin_map).ptr());
                            set_length(thin, 1);
                            std::ptr::write(
                                (thin_base + K_THIN_STRING_ACTUAL_OFFSET) as *mut usize,
                                actual.ptr(),
                            );
                            assert!(supports_externalization_of(
                                thin,
                                ExternalStringEncoding::OneByte,
                                &free_state()
                            ));
                        }
                    })
                })
            })
        });
    }
}
