//! Поиск по `TransitionArray` из `transitions-inl.h` эталона R0:
//! сравнение уникальных имён указательно, бинарный поиск по хешам
//! Name при числе переходов больше 32 (линейный — для малых массивов
//! и concurrent-доступа), вставка по первому большему хешу.
//! Сортировка (Sort по деталям дескрипторов целевых Map) и
//! TransitionsAccessor-транзишены остаются слоями дескрипторов.


use super::name::hash_of;
use super::tagged::{Map, Name, Tagged, TransitionArray, Undefined};
use super::transition_array::{get_key_of, get_raw_target_of, number_of_transitions_of, K_MAX_ELEMENTS_FOR_LINEAR_SEARCH, K_TA_NOT_FOUND};

/// Сравнивает два имени для сортировки переходов (CompareNames эталона):
/// при разных указателях решает хеш, меньший хеш «меньше».
///
/// Вход: `key1`; `hash1`; `key2`; `hash2`. Выход: -1, 0 или 1.
/// Зависимости: нет. Побочные эффекты: нет.
pub fn compare_names_of(key1: Tagged<Name>, hash1: u32, key2: Tagged<Name>, hash2: u32) -> i32 {
    if key1.ptr() != key2.ptr() {
        if hash1 <= hash2 {
            -1
        } else {
            1
        }
    } else {
        0
    }
}

/// Линейный поиск имени по указательному равенству
/// (LinearSearchName эталона; возвращает пару индекс/вставка).
///
/// Вход: `array`; `name`. Выход: (индекс или kNotFound, вставка).
/// Зависимости: [`get_key_of`]. Побочные эффекты: нет.
///
/// # Safety
/// Объект обязан быть валидным TransitionArray; требование безопасности.
pub unsafe fn linear_search_name_of(array: Tagged<TransitionArray>, name: Tagged<Name>) -> (i32, i32) {
    // SAFETY: контракт функции — валидный TransitionArray.
    unsafe {
        let len = number_of_transitions_of(array);
        for i in 0..len {
            if get_key_of(array, i as u32) == name {
                return (i, i);
            }
        }
        (K_TA_NOT_FOUND, len)
    }
}

/// Бинарный поиск по хешам с линейным проходом коллизий
/// (BinarySearchName эталона; массив обязан быть отсортирован по хешам).
///
/// Вход: `array`; `name` с вычисленным хешем. Выход: (индекс или kNotFound, вставка).
/// Зависимости: [`get_key_of`], [`hash_of`].
/// Побочные эффекты: паника при числе переходов не больше порога линейного поиска.
///
/// # Safety
/// Объект обязан быть валидным TransitionArray; требование безопасности.
pub unsafe fn binary_search_name_of(array: Tagged<TransitionArray>, name: Tagged<Name>) -> (i32, i32) {
    // SAFETY: контракт функции — валидный TransitionArray.
    unsafe {
        let end = number_of_transitions_of(array);
        assert!(end > K_MAX_ELEMENTS_FOR_LINEAR_SEARCH as i32, "бинарный поиск только для больших массивов");
        let hash = hash_of(name);
        let mut lo: i32 = 0;
        let mut hi: i32 = end;
        while lo < hi {
            let mid = lo + (hi - lo) / 2;
            if hash_of(get_key_of(array, mid as u32)) < hash {
                lo = mid + 1;
            } else {
                hi = mid;
            }
        }
        let mut i = lo;
        while i < end {
            let entry = get_key_of(array, i as u32);
            if entry == name {
                return (i, i);
            }
            let entry_hash = hash_of(entry);
            if entry_hash != hash {
                let insertion = if entry_hash > hash { i } else { i + 1 };
                return (K_TA_NOT_FOUND, insertion);
            }
            i += 1;
        }
        (K_TA_NOT_FOUND, end)
    }
}

/// Поиск имени с выбором пути оригинала (SearchName эталона):
/// пустой массив, линейный при малом числе или concurrent, иначе бинарный.
///
/// Вход: `array`; `name` уникальное с вычисленным хешем; `concurrent`.
/// Выход: (индекс или kNotFound, вставка).
/// Зависимости: [`linear_search_name_of`], [`binary_search_name_of`]. Побочные эффекты: нет.
///
/// # Safety
/// Объект обязан быть валидным TransitionArray; требование безопасности.
pub unsafe fn search_name_of(array: Tagged<TransitionArray>, name: Tagged<Name>, concurrent_search: bool) -> (i32, i32) {
    // SAFETY: контракт функции — валидный TransitionArray.
    unsafe {
        let len = number_of_transitions_of(array);
        if len == 0 {
            return (K_TA_NOT_FOUND, 0);
        }
        if len <= K_MAX_ELEMENTS_FOR_LINEAR_SEARCH as i32 || concurrent_search {
            linear_search_name_of(array, name)
        } else {
            binary_search_name_of(array, name)
        }
    }
}

/// Тестовый вход поиска (SearchNameForTesting эталона, без concurrent).
///
/// Вход: `array`; `name`. Выход: (индекс или kNotFound, вставка).
/// Зависимости: [`search_name_of`]. Побочные эффекты: нет.
///
/// # Safety
/// Объект обязан быть валидным TransitionArray; требование безопасности.
pub unsafe fn search_name_for_testing_of(array: Tagged<TransitionArray>, name: Tagged<Name>) -> (i32, i32) {
    // SAFETY: контракт функции — валидный TransitionArray.
    unsafe {
        search_name_of(array, name, false)
    }
}

/// Проверяет порядок хешей и отсутствие дублей указателей ключей
/// (DEBUG-проверка IsSortedNoDuplicates эталона в части хешей/указателей;
/// сравнение деталей дескрипторов относится к слою Sort).
///
/// Вход: `array`. Выход: признак упорядоченности.
/// Зависимости: [`get_key_of`], [`hash_of`]. Побочные эффекты: нет.
///
/// # Safety
/// Объект обязан быть валидным TransitionArray; требование безопасности.
pub unsafe fn is_sorted_no_duplicates_of(array: Tagged<TransitionArray>) -> bool {
    // SAFETY: контракт функции — валидный TransitionArray.
    unsafe {
        let len = number_of_transitions_of(array);
        let mut previous_key: Option<Tagged<Name>> = None;
        let mut previous_hash: u32 = 0;
        for i in 0..len {
            let key = get_key_of(array, i as u32);
            let hash = hash_of(key);
            if let Some(previous) = previous_key {
                if key == previous || hash < previous_hash {
                    return false;
                }
            }
            previous_key = Some(key);
            previous_hash = hash;
        }
        true
    }
}

/// Цель перехода при живой ссылке: None при Smi-заглушке десериализации
/// и при undefined-цели (GetTargetIfExists эталона без isolate-зоны
/// десериализатора; undefined предоставляет слой корней).
///
/// Вход: `array`; `n` меньше числа переходов; `undefined`.
/// Выход: целевая Map или None.
/// Зависимости: [`get_raw_target_of`]. Побочные эффекты: паника вне счётчика.
///
/// # Safety
/// Объект обязан быть валидным TransitionArray; требование безопасности.
pub unsafe fn get_target_if_exists_of(
    array: Tagged<TransitionArray>,
    n: u32,
    undefined: Tagged<Undefined>,
) -> Option<Tagged<Map>> {
    // SAFETY: контракт функции — валидный TransitionArray.
    unsafe {
        let raw = get_raw_target_of(array, n);
        if raw.ptr() & 1 == 0 {
            return None;
        }
        if raw.ptr() == undefined.ptr() {
            return None;
        }
        Some(raw.unchecked_cast::<Map>())
    }
}

#[cfg(test)]
mod tests {
    use super::super::name::{create_hash_field_value, HashFieldType};
    use super::super::smi::from_int;
    use super::super::tagged::{Map, Name, Tagged, TransitionArray, Undefined};
    use super::super::transition_array::*;

    /// Буфер имени: map-слово + сырое поле хеша @8.
    #[repr(align(8))]
    struct NameBuffer([u8; 16]);
    /// Буфер TransitionArray на 83 элемента.
    #[repr(align(8))]
    struct Buffer([u8; 680]);

    /// Собирает массив из 40 ключей с возрастающими хешами 0,10,20,...
    ///
    /// Вход: нет. Выход: (буфер массива, буферы имён, указатели имён).
    /// Зависимости: нет. Побочные эффекты: нет.
    fn build_big_array() -> (Buffer, Vec<NameBuffer>, Vec<Tagged<Name>>) {
        let mut names: Vec<NameBuffer> = Vec::new();
        for i in 0..40u32 {
            names.push(NameBuffer([0u8; 16]));
            let field = create_hash_field_value(i * 10, HashFieldType::Hash);
            names[i as usize].0[8..12].copy_from_slice(&field.to_le_bytes());
        }
        let pointers: Vec<Tagged<Name>> = names
            .iter()
            .map(|buf| Tagged::<Name>::from_heap_address(std::ptr::addr_of!(buf.0) as usize))
            .collect();
        let mut array_buf = Buffer([0u8; 680]);
        let base = std::ptr::addr_of_mut!(array_buf.0) as usize;
        let array = Tagged::<TransitionArray>::from_heap_address(base);
        // SAFETY: буферы валидны, сборка завершена до взятия адресов.
        unsafe {
            std::ptr::write((base + 8) as *mut u32, 83);
            set_number_of_transitions_of(array, 40);
            for (i, key) in pointers.iter().enumerate() {
                let member = (base + 16 + to_key_index(i as u32) as usize * 8) as *mut usize;
                std::ptr::write(member, key.ptr());
            }
        }
        (array_buf, names, pointers)
    }

    /// Проверяет линейный и бинарный поиск, вставки и сортированность.
    #[test]
    fn transition_search_paths() {
        let (mut _array_buf, _names, pointers) = build_big_array();
        let base = std::ptr::addr_of_mut!(_array_buf.0) as usize;
        let array = Tagged::<TransitionArray>::from_heap_address(base);
        let mut absent_buf = NameBuffer([0u8; 16]);
        let absent_field = create_hash_field_value(175, HashFieldType::Hash);
        absent_buf.0[8..12].copy_from_slice(&absent_field.to_le_bytes());
        let absent = Tagged::<Name>::from_heap_address(std::ptr::addr_of!(absent_buf.0) as usize);
        let mut low_buf = NameBuffer([0u8; 16]);
        let low_field = create_hash_field_value(5, HashFieldType::Hash);
        low_buf.0[8..12].copy_from_slice(&low_field.to_le_bytes());
        let low = Tagged::<Name>::from_heap_address(std::ptr::addr_of!(low_buf.0) as usize);
        let mut high_buf = NameBuffer([0u8; 16]);
        let high_field = create_hash_field_value(999, HashFieldType::Hash);
        high_buf.0[8..12].copy_from_slice(&high_field.to_le_bytes());
        let high = Tagged::<Name>::from_heap_address(std::ptr::addr_of!(high_buf.0) as usize);
        // SAFETY: массив и имена внутри валидных буферов сборки.
        unsafe {
            assert!(is_sorted_no_duplicates_of(array));
            // Бинарный путь при 40 переходах.
            assert_eq!(search_name_of(array, pointers[17], false), (17, 17));
            assert_eq!(search_name_of(array, absent, false), (-1, 18));
            assert_eq!(search_name_of(array, low, false), (-1, 1));
            assert_eq!(search_name_of(array, high, false), (-1, 40));
            // Concurrent поиск всегда линейный: вставка в конец.
            assert_eq!(search_name_of(array, absent, true), (-1, 40));
            assert_eq!(search_name_of(array, pointers[3], true), (3, 3));
            assert_eq!(search_name_for_testing_of(array, pointers[39]), (39, 39));
            assert_eq!(compare_names_of(pointers[1], 10, pointers[1], 10), 0);
            assert_eq!(compare_names_of(pointers[1], 10, pointers[2], 20), -1);
            assert_eq!(compare_names_of(pointers[2], 20, pointers[1], 10), 1);
        }
    }

    /// Проверяет GetTargetIfExists для живой, Smi и undefined целей.
    #[test]
    fn get_target_if_exists_cases() {
        let (mut _array_buf, _names, _pointers) = build_big_array();
        let base = std::ptr::addr_of_mut!(_array_buf.0) as usize;
        let array = Tagged::<TransitionArray>::from_heap_address(base);
        let undefined = Tagged::<Undefined>::from_raw(0x1b01);
        let target = Tagged::<Map>::from_raw(0x1b03);
        // SAFETY: массив внутри валидного выровненного буфера.
        unsafe {
            let slot0 = (base + 16 + to_target_index(0) as usize * 8) as *mut usize;
            std::ptr::write(slot0, target.ptr());
            assert_eq!(get_target_if_exists_of(array, 0, undefined), Some(target));
            std::ptr::write(slot0, undefined.ptr());
            assert_eq!(get_target_if_exists_of(array, 0, undefined), None);
            std::ptr::write(slot0, from_int(0).ptr());
            assert_eq!(get_target_if_exists_of(array, 0, undefined), None);
        }
    }

    /// Проверяет обнаружение дубликата сортировки.
    #[test]
    fn sorted_check_detects_duplicate() {
        let (mut _array_buf, _names, pointers) = build_big_array();
        let base = std::ptr::addr_of_mut!(_array_buf.0) as usize;
        let array = Tagged::<TransitionArray>::from_heap_address(base);
        // SAFETY: массив внутри валидного выровненного буфера.
        unsafe {
            let slot5 = (base + 16 + to_key_index(5) as usize * 8) as *mut usize;
            std::ptr::write(slot5, pointers[4].ptr());
            assert!(!is_sorted_no_duplicates_of(array));
        }
    }
}
