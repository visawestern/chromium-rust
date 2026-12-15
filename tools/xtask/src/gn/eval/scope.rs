//! Вычисление областей-литералов и простых записей внутри них.

use super::{eval_expr, scope_get_field, scope_set_field, truthiness, Env, Value};
use crate::gn::parser::Stmt;

/// Вычисляет область значений `{ ... }`.
///
/// Вход: `stmts` — записи области; `env` — окружающие значения.
/// Выход: [`Value::Scope`] с полями, заданными областью; `Unknown`, если
/// область задаёт неизвестное значение.
/// Зависимости: [`exec_simple`]. Побочные эффекты: нет.
pub(super) fn eval_scope(stmts: &[Stmt], env: &Env) -> Value {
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
                let dotted_current = name.split_once('.').map(|(b, f)| {
                    let parts: Vec<&str> = f.split('.').collect();
                    scope_get_field(&env.get(b), &parts)
                });
                let current = match dotted_current {
                    Some(v) if v != Value::Unknown => v,
                    _ => env.get(name),
                };
                let combined = match op.as_str() {
                    "=" => value,
                    "+=" => match (current, value) {
                        (Value::List(mut a), Value::List(b)) => {
                            a.extend(b);
                            Value::List(a)
                        }
                        (Value::Unknown, _) | (_, Value::Unknown) => Value::Unknown,
                        _ => Value::Unknown,
                    },
                    _ => Value::Unknown,
                };
                env.set(name, combined.clone());
                if let Some((base, field)) = name.split_once('.') {
                    let mut base_value = env.get(base);
                    if matches!(base_value, Value::Scope(_)) {
                        let parts: Vec<&str> = field.split('.').collect();
                        scope_set_field(&mut base_value, &parts, combined);
                        env.set(base, base_value);
                    }
                }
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
            // В области-литерале переносит поля исходной области в текущую,
            // как forward_variables_from в GN (нужно для toolchain_args).
            Stmt::Call { name, args, .. } if name == "forward_variables_from" => {
                if let Some(source) = args.first().and_then(|a| match eval_expr(a, env) {
                    Value::Scope(fields) => Some(fields),
                    _ => None,
                }) {
                    let mut include_all = false;
                    let mut names: Vec<String> = Vec::new();
                    let mut exclude: Vec<String> = Vec::new();
                    for (index, arg) in args.iter().enumerate().skip(1) {
                        match eval_expr(arg, env) {
                            Value::Str(s) if s == "*" => include_all = true,
                            Value::List(items) => {
                                let list: Vec<String> = items
                                    .into_iter()
                                    .filter_map(|v| {
                                        if let Value::Str(s) = v { Some(s) } else { None }
                                    })
                                    .collect();
                                if index == 1 {
                                    names.extend(list);
                                } else {
                                    exclude.extend(list);
                                }
                            }
                            _ => {}
                        }
                    }
                    for (key, value) in source {
                        if !exclude.contains(&key) && (include_all || names.contains(&key)) {
                            env.set(&key, value);
                        }
                    }
                }
            }
            _ => {}
        }
    }
}
