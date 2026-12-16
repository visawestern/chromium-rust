//! Оставшиеся стратегии `StringSearch` (string-search.h) эталона R0:
//! таблицы сдвигов, `InitialSearch`, `BoyerMooreHorspoolSearch`,
//! `BoyerMooreSearch` и диспетчер `Search`.
//!
//! Вход: срезы шаблона и строки, начальный индекс и таблицы сдвигов
//! вызывающего слоя.
//! Выход: индекс найденного шаблона или −1.
//! Зависимости: [`super::string_search`].
//! Побочные эффекты: заполняет предоставленные таблицы.
//! Таблицы в эталоне живут на Isolate и смещены на start; здесь они
//! передаются срезами вызывающего слоя с той же индексацией [i − start].
//! Безопасности: unsafe нет, все операции над срезами.


use super::string_search::{
    find_first_character_of, linear_search_of, search_strategy_of,
    single_char_search_of, SearchChar, SearchStrategy,
};

/// Размер латинского алфавита таблиц (kLatin1AlphabetSize).
pub const K_LATIN1_ALPHABET_SIZE: usize = 256;
/// Размер uc16-алфавита таблиц (kUC16AlphabetSize).
pub const K_UC16_ALPHABET_SIZE: usize = 256;
/// Максимальный сдвиг таблиц Boyer-Moore (kBMMaxShift).
pub const K_BM_MAX_SHIFT: i32 = 250;

/// Таблицы сдвигов, принадлежащие слою вызывающего (Isolate эталона).
pub struct SearchTables<'a> {
    /// Таблица плохих символов длиной AlphabetSize.
    pub bad_char_occurrence: &'a mut [i32],
    /// Смещена на start: индекс = позиция шаблона в [start, pattern_length].
    pub good_suffix_shift: &'a mut [i32],
    /// Смещена на start: рабочий стек построения.
    pub suffix_table: &'a mut [i32],
}

/// start_ эталона: max(0, длина шаблона − kBMMaxShift).
pub const fn start_of(pattern_length: i32) -> i32 {
    if pattern_length > K_BM_MAX_SHIFT {
        pattern_length - K_BM_MAX_SHIFT
    } else {
        0
    }
}

/// AlphabetSize эталона: обе ветви (Latin1/UC16) дают 256.
pub fn alphabet_size_of<P: SearchChar>() -> usize {
    if P::char_size() == 1 {
        K_LATIN1_ALPHABET_SIZE
    } else {
        K_UC16_ALPHABET_SIZE
    }
}

/// CharOccurrence эталона: прямое обращение для однобайтной строки,
/// отказ для не-Latin1 символа в ней, класс эквивалентности по модулю
/// алфавита для двухбайтных.
pub fn char_occurrence_of<P: SearchChar, S: SearchChar>(
    bad_char_occurrence: &[i32],
    char_code: S,
) -> i32 {
    if S::char_size() == 1 {
        return bad_char_occurrence[char_code.as_u16() as usize];
    }
    if P::char_size() == 1 {
        if char_code.as_u16() > 0xFF {
            return -1;
        }
        return bad_char_occurrence[char_code.as_u16() as usize];
    }
    bad_char_occurrence[(char_code.as_u16() as usize) % K_UC16_ALPHABET_SIZE]
}

/// PopulateBoyerMooreHorspoolTable эталона: заполнение таблицы плохих
/// символов по последним kBMMaxShift позициям шаблона, последний символ
/// не входит.
pub fn populate_boyer_moore_horspool_table_of<P: SearchChar>(
    pattern: &[P],
    tables: &mut SearchTables,
) {
    let pattern_length = pattern.len() as i32;
    let start = start_of(pattern_length);
    let table_size = alphabet_size_of::<P>();
    assert!(
        tables.bad_char_occurrence.len() >= table_size,
        "PopulateBoyerMooreHorspoolTable: таблица на алфавит"
    );
    let bad_char_occurrence = &mut tables.bad_char_occurrence[..table_size];
    if start == 0 {
        bad_char_occurrence.fill(-1);
    } else {
        bad_char_occurrence.fill(start - 1);
    }
    for i in start..pattern_length - 1 {
        let c = pattern[i as usize].as_u16() as usize;
        let bucket = if P::char_size() == 1 { c } else { c % table_size };
        bad_char_occurrence[bucket] = i;
    }
}

/// PopulateBoyerMooreTable эталона: хорошие суффиксы и сдвиги; таблицы
/// смещены на start, индекс эталона i соответствует [i − start].
pub fn populate_boyer_moore_table_of<P: SearchChar>(pattern: &[P], tables: &mut SearchTables) {
    let pattern_length = pattern.len() as i32;
    let start = start_of(pattern_length);
    let length = pattern_length - start;
    assert!(
        tables.good_suffix_shift.len() as i32 > length,
        "PopulateBoyerMooreTable: good suffix на длину"
    );
    assert!(
        tables.suffix_table.len() as i32 > length,
        "PopulateBoyerMooreTable: suffix на длину"
    );
    let shift_table = &mut tables.good_suffix_shift;
    let suffix_table = &mut tables.suffix_table;

    for i in start..pattern_length {
        shift_table[(i - start) as usize] = length;
    }
    shift_table[length as usize] = 1;
    suffix_table[length as usize] = pattern_length + 1;

    if pattern_length <= start {
        return;
    }

    let last_char = pattern[pattern.len() - 1];
    let mut suffix = pattern_length + 1;
    {
        let mut i = pattern_length;
        while i > start {
            let c = pattern[(i - 1) as usize];
            while suffix <= pattern_length
                && c.as_u16() != pattern[(suffix - 1) as usize].as_u16()
            {
                if shift_table[(suffix - start) as usize] == length {
                    shift_table[(suffix - start) as usize] = suffix - i;
                }
                suffix = suffix_table[(suffix - start) as usize];
            }
            i -= 1;
            suffix -= 1;
            suffix_table[(i - start) as usize] = suffix;
            if suffix == pattern_length {
                while i > start
                    && pattern[(i - 1) as usize].as_u16() != last_char.as_u16()
                {
                    if shift_table[length as usize] == length {
                        shift_table[length as usize] = pattern_length - i;
                    }
                    i -= 1;
                    suffix_table[(i - start) as usize] = pattern_length;
                }
                if i > start {
                    i -= 1;
                    suffix -= 1;
                    suffix_table[(i - start) as usize] = suffix;
                }
            }
        }
    }
    if suffix < pattern_length {
        let mut i = start;
        while i <= pattern_length {
            if shift_table[(i - start) as usize] == length {
                shift_table[(i - start) as usize] = suffix - start;
            }
            if i == suffix {
                suffix = suffix_table[(suffix - start) as usize];
            }
            i += 1;
        }
    }
}

/// BoyerMooreSearch эталона: сравнение с конца, сдвиги по таблицам
/// плохого символа и хорошего суффикса, откат на BMH-сдвиг при глубоком
/// совпадении.
pub fn boyer_moore_search_of<P: SearchChar, S: SearchChar>(
    pattern: &[P],
    subject: &[S],
    start_index: i32,
    tables: &SearchTables,
) -> i32 {
    let subject_length = subject.len() as i32;
    let pattern_length = pattern.len() as i32;
    let start = start_of(pattern_length);
    let bad_char_occurrence = &*tables.bad_char_occurrence;
    let good_suffix_shift = &*tables.good_suffix_shift;
    let last_char = pattern[pattern.len() - 1];
    let mut index = start_index;
    while index <= subject_length - pattern_length {
        let mut j = pattern_length - 1;
        let mut c;
        loop {
            c = subject[(index + j) as usize].as_u16();
            if last_char.as_u16() == c {
                break;
            }
            let shift = j - char_occurrence_of::<P, S>(bad_char_occurrence, S::from_u16(c));
            index += shift;
            if index > subject_length - pattern_length {
                return -1;
            }
        }
        loop {
            if j < 0 {
                break;
            }
            c = subject[(index + j) as usize].as_u16();
            if pattern[j as usize].as_u16() != c {
                break;
            }
            j -= 1;
        }
        if j < 0 {
            return index;
        }
        if j < start {
            // Слишком глубокое совпадение: откат на BMH-сдвиг.
            index += pattern_length
                - 1
                - char_occurrence_of::<P, S>(
                    bad_char_occurrence,
                    S::from_u16(last_char.as_u16()),
                );
        } else {
            let good_suffix_shift = good_suffix_shift[(j + 1 - start) as usize];
            let bad_char_occurrence_j =
                char_occurrence_of::<P, S>(bad_char_occurrence, S::from_u16(c));
            let mut shift = j - bad_char_occurrence_j;
            if good_suffix_shift > shift {
                shift = good_suffix_shift;
            }
            index += shift;
        }
    }
    -1
}

/// BoyerMooreHorspoolSearch эталона: сдвиг по таблице плохого символа
/// последнего символа, при накопленной «плохости» переход к Boyer-Moore.
pub fn boyer_moore_horspool_search_of<P: SearchChar, S: SearchChar>(
    pattern: &[P],
    subject: &[S],
    start_index: i32,
    tables: &mut SearchTables,
) -> i32 {
    let subject_length = subject.len() as i32;
    let pattern_length = pattern.len() as i32;
    let mut badness = -pattern_length;
    let last_char = pattern[pattern.len() - 1];
    let last_char_shift = {
        let occurrence = char_occurrence_of::<P, S>(
            tables.bad_char_occurrence,
            S::from_u16(last_char.as_u16()),
        );
        pattern_length - 1 - occurrence
    };
    let mut index = start_index;
    while index <= subject_length - pattern_length {
        let mut j = pattern_length - 1;
        let mut subject_char;
        loop {
            subject_char = subject[(index + j) as usize].as_u16();
            if last_char.as_u16() == subject_char {
                break;
            }
            let occurrence = char_occurrence_of::<P, S>(
                tables.bad_char_occurrence,
                S::from_u16(subject_char),
            );
            let shift = j - occurrence;
            index += shift;
            badness += 1 - shift;
            if index > subject_length - pattern_length {
                return -1;
            }
        }
        j -= 1;
        loop {
            if j < 0 {
                break;
            }
            if pattern[j as usize].as_u16() != subject[(index + j) as usize].as_u16() {
                break;
            }
            j -= 1;
        }
        if j < 0 {
            return index;
        }
        index += last_char_shift;
        badness += (pattern_length - j) - last_char_shift;
        if badness > 0 {
            populate_boyer_moore_table_of(pattern, tables);
            return boyer_moore_search_of(pattern, subject, index, tables);
        }
    }
    -1
}

/// InitialSearch эталона: линейная фаза с «плохостью»; при накоплении
/// переходит на BMH с заполненной таблицей.
pub fn initial_search_of<P: SearchChar, S: SearchChar>(
    pattern: &[P],
    subject: &[S],
    index: i32,
    tables: &mut SearchTables,
) -> i32 {
    let pattern_length = pattern.len() as i32;
    let mut badness = -10 - (pattern_length << 2);
    let mut i = index;
    let n = subject.len() as i32 - pattern_length;
    while i <= n {
        badness += 1;
        if badness <= 0 {
            i = find_first_character_of(pattern, subject, i);
            if i == -1 {
                return -1;
            }
            assert!(i <= n, "InitialSearch: найденная позиция в пределах");
            let mut j = 1usize;
            loop {
                if pattern[j].as_u16() != subject[i as usize + j].as_u16() {
                    break;
                }
                j += 1;
                if j >= pattern.len() {
                    break;
                }
            }
            if j == pattern.len() {
                return i;
            }
            badness += j as i32;
        } else {
            populate_boyer_moore_horspool_table_of(pattern, tables);
            return boyer_moore_horspool_search_of(pattern, subject, i, tables);
        }
        i += 1;
    }
    -1
}

/// Search эталона: выбор стратегии конструктором и её исполнение.
pub fn search_of<P: SearchChar, S: SearchChar>(
    pattern: &[P],
    subject: &[S],
    index: i32,
    tables: &mut SearchTables,
) -> i32 {
    match search_strategy_of(
        pattern.len() as i32,
        P::char_size(),
        S::char_size(),
        P::content_is_one_byte(pattern),
    ) {
        SearchStrategy::Fail => -1,
        SearchStrategy::SingleChar => single_char_search_of(pattern, subject, index),
        SearchStrategy::Linear => linear_search_of(pattern, subject, index),
        SearchStrategy::Initial => initial_search_of(pattern, subject, index, tables),
    }
}

#[cfg(test)]
mod tests {
    use super::super::string_search::SearchChar;
    use super::super::string_search_boyer_moore::*;

    /// Аллоцирует таблицы под шаблон длины `pattern_length`.
    fn with_tables<R>(pattern_length: usize, f: impl FnOnce(&mut SearchTables) -> R) -> R {
        let start = start_of(pattern_length as i32) as usize;
        let table_length = pattern_length - start + 1;
        let mut bad_char_occurrence = vec![-1i32; K_UC16_ALPHABET_SIZE];
        let mut good_suffix_shift = vec![0i32; table_length];
        let mut suffix_table = vec![0i32; table_length];
        let mut tables = SearchTables {
            bad_char_occurrence: &mut bad_char_occurrence,
            good_suffix_shift: &mut good_suffix_shift,
            suffix_table: &mut suffix_table,
        };
        f(&mut tables)
    }

    /// Наивный поиск для сверки.
    fn naive<A: SearchChar, B: SearchChar>(pattern: &[A], subject: &[B], start: usize) -> i32 {
        if pattern.is_empty() || pattern.len() > subject.len() || start > subject.len() - pattern.len() {
            return -1;
        }
        for i in start..=subject.len() - pattern.len() {
            if (0..pattern.len()).all(|j| pattern[j].as_u16() == subject[i + j].as_u16()) {
                return i as i32;
            }
        }
        -1
    }

    /// Проверяет CharOccurrence для всех комбинаций ширин.
    #[test]
    fn char_occurrence() {
        let mut table = [-1i32; K_UC16_ALPHABET_SIZE];
        table[b'b' as usize] = 3;
        assert_eq!(char_occurrence_of::<u8, u8>(&table, b'b'), 3);
        assert_eq!(char_occurrence_of::<u8, u8>(&table, b'c'), -1);
        assert_eq!(char_occurrence_of::<u16, u8>(&table, 0x41), table[0x41]);
        assert_eq!(char_occurrence_of::<u8, u16>(&table, 0x4F60), -1);
        assert_eq!(char_occurrence_of::<u8, u16>(&table, 0x41), table[0x41]);
        assert_eq!(char_occurrence_of::<u16, u16>(&table, 0x4F60), table[0x60]);
    }

    /// Проверяет заполнение BMH-таблицы: последний экземпляр класса
    /// регистрируется, последний символ шаблона не входит.
    #[test]
    fn populate_bmh() {
        with_tables(4, |tables| {
            populate_boyer_moore_horspool_table_of(b"abca", tables);
            assert_eq!(tables.bad_char_occurrence[b'a' as usize], 0);
            assert_eq!(tables.bad_char_occurrence[b'b' as usize], 1);
            assert_eq!(tables.bad_char_occurrence[b'c' as usize], 2);
            assert_eq!(tables.bad_char_occurrence[b'z' as usize], -1);
        });
    }

    /// Проверяет старт таблиц: смещение шаблона сверх kBM_maxShift.
    #[test]
    fn start_offset() {
        assert_eq!(start_of(4), 0);
        assert_eq!(start_of(250), 0);
        assert_eq!(start_of(251), 1);
        assert_eq!(start_of(300), 50);
    }

    /// Проверяет диспетчер Search на шаблонах разной длины против
    /// наивного поиска: короткие (Single/Linear) и длинные
    /// (Initial/BMH/BM).
    #[test]
    fn search_matches_naive() {
        let subject = b"aaaaaabcabcabcxyzabcabcabcabczzz".to_vec();
        for pattern in [
            b"a".to_vec(),
            b"ab".to_vec(),
            b"abc".to_vec(),
            b"abcabcab".to_vec(),
            b"abcabcabc".to_vec(),
            b"xyz".to_vec(),
            b"zzzzzzzz".to_vec(),
            b"cxyzabc".to_vec(),
        ] {
            with_tables(pattern.len(), |tables| {
                let found = search_of(&pattern, &subject, 0, tables);
                assert_eq!(found, naive(&pattern, &subject, 0), "шаблон {pattern:?}");
                let start = 7usize;
                let expected = naive(&pattern, &subject, start);
                with_tables(pattern.len(), |tables| {
                    assert_eq!(
                        search_of(&pattern, &subject, start as i32, tables),
                        expected,
                        "шаблон {pattern:?} со смещения {start}"
                    );
                });
            });
        }
    }

    /// Проверяет двухбайтную строку с нулевыми символами и смешанные
    /// ширины шаблона/строки.
    #[test]
    fn search_two_byte_and_mixed() {
        let subject = [0x41u16, 0, 0, 0, 0x42, 0x4F60, 0, 0, 0, 0, 0x42];
        let pattern = [0u16, 0, 0, 0];
        with_tables(pattern.len(), |tables| {
            assert_eq!(search_of(&pattern, &subject, 0, tables), naive(&pattern, &subject, 0));
        });
        // Двухбайтный Latin1-шаблон в однобайтной строке.
        let pattern = [0x41u16, 0x42];
        let subject_one = b"xxAByyAB";
        with_tables(pattern.len(), |tables| {
            assert_eq!(
                search_of(&pattern, subject_one, 0, tables),
                naive(&pattern, subject_one, 0)
            );
        });
        // Однобайтный шаблон в двухбайтной строке.
        let pattern = b"AB";
        with_tables(pattern.len(), |tables| {
            assert_eq!(search_of(pattern, &subject, 0, tables), naive(pattern, &subject, 0));
        });
    }
}
