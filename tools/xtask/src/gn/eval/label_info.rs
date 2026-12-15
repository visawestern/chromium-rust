//! Свойства меток GN и раскрытие подстановок в строках.

use super::{eval_expr, Env, Value};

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
    // Запись метки может завершаться косой чертой (`//a/b/`): имя цели при
    // этом дополняется последним компонентом пути, как без слэша.
    let trimmed = target.trim_end_matches('/');
    let target = if trimmed.is_empty() { target } else { trimmed };
    let cur = match env.get("__current_dir") {
        Value::Str(s) => s,
        _ => String::new(),
    };
    if let Some(rest) = target.strip_prefix("//") {
        match rest.split_once(':') {
            Some((d, "")) => {
                let last = d.rsplit('/').next().unwrap_or(d);
                format!("//{d}:{last}")
            }
            Some(_) => target.to_string(),
            None => {
                let last = rest.rsplit('/').next().unwrap_or(rest);
                format!("{target}:{last}")
            }
        }
    } else if let Some(name) = target.strip_prefix(':') {
        if cur.is_empty() {
            format!("//:{name}")
        } else {
            format!("//{cur}:{name}")
        }
    } else if let Some((d, n)) = target.rsplit_once(':') {
        let n = if n.is_empty() {
            d.rsplit('/').next().unwrap_or(d)
        } else {
            n
        };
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
pub(super) fn label_info(label: &str, what: &str, env: &Env) -> Value {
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

/// Раскрывает подстановки `$имя` и `${имя}` в строке.
///
/// Вход: `s`; `env` — значения переменных.
/// Выход: строка с подставленными значениями либо `None`, если хотя бы одно
/// значение неизвестно или не является строкой.
/// Зависимости: [`Env`]. Побочные эффекты: нет.
pub(super) fn expand_string(s: &str, env: &Env) -> Option<String> {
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
