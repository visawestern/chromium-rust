//! Вычисление значений GN и условий.
//!
//! Значения и окружение - в [`value`]; вычисление выражений - здесь.

mod value;

pub use value::{Env, Value};

use crate::gn::parser::{Expr, Stmt};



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
            "process_file_template" if args.len() == 2 => {
                let inputs = eval_expr(&args[0], env);
                let templates = eval_expr(&args[1], env);
                match (inputs, templates) {
                    (Value::List(inputs), templates) => {
                        let templates = match templates {
                            Value::List(list) => list,
                            single @ Value::Str(_) => vec![single],
                            _ => return Value::Unknown,
                        };
                        let mut out = Vec::new();
                        for input in inputs {
                            let Value::Str(path) = input else { continue };
                            for template in &templates {
                                let Value::Str(template) = template else { continue };
                                out.push(Value::Str(expand_file_template(template, &path, env)));
                            }
                        }
                        Value::List(out)
                    }
                    _ => Value::Unknown,
                }
            }
            "getenv" if args.len() == 1 => match eval_expr(&args[0], env) {
                Value::Str(name) => match std::env::var(&name) {
                    Ok(value) => Value::Str(value),
                    Err(_) => Value::Unknown,
                },
                _ => Value::Unknown,
            },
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
                    (Value::Str(label), Value::Str(what)) => label_info(&label, &what, env),
                    _ => Value::Unknown,
                }
            }
            "filter_labels_include" if args.len() == 2 => {
                filter_labels(eval_expr(&args[0], env), eval_expr(&args[1], env), true)
            }
            "filter_labels_exclude" if args.len() == 2 => {
                filter_labels(eval_expr(&args[0], env), eval_expr(&args[1], env), false)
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
                    (Value::List(items), Value::Str(from), Some(Value::Str(to))) => Value::List(
                        items
                            .into_iter()
                            .map(|item| match item {
                                Value::Str(s) => Value::Str(rebase_path(&s, &from, Some(&to))),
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
                    (Value::Str(path), Value::Str(what)) => path_info(&path, &what, env),
                    // Для списка путей GN применяет свойство к каждому элементу.
                    (Value::List(items), Value::Str(what)) => Value::List(
                        items
                            .into_iter()
                            .map(|item| match item {
                                Value::Str(path) => path_info(&path, &what, env),
                                other => other,
                            })
                            .collect(),
                    ),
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

/// Отбирает или исключает метки по шаблонам меток GN.
///
/// Вход: `labels` - список строк; `patterns` - список шаблонов (точная метка,
/// `//путь:*`, `//путь/*`, `*`); `include` - отбирать совпавшие или исключать их.
/// Выход: отфильтрованный список либо [`Value::Unknown`] при неверных видах.
/// Зависимости: [`matches_label_pattern`]. Побочные эффекты: нет.
fn filter_labels(labels: Value, patterns: Value, include: bool) -> Value {
    match (labels, patterns) {
        (Value::List(labels), Value::List(patterns)) => Value::List(
            labels
                .into_iter()
                .filter(|label| {
                    let matched = match label {
                        Value::Str(label) => patterns.iter().any(|p| match p {
                            Value::Str(pattern) => matches_label_pattern(label, pattern),
                            _ => false,
                        }),
                        _ => false,
                    };
                    matched == include
                })
                .collect(),
        ),
        _ => Value::Unknown,
    }
}

/// Совпадает ли метка с шаблоном меток GN (с цепочкой инструментов или без неё).
///
/// Вход: `label`; `pattern`.
/// Выход: совпадение по правилам `gn help label_pattern`.
/// Зависимости: нет. Побочные эффекты: нет.
fn matches_label_pattern(label: &str, pattern: &str) -> bool {
    let label = label.split('(').next().unwrap_or(label);
    if pattern == "*" {
        return true;
    }
    if let Some(prefix) = pattern.strip_suffix(":*") {
        return label.rsplit_once(':').map(|(d, _)| d) == Some(prefix);
    }
    if let Some(prefix) = pattern.strip_suffix("/*") {
        let dir = label.rsplit_once(':').map(|(d, _)| d).unwrap_or(label);
        return dir.starts_with(&format!("{prefix}/"));
    }
    label == pattern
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
        crate::gn::labels::normalize_path(&joined)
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

/// Раскрывает шаблон имени файла для `process_file_template`.
///
/// Вход: `template` с записями `{{source_name_part}}`, `{{source_file_part}}`,
/// `{{source_dir}}`, `{{source_root_relative_dir}}`, `{{source_gen_dir}}`,
/// `{{source_out_dir}}`; `path` исходника; `env` корневые каталоги.
/// Выход: готовая строка.
/// Зависимости: [`Env`]. Побочные эффекты: нет.
fn expand_file_template(template: &str, path: &str, env: &Env) -> String {
    let (dir, file) = path.rsplit_once('/').unwrap_or(("", path));
    let (stem, _ext) = file.rsplit_once('.').unwrap_or((file, ""));
    let root = |name: &str| match env.get(name) {
        Value::Str(s) => s,
        _ => String::new(),
    };
    let mut out = template.to_string();
    for (key, value) in [
        ("source_name_part", stem.to_string()),
        ("source_file_part", file.to_string()),
        ("source_dir", dir.to_string()),
        ("source_root_relative_dir", dir.to_string()),
        ("source_gen_dir", format!("{}/{}", root("root_gen_dir"), dir)),
        ("source_out_dir", format!("{}/{}", root("root_out_dir"), dir)),
    ] {
        out = out.replace(&format!("{{{{{key}}}}}"), &value);
    }
    out
}

/// Свойства пути для `get_path_info(путь, свойство)`.
///
/// Вход: `path`; `what` — `dir`, `name`, `extension`, `file_name` или `abspath`.
/// Выход: значение свойства строкой; для `abspath` без корня проекта — неизвестность.
/// Зависимости: нет. Побочные эффекты: нет.
fn path_info(path: &str, what: &str, env: &Env) -> Value {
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
        // Виртуальный абсолютный путь модели: корень проекта отображается в "/".
        // Относительный путь считается от каталога текущего файла.
        "abspath" => {
            let base = match env.get("__current_dir") {
                Value::Str(s) => s,
                _ => String::new(),
            };
            let joined = if path.starts_with('/') {
                path.trim_start_matches('/').to_string()
            } else if base.is_empty() {
                path.to_string()
            } else {
                format!("{base}/{path}")
            };
            Value::Str(format!("/{}", crate::gn::labels::normalize_path(&joined)))
        }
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

/// Приводит метку без цепочки к полному виду `//каталог:цель`.
///
/// Вход: `target` — метка без суффикса цепочки; `env` — окружение
/// (`__current_dir` — каталог текущего файла).
/// Выход: каноническая метка. Как в GN, отсутствующее имя цели дополняется
/// последним компонентом каталога, относительные формы разрешаются от
/// текущего каталога файла.
/// Зависимости: нет. Побочные эффекты: нет.
fn canonical_label(target: &str, env: &Env) -> String {
    if target.is_empty() {
        return String::new();
    }
    let cur = match env.get("__current_dir") {
        Value::Str(s) => s,
        _ => String::new(),
    };
    if let Some(rest) = target.strip_prefix("//") {
        if rest.contains(':') {
            target.to_string()
        } else {
            let last = rest.rsplit('/').next().unwrap_or(rest);
            format!("{target}:{last}")
        }
    } else if let Some(name) = target.strip_prefix(':') {
        if cur.is_empty() {
            format!("//:{name}")
        } else {
            format!("//{cur}:{name}")
        }
    } else if let Some((d, n)) = target.rsplit_once(':') {
        if cur.is_empty() {
            format!("//{d}:{n}")
        } else {
            format!("//{cur}/{d}:{n}")
        }
    } else {
        let last = target.rsplit('/').next().unwrap_or(target);
        if cur.is_empty() {
            format!("//{target}:{last}")
        } else {
            format!("//{cur}/{target}:{last}")
        }
    }
}

/// Вычисляет `get_label_info(метка, свойство)`.
///
/// Вход: `label`; `what` — имя свойства.
/// Выход: значение свойства строкой; неизвестность для свойств путей вывода
/// (они требуют каталога сборки) и для неизвестных свойств.
/// Зависимости: [`split_label`]. Побочные эффекты: нет.
fn label_info(label: &str, what: &str, env: &Env) -> Value {
    let (target, toolchain) = split_label(label);
    let target = canonical_label(&target, env);
    let (dir, name) = match target.rsplit_once(':') {
        Some((d, n)) => (d.to_string(), n.to_string()),
        None => (String::new(), target.clone()),
    };
    let current_toolchain = match env.get("current_toolchain") {
        Value::Str(s) => Some(s),
        _ => None,
    };
    match what {
        "name" => Value::Str(name),
        "dir" => Value::Str(dir),
        "target_label" | "label_no_toolchain" => Value::Str(target),
        "toolchain" => match toolchain.or(current_toolchain) {
            Some(tc) => Value::Str(tc),
            None => Value::Unknown,
        },
        "label_with_toolchain" => match toolchain.or(current_toolchain) {
            Some(tc) => Value::Str(format!("{target}({tc})")),
            None => Value::Str(target),
        },
        "root_out_dir" => env.get("root_out_dir"),
        "root_gen_dir" => env.get("root_gen_dir"),
        "target_out_dir" => match env.get("root_out_dir") {
            Value::Str(root) => Value::Str(format!("{root}/{}", dir.trim_start_matches("//"))),
            _ => Value::Unknown,
        },
        "target_gen_dir" => match env.get("root_gen_dir") {
            Value::Str(root) => Value::Str(format!("{root}/{}", dir.trim_start_matches("//"))),
            _ => Value::Unknown,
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
            let dotted = format!("{obj}.{member}");
            if env.contains(&dotted) {
                return env.get(&dotted);
            }
            // Как в GN: invoker находит и переменные объемлющих областей.
            if obj == "invoker" {
                return env.get(member);
            }
            return Value::Unknown;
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
                // Внутри ${...} в GN может стоять любое выражение.
                match crate::gn::parser::parse_expression(&name)
                    .ok()
                    .map(|expr| eval_expr(&expr, env))
                {
                    Some(Value::Str(v)) => out.push_str(&v),
                    Some(Value::Bool(b)) => out.push_str(if b { "true" } else { "false" }),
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
mod tests;
