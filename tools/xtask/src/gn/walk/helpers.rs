//! Вспомогательные вычисления разбора GN.

use super::*;

/// Краткая запись значения для трассировки: без вывода целых больших списков.
///
/// Вход: `value`.
/// Выход: короткая строка: логическое, строка (до 80 знаков), список с числом
/// записей и первыми тремя краткими, область с числом полей, неизвестность.
/// Зависимости: [`Value`]. Побочные эффекты: нет.
pub(super) fn value_brief(value: &Value) -> String {
    match value {
        Value::Bool(b) => format!("логическое {b}"),
        Value::Str(s) => {
            let mut text: String = s.chars().take(80).collect();
            if s.chars().count() > 80 {
                text.push('…');
            }
            format!("строка {text:?}")
        }
        Value::List(items) => {
            let head: Vec<String> = items.iter().take(3).map(value_brief).collect();
            format!(
                "список[{}] ({}{})",
                items.len(),
                head.join(", "),
                if items.len() > 3 { ", …" } else { "" }
            )
        }
        Value::Scope(fields) => format!(
            "область[{}] {}",
            fields.len(),
            fields.keys().map(String::as_str).take(5).collect::<Vec<_>>().join(",")
        ),
        Value::Unknown => "НЕИЗВЕСТНО".to_string(),
    }
}

/// Стабильная запись значения для отпечатка контекста.
///
/// Вход: `value`.
/// Выход: строка, однозначно представляющая значение.
/// Зависимости: [`Value`]. Побочные эффекты: нет.
pub(super) fn value_fingerprint(value: &Value) -> String {
    match value {
        Value::Bool(b) => format!("b:{b}"),
        Value::Str(s) => format!("s:{s}"),
        Value::List(items) => {
            let inner: Vec<String> = items.iter().map(value_fingerprint).collect();
            format!("l:[{}]", inner.join(","))
        }
        Value::Scope(fields) => {
            let inner: Vec<String> = fields
                .iter()
                .map(|(k, v)| format!("{k}={}", value_fingerprint(v)))
                .collect();
            format!("o:{{{}}}", inner.join(","))
        }
        Value::Unknown => "u".to_string(),
    }
}

/// Укладывается ли значение в небольшой предел, чтобы отпечаток был дешёвым.
///
/// Вход: `value`; `budget` — оставшийся запас знаков и элементов.
/// Выход: да, если суммарный размер строк и число элементов укладываются в бюджет.
/// Зависимости: [`Value`]. Побочные эффекты: уменьшает `budget`.
pub(super) fn is_small(value: &Value, budget: &mut usize) -> bool {
    match value {
        Value::Bool(_) | Value::Unknown => true,
        Value::Scope(fields) => {
            if fields.len() > *budget {
                return false;
            }
            *budget -= fields.len();
            fields.values().all(|item| is_small(item, budget))
        }
        Value::Str(s) => {
            if s.len() > *budget {
                false
            } else {
                *budget -= s.len();
                true
            }
        }
        Value::List(items) => {
            if items.len() > *budget {
                return false;
            }
            *budget -= items.len();
            items.iter().all(|item| is_small(item, budget))
        }
    }
}

/// Свободные переменные файла: читаемые, но не назначенные раньше в файле.
///
/// Считается с запасом в сторону ошибки: присваивания внутри блоков не
/// убирают имя из свободных, поэтому отпечаток контекста учитывает лишнее,
/// но никогда не пропускает нужное.
///
/// Вход: записи файла.
/// Выход: имена в порядке первого чтения.
/// Зависимости: нет. Побочные эффекты: нет.
pub(super) fn free_vars(stmts: &[Stmt]) -> BTreeSet<String> {
    let mut assigned: BTreeSet<String> = BTreeSet::new();
    let mut free: Vec<String> = Vec::new();
    scan_stmts(stmts, &mut assigned, &mut free);
    free.into_iter().collect()
}

/// Обходит записи, собирая чтения и верхнеуровневые присваивания.
pub(super) fn scan_stmts(stmts: &[Stmt], assigned: &mut BTreeSet<String>, free: &mut Vec<String>) {
    for stmt in stmts {
        match stmt {
            Stmt::Assign(name, op, expr) => {
                if op != "=" {
                    take_read(name, assigned, free);
                }
                scan_expr(expr, assigned, free);
                assigned.insert(name.clone());
            }
            Stmt::Import(expr) => scan_expr(expr, assigned, free),
            Stmt::If { cond, then_branch, else_branch } => {
                scan_expr(cond, assigned, free);
                scan_block(then_branch, assigned, free);
                if let Some(branch) = else_branch {
                    scan_block(branch, assigned, free);
                }
            }
            Stmt::Foreach { var, list, body } => {
                scan_expr(list, assigned, free);
                let mut inner = assigned.clone();
                inner.insert(var.clone());
                scan_block(body, &mut inner, free);
            }
            Stmt::Call { name: _, args, block } => {
                for arg in args {
                    scan_expr(arg, assigned, free);
                }
                if let Some(block) = block {
                    scan_block(block, assigned, free);
                }
            }
        }
    }
}

/// Обходит блок с запасом: присваивания внутри блока не сокращают свободные.
pub(super) fn scan_block(stmts: &[Stmt], assigned: &mut BTreeSet<String>, free: &mut Vec<String>) {
    let mut inner = assigned.clone();
    scan_stmts(stmts, &mut inner, free);
}

/// Записывает чтение имени.
pub(super) fn take_read(name: &str, assigned: &BTreeSet<String>, free: &mut Vec<String>) {
    if !assigned.contains(name) && !free.iter().any(|f| f == name) {
        free.push(name.to_string());
    }
}

/// Обходит выражение, собирая чтения имён.
pub(super) fn scan_expr(expr: &Expr, assigned: &BTreeSet<String>, free: &mut Vec<String>) {
    match expr {
        Expr::Ident(name) => {
            if name != "true" && name != "false" {
                take_read(name, assigned, free);
            }
        }
        Expr::Str(text) => scan_string_interp(text, assigned, free),
        Expr::Bool(_) | Expr::Num(_) => {}
        Expr::List(items) => {
            for item in items {
                scan_expr(item, assigned, free);
            }
        }
        Expr::Call(_, args) => {
            for arg in args {
                scan_expr(arg, assigned, free);
            }
        }
        Expr::Binary(_, left, right) => {
            scan_expr(left, assigned, free);
            scan_expr(right, assigned, free);
        }
        Expr::Unary(_, inner) => scan_expr(inner, assigned, free),
        Expr::Scope(stmts) => {
            let mut inner = assigned.clone();
            scan_stmts(stmts, &mut inner, free);
        }
    }
}

/// Читает имена подстановок `$имя` и `${выражение}` в строке.
///
/// Вход: `text`; `assigned`; `free`.
/// Выход: нет. Побочные эффекты: пополняет `free`.
fn scan_string_interp(text: &str, assigned: &BTreeSet<String>, free: &mut Vec<String>) {
    let mut chars = text.chars().peekable();
    while let Some(c) = chars.next() {
        if c != '$' {
            continue;
        }
        match chars.peek().copied() {
            Some('$') => {
                chars.next();
            }
            Some('{') => {
                chars.next();
                let mut inner = String::new();
                for ch in chars.by_ref() {
                    if ch == '}' {
                        break;
                    }
                    inner.push(ch);
                }
                if let Ok(expr) = crate::gn::parser::parse_expression(&inner) {
                    scan_expr(&expr, assigned, free);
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
                take_read(&name, assigned, free);
            }
            _ => {}
        }
    }
}

/// Сложение значений для `+=`.
pub(super) fn add(left: Value, right: Value) -> Value {
    match (left, right) {
        (Value::List(mut a), Value::List(b)) => {
            a.extend(b);
            Value::List(a)
        }
        (Value::Str(a), Value::Str(b)) => Value::Str(format!("{a}{b}")),
        (Value::List(mut a), Value::Str(b)) => {
            a.push(Value::Str(b));
            Value::List(a)
        }
        (Value::Unknown, _) | (_, Value::Unknown) => Value::Unknown,
        (Value::Scope(_), _) | (_, Value::Scope(_)) => Value::Unknown,
        _ => Value::Unknown,
    }
}

/// Вычитание значений для `-=`.
pub(super) fn sub(left: Value, right: Value) -> Value {
    match (left, right) {
        (Value::List(a), Value::List(b)) => {
            Value::List(a.into_iter().filter(|x| !b.contains(x)).collect())
        }
        (Value::Unknown, _) | (_, Value::Unknown) => Value::Unknown,
        (Value::Scope(_), _) | (_, Value::Scope(_)) => Value::Unknown,
        _ => Value::Unknown,
    }
}

/// Есть ли в блоке записи, меняющие списки зависимостей.
pub(super) fn mentions_deps(stmts: &[Stmt]) -> bool {
    stmts.iter().any(|s| match s {
        Stmt::Assign(name, _, _) => name == "deps" || name == "public_deps",
        Stmt::Call { block, .. } => block.as_deref().map(mentions_deps).unwrap_or(false),
        Stmt::If { then_branch, else_branch, .. } => {
            mentions_deps(then_branch)
                || else_branch.as_deref().map(mentions_deps).unwrap_or(false)
        }
        Stmt::Foreach { body, .. } => mentions_deps(body),
        _ => false,
    })
}

/// Заменяет вызовы `get_target_outputs(<метка>)` на их значения из карты выходов.
///
/// Вход: `expr`; `outputs` — объявленные выходы целей; `dir` — каталог файла для
/// разрешения относительных меток; `env` — окружение для вычисления метки
/// из переменной или выражения.
/// Выход: выражение с подставленными списками; неизвестные вызовы остаются как есть.
/// Зависимости: [`resolve_label`], [`eval_expr`]. Побочные эффекты: нет.
pub(super) fn substitute_outputs(
    expr: &Expr,
    outputs: &BTreeMap<String, Vec<String>>,
    dir: &str,
    env: &Env,
) -> Expr {
    match expr {
        Expr::Call(name, args) if name == "get_target_outputs" && args.len() == 1 => {
            let label = match &substitute_outputs(&args[0], outputs, dir, env) {
                Expr::Str(s) => Some(s.clone()),
                other => match eval_expr(other, env) {
                    Value::Str(s) => Some(s),
                    _ => None,
                },
            };
            if let Some(label) = label {
                let full = resolve_label(dir, &label);
                let found = outputs.get(&full).or_else(|| {
                    // Выходы хранятся с суффиксом цепочки для нестандартных
                    // цепочек: тот же ярлык с текущей цепочкой — запасной ключ.
                    match env.get("current_toolchain") {
                        Value::Str(tc) if !full.contains('(') => {
                            outputs.get(&format!("{full}({tc})"))
                        }
                        _ => None,
                    }
                });
                if let Some(list) = found {
                    return Expr::List(list.iter().map(|s| Expr::Str(s.clone())).collect());
                }
            }
            expr.clone()
        }
        Expr::Call(name, args) => Expr::Call(
            name.clone(),
            args.iter().map(|a| substitute_outputs(a, outputs, dir, env)).collect(),
        ),
        Expr::List(items) => Expr::List(
            items.iter().map(|a| substitute_outputs(a, outputs, dir, env)).collect(),
        ),
        Expr::Binary(op, l, r) => Expr::Binary(
            op.clone(),
            Box::new(substitute_outputs(l, outputs, dir, env)),
            Box::new(substitute_outputs(r, outputs, dir, env)),
        ),
        Expr::Unary(op, inner) => Expr::Unary(
            op.clone(),
            Box::new(substitute_outputs(inner, outputs, dir, env)),
        ),
        Expr::Scope(stmts) => Expr::Scope(
            stmts
                .iter()
                .map(|s| match s {
                    Stmt::Assign(n, o, e) => Stmt::Assign(
                        n.clone(),
                        o.clone(),
                        substitute_outputs(e, outputs, dir, env),
                    ),
                    other => other.clone(),
                })
                .collect(),
        ),
        other => other.clone(),
    }
}

/// Разделяет запись зависимости на метку и явную цепочку инструментов.
///
/// Вход: `entry` — запись вида `//a:b` или `//a:b(//t:x)`.
/// Выход: метка без цепочки и цепочка, если она записана явно.
/// Зависимости: нет. Побочные эффекты: нет.
pub(super) fn split_toolchain(entry: &str) -> (&str, Option<&str>) {
    match entry.split_once('(') {
        Some((label, toolchain)) => (label, Some(toolchain.trim_end_matches(')'))),
        None => (entry, None),
    }
}
