//! Рост NameDictionary из `HashTable::EnsureCapacity`/`Rehash`/
//! `NewInternal` (objects.cc) эталона R0 поверх базы раунда 196.
//!
//! Вход: решения о ёмкости, слова старой и новой таблиц
//! вызывающего слоя, sentinel-слова undefined/hole.
//! Выход: решение Keep/Grow с pretenure, длина таблицы по ёмкости,
//! инициализированный заголовок и число перенесённых записей.
//! Зависимости: [`super::hash_table`] (EntryToIndex формы, пробы),
//! `name::hash_of` и `smi::from_int`/`to_int` порта.
//! Побочные эффекты: записывает слова новой таблицы; паника при
//! переполнении новой таблицы.
//! Безопасности: unsafe функция rehash требует валидные слова таблиц.


use super::hash_table::{NAME_DICTIONARY_ELEMENTS_START_INDEX, NAME_DICTIONARY_ENTRY_SIZE, K_PREFIX_START_INDEX};
use super::name_dictionary::find_insertion_entry_of;
use super::name::hash_of;
use super::smi::{from_int, to_int};
use super::tagged::{Name, Object, Tagged};

/// kMinCapacityForPretenure эталона: порог ёмкости для старого поколения.
pub const K_MIN_CAPACITY_FOR_PRETENURE: i32 = 256;

/// Решение EnsureCapacity эталона.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum EnsureCapacityDecision {
    /// Ёмкости достаточно — таблица остаётся.
    Keep,
    /// Нужна новая таблица под new_nof элементов с выбором поколения.
    Grow {
        /// Число элементов после добавления.
        new_nof: i32,
        /// Аллокация в старом поколении.
        should_pretenure: bool,
    },
}

/// EnsureCapacity эталона как решение: достаточная ёмкость сохраняет
/// таблицу; иначе новая под nof+n с pretenure по аллокации или размеру
/// вне молодого поколения.
///
/// Вход: `has_sufficient_capacity`; `capacity`; `number_of_elements`;
/// `n`; `allocation_is_old`; `in_young_generation`.
/// Выход: решение. Зависимости: нет. Побочные эффекты: нет.
pub const fn ensure_capacity_decision_of(
    has_sufficient_capacity: bool,
    capacity: u32,
    number_of_elements: i32,
    n: i32,
    allocation_is_old: bool,
    in_young_generation: bool,
) -> EnsureCapacityDecision {
    if has_sufficient_capacity {
        return EnsureCapacityDecision::Keep;
    }
    let new_nof = number_of_elements + n;
    let should_pretenure = allocation_is_old || (capacity as i32 > K_MIN_CAPACITY_FOR_PRETENURE && !in_young_generation);
    EnsureCapacityDecision::Grow { new_nof, should_pretenure }
}

/// Длина таблицы FixedArray для ёмкости: EntryToIndex(capacity).
pub const fn dictionary_length_for_capacity_of(capacity: u32) -> u32 {
    capacity * NAME_DICTIONARY_ENTRY_SIZE as u32 + NAME_DICTIONARY_ELEMENTS_START_INDEX as u32
}

/// Инициализирует заголовок новой таблицы как NewInternal эталона:
/// элементы 0, удалённые 0, ёмкость (Smi-слова).
///
/// Вход: `words` длиной не меньше длины таблицы; `capacity`.
/// Выход: нет. Зависимости: `smi::from_int`. Побочные эффекты: записывает слова 0..2.
pub fn init_dictionary_header_of(words: &mut [usize], capacity: u32) {
    words[0] = from_int(0).ptr();
    words[1] = from_int(0).ptr();
    words[2] = from_int(capacity as i32).ptr();
}

/// Rehash эталона: prefix переносится как есть, записи-ключи старой
/// таблицы вставляются пробами в новую с переносом value/details,
/// счётчики новой таблицы берутся из старой (удалённые 0).
///
/// Вход: `old_words`; `new_words` (заголовок новой уже инициализирован
/// вызывающим); `old_capacity`; `undefined_word`; `hole_word`.
/// Выход: число перенесённых записей.
/// Зависимости: [`find_insertion_entry_of`], [`hash_of`].
/// Побочные эффекты: записывает новую таблицу; паника при заполнении новой.
///
/// # Safety
/// Слова обязаны быть валидными NameDictionary-таблицами; ключи старых
/// записей — валидные Name; требование безопасности.
pub unsafe fn rehash_into_of(
    old_words: &[usize],
    new_words: &mut [usize],
    old_capacity: u32,
    undefined_word: usize,
    hole_word: usize,
) -> i32 {
    // SAFETY: контракт функции — валидные слова таблиц вызывающего.
    unsafe {
        let old_nof = to_int(Tagged::<Object>::from_raw(old_words[0]));
        let new_capacity = to_int(Tagged::<Object>::from_raw(new_words[2])) as u32;
        assert!((old_nof as u32) < new_capacity, "Rehash: число элементов меньше ёмкости новой таблицы");
        for i in K_PREFIX_START_INDEX..NAME_DICTIONARY_ELEMENTS_START_INDEX {
            new_words[i as usize] = old_words[i as usize];
        }
        let mut copied = 0;
        for entry in 0..old_capacity {
            let from = (NAME_DICTIONARY_ELEMENTS_START_INDEX as u32 + entry * NAME_DICTIONARY_ENTRY_SIZE as u32) as usize;
            let key = old_words[from];
            if key == undefined_word || key == hole_word {
                continue;
            }
            let hash = hash_of(Tagged::<Name>::from_raw(key));
            let insertion = {
                let key_at = |entry: u32| new_words[(NAME_DICTIONARY_ELEMENTS_START_INDEX as u32 + entry * NAME_DICTIONARY_ENTRY_SIZE as u32) as usize];
                let is_key = |word: usize| word != undefined_word && word != hole_word;
                find_insertion_entry_of(new_capacity, hash, &key_at, &is_key)
            };
            let to = (NAME_DICTIONARY_ELEMENTS_START_INDEX as u32 + insertion * NAME_DICTIONARY_ENTRY_SIZE as u32) as usize;
            let entry_size = NAME_DICTIONARY_ENTRY_SIZE as usize;
            new_words[to..to + entry_size].copy_from_slice(&old_words[from..from + entry_size]);
            copied += 1;
        }
        new_words[0] = from_int(old_nof).ptr();
        new_words[1] = from_int(0).ptr();
        copied
    }
}

#[cfg(test)]
mod tests {
    use super::super::name::{create_hash_field_value, HashFieldType};
    use super::super::name_dictionary_growth::*;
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

    /// Проверяет длину таблицы по ёмкости.
    #[test]
    fn table_length() {
        assert_eq!(dictionary_length_for_capacity_of(4), 18);
        assert_eq!(dictionary_length_for_capacity_of(8), 30);
    }

    /// Проверяет инициализацию заголовка новой таблицы.
    #[test]
    fn header_init() {
        let mut words = vec![0xdeadbeefusize; 18];
        init_dictionary_header_of(&mut words, 4);
        assert_eq!(smi(words[0]), 0);
        assert_eq!(smi(words[1]), 0);
        assert_eq!(smi(words[2]), 4);
        assert_eq!(words[3], 0xdeadbeefusize);
    }

    /// Проверяет решения EnsureCapacity.
    #[test]
    fn ensure_capacity_decisions() {
        assert_eq!(
            ensure_capacity_decision_of(true, 100, 3, 1, false, true),
            EnsureCapacityDecision::Keep
        );
        assert_eq!(
            ensure_capacity_decision_of(false, 100, 3, 1, false, true),
            EnsureCapacityDecision::Grow { new_nof: 4, should_pretenure: false }
        );
        assert_eq!(
            ensure_capacity_decision_of(false, 300, 3, 1, false, false),
            EnsureCapacityDecision::Grow { new_nof: 4, should_pretenure: true }
        );
        assert_eq!(
            ensure_capacity_decision_of(false, 100, 3, 1, true, true),
            EnsureCapacityDecision::Grow { new_nof: 4, should_pretenure: true }
        );
        assert_eq!(K_MIN_CAPACITY_FOR_PRETENURE, 256);
    }

    /// Проверяет перенос записей Rehash в новую таблицу.
    #[test]
    fn rehash_moves_entries() {
        let mut k1_buf = NameBuffer([0u8; 16]);
        let mut k3_buf = NameBuffer([0u8; 16]);
        let k1 = make_name(&mut k1_buf, 1);
        let k3 = make_name(&mut k3_buf, 3);
        let undefined_word = 0x4d01usize;
        let hole_word = 0x4d03usize;
        // Старая ёмкость 4: 18 слов; запись 1 и 3 ключи, 0 hole, 2 undefined.
        let mut old = vec![undefined_word; 18];
        old[0] = from_int(2).ptr();
        old[1] = from_int(1).ptr();
        old[2] = from_int(4).ptr();
        old[3] = 0x6101;
        old[4] = 0x6102;
        old[5] = 0x6103;
        old[6 + 3] = k1.ptr();
        old[6 + 4] = 0x6201;
        old[6 + 5] = 0x6202;
        old[6 + 9] = k3.ptr();
        old[6 + 10] = 0x6301;
        old[6 + 11] = 0x6302;
        old[6] = hole_word;
        // Новая ёмкость 8.
        let mut new = vec![undefined_word; 30];
        new[2] = from_int(8).ptr();
        let copied = {
            // SAFETY: слова старых/новых таблиц валидны как NameDictionary теста.
            unsafe { rehash_into_of(&old, &mut new, 4, undefined_word, hole_word) }
        };
        assert_eq!(copied, 2);
        assert_eq!(smi(new[0]), 2);
        assert_eq!(smi(new[1]), 0);
        assert_eq!(smi(new[2]), 8);
        // Prefix скопирован.
        assert_eq!(new[3], 0x6101);
        assert_eq!(new[4], 0x6102);
        assert_eq!(new[5], 0x6103);
        // hash 1 → entry 1; hash 3 → entry 3.
        assert_eq!(new[6 + 3], k1.ptr());
        assert_eq!(new[6 + 4], 0x6201);
        assert_eq!(new[6 + 5], 0x6202);
        assert_eq!(new[6 + 9], k3.ptr());
        assert_eq!(new[6 + 10], 0x6301);
        assert_eq!(new[6 + 11], 0x6302);
        // Hole старой таблицы не переносится.
        assert_eq!(new[6], undefined_word);
    }

    /// Проверяет коллизию при переносе: второй ключ с тем же хешем.
    #[test]
    fn rehash_collision() {
        let mut ka_buf = NameBuffer([0u8; 16]);
        let mut kb_buf = NameBuffer([0u8; 16]);
        let ka = make_name(&mut ka_buf, 5);
        let kb = make_name(&mut kb_buf, 5);
        let undefined_word = 0x4d01usize;
        let hole_word = 0x4d03usize;
        let mut old = vec![undefined_word; 18];
        old[0] = from_int(2).ptr();
        old[2] = from_int(4).ptr();
        old[6] = ka.ptr();
        old[6 + 1] = 0x7101;
        old[6 + 2] = 0x7102;
        old[6 + 3] = kb.ptr();
        old[6 + 4] = 0x7201;
        old[6 + 5] = 0x7202;
        let mut new = vec![undefined_word; 30];
        new[2] = from_int(8).ptr();
        let copied = {
            // SAFETY: слова таблиц валидны как NameDictionary теста.
            unsafe { rehash_into_of(&old, &mut new, 4, undefined_word, hole_word) }
        };
        assert_eq!(copied, 2);
        // hash 5 → entry 5; второй при коллизии → next probe 6.
        assert_eq!(new[6 + 15], ka.ptr());
        assert_eq!(new[6 + 16], 0x7101);
        assert_eq!(new[6 + 18], kb.ptr());
        assert_eq!(new[6 + 19], 0x7201);
    }
}
