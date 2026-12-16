//! Удаление записи NameDictionary из `Dictionary::DeleteEntry`/
//! `ClearEntry`/`ElementRemoved` (objects.cc, dictionary-inl.h, hash-table.h)
//! эталона R0 поверх шагов раундов 196-201.
//!
//! Вход: слова таблицы и таблицы уменьшения вызывающего слоя, индекс
//! удаляемой записи, sentinel-слова, признак молодого поколения.
//! Выход: исход с использованной таблицей и ёмкостью.
//! Зависимости: PropertyDetails (from_smi/is_configurable/empty),
//! `element_removed_of` раунда 198, `shrink_decision_of` раунда 200 и
//! Rehash/заголовок раунда 199.
//! Побочные эффекты: записывает hole в ключ/значение, пустые детали и
//! счётчики; при уменьшении заполняет таблицу уменьшения.
//! Безопасности: unsafe функция требует валидные слова таблиц.


use super::name_dictionary_growth::{dictionary_length_for_capacity_of, init_dictionary_header_of, rehash_into_of};
use super::name_dictionary_shrink::{shrink_decision_of, ShrinkDecision, K_MIN_SHRINK_CAPACITY};
use super::property_details::PropertyDetails;
use super::smi::to_int;
use super::tagged::{Object, Smi, Tagged};

/// Таблица результата удаления.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum DeleteTable {
    /// Текущая таблица (уменьшения не было).
    Current,
    /// Таблица уменьшения вызывающего (Shrink выполнен).
    Shrunk,
}

/// Исход удаления записи.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct DeleteOutcome {
    /// Удалённая запись.
    pub entry: u32,
    /// Таблица результата.
    pub table: DeleteTable,
    /// Ёмкость таблицы результата.
    pub new_capacity: u32,
}

/// DeleteEntry эталона без isolate: DCHECK configurable (entry size 3),
/// ClearEntry (ключ и значение в hole, пустые детали), ElementRemoved
/// и Shrink таблицы с Rehash в предоставленную таблицу уменьшения.
///
/// Вход: `words`; `shrink_words` (нужна при уменьшении); `entry`;
/// `undefined_word`/`hole_word`; `in_young_generation`.
/// Выход: исход удаления.
/// Зависимости: [`shrink_decision_of`], [`rehash_into_of`].
/// Побочные эффекты: записывает таблицы; паника при удалении
/// не-configurable записи (DCHECK оригинала).
///
/// # Safety
/// Слова обязаны быть валидными NameDictionary-таблицами вызывающего;
/// требование безопасности.
pub unsafe fn delete_entry_of(
    words: &mut [usize],
    shrink_words: &mut [usize],
    entry: u32,
    undefined_word: usize,
    hole_word: usize,
    in_young_generation: bool,
) -> DeleteOutcome {
    // SAFETY: контракт функции — валидные слова таблиц вызывающего.
    unsafe {
        let k = (6 + entry * 3) as usize;
        let details = PropertyDetails::from_smi(Tagged::<Smi>::from_raw(words[k + 2]));
        assert!(details.is_configurable(), "DeleteEntry: запись обязана быть configurable");
        assert!(words[k] != undefined_word && words[k] != hole_word, "DeleteEntry: ключ записи обязан существовать");
        words[k] = hole_word;
        words[k + 1] = hole_word;
        words[k + 2] = PropertyDetails::empty().as_smi().ptr();
        let nof = to_int(Tagged::<Object>::from_raw(words[0]));
        let nod = to_int(Tagged::<Object>::from_raw(words[1]));
        let (new_nof, new_nod) = super::name_dictionary::element_removed_of(nof, nod);
        words[0] = super::smi::from_int(new_nof).ptr();
        words[1] = super::smi::from_int(new_nod).ptr();
        let capacity = to_int(Tagged::<Object>::from_raw(words[2])) as u32;
        match shrink_decision_of(capacity, new_nof, 0, K_MIN_SHRINK_CAPACITY, in_young_generation) {
            ShrinkDecision::Keep => DeleteOutcome {
                entry,
                table: DeleteTable::Current,
                new_capacity: capacity,
            },
            ShrinkDecision::Shrink { new_capacity, .. } => {
                assert_eq!(
                    shrink_words.len() as u32,
                    dictionary_length_for_capacity_of(new_capacity),
                    "DeleteEntry: буфер уменьшения обязан соответствовать новой ёмкости"
                );
                init_dictionary_header_of(shrink_words, new_capacity);
                rehash_into_of(words, shrink_words, capacity, undefined_word, hole_word);
                DeleteOutcome {
                    entry,
                    table: DeleteTable::Shrunk,
                    new_capacity,
                }
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::super::name::{create_hash_field_value, HashFieldType};
    use super::super::name_dictionary_delete::*;
    use super::super::property_details::{PropertyDetails, PropertyKind, PropertyConstness, NONE};
    use super::super::smi::{from_int, to_int};
    use super::super::tagged::{Name, Object, Tagged};

    /// Буфер имени на 16 байт.
    #[repr(align(8))]
    struct NameBuffer([u8; 16]);

    /// Создаёт имя с заданным хешем.
    fn make_name(buf: &mut NameBuffer, hash: u32) -> Tagged<Name> {
        let field = create_hash_field_value(hash, HashFieldType::Hash);
        buf.0[8..12].copy_from_slice(&field.to_le_bytes());
        Tagged::<Name>::from_heap_address(std::ptr::addr_of!(buf.0) as usize)
    }

    /// Читает Smi-слово.
    fn smi(word: usize) -> i32 {
        to_int(Tagged::<Object>::from_raw(word))
    }

    /// Пустые слова таблицы ёмкости capacity.
    fn empty_table(capacity: u32, undefined_word: usize) -> Vec<usize> {
        let mut words = vec![undefined_word; (6 + capacity * 3) as usize];
        words[0] = from_int(0).ptr();
        words[1] = from_int(0).ptr();
        words[2] = from_int(capacity as i32).ptr();
        words
    }

    /// Проверяет удаление без уменьшения: hole в ключе/значении, пустые детали, счётчики.
    #[test]
    fn delete_without_shrink() {
        let mut k_buf = NameBuffer([0u8; 16]);
        let key = make_name(&mut k_buf, 5);
        let undefined_word = 0x4d01usize;
        let hole_word = 0x4d03usize;
        let mut words = empty_table(16, undefined_word);
        words[0] = from_int(1).ptr();
        let details = PropertyDetails::for_dictionary(PropertyKind::Data, NONE, PropertyConstness::Mutable, 1);
        words[6 + 15] = key.ptr();
        words[6 + 16] = 0x8201;
        words[6 + 17] = details.as_smi().ptr();
        let mut shrink = vec![];
        // SAFETY: слова таблиц валидны как NameDictionary теста.
        let outcome = unsafe { delete_entry_of(&mut words, &mut shrink, 5, undefined_word, hole_word, true) };
        assert_eq!(outcome.table, DeleteTable::Current);
        assert_eq!(outcome.entry, 5);
        assert_eq!(smi(words[0]), 0);
        assert_eq!(smi(words[1]), 1);
        assert_eq!(words[6 + 15], hole_word);
        assert_eq!(words[6 + 16], hole_word);
        assert_eq!(words[6 + 17], PropertyDetails::empty().as_smi().ptr());
    }

    /// Проверяет уменьшение: rehash живых записей в предоставленную таблицу.
    #[test]
    fn delete_with_shrink() {
        let mut k0_buf = NameBuffer([0u8; 16]);
        let mut k1_buf = NameBuffer([0u8; 16]);
        let k0 = make_name(&mut k0_buf, 0);
        let k1 = make_name(&mut k1_buf, 1);
        let undefined_word = 0x4d01usize;
        let hole_word = 0x4d03usize;
        let mut words = empty_table(64, undefined_word);
        words[0] = from_int(2).ptr();
        let details = PropertyDetails::for_dictionary(PropertyKind::Data, NONE, PropertyConstness::Mutable, 1);
        words[6] = k0.ptr();
        words[7] = 0x8301;
        words[8] = details.as_smi().ptr();
        words[9] = k1.ptr();
        words[10] = 0x8303;
        words[11] = details.as_smi().ptr();
        // Ёмкость 64, после удаления 1 элемент: 1 <= 16 → ComputeCapacity(1)=4 < 16 → Keep.
        let mut shrink = vec![];
        // SAFETY: слова таблиц валидны как NameDictionary теста.
        let outcome = unsafe { delete_entry_of(&mut words, &mut shrink, 0, undefined_word, hole_word, true) };
        assert_eq!(outcome.table, DeleteTable::Current);
        // Ёмкость 64, после удаления 16 элементов: 16 <= 16 → ComputeCapacity(16)=32 >= 16 → Shrink.
        let mut words2 = empty_table(64, undefined_word);
        words2[0] = from_int(17).ptr();
        for entry in 0..17u32 {
            let idx = (6 + entry * 3) as usize;
            words2[idx] = if entry == 0 { k0.ptr() } else { k1.ptr() };
            words2[idx + 1] = 0x8400 + entry as usize;
            words2[idx + 2] = details.as_smi().ptr();
        }
        let mut shrink2 = vec![undefined_word; 102];
        // SAFETY: слова таблиц валидны как NameDictionary теста.
        let outcome = unsafe { delete_entry_of(&mut words2, &mut shrink2, 0, undefined_word, hole_word, true) };
        assert_eq!(outcome.table, DeleteTable::Shrunk);
        assert_eq!(outcome.new_capacity, 32);
        assert_eq!(smi(shrink2[0]), 16);
        assert_eq!(smi(shrink2[1]), 0);
        assert_eq!(smi(shrink2[2]), 32);
    }

    /// Проверяет панику удаления не-configurable свойства (DCHECK оригинала).
    #[test]
    #[should_panic]
    fn delete_non_configurable_panics() {
        let mut k_buf = NameBuffer([0u8; 16]);
        let key = make_name(&mut k_buf, 5);
        let undefined_word = 0x4d01usize;
        let hole_word = 0x4d03usize;
        let mut words = empty_table(16, undefined_word);
        let details = PropertyDetails::for_dictionary(PropertyKind::Data, 4, PropertyConstness::Mutable, 1);
        words[6 + 15] = key.ptr();
        words[6 + 17] = details.as_smi().ptr();
        let mut shrink = vec![];
        // SAFETY: слова валидны; паника ожидаема по DCHECK оригинала.
        unsafe {
            let _ = delete_entry_of(&mut words, &mut shrink, 5, undefined_word, hole_word, true);
        }
    }
}
