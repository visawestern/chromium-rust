//! `StringTable::Data::Print` и обёртка `StringTable::Print`
//! (string-table.cc) эталона R0.
//!
//! Вход: записи таблицы и форматтер ключа вызывающего слоя.
//! Выход: строки вывода (заголовок, «индекс: ключ» на запись, закрытие).
//! Зависимости: [`super::string_table_lookup`].
//! Побочные эффекты: нет; печать в поток остаётся вызывающему.
//! Печать `Brief` объекта кучи (строка или Smi-sentinel) делегируется
//! форматтеру, как и прочие слои кучи в этом порте.
//! Безопасности: unsafe нет.


use super::string_table_lookup::StringTableSlot;

/// Print эталона: строки вывода таблицы без завершающих переводов
/// строки. Обёртка StringTable::Print печатает те же строки для data().
///
/// Вход: `slots` (вся ёмкость таблицы); `format_key` (Brief записи).
/// Выход: строки вывода. Зависимости: нет.
/// Побочные эффекты: нет.
pub fn print_lines_of(
    slots: &[StringTableSlot],
    format_key: &impl Fn(StringTableSlot) -> String,
) -> Vec<String> {
    let mut lines = Vec::with_capacity(slots.len() + 2);
    lines.push(String::from("StringTable {"));
    for (index, slot) in slots.iter().enumerate() {
        lines.push(format!("  {index}: {}", format_key(*slot)));
    }
    lines.push(String::from("}"));
    lines
}

#[cfg(test)]
mod tests {
    use super::super::string_table_lookup::StringTableSlot;
    use super::super::string_table_print::*;

    /// Проверяет печать пустой таблицы: только заголовок и закрытие.
    #[test]
    fn print_empty() {
        let lines = print_lines_of(&[], &|_| String::from("?"));
        assert_eq!(lines, vec![String::from("StringTable {"), String::from("}")]);
    }

    /// Проверяет печать каждой записи с индексом и форматированием ключа
    /// вызывающим слоем (Brief эталона).
    #[test]
    fn print_entries() {
        let slots = [
            StringTableSlot::Empty,
            StringTableSlot::Key {
                raw_hash_field: 0b10,
                length: 3,
                index: 7,
            },
            StringTableSlot::Deleted,
        ];
        let format_key = |slot: StringTableSlot| match slot {
            StringTableSlot::Empty => String::from("0"),
            StringTableSlot::Deleted => String::from("1"),
            StringTableSlot::Key { index, .. } => format!("'строка {index}'"),
        };
        let lines = print_lines_of(&slots, &format_key);
        assert_eq!(
            lines,
            vec![
                String::from("StringTable {"),
                String::from("  0: 0"),
                String::from("  1: 'строка 7'"),
                String::from("  2: 1"),
                String::from("}"),
            ]
        );
    }
}
