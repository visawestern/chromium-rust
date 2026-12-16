//! Объект FreeSpace и создание filler-объектов из `free-space.h/-inl.h`
//! и `CreateFillerObjectAtImpl` (heap.cc) эталона R0.
//!
//! Вход: размеры свободного места в байтах, режим очистки памяти,
//! адреса текущего и следующего FreeSpace вызывающего слоя.
//! Выход: Smi-значение размера, вид filler-а и кодировка next.
//! Зависимости: нет.
//! Побочные эффекты: нет.
//! Безопасности: unsafe нет.


/// kTaggedSize/kObjectAlignment целевой x64-платформы.
pub const K_TAGGED_SIZE: i32 = 8;
/// kMaxSizeInBytes FreeSpace: Smi::kMaxValue * kTaggedSize.
pub const K_FREE_SPACE_MAX_SIZE_IN_BYTES: u64 = (i32::MAX as u64) * 8;

/// Smi-значение размера FreeSpace (SetSize): размер больше двух слов и
/// кратен слову (DCHECK оригинала как assert).
pub fn free_space_smi_value_of(size: i32) -> i32 {
    assert!(size > 2 * K_TAGGED_SIZE, "FreeSpace::SetSize: размер больше двух слов");
    assert_eq!(size % K_TAGGED_SIZE, 0, "FreeSpace::SetSize: размер кратен слову");
    size / K_TAGGED_SIZE
}

/// Размер FreeSpace в байтах из Smi-значения (size()).
pub const fn free_space_size_of(smi_value: i32) -> i32 {
    smi_value * K_TAGGED_SIZE
}

/// Вид объекта, создаваемого на месте свободного места.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum FillerKind {
    /// Нулевой размер: ничего не создаётся.
    Noop,
    /// Однословный filler.
    OnePointer,
    /// Двухсловный filler и число очищаемых слов.
    TwoPointer {
        /// Слов после заголовка при очистке памяти.
        clear_words: i32,
    },
    /// Полноценный FreeSpace с размером и числом очищаемых слов.
    FreeSpace {
        /// Размер в байтах.
        size: i32,
        /// Слов после заголовка при очистке памяти.
        clear_words: i32,
    },
}

/// CreateFillerObjectAt: нулевой размер ничего не делает, слово и два
/// слова получают специальные карты filler-ов, больше двух слов —
/// FreeSpace с размером; очистка памяти заполняет слова после заголовка.
pub fn filler_kind_of(size: i32, clear_memory_mode: bool) -> FillerKind {
    if size == 0 {
        return FillerKind::Noop;
    }
    if size == K_TAGGED_SIZE {
        return FillerKind::OnePointer;
    }
    if size == 2 * K_TAGGED_SIZE {
        return FillerKind::TwoPointer {
            clear_words: if clear_memory_mode { size / K_TAGGED_SIZE - 1 } else { 0 },
        };
    }
    assert!(size > 2 * K_TAGGED_SIZE, "CreateFillerObjectAt: размер больше двух слов");
    FillerKind::FreeSpace {
        size,
        clear_words: if clear_memory_mode { size / K_TAGGED_SIZE - 2 } else { 0 },
    }
}

/// Кодировка next FreeSpace в external code space режиме: null даёт
/// Smi ноль, иначе различие адресов, делённое на выравнивание
/// (DCHECK выровненности как assert).
pub fn next_diff_smi_of(next_ptr: Option<usize>, this_ptr: usize) -> i32 {
    match next_ptr {
        None => 0,
        Some(next) => {
            let diff = next as i64 - this_ptr as i64;
            assert_eq!(diff % K_TAGGED_SIZE as i64, 0, "FreeSpace::SetNext: различие выровнено");
            (diff / K_TAGGED_SIZE as i64) as i32
        }
    }
}

#[cfg(test)]
mod tests {
    use super::super::free_space::*;

    /// Проверяет кодировку размера FreeSpace в Smi.
    #[test]
    fn size_encoding() {
        assert_eq!(free_space_smi_value_of(24), 3);
        assert_eq!(free_space_size_of(3), 24);
        assert_eq!(K_FREE_SPACE_MAX_SIZE_IN_BYTES, (i32::MAX as u64) * 8);
    }

    /// Проверяет паники слишком малого и невыровненного размера (DCHECK оригинала).
    #[test]
    #[should_panic]
    fn too_small_size_panics() {
        let _ = free_space_smi_value_of(16);
    }

    /// Невыровненный размер падает по DCHECK оригинала.
    #[test]
    #[should_panic]
    fn unaligned_size_panics() {
        let _ = free_space_smi_value_of(25);
    }

    /// Проверяет выбор вида filler по размеру и режиму очистки.
    #[test]
    fn filler_kinds() {
        assert_eq!(filler_kind_of(0, true), FillerKind::Noop);
        assert_eq!(filler_kind_of(8, true), FillerKind::OnePointer);
        assert_eq!(filler_kind_of(16, false), FillerKind::TwoPointer { clear_words: 0 });
        assert_eq!(filler_kind_of(16, true), FillerKind::TwoPointer { clear_words: 1 });
        assert_eq!(filler_kind_of(24, false), FillerKind::FreeSpace { size: 24, clear_words: 0 });
        assert_eq!(filler_kind_of(24, true), FillerKind::FreeSpace { size: 24, clear_words: 1 });
        assert_eq!(filler_kind_of(40, true), FillerKind::FreeSpace { size: 40, clear_words: 3 });
    }

    /// Проверяет панику размера между 16 и кратными 8 (DCHECK_GT).
    #[test]
    #[should_panic]
    fn between_sizes_panics() {
        let _ = filler_kind_of(12, false);
    }

    /// Проверяет кодировку следующего FreeSpace (external code space ветка).
    #[test]
    fn next_diff_encoding() {
        assert_eq!(next_diff_smi_of(None, 0x1000), 0);
        assert_eq!(next_diff_smi_of(Some(0x1010), 0x1000), 2);
    }

    /// Проверяет панику невыровненного различия (DCHECK IsAligned).
    #[test]
    #[should_panic]
    fn next_diff_unaligned_panics() {
        let _ = next_diff_smi_of(Some(0x1004), 0x1000);
    }
}
