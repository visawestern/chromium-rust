//! Guard-перегрузки `String::Get` (string-inl.h) эталона R0: модель
//! SharedStringAccessGuardIfNeeded без мьютекса.
//!
//! Вход: строка, индекс и модель guard-а (план доступа из состояния кучи).
//! Выход: код символа uc16.
//! Зависимости: [`super::shared_string_access`], [`super::string`].
//! Побочные эффекты: паника для внешних строк; мьютекс guard-а остаётся
//! слою кучи.
//! Безопасности: функции unsafe требуют валидную строку и части.


use super::shared_string_access::AccessGuard;
use super::string::get_char_at;
use super::tagged::{String, Tagged};

/// Get с удерживаемым guard (String::Get(index, const
/// SharedStringAccessGuardIfNeeded&) эталона): GetImpl без DCHECK
/// ненужности guard.
///
/// Вход: `string`; `index`; `_guard` (удерживается на время чтения).
/// Выход: код символа.
/// Зависимости: [`get_char_at`].
/// Побочные эффекты: паника для внешних строк.
///
/// # Safety
/// Строка и достижимые части обязаны быть валидными String; при
/// Needed вызывающий обязан удерживать мьютекс строки. Требование
/// безопасности.
pub unsafe fn get_with_guard_of(string: Tagged<String>, index: u32, _guard: AccessGuard) -> u16 {
    // SAFETY: контракт функции.
    unsafe { get_char_at(string, index) }
}

/// Get с Isolate/LocalIsolate эталона: guard строится по состоянию кучи
/// (scope SharedStringAccessGuardIfNeeded), затем GetImpl.
///
/// Вход: `string`; `index`; `has_local_heap`; `is_main_thread`;
/// `in_readonly_space`. Выход: код символа.
/// Зависимости: [`AccessGuard::for_heap`], [`get_with_guard_of`].
/// Побочные эффекты: паника для внешних строк.
///
/// # Safety
/// Строка и достижимые части обязаны быть валидными String; требование
/// безопасности.
pub unsafe fn get_with_isolate_of(
    string: Tagged<String>,
    index: u32,
    has_local_heap: bool,
    is_main_thread: bool,
    in_readonly_space: bool,
) -> u16 {
    let guard = AccessGuard::for_heap(has_local_heap, is_main_thread, in_readonly_space);
    // SAFETY: контракт функции.
    unsafe { get_with_guard_of(string, index, guard) }
}

#[cfg(test)]
mod tests {
    use super::super::instance_type::SEQ_ONE_BYTE_STRING_TYPE;
    use super::super::map::set_instance_type;
    use super::super::map_word::MapWord;
    use super::super::seq_one_byte_string::seq_set_chars;
    use super::super::shared_string_access::AccessGuard;
    use super::super::string::set_length;
    use super::super::string_get_guard::*;
    use super::super::tagged::{Map, String, Tagged};

    /// Выровненный буфер строки на 48 байт.
    #[repr(align(8))]
    struct StringBuffer([u8; 48]);

    /// Выровненный буфер карты на 72 байта.
    #[repr(align(8))]
    struct MapBytes([u8; 72]);

    /// Создаёт строку «abc» и отдаёт замыканию.
    fn with_abc<R>(f: impl FnOnce(Tagged<String>) -> R) -> R {
        let mut map_buf = MapBytes([0u8; 72]);
        let map = Tagged::<Map>::from_heap_address(std::ptr::addr_of_mut!(map_buf.0) as usize);
        let mut buf = StringBuffer([0u8; 48]);
        let base = std::ptr::addr_of_mut!(buf.0) as usize;
        let string = Tagged::<String>::from_heap_address(base);
        // SAFETY: карта и строка внутри валидных выровненных буферов.
        unsafe {
            set_instance_type(map, SEQ_ONE_BYTE_STRING_TYPE);
            std::ptr::write(base as *mut usize, MapWord::from_map(map).ptr());
            set_length(string, 3);
            seq_set_chars(string.unchecked_cast(), 0, b"abc");
        }
        f(string)
    }

    /// Проверяет Get с удерживаемым guard: чтение символа.
    #[test]
    fn get_with_guard() {
        with_abc(|string| {
            // SAFETY: строка в валидном буфере.
            unsafe {
                assert_eq!(
                    get_with_guard_of(string, 1, AccessGuard::not_needed()),
                    u16::from(b'b')
                );
            }
        });
    }

    /// Проверяет Get с Isolate/LocalIsolate: guard строится по состоянию
    /// кучи (главный поток и фоновый), чтение одинаково.
    #[test]
    fn get_with_isolate() {
        with_abc(|string| {
            // SAFETY: строка в валидном буфере.
            unsafe {
                assert_eq!(
                    get_with_isolate_of(string, 2, true, true, false),
                    u16::from(b'c')
                );
                assert_eq!(
                    get_with_isolate_of(string, 0, true, false, false),
                    u16::from(b'a')
                );
            }
        });
    }
}
