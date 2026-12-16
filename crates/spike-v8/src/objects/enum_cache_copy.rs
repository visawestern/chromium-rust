//! Копирование перечислимых ключей NameDictionary в хранилище из
//! `CommonCopyEnumKeysTo`/`CopyEnumKeysTo` (keys.cc) эталона R0.
//!
//! Вход: слова словаря и хранилища вызывающего слоя, режим сбора,
//! предикат символа и колбэк shadowing-ключа (accumulator слой).
//! Выход: хранилище индексов, отсортированное по индексу перечисления
//! и заменённое ключами записей.
//! Зависимости: PropertyDetails (from_smi/is_dont_enum/dictionary_index).
//! Побочные эффекты: записывает хранилище; паника при расхождении
//! длины хранилища и числа отобранных (CHECK_EQ оригинала).
//! Безопасности: unsafe нет.


use super::property_details::PropertyDetails;
use super::smi::from_int;
use super::tagged::{Object, Smi, Tagged};

/// CopyEnumKeysTo эталона для NameDictionary (не ordered): общий отбор
/// перечислимых не-символьных ключей в хранилище индексами записей с
/// shadowing-колбэком в режиме include prototypes, CHECK равенства
/// длины и числа отобранных, затем сортировка по индексу перечисления
/// и замена индексов ключами записей.
///
/// Вход: `words`; `capacity`; `storage`; `include_prototypes`;
/// `is_symbol`; `add_shadowing_key`; `undefined_word`; `hole_word`.
/// Выход: нет.
/// Зависимости: PropertyDetails::from_smi.
/// Побочные эффекты: записывает хранилище; паника при несовпадении.
#[allow(clippy::too_many_arguments)]
pub fn copy_enum_keys_to_of<S: Fn(usize) -> bool, A: FnMut(usize)>(
    words: &[usize],
    capacity: u32,
    storage: &mut [usize],
    include_prototypes: bool,
    is_symbol: &S,
    add_shadowing_key: &mut A,
    undefined_word: usize,
    hole_word: usize,
) {
    let length = storage.len() as u32;
    let mut properties = 0u32;
    for entry in 0..capacity {
        let k = (6 + entry * 3) as usize;
        let key = words[k];
        if key == undefined_word || key == hole_word {
            continue;
        }
        if is_symbol(key) {
            continue;
        }
        let details = PropertyDetails::from_smi(Tagged::<Smi>::from_raw(words[k + 2]));
        let mut is_shadowing_key = false;
        if details.is_dont_enum() {
            if include_prototypes {
                is_shadowing_key = true;
            } else {
                continue;
            }
        }
        if is_shadowing_key {
            add_shadowing_key(key);
            continue;
        }
        storage[properties as usize] = from_int(entry as i32).ptr();
        properties += 1;
        if !include_prototypes && properties == length {
            break;
        }
    }
    assert_eq!(length, properties, "CopyEnumKeysTo: длина хранилища обязана совпасть с числом отобранных");
    storage.sort_by_key(|word| {
        let entry = super::smi::to_int(Tagged::<Object>::from_raw(*word)) as u32;
        PropertyDetails::from_smi(Tagged::<Smi>::from_raw(words[(6 + entry * 3 + 2) as usize])).dictionary_index()
    });
    for slot in storage.iter_mut() {
        let entry = super::smi::to_int(Tagged::<Object>::from_raw(*slot)) as u32;
        *slot = words[(6 + entry * 3) as usize];
    }
}

#[cfg(test)]
mod tests {
    use super::super::enum_cache_copy::*;
    use super::super::property_details::{PropertyDetails, PropertyKind, PropertyConstness, DONT_ENUM, NONE};
    use super::super::smi::from_int;
    use std::cell::RefCell;

    /// Таблица ёмкости capacity с unspecified-словами и заголовком.
    fn empty_table(capacity: u32, undefined_word: usize) -> Vec<usize> {
        let mut words = vec![undefined_word; (6 + capacity * 3) as usize];
        words[0] = from_int(0).ptr();
        words[1] = from_int(0).ptr();
        words[2] = from_int(capacity as i32).ptr();
        words
    }

    /// Детали с индексом перечисления и атрибутами.
    fn details(attributes: u32, index: i32) -> PropertyDetails {
        PropertyDetails::for_dictionary(PropertyKind::Data, attributes, PropertyConstness::Mutable, index)
    }

    /// Проверяет порядок: перечислимые отбираются, не-перечислимые пропускаются,
    /// индекс перечисления определяет порядок, символы и hole/undefined пропускаются.
    #[test]
    fn copies_and_sorts_enumerable_keys() {
        let undefined_word = 0x4d01usize;
        let hole_word = 0x4d03usize;
        let mut words = empty_table(8, undefined_word);
        words[0] = from_int(4).ptr();
        // Запись 0: enumerable index 3; 1: symbol; 2: dont-enum; 3: hole;
        // 4: enumerable index 1; 5: enumerable index 2.
        for (entry, attrs, index) in [(0u32, NONE, 3i32), (1, NONE, 0), (2, DONT_ENUM, 0), (4, NONE, 1), (5, NONE, 2)] {
            let k = (6 + entry * 3) as usize;
            words[k] = 0xA000 + entry as usize;
            words[k + 1] = 0xB000 + entry as usize;
            words[k + 2] = details(attrs, index).as_smi().ptr();
        }
        words[6 + 3] = hole_word;
        let mut storage = vec![0usize; 3];
        let is_symbol = |word: usize| word == 0xA001;
        let shadowing: RefCell<Vec<usize>> = RefCell::new(Vec::new());
        let mut add_shadowing = |key: usize| shadowing.borrow_mut().push(key);
        copy_enum_keys_to_of(&words, 8, &mut storage, false, &is_symbol, &mut add_shadowing, undefined_word, hole_word);
        // Индексы перечисления 1,2,3 → ключи записей 4,5,0.
        assert_eq!(storage, vec![0xA004, 0xA005, 0xA000]);
        assert!(shadowing.borrow().is_empty());
    }

    /// Проверяет режим include prototypes: dont-enum уходит в shadowing.
    #[test]
    fn shadowing_keys_in_prototype_mode() {
        let undefined_word = 0x4d01usize;
        let hole_word = 0x4d03usize;
        let mut words = empty_table(4, undefined_word);
        words[0] = from_int(2).ptr();
        for (entry, attrs, index) in [(0u32, NONE, 1i32), (2, DONT_ENUM, 0)] {
            let k = (6 + entry * 3) as usize;
            words[k] = 0xC000 + entry as usize;
            words[k + 1] = 0xD000 + entry as usize;
            words[k + 2] = details(attrs, index).as_smi().ptr();
        }
        let mut storage = vec![0usize; 1];
        let is_symbol = |_word: usize| false;
        let shadowing: RefCell<Vec<usize>> = RefCell::new(Vec::new());
        let mut add_shadowing = |key: usize| shadowing.borrow_mut().push(key);
        copy_enum_keys_to_of(&words, 4, &mut storage, true, &is_symbol, &mut add_shadowing, undefined_word, hole_word);
        assert_eq!(storage, vec![0xC000]);
        assert_eq!(*shadowing.borrow(), vec![0xC002]);
    }

    /// Проверяет панику при расхождении длины хранилища и числа отобранных (CHECK_EQ).
    #[test]
    #[should_panic]
    fn length_mismatch_panics() {
        let undefined_word = 0x4d01usize;
        let hole_word = 0x4d03usize;
        let mut words = empty_table(4, undefined_word);
        words[0] = from_int(1).ptr();
        words[6] = 0xE001;
        words[6 + 2] = details(NONE, 1).as_smi().ptr();
        let mut storage = vec![0usize; 2];
        let is_symbol = |_word: usize| false;
        let mut add_shadowing = |_key: usize| {};
        copy_enum_keys_to_of(&words, 4, &mut storage, false, &is_symbol, &mut add_shadowing, undefined_word, hole_word);
    }
}
