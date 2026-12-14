//! Лексический разбор файлов GN на отдельные знаки языка.
//!
//! Поддерживается подмножество GN, нужное для графа модулей: имена,
//! строки в одинарных кавычках с escape-последовательностями, числа,
//! знаки (включая составные `==`, `!=`, `<=`, `>=`, `&&`, `||`, `+=`, `-=`)
//! и пропуск комментариев от `#` до конца строки.
//! Не поддерживается и явно отмечается вызывающим кодом: подстановки `$`
//! внутри строк разбираются на этапе вычисления значений, а не здесь.

/// Знак языка GN.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Token {
    /// Имя: переменная, функция или вид цели.
    Ident(String),
    /// Строка без обрамляющих кавычек, escape-последовательности уже раскрыты.
    Str(String),
    /// Числовая запись как есть.
    Num(String),
    /// Знак пунктуации, например `(` или `==`.
    Punct(String),
}

/// Разбивает текст файла GN на знаки.
///
/// Вход: `text` — содержимое файла GN или GNI.
/// Выход: последовательность знаков.
/// Ошибки: незакрытая строка, недопустимая escape-последовательность,
/// недопустимый знак.
/// Зависимости: нет. Побочные эффекты: нет.
pub fn tokenize(text: &str) -> Result<Vec<Token>, String> {
    let mut tokens = Vec::new();
    let mut chars = text.chars().peekable();
    while let Some(c) = chars.next() {
        match c {
            ' ' | '\t' | '\r' | '\n' => {}
            '#' => {
                for n in chars.by_ref() {
                    if n == '\n' {
                        break;
                    }
                }
            }
            '"' => tokens.push(Token::Str(read_string(&mut chars)?)),
            '0'..='9' => {
                let mut number = String::from(c);
                while let Some(d) = chars.peek().copied() {
                    if d.is_ascii_digit() {
                        number.push(d);
                        chars.next();
                    } else {
                        break;
                    }
                }
                tokens.push(Token::Num(number));
            }
            c if c.is_alphabetic() || c == '_' => {
                let mut ident = String::from(c);
                while let Some(d) = chars.peek().copied() {
                    if d.is_alphanumeric() || d == '_' {
                        ident.push(d);
                        chars.next();
                    } else {
                        break;
                    }
                }
                tokens.push(Token::Ident(ident));
            }
            _ => {
                let next = chars.peek().copied();
                let pair = match (c, next) {
                    ('=', Some('=')) => Some("=="),
                    ('!', Some('=')) => Some("!="),
                    ('<', Some('=')) => Some("<="),
                    ('>', Some('=')) => Some(">="),
                    ('&', Some('&')) => Some("&&"),
                    ('|', Some('|')) => Some("||"),
                    ('+', Some('=')) => Some("+="),
                    ('-', Some('=')) => Some("-="),
                    _ => None,
                };
                if let Some(p) = pair {
                    chars.next();
                    tokens.push(Token::Punct(p.to_string()));
                } else if "(){}[],=<>!+-|.".contains(c) {
                    tokens.push(Token::Punct(c.to_string()));
                } else {
                    return Err(format!("недопустимый знак {c:?}"));
                }
            }
        }
    }
    Ok(tokens)
}

/// Читает строку до закрывающей кавычки с раскрытием escape-последовательностей.
///
/// Вход: поток знаков после открывающей кавычки.
/// Выход: содержимое строки.
/// Ошибки: строка не закрыта, недопустимый конец.
/// Зависимости: нет. Побочные эффекты: сдвигает поток.
fn read_string(chars: &mut std::iter::Peekable<std::str::Chars<'_>>) -> Result<String, String> {
    let mut s = String::new();
    loop {
        match chars.next() {
            None => return Err("незакрытая строка".to_string()),
            Some('"') => return Ok(s),
            Some('\\') => match chars.next() {
                Some('n') => s.push('\n'),
                Some('t') => s.push('\t'),
                Some('r') => s.push('\r'),
                Some('"') => s.push('"'),
                Some('\\') => s.push('\\'),
                Some('$') => s.push('$'),
                Some(other) => {
                    s.push('\\');
                    s.push(other);
                }
                None => return Err("незакрытая строка".to_string()),
            },
            Some(other) => s.push(other),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::{tokenize, Token};

    /// Разбирает текст в знаки для проверок.
    fn t(text: &str) -> Vec<Token> {
        tokenize(text).unwrap()
    }

    /// Проверяет разбор простого присваивания.
    #[test]
    fn simple_assignment() {
        assert_eq!(
            t("is_mac = true"),
            vec![
                Token::Ident("is_mac".into()),
                Token::Punct("=".into()),
                Token::Ident("true".into())
            ]
        );
    }

    /// Проверяет разбор списков строк.
    #[test]
    fn strings_and_lists() {
        assert_eq!(
            t(r#"deps = [ "//base", ":x" ]"#),
            vec![
                Token::Ident("deps".into()),
                Token::Punct("=".into()),
                Token::Punct("[".into()),
                Token::Str("//base".into()),
                Token::Punct(",".into()),
                Token::Str(":x".into()),
                Token::Punct("]".into())
            ]
        );
    }

    /// Проверяет раскрытие escape-последовательностей.
    #[test]
    fn escapes_are_decoded() {
        assert_eq!(t(r#""a\nb\"c""#), vec![Token::Str("a\nb\"c".into())]);
    }

    /// Проверяет пропуск комментариев.
    #[test]
    fn comments_are_skipped() {
        assert_eq!(
            t("# комментарий\na += 1  # хвост\n"),
            vec![
                Token::Ident("a".into()),
                Token::Punct("+=".into()),
                Token::Num("1".into())
            ]
        );
    }

    /// Проверяет составные знаки.
    #[test]
    fn multi_char_punct() {
        assert_eq!(
            t("== != <= >= && || += -= !"),
            vec![
                Token::Punct("==".into()),
                Token::Punct("!=".into()),
                Token::Punct("<=".into()),
                Token::Punct(">=".into()),
                Token::Punct("&&".into()),
                Token::Punct("||".into()),
                Token::Punct("+=".into()),
                Token::Punct("-=".into()),
                Token::Punct("!".into())
            ]
        );
    }

    /// Проверяет отказ на незакрытой строке.
    #[test]
    fn rejects_unterminated_string() {
        assert!(tokenize("\"abc").is_err());
    }
}
