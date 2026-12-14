//! Вычисление значений GN и условий.
//!
//! Значение выражения GN: логическое, строка, число как строка, список или
//! [`Value::Unknown`]. Неизвестное значение возникает, когда переменная не
//! определена, условие зависит от непереданной настройки или встретилась
//! неподдерживаемая конструкция. Неизвестность распространяется по
//! выражению и никогда не превращается молча в «ложь» или «истину»:
//! вызывающий код обязан записать её в отчёт.

use std::collections::BTreeMap;

use crate::gn::parser::{Expr, Stmt};

/// Значение выражения GN.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Value {
    Bool(bool),
    Str(String),
    List(Vec<Value>),
    /// Область значений: именованные поля.
    Scope(BTreeMap<String, Value>),
    Unknown,
}

/// Окружение вычисления: слои значений переменных.
///
/// Чтение идёт от верхнего слоя к нижнему, запись всегда в верхний.
/// Открытие слоя не копирует значения: это и есть причина, по которой
/// большие списки исходников не копируются на каждом вызове шаблона.
#[derive(Debug, Clone, Default)]
pub struct Env {
    layers: Vec<BTreeMap<String, Value>>,
}

impl Env {
    /// Пустое окружение с одним слоем.
    pub fn new() -> Self {
        Env { layers: vec![BTreeMap::new()] }
    }

    /// Окружение из готовых значений.
    pub fn from_pairs(pairs: impl IntoIterator<Item = (String, Value)>) -> Self {
        let mut env = Env::new();
        for (k, v) in pairs {
            env.set(&k, v);
        }
        env
    }

    /// Значение переменной либо [`Value::Unknown`]: поиск от верхнего слоя.
    pub fn get(&self, name: &str) -> Value {
        self.get_ref(name).cloned().unwrap_or(Value::Unknown)
    }

    /// Ссылка на значение переменной без копирования.
    pub fn get_ref(&self, name: &str) -> Option<&Value> {
        for layer in self.layers.iter().rev() {
            if let Some(value) = layer.get(name) {
                return Some(value);
            }
        }
        None
    }

    /// Забирает значение из ВЕРХНЕГО слоя без копирования.
    ///
    /// Вход: `name`.
    /// Выход: значение либо [`Value::Unknown`], если в верхнем слое его нет;
    /// нижележащие слои не изменяются.
    /// Зависимости: нет. Побочные эффекты: изменяет верхний слой.
    pub fn take_top(&mut self, name: &str) -> Value {
        self.layers
            .last_mut()
            .and_then(|layer| layer.remove(name))
            .unwrap_or(Value::Unknown)
    }

    /// Есть ли переменная в верхнем слое.
    pub fn has_in_top(&self, name: &str) -> bool {
        self.layers.last().map(|l| l.contains_key(name)).unwrap_or(false)
    }

    /// Есть ли переменная в любом слое.
    pub fn contains(&self, name: &str) -> bool {
        self.layers.iter().any(|l| l.contains_key(name))
    }

    /// Записывает переменную в верхний слой.
    pub fn set(&mut self, name: &str, value: Value) {
        if let Some(layer) = self.layers.last_mut() {
            layer.insert(name.to_string(), value);
        }
    }

    /// Значения верхнего слоя: то, что записано в текущей области.
    /// Копирует найденные значения с заданным началом имени из всех слоёв.
    ///
    /// Вход: `prefix` — начало имени, например `invoker.`.
    /// Выход: карта `<имя без начала -> значение>`; верхние слои главнее.
    /// Зависимости: нет. Побочные эффекты: нет.
    pub fn with_prefix(&self, prefix: &str) -> BTreeMap<String, Value> {
        let mut found = BTreeMap::new();
        for layer in &self.layers {
            for (key, value) in layer {
                if let Some(rest) = key.strip_prefix(prefix) {
                    found.insert(rest.to_string(), value.clone());
                }
            }
        }
        found
    }

    pub fn vars(&self) -> &BTreeMap<String, Value> {
        self.layers.last().expect("у окружения всегда есть слой")
    }

    /// Число слоёв окружения.
    pub fn depth(&self) -> usize {
        self.layers.len()
    }

    /// Открывает новый слой без копирования значений.
    pub fn push_scope(&mut self) {
        self.layers.push(BTreeMap::new());
    }

    /// Закрывает верхний слой; последний слой не закрывается.
    pub fn pop_scope(&mut self) {
        if self.layers.len() > 1 {
            self.layers.pop();
        }
    }
}

/// Вычисляет выражение.
///
/// Вход: `expr`; `env` — известные значения переменных.
/// Выход: значение, возможно [`Value::Unknown`].
/// Ошибки: не возвращает; ошибки выражаются неизвестностью.
/// Зависимости: [`Env`]. Побочные эффекты: нет.
pub fn eval_expr(expr: &Expr, env: &Env) -> Value {
    match expr {
        Expr::Bool(b) => Value::Bool(*b),
        Expr::Str(s) => match expand_string(s, env) {
            Some(text) => Value::Str(text),
            None => Value::Unknown,
        },
        Expr::Num(n) => Value::Str(n.clone()),
        Expr::Ident(name) => env.get(name),
        Expr::List(items) => {
            // Частично известный список сохраняется: неизвестные записи остаются
            // в нём отметкой, а не стирают весь список.
            Value::List(items.iter().map(|item| eval_expr(item, env)).collect())
        }
        Expr::Scope(stmts) => eval_scope(stmts, env),
        Expr::Call(name, args) => match name.as_str() {
            "defined" if args.len() == 1 => defined(&args[0], env),
            "string_replace" if args.len() == 3 => {
                match (eval_expr(&args[0], env), eval_expr(&args[1], env), eval_expr(&args[2], env)) {
                    (Value::Str(s), Value::Str(from), Value::Str(to)) => {
                        Value::Str(s.replace(&from, &to))
                    }
                    _ => Value::Unknown,
                }
            }
            "get_label_info" if args.len() == 2 => {
                let label = eval_expr(&args[0], env);
                let what = eval_expr(&args[1], env);
                match (label, what) {
                    (Value::Str(label), Value::Str(what)) => label_info(&label, &what),
                    _ => Value::Unknown,
                }
            }
            "filter_include" if args.len() == 2 => {
                let all = eval_expr(&args[0], env);
                let patterns = eval_expr(&args[1], env);
                filter_values(all, patterns, true)
            }
            "rebase_path" if args.len() == 2 || args.len() == 3 => {
                let input = eval_expr(&args[0], env);
                let from = eval_expr(&args[1], env);
                let to = args.get(2).map(|a| eval_expr(a, env));
                match (input, from, to) {
                    (Value::Str(input), Value::Str(from), None) => {
                        Value::Str(rebase_path(&input, &from, None))
                    }
                    (Value::Str(input), Value::Str(from), Some(Value::Str(to))) => {
                        Value::Str(rebase_path(&input, &from, Some(&to)))
                    }
                    (Value::List(items), Value::Str(from), None) => Value::List(
                        items
                            .into_iter()
                            .map(|item| match item {
                                Value::Str(s) => Value::Str(rebase_path(&s, &from, None)),
                                other => other,
                            })
                            .collect(),
                    ),
                    _ => Value::Unknown,
                }
            }
            "get_path_info" if args.len() == 2 => {
                let path = eval_expr(&args[0], env);
                let what = eval_expr(&args[1], env);
                match (path, what) {
                    (Value::Str(path), Value::Str(what)) => path_info(&path, &what),
                    _ => Value::Unknown,
                }
            }
            "filter_exclude" if args.len() == 2 => {
                let all = eval_expr(&args[0], env);
                let patterns = eval_expr(&args[1], env);
                filter_values(all, patterns, false)
            }
            _ => Value::Unknown,
        },
        Expr::Binary(op, left, right) => eval_binary(op, left, right, env),
        Expr::Unary(op, inner) => match (op.as_str(), eval_expr(inner, env)) {
            ("!", Value::Bool(b)) => Value::Bool(!b),
            ("-", Value::Str(s)) => s
                .parse::<i64>()
                .map(|n| Value::Str((-n).to_string()))
                .unwrap_or(Value::Unknown),
            _ => Value::Unknown,
        },
    }
}

/// Отбирает или исключает записи списка по шаблонам с `*`.
///
/// Вход: `all` — список; `patterns` — список шаблонов (`*.cc`, точное имя); `include` —
/// отбирать совпавшие или исключать их.
/// Выход: отфильтрованный список либо [`Value::Unknown`] при неверных видах.
/// Зависимости: [`matches_pattern`]. Побочные эффекты: нет.
fn filter_values(all: Value, patterns: Value, include: bool) -> Value {
    match (all, patterns) {
        (Value::List(all), Value::List(patterns)) => Value::List(
            all.into_iter()
                .filter(|item| {
                    let matched = patterns.iter().any(|p| match (item, p) {
                        (Value::Str(item), Value::Str(pattern)) => matches_pattern(item, pattern),
                        _ => false,
                    });
                    matched == include
                })
                .collect(),
        ),
        _ => Value::Unknown,
    }
}

/// Совпадает ли запись с шаблоном: `*` в начале или конце или точное равенство.
///
/// Вход: `text`; `pattern`.
/// Выход: совпадение.
/// Зависимости: нет. Побочные эффекты: нет.
fn matches_pattern(text: &str, pattern: &str) -> bool {
    if let Some(suffix) = pattern.strip_prefix('*') {
        text.ends_with(suffix)
    } else if let Some(prefix) = pattern.strip_suffix('*') {
        text.starts_with(prefix)
    } else {
        text == pattern
    }
}

/// Пересчитывает путь от одного каталога к другому.
///
/// Вход: `input` — путь, абсолютный от корня (`//...`) или относительный; `from` —
/// каталог, относительно которого задан `input`; `to` — каталог результата
/// (отсутствие означает вернуть путь от корня с `//`).
/// Выход: путь относительно `to` (или от корня).
/// Зависимости: [`crate::gn::graph::normalize_path`]. Побочные эффекты: нет.
fn rebase_path(input: &str, from: &str, to: Option<&str>) -> String {
    let absolute = |path: &str, base: &str| -> Vec<String> {
        let joined = if path.starts_with("//") {
            path.trim_start_matches("//").to_string()
        } else {
            let base = base.trim_start_matches("//");
            if base.is_empty() {
                path.to_string()
            } else {
                format!("{base}/{path}")
            }
        };
        crate::gn::graph::normalize_path(&joined)
            .split('/')
            .filter(|c| !c.is_empty())
            .map(str::to_string)
            .collect()
    };
    let target = absolute(input, from);
    match to {
        None => format!("//{}", target.join("/")),
        Some(to) => {
            let base = absolute(to, "");
            let common = base
                .iter()
                .zip(target.iter())
                .take_while(|(a, b)| a == b)
                .count();
            let mut parts: Vec<String> = vec!["..".to_string(); base.len() - common];
            parts.extend(target[common..].iter().cloned());
            if parts.is_empty() {
                ".".to_string()
            } else {
                parts.join("/")
            }
        }
    }
}

/// Свойства пути для `get_path_info(путь, свойство)`.
///
/// Вход: `path`; `what` — `dir`, `name`, `extension`, `file_name` или `abspath`.
/// Выход: значение свойства строкой; для `abspath` без корня проекта — неизвестность.
/// Зависимости: нет. Побочные эффекты: нет.
fn path_info(path: &str, what: &str) -> Value {
    let (dir, file) = path.rsplit_once('/').unwrap_or(("", path));
    let (stem, ext) = file.rsplit_once('.').unwrap_or((file, ""));
    match what {
        "dir" => Value::Str(dir.to_string()),
        "name" => Value::Str(stem.to_string()),
        "extension" => Value::Str(ext.to_string()),
        "file_name" => Value::Str(file.to_string()),
        // Виртуальный абсолютный путь модели: корень проекта отображается в "/".
        // Это не путь файловой системы, а согласованное представление для
        // сравнений внутри разбора; записано в ограничениях.
        "abspath" => Value::Str(format!(
            "/{}",
            crate::gn::graph::normalize_path(path).trim_start_matches('/')
        )),
        _ => Value::Unknown,
    }
}

/// Вычисляет область значений `{ ... }`.
///
/// Вход: `stmts` — записи области; `env` — окружающие значения.
/// Выход: [`Value::Scope`] с полями, заданными областью; `Unknown`, если
/// область задаёт неизвестное значение.
/// Зависимости: [`exec_simple`]. Побочные эффекты: нет.
fn eval_scope(stmts: &[Stmt], env: &Env) -> Value {
    let mut child = env.clone();
    child.push_scope();
    exec_simple(stmts, &mut child);
    let fields = child.vars().clone();
    if fields.values().any(|v| *v == Value::Unknown) {
        return Value::Unknown;
    }
    Value::Scope(fields)
}

/// Исполняет простые записи области: присваивания и ветвления.
///
/// Вход: `stmts`; `env`.
/// Побочные эффекты: изменяет `env`; прочие записи пропускаются и остаются
/// заметными через неизвестность значений.
fn exec_simple(stmts: &[Stmt], env: &mut Env) {
    for stmt in stmts {
        match stmt {
            Stmt::Assign(name, op, expr) => {
                let value = eval_expr(expr, env);
                let combined = match op.as_str() {
                    "=" => value,
                    "+=" => match (env.get(name), value) {
                        (Value::List(mut a), Value::List(b)) => {
                            a.extend(b);
                            Value::List(a)
                        }
                        (Value::Unknown, _) | (_, Value::Unknown) => Value::Unknown,
                        _ => Value::Unknown,
                    },
                    _ => Value::Unknown,
                };
                env.set(name, combined);
            }
            Stmt::If { cond, then_branch, else_branch } => {
                match truthiness(&eval_expr(cond, env)) {
                    Some(true) => exec_simple(then_branch, env),
                    Some(false) => {
                        if let Some(branch) = else_branch {
                            exec_simple(branch, env);
                        }
                    }
                    None => {}
                }
            }
            _ => {}
        }
    }
}

/// Вычисляет встроенную проверку `defined(имя)`.
///
/// Вход: `expr` — имя или поле вида `invoker.x`; `env`.
/// Выход: логическое значение, определено ли имя; неизвестность для прочих выражений.
/// Зависимости: [`Env::contains`]. Побочные эффекты: нет.
fn defined(expr: &Expr, env: &Env) -> Value {
    match expr {
        Expr::Ident(name) => Value::Bool(env.contains(name)),
        Expr::Binary(op, left, right) if op == "." => {
            if let (Expr::Ident(obj), Expr::Ident(field)) = (left.as_ref(), right.as_ref()) {
                if let Value::Scope(fields) = env.get(obj) {
                    Value::Bool(fields.contains_key(field))
                } else {
                    Value::Bool(env.contains(&format!("{obj}.{field}")))
                }
            } else {
                Value::Unknown
            }
        }
        _ => Value::Unknown,
    }
}

/// Разбирает метку GN на составные части.
///
/// Вход: `label` — метка вида `//путь:имя` или `//путь:имя(//цепочка:имя)`.
/// Выход: составная часть метки без цепочки инструментов и цепочка, если она записана.
/// Зависимости: нет. Побочные эффекты: нет.
fn split_label(label: &str) -> (String, Option<String>) {
    match label.split_once('(') {
        Some((target, toolchain)) => (
            target.to_string(),
            Some(toolchain.trim_end_matches(')').to_string()),
        ),
        None => (label.to_string(), None),
    }
}

/// Вычисляет `get_label_info(метка, свойство)`.
///
/// Вход: `label`; `what` — имя свойства.
/// Выход: значение свойства строкой; неизвестность для свойств путей вывода
/// (они требуют каталога сборки) и для неизвестных свойств.
/// Зависимости: [`split_label`]. Побочные эффекты: нет.
fn label_info(label: &str, what: &str) -> Value {
    let (target, toolchain) = split_label(label);
    let (dir, name) = match target.rsplit_once(':') {
        Some((d, n)) => (d.to_string(), n.to_string()),
        None => match target.rsplit_once('/') {
            Some((d, n)) => (d.to_string(), n.to_string()),
            None => (String::new(), target.clone()),
        },
    };
    match what {
        "name" => Value::Str(name),
        "dir" => Value::Str(dir),
        "target_label" | "label_no_toolchain" => Value::Str(target),
        "toolchain" => match toolchain {
            Some(tc) => Value::Str(tc),
            None => Value::Unknown,
        },
        "label_with_toolchain" => match toolchain {
            Some(tc) => Value::Str(format!("{target}({tc})")),
            None => Value::Str(target),
        },
        _ => Value::Unknown,
    }
}

/// Вычисляет двоичную операцию.
///
/// Вход: `op`; `left`, `right`; `env`.
/// Выход: значение либо неизвестность.
/// Зависимости: [`eval_expr`], [`truthiness`]. Побочные эффекты: нет.
fn eval_binary(op: &str, left: &Expr, right: &Expr, env: &Env) -> Value {
    // Обращение к полю вида `invoker.deps`: имя переменной с точкой.
    if op == "." {
        if let (Expr::Ident(obj), Expr::Ident(member)) = (left, right) {
            if let Value::Scope(fields) = env.get(obj) {
                if let Some(value) = fields.get(member) {
                    return value.clone();
                }
            }
            return env.get(&format!("{obj}.{member}"));
        }
        return Value::Unknown;
    }
    let l = eval_expr(left, env);
    let r = eval_expr(right, env);
    match op {
        "[ ]" => match (&l, &r) {
            (Value::List(items), Value::Str(index)) => index
                .parse::<usize>()
                .ok()
                .and_then(|i| items.get(i).cloned())
                .unwrap_or(Value::Unknown),
            _ => Value::Unknown,
        },
        "&&" => match (truthiness(&l), truthiness(&r)) {
            (Some(false), _) | (_, Some(false)) => Value::Bool(false),
            (Some(true), Some(true)) => Value::Bool(true),
            _ => Value::Unknown,
        },
        "||" => match (truthiness(&l), truthiness(&r)) {
            (Some(true), _) | (_, Some(true)) => Value::Bool(true),
            (Some(false), Some(false)) => Value::Bool(false),
            _ => Value::Unknown,
        },
        "==" => equality(&l, &r),
        "!=" => match equality(&l, &r) {
            Value::Bool(b) => Value::Bool(!b),
            _ => Value::Unknown,
        },
        "<" | ">" | "<=" | ">=" => match (&l, &r) {
            (Value::Str(a), Value::Str(b)) => Value::Bool(match op {
                "<" => a < b,
                ">" => a > b,
                "<=" => a <= b,
                _ => a >= b,
            }),
            _ => Value::Unknown,
        },
        "+" => match (l, r) {
            (Value::List(mut a), Value::List(b)) => {
                a.extend(b);
                Value::List(a)
            }
            (Value::Str(a), Value::Str(b)) => Value::Str(format!("{a}{b}")),
            (Value::List(mut a), Value::Str(b)) => {
                a.push(Value::Str(b));
                Value::List(a)
            }
            _ => Value::Unknown,
        },
        "-" => match (l, r) {
            (Value::List(a), Value::List(b)) => Value::List(
                a.into_iter().filter(|x| !b.contains(x)).collect(),
            ),
            _ => Value::Unknown,
        },
        _ => Value::Unknown,
    }
}

/// Сравнивает два значения на равенство.
///
/// Вход: `a`, `b`.
/// Выход: логическое значение либо неизвестность.
/// Зависимости: [`Value`]. Побочные эффекты: нет.
fn equality(a: &Value, b: &Value) -> Value {
    match (a, b) {
        (Value::Bool(x), Value::Bool(y)) => Value::Bool(x == y),
        (Value::Str(x), Value::Str(y)) => Value::Bool(x == y),
        (Value::List(x), Value::List(y)) => Value::Bool(x == y),
        (Value::Unknown, _) | (_, Value::Unknown) => Value::Unknown,
        _ => Value::Bool(false),
    }
}

/// Раскрывает подстановки `$имя` и `${имя}` в строке.
///
/// Вход: `s`; `env` — значения переменных.
/// Выход: строка с подставленными значениями либо `None`, если хотя бы одно
/// значение неизвестно или не является строкой.
/// Зависимости: [`Env`]. Побочные эффекты: нет.
fn expand_string(s: &str, env: &Env) -> Option<String> {
    let mut out = String::new();
    let mut chars = s.chars().peekable();
    while let Some(c) = chars.next() {
        if c != '$' {
            out.push(c);
            continue;
        }
        match chars.peek().copied() {
            Some('$') => {
                chars.next();
                out.push('$');
            }
            Some('{') => {
                chars.next();
                let mut name = String::new();
                loop {
                    match chars.next() {
                        Some('}') => break,
                        Some(ch) => name.push(ch),
                        None => return None,
                    }
                }
                match env.get(&name) {
                    Value::Str(v) => out.push_str(&v),
                    Value::Bool(b) => out.push_str(if b { "true" } else { "false" }),
                    _ => return None,
                }
            }
            Some(ch) if ch.is_alphanumeric() || ch == '_' => {
                let mut name = String::new();
                while let Some(ch) = chars.peek().copied() {
                    if ch.is_alphanumeric() || ch == '_' {
                        name.push(ch);
                        chars.next();
                    } else {
                        break;
                    }
                }
                match env.get(&name) {
                    Value::Str(v) => out.push_str(&v),
                    Value::Bool(b) => out.push_str(if b { "true" } else { "false" }),
                    _ => return None,
                }
            }
            _ => out.push('$'),
        }
    }
    Some(out)
}

/// Логическая истинность значения для условий.
///
/// Вход: `value`.
/// Выход: `Some(истина)` для известного значения; `None` для неизвестного
/// или значения, которое в GN не является условием.
/// Зависимости: [`Value`]. Побочные эффекты: нет.
pub fn truthiness(value: &Value) -> Option<bool> {
    match value {
        Value::Bool(b) => Some(*b),
        _ => None,
    }
}

#[cfg(test)]
mod tests {
    use super::{eval_expr, truthiness, Env, Value};
    use crate::gn::parser::{Expr, Stmt};

    fn env() -> Env {
        Env::from_pairs([
            ("is_mac".to_string(), Value::Bool(true)),
            ("is_win".to_string(), Value::Bool(false)),
            ("target_os".to_string(), Value::Str("mac".into())),
            ("empty".to_string(), Value::List(vec![])),
            ("items".to_string(), Value::List(vec![Value::Str("a".into()), Value::Str("b".into())])),
        ])
    }

    #[test]
    fn simple_values() {
        let e = env();
        assert_eq!(eval_expr(&Expr::Ident("is_mac".into()), &e), Value::Bool(true));
        assert_eq!(eval_expr(&Expr::Bool(false), &e), Value::Bool(false));
        assert_eq!(eval_expr(&Expr::Str("x".into()), &e), Value::Str("x".into()));
        assert_eq!(eval_expr(&Expr::Ident("missing".into()), &e), Value::Unknown);
    }

    #[test]
    fn comparisons() {
        let e = env();
        let eq = Expr::Binary(
            "==".into(),
            Box::new(Expr::Ident("target_os".into())),
            Box::new(Expr::Str("mac".into())),
        );
        assert_eq!(eval_expr(&eq, &e), Value::Bool(true));
        let ne = Expr::Binary(
            "!=".into(),
            Box::new(Expr::Ident("is_win".into())),
            Box::new(Expr::Ident("is_mac".into())),
        );
        assert_eq!(eval_expr(&ne, &e), Value::Bool(true));
    }

    #[test]
    fn logic_operators() {
        let e = env();
        let and = Expr::Binary(
            "&&".into(),
            Box::new(Expr::Ident("is_mac".into())),
            Box::new(Expr::Ident("is_win".into())),
        );
        assert_eq!(eval_expr(&and, &e), Value::Bool(false));
        let or = Expr::Binary(
            "||".into(),
            Box::new(Expr::Ident("is_mac".into())),
            Box::new(Expr::Ident("is_win".into())),
        );
        assert_eq!(eval_expr(&or, &e), Value::Bool(true));
        let not = Expr::Unary("!".into(), Box::new(Expr::Ident("is_win".into())));
        assert_eq!(eval_expr(&not, &e), Value::Bool(true));
    }

    #[test]
    fn unknown_propagates() {
        let e = env();
        let and = Expr::Binary(
            "&&".into(),
            Box::new(Expr::Ident("missing".into())),
            Box::new(Expr::Ident("is_mac".into())),
        );
        assert_eq!(eval_expr(&and, &e), Value::Unknown);
        let or = Expr::Binary(
            "||".into(),
            Box::new(Expr::Ident("is_mac".into())),
            Box::new(Expr::Ident("missing".into())),
        );
        assert_eq!(eval_expr(&or, &e), Value::Bool(true));
    }

    #[test]
    fn lists_concatenate() {
        let e = env();
        let plus = Expr::Binary(
            "+".into(),
            Box::new(Expr::Ident("empty".into())),
            Box::new(Expr::Ident("items".into())),
        );
        assert_eq!(
            eval_expr(&plus, &e),
            Value::List(vec![Value::Str("a".into()), Value::Str("b".into())])
        );
    }

    #[test]
    fn scopes_have_fields() {
        let e = env();
        let scope = Expr::Scope(vec![
            Stmt::Assign(
                "name".into(),
                "=".into(),
                Expr::Str("blink".into()),
            ),
            Stmt::Assign(
                "suffix".into(),
                "=".into(),
                Expr::Str("_blink".into()),
            ),
        ]);
        let value = eval_expr(&scope, &e);
        match &value {
            Value::Scope(fields) => {
                assert_eq!(fields.get("name"), Some(&Value::Str("blink".into())));
                assert_eq!(fields.get("suffix"), Some(&Value::Str("_blink".into())));
            }
            other => panic!("ожидалась область, получено {other:?}"),
        }
        let mut with_scope = e.clone();
        with_scope.set("variant", value);
        let access = Expr::Binary(
            ".".into(),
            Box::new(Expr::Ident("variant".into())),
            Box::new(Expr::Ident("name".into())),
        );
        assert_eq!(eval_expr(&access, &with_scope), Value::Str("blink".into()));
        let defined = Expr::Call(
            "defined".into(),
            vec![Expr::Binary(
                ".".into(),
                Box::new(Expr::Ident("variant".into())),
                Box::new(Expr::Ident("suffix".into())),
            )],
        );
        assert_eq!(eval_expr(&defined, &with_scope), Value::Bool(true));
    }

    #[test]
    fn string_interpolation_of_bools() {
        let e = env();
        assert_eq!(
            eval_expr(&Expr::Str("mac=$is_mac".into()), &e),
            Value::Str("mac=true".into())
        );
        assert_eq!(
            eval_expr(&Expr::Str("win=$is_win".into()), &e),
            Value::Str("win=false".into())
        );
        assert_eq!(eval_expr(&Expr::Str("x=$missing".into()), &e), Value::Unknown);
    }

    #[test]
    fn rebase_path_arithmetic() {
        let e = env();
        let call = |input: &str, from: &str, to: Option<&str>| {
            let mut args = vec![Expr::Str(input.into()), Expr::Str(from.into())];
            if let Some(to) = to {
                args.push(Expr::Str(to.into()));
            }
            eval_expr(&Expr::Call("rebase_path".into(), args), &e)
        };
        assert_eq!(call("//a/b", "//out/ref", None), Value::Str("//a/b".into()));
        assert_eq!(call("//a/b", "//out/ref", Some("//")), Value::Str("a/b".into()));
        assert_eq!(
            call("gen/x", "out/ref", Some("//out/ref")),
            Value::Str("gen/x".into())
        );
        assert_eq!(
            call("//a/b", "//out/ref", Some("//out")),
            Value::Str("../a/b".into())
        );
    }

    #[test]
    fn filter_include_and_get_path_info() {
        let e = env();
        let filter = Expr::Call(
            "filter_include".into(),
            vec![
                Expr::List(vec![
                    Expr::Str("a.cc".into()),
                    Expr::Str("b.h".into()),
                    Expr::Str("c.cc".into()),
                ]),
                Expr::List(vec![Expr::Str("*.cc".into())]),
            ],
        );
        assert_eq!(
            eval_expr(&filter, &e),
            Value::List(vec![Value::Str("a.cc".into()), Value::Str("c.cc".into())])
        );
        let info = |what: &str| {
            eval_expr(
                &Expr::Call(
                    "get_path_info".into(),
                    vec![Expr::Str("base/strings/x.cc".into()), Expr::Str(what.into())],
                ),
                &e,
            )
        };
        assert_eq!(info("dir"), Value::Str("base/strings".into()));
        assert_eq!(info("name"), Value::Str("x".into()));
        assert_eq!(info("extension"), Value::Str("cc".into()));
        assert_eq!(info("file_name"), Value::Str("x.cc".into()));
        assert_eq!(info("abspath"), Value::Str("/base/strings/x.cc".into()));
    }

    #[test]
    fn string_replace_works() {
        let e = env();
        let call = Expr::Call(
            "string_replace".into(),
            vec![
                Expr::Str("en-US".into()),
                Expr::Str("-".into()),
                Expr::Str("_".into()),
            ],
        );
        assert_eq!(eval_expr(&call, &e), Value::Str("en_US".into()));
        let unknown = Expr::Call(
            "string_replace".into(),
            vec![Expr::Str("a".into()), Expr::Ident("missing".into()), Expr::Str("b".into())],
        );
        assert_eq!(eval_expr(&unknown, &e), Value::Unknown);
    }

    #[test]
    fn label_info_parts() {
        let e = env();
        let call = |label: &str, what: &str| {
            eval_expr(
                &Expr::Call(
                    "get_label_info".into(),
                    vec![Expr::Str(label.into()), Expr::Str(what.into())],
                ),
                &e,
            )
        };
        assert_eq!(call("//a/b:c", "name"), Value::Str("c".into()));
        assert_eq!(call("//a/b:c", "dir"), Value::Str("//a/b".into()));
        assert_eq!(call("//a/b:c", "target_label"), Value::Str("//a/b:c".into()));
        assert_eq!(
            call("//a/b:c(//t:default)", "label_no_toolchain"),
            Value::Str("//a/b:c".into())
        );
        assert_eq!(
            call("//a/b:c(//t:default)", "toolchain"),
            Value::Str("//t:default".into())
        );
        assert_eq!(
            call("//a/b:c(//t:default)", "label_with_toolchain"),
            Value::Str("//a/b:c(//t:default)".into())
        );
        assert_eq!(call("//a/b:c", "root_out_dir"), Value::Unknown);
    }

    #[test]
    fn defined_checks_presence() {
        let e = env();
        assert_eq!(
            eval_expr(&Expr::Call("defined".into(), vec![Expr::Ident("is_mac".into())]), &e),
            Value::Bool(true)
        );
        assert_eq!(
            eval_expr(&Expr::Call("defined".into(), vec![Expr::Ident("missing".into())]), &e),
            Value::Bool(false)
        );
        assert_eq!(
            eval_expr(
                &Expr::Call(
                    "defined".into(),
                    vec![Expr::Binary(
                        ".".into(),
                        Box::new(Expr::Ident("invoker".into())),
                        Box::new(Expr::Ident("deps".into()))
                    )]
                ),
                &e
            ),
            Value::Bool(false)
        );
    }

    #[test]
    fn truthiness_only_for_bool() {
        assert_eq!(truthiness(&Value::Bool(true)), Some(true));
        assert_eq!(truthiness(&Value::Str("x".into())), None);
        assert_eq!(truthiness(&Value::Unknown), None);
    }
}
