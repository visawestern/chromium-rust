//! Разбор файлов Mojom (подмножество спайка В, этап v2.3).
//!
//! Поддерживаются декларации модуля, импортов, перечислений, структур,
//! объединений, интерфейсов и констант с типами, нужными выбранным
//! описаниям эталона. Всё вне подмножества даёт ошибку разбора.

mod codec;
mod gen;

pub use gen::generate_rust;

use std::collections::BTreeMap;

/// Значение по умолчанию поля или параметра.
#[derive(Debug, Clone, PartialEq)]
pub enum DefaultValue {
    /// Целое число.
    Int(i64),
    /// Вещественное число как исходный текст.
    Float(String),
    /// Логическое значение.
    Bool(bool),
    /// Строковый литерал без кавычек.
    Str(String),
    /// Ссылка на вариант перечисления (`Тип.Вариант`).
    EnumRef(String),
    /// Пустой список.
    EmptyList,
}

/// Тип поля: квалифицированное имя с доводами и признаком nullable.
#[derive(Debug, Clone, PartialEq)]
pub struct TypeRef {
    /// Имя типа с точками, например `url.mojom.Url` или `array<string>`.
    pub name: String,
    /// Доводы в угловых скобках.
    pub args: Vec<TypeRef>,
    /// Суффикс `?` — nullable.
    pub nullable: bool,
}

/// Поле структуры или объединения и параметр метода.
#[derive(Debug, Clone, PartialEq)]
pub struct Field {
    /// Имя поля.
    pub name: String,
    /// Тип поля.
    pub ty: TypeRef,
    /// Значение по умолчанию, если задано.
    pub default: Option<DefaultValue>,
}

/// Вариант перечисления.
#[derive(Debug, Clone, PartialEq)]
pub struct EnumVariant {
    /// Имя варианта как в исходнике.
    pub name: String,
    /// Явное числовое значение, если задано.
    pub value: Option<i64>,
}

/// Метод интерфейса.
#[derive(Debug, Clone, PartialEq)]
pub struct Method {
    /// Имя метода как в исходнике.
    pub name: String,
    /// Параметры запроса.
    pub params: Vec<Field>,
    /// Параметры ответа; пусто — ответа нет.
    pub responses: Vec<Field>,
}

/// Одно описание верхнего уровня разобранного файла.
#[derive(Debug, Clone, PartialEq)]
pub enum Decl {
    /// Перечисление.
    Enum { name: String, variants: Vec<EnumVariant> },
    /// Структура.
    Struct { name: String, fields: Vec<Field> },
    /// Объединение.
    Union { name: String, fields: Vec<Field> },
    /// Интерфейс.
    Interface { name: String, methods: Vec<Method> },
    /// Константа верхнего уровня.
    Const { name: String, ty: TypeRef, value: DefaultValue },
}

/// Разобранный файл Mojom.
#[derive(Debug, Clone, PartialEq)]
pub struct MojomFile {
    /// Имя модуля (`module a.b.c;`).
    pub module: Option<String>,
    /// Импорты как заданы в исходнике.
    pub imports: Vec<String>,
    /// Объявления в исходном порядке.
    pub decls: Vec<Decl>,
}

/// Токен разбора с местом для сообщений об ошибках.
#[derive(Debug, Clone, PartialEq)]
enum Tok {
    Ident(String),
    Str(String),
    Num(String),
    Sym(char),
    Eof,
}

/// Разбивает текст Mojom на токены, отбрасывая комментарии.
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
            '-' if chars.peek() == Some(&'>') => {
                chars.next();
                out.push(Tok::Sym('>'));
                out.push(Tok::Sym('-'));
            }
            other => out.push(Tok::Sym(other)),
        }
    }
    out.push(Tok::Eof);
    Ok(out)
}

/// Курсор по токенам с сообщениями об ошибках разбора.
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

    /// Ожидает символ; ошибка — если следующий токен другой.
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

    /// Пропускает атрибут в квадратных скобках перед объявлением.
    fn skip_attribute(&mut self) -> Result<(), String> {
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
                Tok::Eof => return Err("незакрытый атрибут".into()),
                _ => {}
            }
        }
    }

    /// Разбирает значение по умолчанию после `=`.
    fn parse_default(&mut self) -> Result<DefaultValue, String> {
        match self.next() {
            Tok::Sym('-') => match self.next() {
                Tok::Num(n) => Ok(DefaultValue::Int(-n.parse::<i64>().map_err(|e| e.to_string())?)),
                other => Err(format!("ожидалось число после '-', получено {other:?}")),
            },
            Tok::Num(n) => {
                if n.contains('.') || n.contains('e') || n.contains('E') {
                    Ok(DefaultValue::Float(n))
                } else {
                    Ok(DefaultValue::Int(n.parse::<i64>().map_err(|e| e.to_string())?))
                }
            }
            Tok::Str(s) => Ok(DefaultValue::Str(s)),
            Tok::Ident(name) if name == "true" => Ok(DefaultValue::Bool(true)),
            Tok::Ident(name) if name == "false" => Ok(DefaultValue::Bool(false)),
            Tok::Ident(name) => Ok(DefaultValue::EnumRef(name)),
            Tok::Sym('[') => {
                self.expect_sym(']')?;
                Ok(DefaultValue::EmptyList)
            }
            other => Err(format!("ожидалось значение по умолчанию, получено {other:?}")),
        }
    }

    /// Разбирает тип с доводами и nullable-суффиксом.
    fn parse_type(&mut self) -> Result<TypeRef, String> {
        let name = self.expect_ident()?;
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
        Ok(TypeRef { name, args, nullable })
    }

    /// Разбирает поле: тип, имя, необязательное значение по умолчанию, `;`.
    fn parse_field(&mut self) -> Result<Field, String> {
        self.skip_attribute()?;
        let ty = self.parse_type()?;
        let name = self.expect_ident()?;
        let default = if self.peek() == &Tok::Sym('=') {
            self.next();
            Some(self.parse_default()?)
        } else {
            None
        };
        self.expect_sym(';')?;
        Ok(Field { name, ty, default })
    }

    /// Разбирает тело перечисления после имени.
    fn parse_enum(&mut self, name: String) -> Result<Decl, String> {
        self.expect_sym('{')?;
        let mut variants = Vec::new();
        loop {
            match self.peek().clone() {
                Tok::Sym('}') => {
                    self.next();
                    break;
                }
                Tok::Eof => return Err("незакрытое перечисление".into()),
                _ => {}
            }
            self.skip_attribute()?;
            let variant = self.expect_ident()?;
            let value = if self.peek() == &Tok::Sym('=') {
                self.next();
                match self.parse_default()? {
                    DefaultValue::Int(v) => Some(v),
                    _ => return Err("значение варианта не целое".into()),
                }
            } else {
                None
            };
            variants.push(EnumVariant { name: variant, value });
            match self.next() {
                Tok::Sym(',') => continue,
                Tok::Sym('}') => break,
                Tok::Eof => return Err("незакрытое перечисление".into()),
                other => return Err(format!("ожидался ',' или '}}', получено {other:?}")),
            }
        }
        self.expect_sym(';')?;
        Ok(Decl::Enum { name, variants })
    }

    /// Разбирает тело структуры или объединения после имени.
    fn parse_struct_like(&mut self, name: String, union: bool) -> Result<Decl, String> {
        self.expect_sym('{')?;
        let mut fields = Vec::new();
        loop {
            match self.peek().clone() {
                Tok::Sym('}') => {
                    self.next();
                    break;
                }
                Tok::Eof => return Err("незакрытая структура".into()),
                _ => {}
            }
            fields.push(self.parse_field()?);
        }
        self.expect_sym(';')?;
        Ok(if union {
            Decl::Union { name, fields }
        } else {
            Decl::Struct { name, fields }
        })
    }

    /// Разбирает тело интерфейса после имени.
    fn parse_interface(&mut self, name: String) -> Result<Decl, String> {
        self.expect_sym('{')?;
        let mut methods = Vec::new();
        loop {
            match self.peek().clone() {
                Tok::Sym('}') => {
                    self.next();
                    break;
                }
                Tok::Eof => return Err("незакрытый интерфейс".into()),
                _ => {}
            }
            self.skip_attribute()?;
            let method_name = self.expect_ident()?;
            let mut params = Vec::new();
            self.expect_sym('(')?;
            if self.peek() != &Tok::Sym(')') {
                loop {
                    let ty = self.parse_type()?;
                    let pname = self.expect_ident()?;
                    let default = if self.peek() == &Tok::Sym('=') {
                        self.next();
                        Some(self.parse_default()?)
                    } else {
                        None
                    };
                    params.push(Field { name: pname, ty, default });
                    match self.next() {
                        Tok::Sym(',') => continue,
                        Tok::Sym(')') => break,
                        other => return Err(format!("ожидался ',' или ')', получено {other:?}")),
                    }
                }
            } else {
                self.next();
            }
            let mut responses = Vec::new();
            // Ответ помечается парой токенов '-' '>' из лексера.
            if self.peek() == &Tok::Sym('-') {
                self.next();
                self.expect_sym('>')?;
                self.expect_sym('(')?;
                if self.peek() != &Tok::Sym(')') {
                    loop {
                        let ty = self.parse_type()?;
                        let pname = self.expect_ident()?;
                        responses.push(Field { name: pname, ty, default: None });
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
            }
            self.expect_sym(';')?;
            methods.push(Method { name: method_name, params, responses });
        }
        self.expect_sym(';')?;
        Ok(Decl::Interface { name, methods })
    }

    /// Разбирает весь файл.
    fn parse_file(&mut self) -> Result<MojomFile, String> {
        let mut file = MojomFile { module: None, imports: Vec::new(), decls: Vec::new() };
        loop {
            if self.peek() == &Tok::Eof {
                break;
            }
            self.skip_attribute()?;
            match self.peek().clone() {
                Tok::Ident(kw) if kw == "module" => {
                    self.next();
                    file.module = Some(self.expect_ident()?);
                    self.expect_sym(';')?;
                }
                Tok::Ident(kw) if kw == "import" => {
                    self.next();
                    match self.next() {
                        Tok::Str(path) => file.imports.push(path),
                        other => return Err(format!("ожидался путь импорта, получено {other:?}")),
                    }
                    self.expect_sym(';')?;
                }
                Tok::Ident(kw) if kw == "enum" => {
                    self.next();
                    let name = self.expect_ident()?;
                    file.decls.push(self.parse_enum(name)?);
                }
                Tok::Ident(kw) if kw == "struct" => {
                    self.next();
                    let name = self.expect_ident()?;
                    file.decls.push(self.parse_struct_like(name, false)?);
                }
                Tok::Ident(kw) if kw == "union" => {
                    self.next();
                    let name = self.expect_ident()?;
                    file.decls.push(self.parse_struct_like(name, true)?);
                }
                Tok::Ident(kw) if kw == "interface" => {
                    self.next();
                    let name = self.expect_ident()?;
                    file.decls.push(self.parse_interface(name)?);
                }
                Tok::Ident(kw) if kw == "const" => {
                    self.next();
                    let ty = self.parse_type()?;
                    let name = self.expect_ident()?;
                    self.expect_sym('=')?;
                    let value = self.parse_default()?;
                    self.expect_sym(';')?;
                    file.decls.push(Decl::Const { name, ty, value });
                }
                Tok::Ident(kw) if kw == "typedef" => {
                    self.next();
                    let _from = self.parse_type()?;
                    let _alias = self.expect_ident()?;
                    self.expect_sym(';')?;
                }
                other => return Err(format!("неожиданный токен {other:?}")),
            }
        }
        Ok(file)
    }
}

/// Разбирает текст файла Mojom в структуру (спайк В).
///
/// Вход: `text`.
/// Выход: разобранный файл.
/// Ошибки: синтаксис вне поддерживаемого подмножества.
/// Зависимости: [`lex`]. Побочные эффекты: нет.
pub fn parse_mojom(text: &str) -> Result<MojomFile, String> {
    let toks = lex(text)?;
    let mut parser = Parser { toks, pos: 0 };
    parser.parse_file()
}

/// Собирает объявления по именам для проверки ссылок генератора.
///
/// Вход: `file`.
/// Выход: имя → объявление.
/// Зависимости: нет. Побочные эффекты: нет.
pub fn index_decls(file: &MojomFile) -> BTreeMap<String, Decl> {
    let mut out = BTreeMap::new();
    for decl in &file.decls {
        let name = match decl {
            Decl::Enum { name, .. }
            | Decl::Struct { name, .. }
            | Decl::Union { name, .. }
            | Decl::Interface { name, .. }
            | Decl::Const { name, .. } => name.clone(),
        };
        out.insert(name, decl.clone());
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Проверяет разбор структур времени с полями и типами.
    #[test]
    fn parses_time_structs() {
        let text = "module mojo_base.mojom;\nstruct Time { int64 internal_value; };\nstruct TimeDelta { int64 microseconds; };\n";
        let file = parse_mojom(text).unwrap();
        assert_eq!(file.module.as_deref(), Some("mojo_base.mojom"));
        assert_eq!(file.decls.len(), 2);
        match &file.decls[0] {
            Decl::Struct { name, fields } => {
                assert_eq!(name, "Time");
                assert_eq!(fields[0].name, "internal_value");
                assert_eq!(fields[0].ty.name, "int64");
            }
            other => panic!("ожидалась структура, получено {other:?}"),
        }
    }

    /// Проверяет разбор enum, interface и struct с импортами и умолчаниями.
    #[test]
    fn parses_policy_module() {
        let text = "module network.mojom;\nimport \"url/mojom/url.mojom\";\nenum PolicyValue { kNone, kRequireCorp, kCredentialless };\ninterface Reporter { Queue(url.mojom.Url blocked_url, bool report_only); Clone(pending_receiver<Reporter> receiver); };\nstruct Policy { PolicyValue value = PolicyValue.kNone; string? endpoint; };\n";
        let file = parse_mojom(text).unwrap();
        assert_eq!(file.imports, vec!["url/mojom/url.mojom"]);
        assert_eq!(file.decls.len(), 3);
        match &file.decls[2] {
            Decl::Struct { fields, .. } => {
                assert_eq!(fields[0].default, Some(DefaultValue::EnumRef("PolicyValue.kNone".into())));
                assert!(fields[1].ty.nullable);
            }
            other => panic!("ожидалась структура, получено {other:?}"),
        }
    }

    /// Проверяет отказ на незакрытом интерфейсе.
    #[test]
    fn rejects_unclosed_interface() {
        assert!(parse_mojom("interface Foo { Bar(").is_err());
    }
}
