//! Обновление существующей записи NameDictionary из `Dictionary::AtPut`
//! (objects.cc) эталона R0 поверх поиска раунда 196.
//!
//! Вход: слова таблицы вызывающего слоя, ключ Name, новое слово
//! значения, новые детали, sentinel-слова.
//! Выход: исход Updated с записью или NeedsAdd для слоя Add раунда 201.
//! Зависимости: [`super::name::hash_of`], [`super::hash_table::find_entry_of`].
//! Побочные эффекты: записывает value/details найденной записи.
//! Безопасности: unsafe функция требует валидные слова таблицы.


use super::hash_table::find_entry_of;
use super::name::hash_of;
use super::property_details::PropertyDetails;
use super::tagged::{Name, Tagged};

/// Исход AtPut эталона.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum AtPutOutcome {
    /// Запись найдена и обновлена (индекс записи).
    Updated {
        /// Индекс обновлённой записи.
        entry: u32,
    },
    /// Запись отсутствует: вызывающий выполняет Add.
    NeedsAdd,
}

/// AtPut эталона без isolate: поиск ключа (IsMatch уникального имени равен
/// идентичности слова, hole не совпадает), при находке запись значения и
/// деталей без копирования индекса перечисления; иначе NeedsAdd.
///
/// Вход: `words`; `key`; `value`; `details`; `undefined_word`/`hole_word`.
/// Выход: исход обновления.
/// Зависимости: [`hash_of`], [`find_entry_of`].
/// Побочные эффекты: записывает слова записи при находке.
///
/// # Safety
/// Слова обязаны быть валидной NameDictionary-таблицей вызывающего;
/// ключ обязан быть валидным Name; требование безопасности.
pub unsafe fn at_put_of(
    words: &mut [usize],
    key: Tagged<Name>,
    value: usize,
    details: PropertyDetails,
    undefined_word: usize,
    hole_word: usize,
) -> AtPutOutcome {
    // SAFETY: контракт функции — валидные слова таблицы вызывающего.
    unsafe {
        let capacity = super::smi::to_int(super::tagged::Tagged::<super::tagged::Object>::from_raw(words[2])) as u32;
        let hash = hash_of(key);
        let key_at = |entry: u32| words[(6 + entry * 3) as usize];
        let is_undefined = |word: usize| word == undefined_word;
        let is_the_hole = |word: usize| word == hole_word;
        let is_match = |word: usize| word == key.ptr();
        match find_entry_of(capacity, hash, false, &key_at, &is_undefined, &is_the_hole, &is_match) {
            None => AtPutOutcome::NeedsAdd,
            Some(entry) => {
                let k = (6 + entry * 3) as usize;
                words[k + 1] = value;
                words[k + 2] = details.as_smi().ptr();
                AtPutOutcome::Updated { entry }
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::super::name::{create_hash_field_value, HashFieldType};
    use super::super::name_dictionary_at_put::*;
    use super::super::property_details::{PropertyDetails, PropertyKind, PropertyConstness, NONE};
    use super::super::smi::from_int;
    use super::super::tagged::{Name, Tagged};

    /// Буфер имени на 16 байт.
    #[repr(align(8))]
    struct NameBuffer([u8; 16]);

    /// Создаёт имя с заданным хешем.
    fn make_name(buf: &mut NameBuffer, hash: u32) -> Tagged<Name> {
        let field = create_hash_field_value(hash, HashFieldType::Hash);
        buf.0[8..12].copy_from_slice(&field.to_le_bytes());
        Tagged::<Name>::from_heap_address(std::ptr::addr_of!(buf.0) as usize)
    }

    /// Слова таблицы ёмкости capacity с заголовком.
    fn empty_table(capacity: u32, undefined_word: usize) -> Vec<usize> {
        let mut words = vec![undefined_word; (6 + capacity * 3) as usize];
        words[0] = from_int(0).ptr();
        words[1] = from_int(0).ptr();
        words[2] = from_int(capacity as i32).ptr();
        words
    }

    /// Проверяет обновление значения и деталей существующей записи.
    #[test]
    fn at_put_updates_existing() {
        let mut k_buf = NameBuffer([0u8; 16]);
        let key = make_name(&mut k_buf, 5);
        let undefined_word = 0x4d01usize;
        let hole_word = 0x4d03usize;
        let mut words = empty_table(8, undefined_word);
        words[3] = from_int(3).ptr();
        words[6 + 15] = key.ptr();
        words[6 + 16] = 0x8501;
        words[6 + 17] = PropertyDetails::for_dictionary(PropertyKind::Data, NONE, PropertyConstness::Mutable, 1).as_smi().ptr();
        let new_details = PropertyDetails::for_dictionary(PropertyKind::Accessor, NONE, PropertyConstness::Const, 0);
        // SAFETY: слова таблицы валидны как NameDictionary теста.
        let outcome = unsafe { at_put_of(&mut words, key, 0x8503, new_details, undefined_word, hole_word) };
        assert_eq!(outcome, AtPutOutcome::Updated { entry: 5 });
        assert_eq!(words[6 + 15], key.ptr());
        assert_eq!(words[6 + 16], 0x8503);
        assert_eq!(words[6 + 17], new_details.as_smi().ptr());
        // Счётчики и next enumeration index не тронуты.
        assert_eq!(words[0], from_int(0).ptr());
        assert_eq!(words[3], from_int(3).ptr());
    }

    /// Проверяет отсутствие ключа: исход NeedsAdd без изменений.
    #[test]
    fn at_put_missing_needs_add() {
        let mut k_buf = NameBuffer([0u8; 16]);
        let mut other_buf = NameBuffer([0u8; 16]);
        let key = make_name(&mut k_buf, 2);
        let other = make_name(&mut other_buf, 3);
        let undefined_word = 0x4d01usize;
        let hole_word = 0x4d03usize;
        let mut words = empty_table(8, undefined_word);
        words[6 + 6] = other.ptr();
        words[6 + 7] = 0x8601;
        let before = words.clone();
        let details = PropertyDetails::for_dictionary(PropertyKind::Data, NONE, PropertyConstness::Mutable, 0);
        // SAFETY: слова таблицы валидны как NameDictionary теста.
        let outcome = unsafe { at_put_of(&mut words, key, 0x8603, details, undefined_word, hole_word) };
        assert_eq!(outcome, AtPutOutcome::NeedsAdd);
        assert_eq!(words, before);
    }

    /// Проверяет пропуск hole при поиске: hole не совпадает с ключом.
    #[test]
    fn at_put_skips_hole() {
        let mut k_buf = NameBuffer([0u8; 16]);
        let key = make_name(&mut k_buf, 4);
        let undefined_word = 0x4d01usize;
        let hole_word = 0x4d03usize;
        let mut words = empty_table(8, undefined_word);
        words[6 + 12] = hole_word;
        words[6 + 15] = key.ptr();
        words[6 + 16] = 0x8701;
        let details = PropertyDetails::for_dictionary(PropertyKind::Data, NONE, PropertyConstness::Mutable, 0);
        // SAFETY: слова таблицы валидны как NameDictionary теста.
        let outcome = unsafe { at_put_of(&mut words, key, 0x8703, details, undefined_word, hole_word) };
        assert_eq!(outcome, AtPutOutcome::Updated { entry: 5 });
        assert_eq!(words[6 + 16], 0x8703);
    }
}
