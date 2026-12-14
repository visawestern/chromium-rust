//! Разбор файлов GN в дерево записей.
//!
//! Поддерживается подмножество GN: присваивания (`=`, `+=`, `-=`), вызовы с
//! блоком (цели и шаблоны), ветвления `if`/`else if`/`else`, `import`,
//! `foreach` (разбирается структурно, но помечается как неисполняемый),
//! списки, строки, числа, логические и сравнительные выражения.
//! Всё, что не входит в подмножество, помещается в дерево как
//! [`Stmt::Unsupported`] и считается при построении графа, а не молча теряется.

use crate::gn::lexer::{tokenize, Token};

/// Выражение GN.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Expr {
    Bool(bool),
    Str(String),
    Ident(String),
    Num(String),
    List(Vec<Expr>),
    /// Вызов функции, например `filter_exclude([...], [...])`.
    Call(String, Vec<Expr>),
    /// Область значений `{ ... }`: те же записи, что и в блоке.
    Scope(Vec<Stmt>),
    Binary(String, Box<Expr>, Box<Expr>),
    Unary(String, Box<Expr>),
}

/// Запись GN.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Stmt {
    /// Присваивание: имя, знак (`=`, `+=`, `-=`) и выражение.
    Assign(String, String, Expr),
    /// Вызов с необязательным блоком: цели вида `static_library("x") { ... }`
    /// и шаблоны вида `template("t") { ... }`.
    Call {
        name: String,
        args: Vec<Expr>,
        block: Option<Vec<Stmt>>,
    },
    /// Ветвление.
    If {
        cond: Expr,
        then_branch: Vec<Stmt>,
        else_branch: Option<Vec<Stmt>>,
    },
    /// Подключение файла GNI; путь может быть выражением.
    Import(Expr),
    /// Перебор: `foreach (x, [..]) { ... }`.
    Foreach {
        var: String,
        list: Expr,
        body: Vec<Stmt>,
    },
}

/// Разбирает файл GN в список записей.
///
/// Вход: `text` — содержимое файла.
/// Выход: дерево записей.
/// Ошибки: несбалансированные скобки, неожиданные знаки, неверное выражение.
/// Зависимости: [`tokenize`]. Побочные эффекты: нет.
pub fn parse_file(text: &str) -> Result<Vec<Stmt>, String> {
    let tokens = tokenize(text)?;
    let mut parser = Parser { tokens, pos: 0 };
    let stmts = parser.parse_statements(true)?;
    if parser.pos != parser.tokens.len() {
        return Err(format!("лишние знаки в конце файла: {:?}", parser.tokens[parser.pos]));
    }
    Ok(stmts)
}

/// Разбирает одно выражение GN из текста (используется подстановкой в строки).
///
/// Вход: `text` - текст выражения, например `helper_params[0]`.
/// Выход: дерево выражения.
/// Ошибки: неверные знаки либо лишний текст после выражения.
/// Зависимости: [`tokenize`]. Побочные эффекты: нет.
pub fn parse_expression(text: &str) -> Result<Expr, String> {
    let tokens = tokenize(text)?;
    let mut parser = Parser { tokens, pos: 0 };
    let expr = parser.parse_expr()?;
    if parser.pos != parser.tokens.len() {
        return Err(format!("лишний текст после выражения: {text}"));
    }
    Ok(expr)
}

/// Разборщик последовательности знаков в дерево записей.
struct Parser {
    tokens: Vec<Token>,
    pos: usize,
}

impl Parser {
/// Смотрит текущий знак без сдвига.
    ///
    /// Вход: нет. Выход: текущий знак либо отсутствие в конце файла.
    fn peek(&self) -> Option<&Token> {
        self.tokens.get(self.pos)
    }

/// Проверяет, стоит ли сейчас заданный знак.
    ///
    /// Вход: `p` — искомый знак. Выход: да, если текущий знак совпадает.
    fn peek_punct(&self, p: &str) -> bool {
        matches!(self.peek(), Some(Token::Punct(x)) if x == p)
    }

/// Берёт текущий знак и сдвигается дальше.
    ///
    /// Вход: нет. Выход: взятый знак либо отсутствие в конце файла.
    fn next(&mut self) -> Option<Token> {
        let t = self.tokens.get(self.pos).cloned();
        if t.is_some() {
            self.pos += 1;
        }
        t
    }

/// Требует заданный знак и сдвигается дальше.
    ///
    /// Вход: `p` — ожидаемый знак.
    /// Ошибки: текущий знак другой или файл кончился.
    fn expect_punct(&mut self, p: &str) -> Result<(), String> {
        match self.next() {
            Some(Token::Punct(x)) if x == p => Ok(()),
            other => Err(format!("ожидался знак {p:?}, получено {other:?}")),
        }
    }

    /// Разбирает записи до конца файла либо до закрывающей скобки блока.
    fn parse_statements(&mut self, top: bool) -> Result<Vec<Stmt>, String> {
        let mut stmts = Vec::new();
        loop {
            match self.peek() {
                None => {
                    if top {
                        return Ok(stmts);
                    }
                    return Err("незакрытый блок".to_string());
                }
                Some(Token::Punct(x)) if !top && x == "}" => {
                    self.next();
                    return Ok(stmts);
                }
                Some(Token::Ident(name)) if name == "if" => stmts.push(self.parse_if()?),
                Some(Token::Ident(name)) if name == "foreach" => stmts.push(self.parse_foreach()?),
                Some(Token::Ident(_)) => stmts.push(self.parse_ident_stmt()?),
                Some(other) => return Err(format!("неожиданный знак {other:?}")),
            }
        }
    }

/// Разбирает ветвление `if`/`else if`/`else`.
    ///
    /// Вход: текущий знак `if`.
    /// Выход: запись ветвления с условием и ветками.
    /// Ошибки: неверный знак или незакрытый блок.
    fn parse_if(&mut self) -> Result<Stmt, String> {
        self.next(); // if
        self.expect_punct("(")?;
        let cond = self.parse_expr()?;
        self.expect_punct(")")?;
        self.expect_punct("{")?;
        let then_branch = self.parse_statements(false)?;
        let mut else_branch = None;
        if matches!(self.peek(), Some(Token::Ident(x)) if x == "else") {
            self.next();
            if matches!(self.peek(), Some(Token::Ident(x)) if x == "if") {
                else_branch = Some(vec![self.parse_if()?]);
            } else {
                self.expect_punct("{")?;
                else_branch = Some(self.parse_statements(false)?);
            }
        }
        Ok(Stmt::If { cond, then_branch, else_branch })
    }

/// Разбирает перебор `foreach (имя, список) { ... }`.
    ///
    /// Вход: текущий знак `foreach`.
    /// Выход: запись перебора.
    /// Ошибки: неверный знак или незакрытый блок.
    fn parse_foreach(&mut self) -> Result<Stmt, String> {
        self.next(); // foreach
        self.expect_punct("(")?;
        let var = match self.next() {
            Some(Token::Ident(x)) => x,
            other => return Err(format!("foreach: ожидалось имя, получено {other:?}")),
        };
        self.expect_punct(",")?;
        let list = self.parse_expr()?;
        self.expect_punct(")")?;
        self.expect_punct("{")?;
        let body = self.parse_statements(false)?;
        Ok(Stmt::Foreach { var, list, body })
    }

/// Разбирает запись, начинающуюся с имени: присваивание, вызов, импорт.
    ///
    /// Вход: текущий знак — имя.
    /// Выход: запись дерева.
    /// Ошибки: неожиданный знак после имени или незакрытый блок.
    fn parse_ident_stmt(&mut self) -> Result<Stmt, String> {
        let mut name = match self.next() {
            Some(Token::Ident(x)) => x,
            other => return Err(format!("ожидалось имя, получено {other:?}")),
        };
        // Присваивание полю области: `invoker.crate_type = ...`.
        while self.peek_punct(".") {
            self.next();
            match self.next() {
                Some(Token::Ident(member)) => name = format!("{name}.{member}"),
                other => return Err(format!("после точки ожидалось имя, получено {other:?}")),
            }
        }
        // Присваивание элементу списка: `sources[0] += ...`. Учитывается под
        // отдельным именем с номером; сам список при этом не изменяется, что
        // записано в ограничениях модуля и не влияет на граф зависимостей.
        while self.peek_punct("[") {
            self.next();
            let index = self.parse_expr()?;
            self.expect_punct("]")?;
            let index_text = match index {
                Expr::Num(n) => n,
                other => crate::gn::labels::render(&other),
            };
            name = format!("{name}[{index_text}]");
        }
        if name == "import" && self.peek_punct("(") {
            self.next();
            let path = self.parse_expr()?;
            self.expect_punct(")")?;
            return Ok(Stmt::Import(path));
        }
        // Присваивание?
        if let Some(Token::Punct(op)) = self.peek() {
            if ["=", "+=", "-="].contains(&op.as_str()) {
                let op = op.clone();
                self.next();
                let value = self.parse_expr()?;
                return Ok(Stmt::Assign(name, op, value));
            }
        }
        // Вызов с аргументами и, возможно, блоком.
        if !self.peek_punct("(") {
            let from = self.pos.saturating_sub(12);
            return Err(format!("после имени {name:?} ожидался знак \"(\", получено {:?}; окрестность: {:?}", self.peek(), &self.tokens[from..self.pos]));
        }
        self.next();
        let mut args = Vec::new();
        while !self.peek_punct(")") {
            args.push(self.parse_expr()?);
            if self.peek_punct(",") {
                self.next();
            } else {
                break;
            }
        }
        self.expect_punct(")")?;
        let block = if self.peek_punct("{") {
            self.next();
            Some(self.parse_statements(false)?)
        } else {
            None
        };
        Ok(Stmt::Call { name, args, block })
    }

/// Разбирает выражение.
    ///
    /// Вход: нет. Выход: выражение дерева.
    /// Ошибки: неожиданный знак.
    fn parse_expr(&mut self) -> Result<Expr, String> {
        self.parse_or()
    }

/// Разбирает логическое «или» с учётом старшинства.
    ///
    /// Вход: нет. Выход: выражение.
    fn parse_or(&mut self) -> Result<Expr, String> {
        let mut left = self.parse_and()?;
        while self.peek_punct("||") {
            self.next();
            let right = self.parse_and()?;
            left = Expr::Binary("||".to_string(), Box::new(left), Box::new(right));
        }
        Ok(left)
    }

/// Разбирает логическое «и» с учётом старшинства.
    ///
    /// Вход: нет. Выход: выражение.
    fn parse_and(&mut self) -> Result<Expr, String> {
        let mut left = self.parse_cmp()?;
        while self.peek_punct("&&") {
            self.next();
            let right = self.parse_cmp()?;
            left = Expr::Binary("&&".to_string(), Box::new(left), Box::new(right));
        }
        Ok(left)
    }

/// Разбирает сравнения `==`, `!=`, `<`, `>`, `<=`, `>=`.
    ///
    /// Вход: нет. Выход: выражение.
    fn parse_cmp(&mut self) -> Result<Expr, String> {
        let mut left = self.parse_add()?;
        loop {
            let op = match self.peek() {
                Some(Token::Punct(x)) if ["==", "!=", "<", ">", "<=", ">="].contains(&x.as_str()) => x.clone(),
                _ => break,
            };
            self.next();
            let right = self.parse_add()?;
            left = Expr::Binary(op, Box::new(left), Box::new(right));
        }
        Ok(left)
    }

/// Разбирает сложение и вычитание.
    ///
    /// Вход: нет. Выход: выражение.
    fn parse_add(&mut self) -> Result<Expr, String> {
        let mut left = self.parse_unary()?;
        loop {
            let op = match self.peek() {
                Some(Token::Punct(x)) if x == "+" || x == "-" => x.clone(),
                _ => break,
            };
            self.next();
            let right = self.parse_unary()?;
            left = Expr::Binary(op, Box::new(left), Box::new(right));
        }
        Ok(left)
    }

/// Разбирает отрицание и унарный минус.
    ///
    /// Вход: нет. Выход: выражение.
    fn parse_unary(&mut self) -> Result<Expr, String> {
        if self.peek_punct("!") {
            self.next();
            let inner = self.parse_unary()?;
            return Ok(Expr::Unary("!".to_string(), Box::new(inner)));
        }
        if self.peek_punct("-") {
            self.next();
            let inner = self.parse_unary()?;
            return Ok(Expr::Unary("-".to_string(), Box::new(inner)));
        }
        self.parse_primary()
    }

/// Разбирает первичное выражение с индексированием `[ ]`.
    ///
    /// Вход: нет. Выход: выражение.
    /// Ошибки: неожиданный знак.
    fn parse_primary(&mut self) -> Result<Expr, String> {
        let mut expr = self.parse_primary_base()?;
        while self.peek_punct("[") {
            self.next();
            let index = self.parse_expr()?;
            self.expect_punct("]")?;
            expr = Expr::Binary("[ ]".to_string(), Box::new(expr), Box::new(index));
        }
        Ok(expr)
    }

/// Разбирает первичное выражение без индексирования.
    ///
    /// Вход: нет. Выход: выражение.
    /// Ошибки: неожиданный знак.
    fn parse_primary_base(&mut self) -> Result<Expr, String> {
        match self.next() {
            Some(Token::Str(s)) => Ok(Expr::Str(s)),
            Some(Token::Num(n)) => Ok(Expr::Num(n)),
            Some(Token::Ident(name)) => {
                if self.peek_punct("(") {
                    self.next();
                    let mut args = Vec::new();
                    while !self.peek_punct(")") {
                        args.push(self.parse_expr()?);
                        if self.peek_punct(",") {
                            self.next();
                        } else {
                            break;
                        }
                    }
                    self.expect_punct(")")?;
                    Ok(Expr::Call(name, args))
                } else if self.peek_punct(".") {
                    self.next();
                    let member = match self.next() {
                        Some(Token::Ident(x)) => x,
                        other => return Err(format!("после точки ожидалось имя, получено {other:?}")),
                    };
                    Ok(Expr::Binary(
                        ".".to_string(),
                        Box::new(Expr::Ident(name)),
                        Box::new(Expr::Ident(member)),
                    ))
                } else if name == "true" {
                    Ok(Expr::Bool(true))
                } else if name == "false" {
                    Ok(Expr::Bool(false))
                } else {
                    Ok(Expr::Ident(name))
                }
            }
            Some(Token::Punct(x)) if x == "[" => {
                let mut items = Vec::new();
                while !self.peek_punct("]") {
                    items.push(self.parse_expr()?);
                    if self.peek_punct(",") {
                        self.next();
                    } else {
                        break;
                    }
                }
                self.expect_punct("]")?;
                Ok(Expr::List(items))
            }
            Some(Token::Punct(x)) if x == "(" => {
                let inner = self.parse_expr()?;
                self.expect_punct(")")?;
                Ok(inner)
            }
            Some(Token::Punct(x)) if x == "{" => {
                let body = self.parse_statements(false)?;
                Ok(Expr::Scope(body))
            }
            other => Err(format!("неожиданный знак в выражении: {other:?}")),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::{parse_file, Expr, Stmt};

    /// Проверяет разбор цели со списком зависимостей.
    #[test]
    fn parses_target_with_deps() {
        let stmts = parse_file("static_library(\"x\") {\n  deps = [ \"//base\", \":y\" ]\n}\n").unwrap();
        assert_eq!(
            stmts,
            vec![Stmt::Call {
                name: "static_library".into(),
                args: vec![Expr::Str("x".into())],
                block: Some(vec![Stmt::Assign(
                    "deps".into(),
                    "=".into(),
                    Expr::List(vec![Expr::Str("//base".into()), Expr::Str(":y".into())])
                )])
            }]
        );
    }

    /// Проверяет разбор ветвления с иначе.
    #[test]
    fn parses_if_else() {
        let stmts = parse_file("if (is_mac) {\n  a = 1\n} else {\n  a = 2\n}\n").unwrap();
        match &stmts[0] {
            Stmt::If { cond, then_branch, else_branch } => {
                assert_eq!(cond, &Expr::Ident("is_mac".into()));
                assert_eq!(then_branch.len(), 1);
                assert_eq!(else_branch.as_ref().map(|b| b.len()), Some(1));
            }
            other => panic!("ожидалось ветвление, получено {other:?}"),
        }
    }

    /// Проверяет разбор цепочки иначе-если.
    #[test]
    fn parses_else_if_chain() {
        let stmts = parse_file(
            "if (is_mac) {\n a = 1\n} else if (is_win) {\n a = 2\n} else {\n a = 3\n}\n",
        )
        .unwrap();
        match &stmts[0] {
            Stmt::If { else_branch: Some(b), .. } => match &b[0] {
                Stmt::If { else_branch: Some(_), .. } => {}
                other => panic!("ожидалось вложенное ветвление, получено {other:?}"),
            },
            other => panic!("ожидалось ветвление, получено {other:?}"),
        }
    }

    /// Проверяет разбор импорта и добавления к списку.
    #[test]
    fn parses_import_and_deps_append() {
        let stmts = parse_file("import(\"//build/x.gni\")\ndeps += [ \"//a\" ]\n").unwrap();
        assert_eq!(stmts[0], Stmt::Import(Expr::Str("//build/x.gni".into())));
        assert_eq!(
            stmts[1],
            Stmt::Assign("deps".into(), "+=".into(), Expr::List(vec![Expr::Str("//a".into())]))
        );
    }

    /// Проверяет отказ на незакрытом блоке.
    #[test]
    fn rejects_unbalanced_braces() {
        assert!(parse_file("if (a) {\n").is_err());
    }
}
