//! Перенос таблицы решений владельца по сторонним библиотекам в машинный реестр.
//!
//! Исходная таблица — отдельная страница страницы с разметкой, где у каждой
//! строки есть номер, имя папки и выбранное решение «ДА» или «НЕТ».
//! Номера строк сохраняются без изменения: номер строки таблицы является
//! постоянным идентификатором исходного решения.
//!
//! Формат реестра (поля через знак табуляции):
//! `<номер>\t<имя>\t<решение да|нет>\t<заметка>`.

/// Решение владельца по одной строке таблицы.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Decision {
    Yes,
    No,
    /// Ни один переключатель не отмечен.
    Unmarked,
}

impl Decision {
    /// Короткая запись решения.
    pub fn as_str(self) -> &'static str {
        match self {
            Decision::Yes => "да",
            Decision::No => "нет",
            Decision::Unmarked => "не отмечено",
        }
    }

    /// Разбирает запись решения.
    pub fn parse(s: &str) -> Option<Self> {
        match s {
            "да" => Some(Decision::Yes),
            "нет" => Some(Decision::No),
            "не отмечено" => Some(Decision::Unmarked),
            _ => None,
        }
    }
}

/// Одна строка таблицы решений.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Row {
    /// Номер строки таблицы, постоянный идентификатор решения.
    pub number: u32,
    /// Имя папки или модуля.
    pub name: String,
    /// Решение владельца.
    pub decision: Decision,
    /// Заметка, если она сохранена в исходной таблице.
    pub note: String,
}

/// Разбирает страницу с таблицей решений.
///
/// Вход: `html` — содержимое страницы.
/// Выход: строки в порядке страницы.
/// Ошибки: строка без номера или имени, повтор номера.
/// Зависимости: нет. Побочные эффекты: нет.
pub fn parse_table(html: &str) -> Result<Vec<Row>, String> {
    let mut rows = Vec::new();
    let mut rest = html;
    while let Some(start) = rest.find("<tr data-prop=") {
        let rest_from_row = &rest[start..];
        let end = rest_from_row
            .find("</tr>")
            .ok_or_else(|| "незакрытая строка таблицы".to_string())?;
        let chunk = &rest_from_row[..end];
        rest = &rest_from_row[end + "</tr>".len()..];
        let number = extract_between(chunk, "<td>", "</td>")
            .and_then(|s| s.trim().parse::<u32>().ok())
            .ok_or_else(|| "строка таблицы без номера".to_string())?;
        let name_raw = extract_between(chunk, "<td class=\"nm\">", "</td>")
            .ok_or_else(|| format!("строка {number}: нет имени"))?;
        let decision = match (
            chunk.contains("value=\"ДА\" checked>"),
            chunk.contains("value=\"НЕТ\" checked>"),
        ) {
            (true, false) => Decision::Yes,
            (false, true) => Decision::No,
            (false, false) => Decision::Unmarked,
            (true, true) => return Err(format!("строка {number}: отмечены оба решения")),
        };
        let note = extract_between(chunk, "class=\"comment\" type=\"text\" value=\"", "\">")
            .map(|s| unescape(&s))
            .unwrap_or_default();
        rows.push(Row { number, name: unescape(name_raw.trim()), decision, note });
    }
    if rows.is_empty() {
        return Err("таблица решений не найдена".to_string());
    }
    let mut seen = std::collections::BTreeSet::new();
    for row in &rows {
        if !seen.insert(row.number) {
            return Err(format!("повтор номера строки {}", row.number));
        }
    }
    Ok(rows)
}

/// Находит текст между двумя разделителями.
///
/// Вход: `text`; `open` и `close` — разделители.
/// Выход: внутренний текст первого вхождения либо `None`.
/// Зависимости: нет. Побочные эффекты: нет.
fn extract_between(text: &str, open: &str, close: &str) -> Option<String> {
    let start = text.find(open)? + open.len();
    let rest = &text[start..];
    let end = rest.find(close)?;
    Some(rest[..end].to_string())
}

/// Раскрывает основные знаки разметки в тексте.
///
/// Вход: `s` — текст из страницы.
/// Выход: текст с обычными знаками вместо `&amp;`, `&lt;`, `&gt;`, `&quot;`, `&#39;`.
/// Зависимости: нет. Побочные эффекты: нет.
fn unescape(s: &str) -> String {
    s.replace("&lt;", "<")
        .replace("&gt;", ">")
        .replace("&quot;", "\"")
        .replace("&#39;", "'")
        .replace("&amp;", "&")
}

/// Записывает строки решений в текстовый реестр.
///
/// Вход: `rows` — строки.
/// Выход: текст реестра, по строке на решение.
/// Зависимости: [`Decision::as_str`]. Побочные эффекты: нет.
pub fn to_tsv(rows: &[Row]) -> String {
    let mut text = String::new();
    for row in rows {
        text.push_str(&format!(
            "{}\t{}\t{}\t{}\n",
            row.number,
            row.name,
            row.decision.as_str(),
            row.note
        ));
    }
    text
}

/// Разбирает текстовый реестр.
///
/// Вход: `text` — текст из [`to_tsv`].
/// Выход: строки решений.
/// Ошибки: неверное число полей, неизвестное решение, повтор номера.
/// Зависимости: [`Decision::parse`]. Побочные эффекты: нет.
pub fn parse_tsv(text: &str) -> Result<Vec<Row>, String> {
    let mut rows = Vec::new();
    let mut seen = std::collections::BTreeSet::new();
    for (n, line) in text.lines().enumerate() {
        if line.trim().is_empty() {
            continue;
        }
        let fields: Vec<&str> = line.split('\t').collect();
        if fields.len() != 4 {
            return Err(format!("строка {}: неверное число полей", n + 1));
        }
        let number: u32 = fields[0]
            .parse()
            .map_err(|_| format!("строка {}: неверный номер", n + 1))?;
        let decision = Decision::parse(fields[2])
            .ok_or_else(|| format!("строка {}: неизвестное решение", n + 1))?;
        if !seen.insert(number) {
            return Err(format!("строка {}: повтор номера {}", n + 1, number));
        }
        rows.push(Row {
            number,
            name: fields[1].to_string(),
            decision,
            note: fields[3].to_string(),
        });
    }
    Ok(rows)
}

/// Сводка решений.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Counts {
    pub total: usize,
    pub yes: usize,
    pub no: usize,
    pub unmarked: usize,
}

/// Считает решения и проверяет полноту номеров.
///
/// Вход: `rows` — строки решений.
/// Выход: сводка.
/// Ошибки: номера не образуют ровно 1..=N, есть не отмеченные строки.
/// Зависимости: нет. Побочные эффекты: нет.
pub fn counts(rows: &[Row]) -> Result<Counts, String> {
    let mut numbers: Vec<u32> = rows.iter().map(|r| r.number).collect();
    numbers.sort_unstable();
    let expected: Vec<u32> = (1..=rows.len() as u32).collect();
    if numbers != expected {
        return Err("номера строк не образуют ровно 1..=N".to_string());
    }
    let yes = rows.iter().filter(|r| r.decision == Decision::Yes).count();
    let no = rows.iter().filter(|r| r.decision == Decision::No).count();
    let unmarked = rows.iter().filter(|r| r.decision == Decision::Unmarked).count();
    if unmarked > 0 {
        return Err(format!("не отмечено решений: {unmarked}"));
    }
    Ok(Counts { total: rows.len(), yes, no, unmarked })
}

#[cfg(test)]
mod tests {
    use super::{counts, parse_table, parse_tsv, to_tsv, Decision, Row};

    /// Создаёт строку таблицы для проверок.
    fn row_html(number: u32, name: &str, yes: bool, no: bool) -> String {
        let yes_attr = if yes { " checked" } else { "" };
        let no_attr = if no { " checked" } else { "" };
        format!(
            "<tr data-prop=\"now\"><td>{number}</td><td class=\"nm\">{name}</td><td>1</td><td>описание</td><td>язык</td><td>предложение</td><td class=\"mark\"><label><input type=\"radio\" name=\"row{number}\" class=\"yes\" value=\"ДА\"{yes_attr}> ДА</label><label><input type=\"radio\" name=\"row{number}\" class=\"no\" value=\"НЕТ\"{no_attr}> НЕТ</label></td><td><input class=\"comment\" type=\"text\" placeholder=\"заметка\"></td></tr>"
        )
    }

    /// Создаёт образец страницы таблицы для проверок.
    fn sample_html() -> String {
        format!(
            "<html><body><table><tbody id=\"rows\">{}{}{}</tbody></table></body></html>",
            row_html(1, "zlib", true, false),
            row_html(2, "opus", false, true),
            row_html(3, "unrar", false, false)
        )
    }

    /// Проверяет разбор строк в порядке страницы.
    #[test]
    fn parses_rows_in_order() {
        let rows = parse_table(&sample_html()).unwrap();
        assert_eq!(rows.len(), 3);
        assert_eq!(rows[0].number, 1);
        assert_eq!(rows[0].name, "zlib");
        assert_eq!(rows[0].decision, Decision::Yes);
        assert_eq!(rows[1].decision, Decision::No);
        assert_eq!(rows[2].decision, Decision::Unmarked);
    }

    /// Проверяет отказ на повторе номера строки.
    #[test]
    fn rejects_duplicate_number() {
        let html = format!(
            "{}{}",
            row_html(1, "a", true, false),
            row_html(1, "b", true, false)
        );
        assert!(parse_table(&html).is_err());
    }

    /// Проверяет запись и обратный разбор реестра.
    #[test]
    fn tsv_roundtrip() {
        let rows = parse_table(&sample_html()).unwrap();
        let text = to_tsv(&rows);
        assert_eq!(text.lines().count(), 3);
        assert_eq!(parse_tsv(&text).unwrap(), rows);
    }

    /// Проверяет отказ на неверных строках реестра.
    #[test]
    fn tsv_rejects_bad_lines() {
        assert!(parse_tsv("1\tzlib\n").is_err());
        assert!(parse_tsv("1\tzlib\tможет быть\t\n").is_err());
        assert!(parse_tsv("1\tzlib\tда\t\n1\topus\tда\t\n").is_err());
    }

    /// Проверяет требования к нумерации и отметкам при подсчёте.
    #[test]
    fn counts_require_complete_numbering_and_decisions() {
        let ok: Vec<Row> = vec![
            Row { number: 1, name: "a".into(), decision: Decision::Yes, note: String::new() },
            Row { number: 2, name: "b".into(), decision: Decision::No, note: String::new() },
        ];
        let c = counts(&ok).unwrap();
        assert_eq!((c.total, c.yes, c.no, c.unmarked), (2, 1, 1, 0));
        let gap = vec![
            Row { number: 1, name: "a".into(), decision: Decision::Yes, note: String::new() },
            Row { number: 3, name: "b".into(), decision: Decision::No, note: String::new() },
        ];
        assert!(counts(&gap).is_err());
        let unmarked = vec![Row {
            number: 1,
            name: "a".into(),
            decision: Decision::Unmarked,
            note: String::new(),
        }];
        assert!(counts(&unmarked).is_err());
    }
}
