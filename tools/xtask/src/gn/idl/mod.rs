//! Разбор файлов WebIDL (подмножество спайка В, этап v2.3).
//!
//! Поддерживаются интерфейсы с константами, атрибутами и методами,
//! словари, строковые перечисления и расширенные атрибуты в скобках.
//! Остальное даёт явную ошибку разбора.

mod gen;

pub use gen::generate_rust;

/// Расширенный атрибут WebIDL: имя и необязательный аргумент текстом.
#[derive(Debug, Clone, PartialEq)]
pub struct ExtAttr {
    /// Имя атрибута.
    pub name: String,
    /// Аргумент за `=` или в круглых скобках, если есть.
    pub arg: Option<String>,
}

/// Тип WebIDL: имя с доводами, объединение или nullable.
#[derive(Debug, Clone, PartialEq)]
pub enum IdlType {
    /// Простое или параметризованное имя, например `sequence<DOMString>`.
    Named { name: String, args: Vec<IdlType>, nullable: bool },
    /// Объединение `(A or B)`.
    Union(Vec<IdlType>),
}

/// Член интерфейса или словаря.
#[derive(Debug, Clone, PartialEq)]
pub enum Member {
    /// Константа: тип, имя, значение текстом.
    Const { ty: IdlType, name: String, value: String, attrs: Vec<ExtAttr> },
    /// Атрибут (только для интерфейсов).
    Attribute { ty: IdlType, name: String, readonly: bool, attrs: Vec<ExtAttr> },
    /// Метод: тип возврата, имя, параметры (имя, тип).
    Operation { ret: IdlType, name: String, params: Vec<(String, IdlType)>, attrs: Vec<ExtAttr> },
    /// Поле словаря.
    DictField { ty: IdlType, name: String, default: Option<String>, required: bool, attrs: Vec<ExtAttr> },
}

/// Одно описание верхнего уровня.
#[derive(Debug, Clone, PartialEq)]
pub enum Decl {
    /// Интерфейс (имя, родитель, расширенные атрибуты, члены).
    Interface { name: String, parent: Option<String>, attrs: Vec<ExtAttr>, members: Vec<Member> },
    /// Словарь (имя, родитель, расширенные атрибуты, поля).
    Dictionary { name: String, parent: Option<String>, attrs: Vec<ExtAttr>, members: Vec<Member> },
    /// Строковое перечисление.
    Enum { name: String, values: Vec<String> },
    /// Псевдоним типа.
    Typedef { name: String, ty: IdlType },
}

/// Разобранный файл WebIDL.
#[derive(Debug, Clone, PartialEq)]
pub struct IdlFile {
    /// Объявления в исходном порядке.
    pub decls: Vec<Decl>,
}

/// Токен разбора WebIDL.
#[derive(Debug, Clone, PartialEq)]
enum Tok {
    Ident(String),
    Str(String),
    Num(String),
    Sym(char),
    Eof,
}

/// Разбивает текст WebIDL на токены, отбрасывая комментарии.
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
            c if c.is_ascii_alphanumeric() || c == '_' => {
                let mut value = String::new();
                value.push(c);
                while let Some(&next) = chars.peek() {
                    if next.is_ascii_alphanumeric() || next == '_' {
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

/// Курсор по токенам разбора WebIDL.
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

    /// Ожидает идентификатор (допустимы ключевые слова как имена полей).
    fn expect_ident(&mut self) -> Result<String, String> {
        match self.next() {
            Tok::Ident(name) => Ok(name),
            other => Err(format!("ожидался идентификатор, получено {other:?}")),
        }
    }

    /// Разбирает блок расширенных атрибутов `[...]`, если присутствует.
    fn parse_ext_attrs(&mut self) -> Result<Vec<ExtAttr>, String> {
        let mut out = Vec::new();
        if self.peek() != &Tok::Sym('[') {
            return Ok(out);
        }
        self.next();
        loop {
            let name = self.expect_ident()?;
            let mut arg = None;
            if self.peek() == &Tok::Sym('=') {
                self.next();
                arg = Some(match self.next() {
                    Tok::Ident(s) | Tok::Str(s) | Tok::Num(s) => s,
                    Tok::Sym('-') => match self.next() {
                        Tok::Num(n) => format!("-{n}"),
                        other => return Err(format!("ожидалось число, получено {other:?}")),
                    },
                    other => return Err(format!("ожидался аргумент атрибута, получено {other:?}")),
                });
            } else if self.peek() == &Tok::Sym('(') {
                self.next();
                let mut depth = 1;
                let mut text = String::new();
                loop {
                    match self.next() {
                        Tok::Sym('(') => {
                            depth += 1;
                            text.push('(');
                        }
                        Tok::Sym(')') => {
                            depth -= 1;
                            if depth == 0 {
                                break;
                            }
                            text.push(')');
                        }
                        Tok::Ident(s) | Tok::Str(s) | Tok::Num(s) => {
                            text.push_str(&s);
                        }
                        Tok::Sym(c) => text.push(c),
                        Tok::Eof => return Err("незакрытый аргумент атрибута".into()),
                    }
                }
                arg = Some(text);
            }
            out.push(ExtAttr { name, arg });
            match self.peek().clone() {
                Tok::Sym(',') => {
                    self.next();
                }
                Tok::Sym(']') => {
                    self.next();
                    break;
                }
                other => return Err(format!("ожидался ',' или ']', получено {other:?}")),
            }
        }
        Ok(out)
    }

    /// Разбирает тип WebIDL: имя с доводами, объединение, nullable.
    fn parse_type(&mut self) -> Result<IdlType, String> {
        if self.peek() == &Tok::Sym('(') {
            self.next();
            let mut parts = Vec::new();
            loop {
                parts.push(self.parse_type()?);
                match self.next() {
                    Tok::Ident(k) if k == "or" => continue,
                    Tok::Sym(')') => break,
                    other => return Err(format!("ожидалось 'or' или ')', получено {other:?}")),
                }
            }
            return Ok(IdlType::Union(parts));
        }
        // Многоключевые скаляры вида `unsigned long long`.
        let first = self.expect_ident()?;
        let mut name = first.clone();
        if first == "unsigned" {
            if let Tok::Ident(second) = self.peek().clone() {
                self.next();
                name = format!("unsigned {second}");
                if second == "long" && matches!(self.peek(), Tok::Ident(k) if k == "long") {
                    self.next();
                    name = "unsigned long long".into();
                }
            }
        }
        let mut args = Vec::new();
        if self.peek() == &Tok::Sym('<') {
            self.next();
            loop {
                args.push(self.parse_type()?);
                match self.next() {
                    Tok::Sym(',') => continue,
                    Tok::Sym('>') => break,
                    other => return Err(format!("ожидался ',' или '>', получено {other:?}")),
                }
            }
        }
        let nullable = if self.peek() == &Tok::Sym('?') {
            self.next();
            true
        } else {
            false
        };
        Ok(IdlType::Named { name, args, nullable })
    }

    /// Разбирает значение по умолчанию или константы как исходный текст.
    fn parse_literal(&mut self) -> Result<String, String> {
        match self.peek().clone() {
            Tok::Sym('-') => {
                self.next();
                match self.next() {
                    Tok::Num(n) => Ok(format!("-{n}")),
                    other => Err(format!("ожидалось число, получено {other:?}")),
                }
            }
            Tok::Num(n) => {
                self.next();
                Ok(n)
            }
            Tok::Str(s) => {
                self.next();
                Ok(format!("\"{s}\""))
            }
            Tok::Ident(s) if s == "true" || s == "false" || s == "null" || s == "Infinity" || s == "NaN" => {
                self.next();
                Ok(s)
            }
            Tok::Sym('[') => {
                self.next();
                let mut depth = 1;
                let mut text = String::from("[");
                loop {
                    match self.next() {
                        Tok::Sym('[') => {
                            depth += 1;
                            text.push('[');
                        }
                        Tok::Sym(']') => {
                            depth -= 1;
                            text.push(']');
                            if depth == 0 {
                                break;
                            }
                        }
                        Tok::Ident(s) | Tok::Str(s) | Tok::Num(s) => text.push_str(&s),
                        Tok::Sym(c) => text.push(c),
                        Tok::Eof => return Err("незакрытый список по умолчанию".into()),
                    }
                }
                Ok(text)
            }
            other => Err(format!("ожидался литерал, получено {other:?}")),
        }
    }

    /// Разбирает члены интерфейса.
    fn parse_interface_members(&mut self) -> Result<Vec<Member>, String> {
        let mut members = Vec::new();
        loop {
            match self.peek().clone() {
                Tok::Sym('}') => {
                    self.next();
                    break;
                }
                Tok::Eof => return Err("незакрытый интерфейс".into()),
                Tok::Sym(';') => {
                    self.next();
                    continue;
                }
                _ => {}
            }
            let attrs = self.parse_ext_attrs()?;
            match self.peek().clone() {
                Tok::Ident(k) if k == "const" => {
                    self.next();
                    let ty = self.parse_type()?;
                    let name = self.expect_ident()?;
                    self.expect_sym('=')?;
                    let value = self.parse_literal()?;
                    self.expect_sym(';')?;
                    members.push(Member::Const { ty, name, value, attrs });
                }
                Tok::Ident(k) if k == "readonly" => {
                    self.next();
                    if !matches!(self.peek(), Tok::Ident(a) if a == "attribute") {
                        return Err("ожидался attribute после readonly".into());
                    }
                    self.next();
                    let ty = self.parse_type()?;
                    let name = self.expect_ident()?;
                    self.expect_sym(';')?;
                    members.push(Member::Attribute { ty, name, readonly: true, attrs });
                }
                Tok::Ident(k) if k == "attribute" => {
                    self.next();
                    let ty = self.parse_type()?;
                    let name = self.expect_ident()?;
                    self.expect_sym(';')?;
                    members.push(Member::Attribute { ty, name, readonly: false, attrs });
                }
                Tok::Ident(k) if k == "static" || k == "getter" || k == "setter" || k == "deleter" => {
                    return Err(format!("член интерфейса {k} пока не поддерживается"));
                }
                _ => {
                    let ret = self.parse_type()?;
                    let name = self.expect_ident()?;
                    self.expect_sym('(')?;
                    let mut params = Vec::new();
                    if self.peek() != &Tok::Sym(')') {
                        loop {
                            let _pattrs = self.parse_ext_attrs()?;
                            let pty = self.parse_type()?;
                            let pname = self.expect_ident()?;
                            params.push((pname, pty));
                            match self.next() {
                                Tok::Sym(',') => continue,
                                Tok::Sym(')') => break,
                                other => {
                                    return Err(format!(
                                        "ожидался ',' или ')', получено {other:?}"
                                    ))
                                }
                            }
                        }
                    } else {
                        self.next();
                    }
                    self.expect_sym(';')?;
                    members.push(Member::Operation { ret, name, params, attrs });
                }
            }
        }
        Ok(members)
    }

    /// Разбирает члены словаря.
    fn parse_dict_members(&mut self) -> Result<Vec<Member>, String> {
        let mut members = Vec::new();
        loop {
            match self.peek().clone() {
                Tok::Sym('}') => {
                    self.next();
                    break;
                }
                Tok::Eof => return Err("незакрытый словарь".into()),
                Tok::Sym(';') => {
                    self.next();
                    continue;
                }
                _ => {}
            }
            let attrs = self.parse_ext_attrs()?;
            let (required, ty) = if matches!(self.peek(), Tok::Ident(k) if k == "required") {
                self.next();
                (true, self.parse_type()?)
            } else {
                (false, self.parse_type()?)
            };
            let name = self.expect_ident()?;
            let default = if self.peek() == &Tok::Sym('=') {
                self.next();
                Some(self.parse_literal()?)
            } else {
                None
            };
            self.expect_sym(';')?;
            members.push(Member::DictField { ty, name, default, required, attrs });
        }
        Ok(members)
    }

    /// Разбирает остаток объявления интерфейса после ключевого слова.
    fn parse_interface(&mut self, attrs: Vec<ExtAttr>) -> Result<Decl, String> {
        let name = self.expect_ident()?;
        let parent = if matches!(self.peek(), Tok::Sym(':')) {
            self.next();
            Some(self.expect_ident()?)
        } else {
            None
        };
        self.expect_sym('{')?;
        let members = self.parse_interface_members()?;
        self.expect_sym(';')?;
        Ok(Decl::Interface { name, parent, attrs, members })
    }

    /// Разбирает остаток объявления словаря после ключевого слова.
    fn parse_dictionary(&mut self, attrs: Vec<ExtAttr>) -> Result<Decl, String> {
        let name = self.expect_ident()?;
        let parent = if matches!(self.peek(), Tok::Sym(':')) {
            self.next();
            Some(self.expect_ident()?)
        } else {
            None
        };
        self.expect_sym('{')?;
        let members = self.parse_dict_members()?;
        self.expect_sym(';')?;
        Ok(Decl::Dictionary { name, parent, attrs, members })
    }

    /// Разбирает перечисление после ключевого слова.
    fn parse_enum(&mut self) -> Result<Decl, String> {
        let name = self.expect_ident()?;
        self.expect_sym('{')?;
        let mut values = Vec::new();
        loop {
            match self.next() {
                Tok::Str(s) => values.push(s),
                Tok::Sym('}') => break,
                Tok::Eof => return Err("незакрытое перечисление".into()),
                other => return Err(format!("ожидалась строка перечисления, получено {other:?}")),
            }
            match self.next() {
                Tok::Sym(',') => continue,
                Tok::Sym('}') => break,
                other => return Err(format!("ожидался ',' или '}}', получено {other:?}")),
            }
        }
        self.expect_sym(';')?;
        Ok(Decl::Enum { name, values })
    }

    /// Разбирает весь файл WebIDL.
    fn parse_file(&mut self) -> Result<IdlFile, String> {
        let mut file = IdlFile { decls: Vec::new() };
        loop {
            if self.peek() == &Tok::Eof {
                break;
            }
            if self.peek() == &Tok::Sym(';') {
                self.next();
                continue;
            }
            let attrs = self.parse_ext_attrs()?;
            match self.peek().clone() {
                Tok::Ident(k) if k == "interface" => {
                    self.next();
                    file.decls.push(self.parse_interface(attrs)?);
                }
                Tok::Ident(k) if k == "dictionary" => {
                    self.next();
                    file.decls.push(self.parse_dictionary(attrs)?);
                }
                Tok::Ident(k) if k == "enum" => {
                    self.next();
                    file.decls.push(self.parse_enum()?);
                }
                Tok::Ident(k) if k == "typedef" => {
                    self.next();
                    let ty = self.parse_type()?;
                    let name = self.expect_ident()?;
                    self.expect_sym(';')?;
                    file.decls.push(Decl::Typedef { name, ty });
                }
                other => return Err(format!("неожиданный токен {other:?}")),
            }
        }
        Ok(file)
    }
}

/// Разбирает текст WebIDL в структуру (спайк В).
///
/// Вход: `text`.
/// Выход: разобранный файл.
/// Ошибки: синтаксис вне поддерживаемого подмножества.
/// Зависимости: [`lex`]. Побочные эффекты: нет.
pub fn parse_idl(text: &str) -> Result<IdlFile, String> {
    let toks = lex(text)?;
    let mut parser = Parser { toks, pos: 0 };
    parser.parse_file()
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Проверяет разбор интерфейса с константами и атрибутами-методами.
    #[test]
    fn parses_interface_members() {
        let text = "interface T {\n const unsigned short UNKNOWN = 0;\n readonly attribute unsigned short type;\n [RaisesException] void setTranslate(float tx, float ty);\n};\n";
        let file = parse_idl(text).unwrap();
        match &file.decls[0] {
            Decl::Interface { members, .. } => {
                assert_eq!(members.len(), 3);
                assert!(matches!(members[0], Member::Const { .. }));
                assert!(matches!(members[1], Member::Attribute { readonly: true, .. }));
            }
            other => panic!("ожидался интерфейс, получено {other:?}"),
        }
    }

    /// Проверяет разбор словаря с умолчанием и перечисления строк.
    #[test]
    fn parses_dictionary_and_enum() {
        let text = "enum Durability { \"strict\", \"relaxed\" };\ndictionary Options { boolean persisted; Durability durability = \"strict\"; };\n";
        let file = parse_idl(text).unwrap();
        assert_eq!(file.decls.len(), 2);
        match &file.decls[1] {
            Decl::Dictionary { members, .. } => assert_eq!(members.len(), 2),
            other => panic!("ожидался словарь, получено {other:?}"),
        }
    }

    /// Проверяет отказ на незакрытом интерфейсе.
    #[test]
    fn rejects_unclosed_interface() {
        assert!(parse_idl("interface Foo { void bar(").is_err());
    }
}
