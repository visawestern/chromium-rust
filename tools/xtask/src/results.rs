//! Регистрация результатов проверок по постоянным идентификаторам.
//!
//! Формат хранения выбран простым текстовым (поля через знак табуляции) вместо
//! JSON, чтобы у инструмента не было ни одной сторонней зависимости:
//! одна строка `<идент>\t<часть>\t<состояние>\t<подробность>`.
//! Знаки табуляции и переводы строк внутри полей заменяются пробелами.

use std::fmt;

/// Состояние одной проверки.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Status {
    /// Проверка пройдена.
    Passed,
    /// Проверка выполнена и провалена.
    Failed,
    /// Проверка пропущена исполнителем.
    Skipped,
    /// Проверку нельзя было выполнить (например, нет устройства).
    Blocked,
}

impl Status {
    /// Короткая запись состояния для текстового формата.
    ///
    /// Вход: нет. Выход: одно из `passed`, `failed`, `skipped`, `blocked`.
    /// Ошибки: не возвращает.
    pub fn as_str(self) -> &'static str {
        match self {
            Status::Passed => "passed",
            Status::Failed => "failed",
            Status::Skipped => "skipped",
            Status::Blocked => "blocked",
        }
    }

    /// Разбирает запись состояния.
    ///
    /// Вход: `s` — запись из [`Status::as_str`].
    /// Выход: состояние либо `None` для неизвестной записи.
    pub fn parse(s: &str) -> Option<Self> {
        match s {
            "passed" => Some(Status::Passed),
            "failed" => Some(Status::Failed),
            "skipped" => Some(Status::Skipped),
            "blocked" => Some(Status::Blocked),
            _ => None,
        }
    }
}

impl fmt::Display for Status {
    /// Печатает состояние через [`Status::as_str`].
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(self.as_str())
    }
}

/// Результат одной проверки с постоянным идентификатором.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CheckResult {
    /// Постоянный идентификатор проверки, например `base/strings/split_01`.
    pub id: String,
    /// Часть проекта, которой принадлежит проверка, например `base`.
    pub part: String,
    /// Состояние проверки.
    pub status: Status,
    /// Свободное пояснение: текст ошибки проверки или причина пропуска.
    pub detail: String,
}

impl CheckResult {
    /// Собирает результат и очищает поля от знаков табуляции и переводов строк.
    ///
    /// Вход: идентификатор, часть, состояние, подробность.
    /// Выход: готовый результат.
    /// Зависимости: [`sanitize`]. Побочные эффекты: нет.
    pub fn new(id: &str, part: &str, status: Status, detail: &str) -> Self {
        CheckResult {
            id: sanitize(id),
            part: sanitize(part),
            status,
            detail: sanitize(detail),
        }
    }

    /// Записывает результат одной строкой текстового формата.
    ///
    /// Вход: нет. Выход: строка без завершающего перевода строки.
    /// Зависимости: [`Status::as_str`]. Побочные эффекты: нет.
    pub fn to_line(&self) -> String {
        format!("{}\t{}\t{}\t{}", self.id, self.part, self.status, self.detail)
    }

    /// Разбирает одну строку текстового формата.
    ///
    /// Вход: `line` — строка из [`CheckResult::to_line`].
    /// Выход: результат проверки.
    /// Ошибки: строка с неверным числом полей или неизвестным состоянием.
    pub fn parse_line(line: &str) -> Result<Self, String> {
        let mut fields = line.split('\t');
        let id = fields.next().ok_or("пустая строка")?;
        let part = fields.next().ok_or("нет поля части")?;
        let status = fields.next().ok_or("нет поля состояния")?;
        let detail = fields.next().unwrap_or("");
        if fields.next().is_some() {
            return Err(format!("лишние поля в строке: {line}"));
        }
        let status = Status::parse(status).ok_or(format!("неизвестное состояние: {status}"))?;
        Ok(CheckResult {
            id: id.to_string(),
            part: part.to_string(),
            status,
            detail: detail.to_string(),
        })
    }
}

/// Заменяет знаки табуляции и переводы строк пробелами.
///
/// Вход: `s` — произвольный текст.
/// Выход: текст в одну строку без табуляций.
/// Зависимости: нет. Побочные эффекты: нет.
pub fn sanitize(s: &str) -> String {
    s.chars()
        .map(|c| match c {
            '\t' | '\n' | '\r' => ' ',
            other => other,
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::{CheckResult, Status};

    /// Проверяет запись и обратный разбор результата.
    #[test]
    fn roundtrip() {
        let r = CheckResult::new("base/split/01", "base", Status::Passed, "ok");
        assert_eq!(r.to_line(), "base/split/01\tbase\tpassed\tok");
        assert_eq!(CheckResult::parse_line(&r.to_line()).unwrap(), r);
    }

    /// Проверяет очистку полей от табуляции и переводов строк.
    #[test]
    fn sanitizes_fields() {
        let r = CheckResult::new("id\t1", "p\n2", Status::Failed, "a\tb\nc");
        assert_eq!(r.id, "id 1");
        assert_eq!(r.part, "p 2");
        assert_eq!(r.detail, "a b c");
        assert_eq!(CheckResult::parse_line(&r.to_line()).unwrap(), r);
    }

    /// Проверяет отказ на неверных строках.
    #[test]
    fn rejects_bad_lines() {
        assert!(CheckResult::parse_line("").is_err());
        assert!(CheckResult::parse_line("a\tb").is_err());
        assert!(CheckResult::parse_line("a\tb\tbogus\tc").is_err());
        assert!(CheckResult::parse_line("a\tb\tpassed\tc\td").is_err());
    }

    /// Проверяет текстовое имя и разбор каждого состояния.
    #[test]
    fn status_text() {
        for s in [Status::Passed, Status::Failed, Status::Skipped, Status::Blocked] {
            assert_eq!(Status::parse(s.as_str()), Some(s));
            assert_eq!(s.to_string(), s.as_str());
        }
        assert_eq!(Status::parse("nope"), None);
    }
}
