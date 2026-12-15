//! Разбор файлов proto3 (подмножество спайка В, этап v2.3).
//!
//! Поддерживаются пакеты, сообщения (включая вложенные), перечисления
//! с резервами, повторяющиеся и optional-поля, скаляры proto3.
//! Proto2, oneof и map дают явную ошибку разбора.

mod gen;

pub use gen::generate_rust;

/// Поле сообщения proto3.
#[derive(Debug, Clone, PartialEq)]
pub struct ProtoField {
    /// Имя поля.
    pub name: String,
    /// Тип поля как записан (может быть квалифицированным).
    pub ty: String,
    /// Номер поля.
    pub number: u32,
    /// Повторяющееся поле.
    pub repeated: bool,
    /// Явное `optional` (присутствие поля).
    pub optional: bool,
}

/// Элемент тела сообщения или файла.
#[derive(Debug, Clone, PartialEq)]
pub enum ProtoItem {
    /// Вложенное сообщение.
    Message(ProtoMessage),
    /// Вложенное перечисление.
    Enum(ProtoEnum),
}

/// Вариант перечисления proto.
#[derive(Debug, Clone, PartialEq)]
pub struct ProtoVariant {
    /// Имя варианта.
    pub name: String,
    /// Числовое значение.
    pub value: i32,
}

/// Сообщение proto3.
#[derive(Debug, Clone, PartialEq)]
pub struct ProtoMessage {
    /// Имя сообщения как записано.
    pub name: String,
    /// Поля в исходном порядке.
    pub fields: Vec<ProtoField>,
    /// Вложенные типы в исходном порядке.
    pub items: Vec<ProtoItem>,
    /// Зарезервированные имена полей.
    pub reserved_names: Vec<String>,
    /// Зарезервированные диапазоны номеров (включительно).
    pub reserved_ranges: Vec<(u32, u32)>,
}

/// Перечисление proto3.
#[derive(Debug, Clone, PartialEq)]
pub struct ProtoEnum {
    /// Имя перечисления.
    pub name: String,
    /// Варианты в исходном порядке.
    pub variants: Vec<ProtoVariant>,
    /// Зарезервированные номера.
    pub reserved_numbers: Vec<i32>,
    /// Зарезервированные имена.
    pub reserved_names: Vec<String>,
}

/// Разобранный файл proto.
#[derive(Debug, Clone, PartialEq)]
pub struct ProtoFile {
    /// Пакет (`package a.b;`), если задан.
    pub package: Option<String>,
    /// Сообщения и перечисления верхнего уровня в исходном порядке.
    pub items: Vec<ProtoItem>,
}

/// Токен разбора proto.
#[derive(Debug, Clone, PartialEq)]
enum Tok {
    Ident(String),
    Str(String),
    Num(String),
    Sym(char),
    Eof,
}

/// Разбивает текст proto на токены, отбрасывая комментарии.
///
/// Вход: `text`.
/// Выход: токены с финальным [`Tok::Eof`].
/// Ошибки: незакрытая строка или блочный комментарий.
/// Зависимости: нет. Побочные эффекты: нет.
fn lex(text: &str) -> Result<Vec<Tok>, String> {
    let mut out = Vec::new();
    let mut chars = text.chars().peekable();
    while let Some(c) = chars.next() {
        match c {
            c if c.is_whitespace() => {}
            '/' if chars.peek() == Some(&'/') => {
                for next in chars.by_ref() {
                    if next == '\n' {
                        break;
                    }
                }
            }
            '/' if chars.peek() == Some(&'*') => {
                chars.next();
                let mut prev = '*';
                let mut closed = false;
                for next in chars.by_ref() {
                    if prev == '*' && next == '/' {
                        closed = true;
                        break;
                    }
                    prev = next;
                }
                if !closed {
                    return Err("незакрытый блочный комментарий".into());
                }
            }
            '"' => {
                let mut value = String::new();
                let mut closed = false;
                while let Some(next) = chars.next() {
                    if next == '"' {
                        closed = true;
                        break;
                    }
                    if next == '\\' {
                        if let Some(escaped) = chars.next() {
                            value.push(escaped);
                        }
                        continue;
                    }
                    value.push(next);
                }
                if !closed {
                    return Err("незакрытая строка".into());
                }
                out.push(Tok::Str(value));
            }
            c if c.is_ascii_alphanumeric() || c == '_' || c == '.' => {
                let mut value = String::new();
                value.push(c);
                while let Some(&next) = chars.peek() {
                    if next.is_ascii_alphanumeric() || next == '_' || next == '.' {
                        value.push(next);
                        chars.next();
                    } else {
                        break;
                    }
                }
                if value.chars().next().is_some_and(|f| f.is_ascii_digit()) {
                    out.push(Tok::Num(value));
                } else {
                    out.push(Tok::Ident(value));
                }
            }
            other => out.push(Tok::Sym(other)),
        }
    }
    out.push(Tok::Eof);
    Ok(out)
}

/// Курсор по токенам разбора proto.
struct Parser {
    toks: Vec<Tok>,
    pos: usize,
}

impl Parser {
    /// Текущий токен без продвижения.
    fn peek(&self) -> &Tok {
        &self.toks[self.pos.min(self.toks.len() - 1)]
    }

    /// Следующий токен с продвижением.
    fn next(&mut self) -> Tok {
        let tok = self.peek().clone();
        if self.pos < self.toks.len() - 1 {
            self.pos += 1;
        }
        tok
    }

    /// Ожидает символ.
    fn expect_sym(&mut self, sym: char) -> Result<(), String> {
        match self.next() {
            Tok::Sym(c) if c == sym => Ok(()),
            other => Err(format!("ожидался '{sym}', получено {other:?}")),
        }
    }

    /// Ожидает идентификатор.
    fn expect_ident(&mut self) -> Result<String, String> {
        match self.next() {
            Tok::Ident(name) => Ok(name),
            other => Err(format!("ожидался идентификатор, получено {other:?}")),
        }
    }

    /// Пропускает остаток опции до точки с запятой на той же глубине скобок.
    fn skip_to_semicolon(&mut self) -> Result<(), String> {
        let mut depth = 0;
        loop {
            match self.next() {
                Tok::Sym('{') | Tok::Sym('(') | Tok::Sym('[') => depth += 1,
                Tok::Sym('}') | Tok::Sym(')') | Tok::Sym(']') => depth -= 1,
                Tok::Sym(';') if depth == 0 => return Ok(()),
                Tok::Eof => return Err("неожиданный конец файла в опции".into()),
                _ => {}
            }
        }
    }

    /// Пропускает параметры поля в квадратных скобках, если они есть.
    fn skip_field_options(&mut self) -> Result<(), String> {
        if self.peek() != &Tok::Sym('[') {
            return Ok(());
        }
        let mut depth = 0;
        loop {
            match self.next() {
                Tok::Sym('[') => depth += 1,
                Tok::Sym(']') => {
                    depth -= 1;
                    if depth == 0 {
                        return Ok(());
                    }
                }
                Tok::Eof => return Err("незакрытые параметры поля".into()),
                _ => {}
            }
        }
    }

    /// Разбирает резервы тела (`reserved 2, 4 to 6;` / `reserved "NAME";`).
    fn parse_reserved(&mut self, names: &mut Vec<String>, ranges: &mut Vec<(u32, u32)>) -> Result<(), String> {
        match self.peek().clone() {
            Tok::Str(first) => {
                names.push(first);
                self.next();
                loop {
                    match self.next() {
                        Tok::Sym(',') => match self.next() {
                            Tok::Str(s) => names.push(s),
                            other => return Err(format!("ожидалась строка резерва, получено {other:?}")),
                        },
                        Tok::Sym(';') => return Ok(()),
                        other => return Err(format!("ожидался ',' или ';', получено {other:?}")),
                    }
                }
            }
            Tok::Num(_) => loop {
                let start: u32 = match self.next() {
                    Tok::Num(n) => n.parse::<u32>().map_err(|e| e.to_string())?,
                    other => return Err(format!("ожидался номер резерва, получено {other:?}")),
                };
                let end = if matches!(self.peek(), Tok::Ident(k) if k == "to") {
                    self.next();
                    match self.next() {
                        Tok::Ident(k) if k == "max" => u32::MAX,
                        Tok::Num(n) => n.parse::<u32>().map_err(|e| e.to_string())?,
                        other => return Err(format!("ожидался конец диапазона, получено {other:?}")),
                    }
                } else {
                    start
                };
                ranges.push((start, end));
                match self.next() {
                    Tok::Sym(',') => continue,
                    Tok::Sym(';') => return Ok(()),
                    other => return Err(format!("ожидался ',' или ';', получено {other:?}")),
                }
            },
            other => Err(format!("неожиданный резерв: {other:?}")),
        }
    }

    /// Разбирает одно поле сообщения.
    fn parse_field(&mut self) -> Result<ProtoField, String> {
        let mut repeated = false;
        let mut optional = false;
        match self.peek().clone() {
            Tok::Ident(k) if k == "repeated" => {
                self.next();
                repeated = true;
            }
            Tok::Ident(k) if k == "optional" => {
                self.next();
                optional = true;
            }
            Tok::Ident(k) if k == "required" => {
                return Err("proto2 required не поддерживается".into());
            }
            Tok::Ident(k) if k == "map" => {
                return Err("map пока не поддерживается".into());
            }
            _ => {}
        }
        let ty = self.expect_ident()?;
        let name = self.expect_ident()?;
        self.expect_sym('=')?;
        let number: u32 = match self.next() {
            Tok::Num(n) => n.parse::<u32>().map_err(|e| e.to_string())?,
            other => return Err(format!("ожидался номер поля, получено {other:?}")),
        };
        self.skip_field_options()?;
        self.expect_sym(';')?;
        Ok(ProtoField { name, ty, number, repeated, optional })
    }

    /// Разбирает перечисление после ключевого слова.
    fn parse_enum(&mut self) -> Result<ProtoEnum, String> {
        let name = self.expect_ident()?;
        self.expect_sym('{')?;
        let mut en = ProtoEnum { name, variants: Vec::new(), reserved_numbers: Vec::new(), reserved_names: Vec::new() };
        loop {
            match self.peek().clone() {
                Tok::Sym('}') => {
                    self.next();
                    break;
                }
                Tok::Eof => return Err("незакрытое перечисление".into()),
                Tok::Ident(k) if k == "reserved" => {
                    self.next();
                    let mut names = Vec::new();
                    let mut ranges = Vec::new();
                    self.parse_reserved(&mut names, &mut ranges)?;
                    en.reserved_names.extend(names);
                    for (a, b) in ranges {
                        for v in a..=b.min(a + 100_000) {
                            en.reserved_numbers.push(v as i32);
                        }
                    }
                }
                Tok::Ident(k) if k == "option" => {
                    self.next();
                    self.skip_to_semicolon()?;
                }
                _ => {
                    let variant = self.expect_ident()?;
                    self.expect_sym('=')?;
                    let neg = if self.peek() == &Tok::Sym('-') {
                        self.next();
                        true
                    } else {
                        false
                    };
                    let value: i32 = match self.next() {
                        Tok::Num(n) => n.parse::<i32>().map_err(|e| e.to_string())?,
                        other => return Err(format!("ожидалось число варианта, получено {other:?}")),
                    };
                    self.skip_field_options()?;
                    self.expect_sym(';')?;
                    en.variants.push(ProtoVariant { name: variant, value: if neg { -value } else { value } });
                }
            }
        }
        Ok(en)
    }

    /// Разбирает сообщение после ключевого слова.
    fn parse_message(&mut self) -> Result<ProtoMessage, String> {
        let name = self.expect_ident()?;
        self.expect_sym('{')?;
        let mut msg = ProtoMessage {
            name,
            fields: Vec::new(),
            items: Vec::new(),
            reserved_names: Vec::new(),
            reserved_ranges: Vec::new(),
        };
        loop {
            match self.peek().clone() {
                Tok::Sym('}') => {
                    self.next();
                    break;
                }
                Tok::Eof => return Err("незакрытое сообщение".into()),
                Tok::Ident(k) if k == "message" => {
                    self.next();
                    msg.items.push(ProtoItem::Message(self.parse_message()?));
                }
                Tok::Ident(k) if k == "enum" => {
                    self.next();
                    msg.items.push(ProtoItem::Enum(self.parse_enum()?));
                }
                Tok::Ident(k) if k == "reserved" => {
                    self.next();
                    self.parse_reserved(&mut msg.reserved_names, &mut msg.reserved_ranges)?;
                }
                Tok::Ident(k) if k == "option" => {
                    self.next();
                    self.skip_to_semicolon()?;
                }
                Tok::Ident(k) if k == "oneof" => {
                    return Err("oneof пока не поддерживается".into());
                }
                Tok::Sym(';') => {
                    self.next();
                }
                _ => {
                    msg.fields.push(self.parse_field()?);
                }
            }
        }
        Ok(msg)
    }

    /// Разбирает весь файл proto3.
    fn parse_file(&mut self) -> Result<ProtoFile, String> {
        let mut file = ProtoFile { package: None, items: Vec::new() };
        loop {
            match self.peek().clone() {
                Tok::Eof => break,
                Tok::Ident(k) if k == "syntax" => {
                    self.next();
                    self.expect_sym('=')?;
                    match self.next() {
                        Tok::Str(s) if s == "proto3" => {}
                        other => return Err(format!("поддерживается только proto3, получено {other:?}")),
                    }
                    self.expect_sym(';')?;
                }
                Tok::Ident(k) if k == "package" => {
                    self.next();
                    file.package = Some(self.expect_ident()?);
                    self.expect_sym(';')?;
                }
                Tok::Ident(k) if k == "import" => {
                    self.next();
                    match self.next() {
                        Tok::Str(_) => {}
                        other => return Err(format!("ожидался путь импорта, получено {other:?}")),
                    }
                    self.expect_sym(';')?;
                }
                Tok::Ident(k) if k == "option" => {
                    self.next();
                    self.skip_to_semicolon()?;
                }
                Tok::Ident(k) if k == "message" => {
                    self.next();
                    file.items.push(ProtoItem::Message(self.parse_message()?));
                }
                Tok::Ident(k) if k == "enum" => {
                    self.next();
                    file.items.push(ProtoItem::Enum(self.parse_enum()?));
                }
                Tok::Sym(';') => {
                    self.next();
                }
                other => return Err(format!("неожиданный токен {other:?}")),
            }
        }
        Ok(file)
    }
}

/// Разбирает текст файла proto3 в структуру (спайк В).
///
/// Вход: `text`.
/// Выход: разобранный файл.
/// Ошибки: синтаксис вне поддерживаемого подмножества proto3.
/// Зависимости: [`lex`]. Побочные эффекты: нет.
pub fn parse_proto(text: &str) -> Result<ProtoFile, String> {
    let toks = lex(text)?;
    let mut parser = Parser { toks, pos: 0 };
    parser.parse_file()
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Проверяет разбор сообщения с вложенной записью и резервом перечисления.
    #[test]
    fn parses_nested_message_and_reserved_enum() {
        let text = "syntax = \"proto3\";\npackage demo;\nmessage Outer {\n  message Inner { string host = 1; int32 port = 2; }\n  Inner inner = 1;\n  repeated bytes chunks = 2;\n  enum Status { NONE = 0; reserved 2; reserved \"INVALID\"; OK = 3; }\n  Status status = 3;\n}\n";
        let file = parse_proto(text).unwrap();
        assert_eq!(file.package.as_deref(), Some("demo"));
        match &file.items[0] {
            ProtoItem::Message(m) => {
                assert_eq!(m.name, "Outer");
                assert_eq!(m.fields.len(), 3);
                assert_eq!(m.items.len(), 2);
            }
            other => panic!("ожидалось сообщение, получено {other:?}"),
        }
    }

    /// Проверяет отказ на proto2.
    #[test]
    fn rejects_proto2() {
        assert!(parse_proto("syntax = \"proto2\";\nmessage M { optional int32 a = 1; }\n").is_err());
    }
}
