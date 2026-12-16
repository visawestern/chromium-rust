//! Перечисление NameDictionary из `BaseNameDictionary::IterationIndices`
//! и `NextEnumerationIndex` (objects.cc) эталона R0 поверх базы раунда 196.
//!
//! Вход: слова таблицы вызывающего слоя, ёмкость, sentinel-слова.
//! Выход: индексы записей в порядке перечисления и следующий индекс.
//! Зависимости: PropertyDetails (from_smi/dictionary_index/is_valid_index/
//! set_index) и `K_INITIAL_INDEX` существующего порта.
//! Побочные эффекты: при невалидном next index переназначает индексы
//! перечисления записей; паника при расхождении счётчика.
//! Безопасности: unsafe нет (все операции над словами).


use super::property_details::{PropertyDetails, K_INITIAL_INDEX};
use super::smi::to_int;
use super::tagged::{Object, Smi, Tagged};

/// IterationIndices эталона: индексы записей-ключей в порядке их индекса
/// перечисления (EnumIndexComparator), с DCHECK равенства длины и числа
/// элементов как assert.
///
/// Вход: `words`; `capacity`; `undefined_word`; `hole_word`.
/// Выход: упорядоченные индексы записей.
/// Зависимости: PropertyDetails::from_smi. Побочные эффекты: паника при
/// расхождении числа ключей со счётчиком элементов.
pub fn iteration_indices_of(words: &[usize], capacity: u32, undefined_word: usize, hole_word: usize) -> Vec<u32> {
    let mut indices: Vec<u32> = Vec::new();
    for entry in 0..capacity {
        let key = words[(6 + entry * 3) as usize];
        if key == undefined_word || key == hole_word {
            continue;
        }
        indices.push(entry);
    }
    let number_of_elements = to_int(Tagged::<Object>::from_raw(words[0]));
    assert_eq!(
        indices.len() as i32, number_of_elements,
        "IterationIndices: число ключей обязано совпасть со счётчиком элементов"
    );
    indices.sort_by_key(|entry| {
        let details_word = words[(6 + entry * 3 + 2) as usize];
        PropertyDetails::from_smi(Tagged::<Smi>::from_raw(details_word)).dictionary_index()
    });
    indices
}

/// NextEnumerationIndex эталона: валидный индекс возвращается как есть;
/// невалидный запускает переназначение индексов в порядке перечисления
/// (kInitialIndex + позиция) и возвращает kInitialIndex + длина;
/// поле next index не обновляется (immutable empty случай).
///
/// Вход: `words`; `capacity`; `undefined_word`; `hole_word`.
/// Выход: следующий индекс перечисления.
/// Зависимости: [`iteration_details_indices_of`], PropertyDetails.
/// Побочные эффекты: при невалидном индексе перезаписывает детали записей.
pub fn next_enumeration_index_of(words: &mut [usize], capacity: u32, undefined_word: usize, hole_word: usize) -> i32 {
    let index = to_int(Tagged::<Object>::from_raw(words[3]));
    if PropertyDetails::is_valid_index(index) {
        return index;
    }
    let order = iteration_details_indices_of(words, capacity, undefined_word, hole_word);
    let length = order.len();
    for (i, entry) in order.iter().enumerate() {
        let k = (6 + entry * 3) as usize;
        let details = PropertyDetails::from_smi(Tagged::<Smi>::from_raw(words[k + 2]));
        words[k + 2] = details.set_index(K_INITIAL_INDEX + i as i32).as_smi().ptr();
    }
    K_INITIAL_INDEX + length as i32
}

/// Внутренний обход IterationIndices для переназначения: индексы записей
/// в порядке перечисления с проверкой счётчика.
fn iteration_details_indices_of(words: &[usize], capacity: u32, undefined_word: usize, hole_word: usize) -> Vec<u32> {
    iteration_indices_of(words, capacity, undefined_word, hole_word)
}

#[cfg(test)]
mod tests {
    use super::super::name_dictionary_enumeration::*;
    use super::super::property_details::{PropertyDetails, PropertyKind, PropertyConstness, NONE};
    use super::super::smi::{from_int, to_int};
    use super::super::tagged::{Object, Tagged};

    /// Читает Smi-слово.
    fn smi(word: usize) -> i32 {
        to_int(Tagged::<Object>::from_raw(word))
    }

    /// Читает индекс перечисления из слова деталей.
    fn enum_index(word: usize) -> i32 {
        PropertyDetails::from_smi(Tagged::<super::super::tagged::Smi>::from_raw(word)).dictionary_index()
    }

    /// Таблица ёмкости capacity с unspecified-словами и заголовком.
    fn empty_table(capacity: u32, undefined_word: usize) -> Vec<usize> {
        let mut words = vec![undefined_word; (6 + capacity * 3) as usize];
        words[0] = from_int(0).ptr();
        words[1] = from_int(0).ptr();
        words[2] = from_int(capacity as i32).ptr();
        words
    }

    /// Детали с индексом перечисления.
    fn details_with_index(index: i32) -> PropertyDetails {
        PropertyDetails::for_dictionary(PropertyKind::Data, NONE, PropertyConstness::Mutable, index)
    }

    /// Проверяет порядок индексов записей по индексу перечисления.
    #[test]
    fn iteration_indices_sorted() {
        let undefined_word = 0x4d01usize;
        let hole_word = 0x4d03usize;
        let mut words = empty_table(8, undefined_word);
        words[0] = from_int(3).ptr();
        // Запись 2: enum 2; запись 5: enum 0; запись 7: enum 1; запись 6: hole.
        words[6 + 6] = hole_word;
        for (entry, index) in [(2u32, 2i32), (5, 0), (7, 1)] {
            let k = (6 + entry * 3) as usize;
            words[k] = 0x9100 + entry as usize;
            words[k + 1] = 0x9200 + entry as usize;
            words[k + 2] = details_with_index(index).as_smi().ptr();
        }
        let order = iteration_indices_of(&words, 8, undefined_word, hole_word);
        assert_eq!(order, vec![5, 7, 2]);
    }

    /// Проверяет панику при расхождении числа записей и счётчика (DCHECK_EQ оригинала).
    #[test]
    #[should_panic]
    fn iteration_indices_count_mismatch_panics() {
        let undefined_word = 0x4d01usize;
        let hole_word = 0x4d03usize;
        let mut words = empty_table(4, undefined_word);
        words[0] = from_int(2).ptr();
        words[6] = 0x9101;
        words[6 + 2] = details_with_index(1).as_smi().ptr();
        let _ = iteration_indices_of(&words, 4, undefined_word, hole_word);
    }

    /// Проверяет валидный next enumeration index без изменений.
    #[test]
    fn next_index_valid_untouched() {
        let undefined_word = 0x4d01usize;
        let hole_word = 0x4d03usize;
        let mut words = empty_table(4, undefined_word);
        words[3] = from_int(5).ptr();
        let before = words.clone();
        let next = next_enumeration_index_of(&mut words, 4, undefined_word, hole_word);
        assert_eq!(next, 5);
        assert_eq!(words, before);
    }

    /// Проверяет переназначение индексов при невалидном next index.
    #[test]
    fn next_index_regenerates() {
        let undefined_word = 0x4d01usize;
        let hole_word = 0x4d03usize;
        let mut words = empty_table(8, undefined_word);
        words[0] = from_int(3).ptr();
        words[3] = from_int(1 << 23).ptr();
        // Записи с индексами 3, 1, 2 в порядке записей 0, 1, 2.
        for (entry, index) in [(0u32, 3i32), (1, 1), (2, 2)] {
            let k = (6 + entry * 3) as usize;
            words[k] = 0x9300 + entry as usize;
            words[k + 1] = 0x9400 + entry as usize;
            words[k + 2] = details_with_index(index).as_smi().ptr();
        }
        let next = next_enumeration_index_of(&mut words, 8, undefined_word, hole_word);
        assert_eq!(next, 4);
        // Индексы переназначены по порядку перечисления: запись 1 → 1, запись 2 → 2, запись 0 → 3.
        assert_eq!(enum_index(words[6 + 2]), 3);
        assert_eq!(enum_index(words[6 + 5]), 1);
        assert_eq!(enum_index(words[6 + 8]), 2);
        // Сам next enumeration index не обновляется (immutable empty случай).
        assert_eq!(smi(words[3]), 1 << 23);
    }
}
