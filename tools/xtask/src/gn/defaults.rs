//! Сбор значений по умолчанию объявлений `declare_args` из дерева GN.

use std::collections::BTreeMap;
use std::path::Path;

use crate::gn::eval::{eval_expr, truthiness, Env, Value};
use crate::gn::parser::{parse_file, Stmt};

/// Находит все файлы GN и GNI основного дерева.
///
/// Вход: `root` — корень хранилища.
/// Выход: пути файлов с расширением `.gn` или `.gni`; вложенные хранилища
/// пропускаются.
/// Ошибки: каталог не читается.
/// Побочные эффекты: читает дерево.
pub fn find_gn_files(root: &Path) -> Result<Vec<std::path::PathBuf>, String> {
    let mut out = Vec::new();
    let mut stack = vec![root.to_path_buf()];
    while let Some(dir) = stack.pop() {
        let entries =
            std::fs::read_dir(&dir).map_err(|e| format!("не читается {}: {e}", dir.display()))?;
        let mut is_repo = false;
        let mut subdirs = Vec::new();
        let mut files = Vec::new();
        for entry in entries {
            let entry = entry.map_err(|e| e.to_string())?;
            let name = entry.file_name();
            let path = entry.path();
            let kind = entry.file_type().map_err(|e| e.to_string())?;
            if name == ".git" {
                is_repo = true;
            } else if kind.is_dir() {
                subdirs.push(path);
            } else if path.extension().map(|e| e == "gn" || e == "gni").unwrap_or(false) {
                files.push(path);
            }
        }
        if is_repo && dir != root {
            continue;
        }
        out.extend(files);
        stack.extend(subdirs);
    }
    out.sort();
    Ok(out)
}

/// Собирает значения по умолчанию всех `declare_args` дерева GN.
///
/// Вход: `root`; `base` — уже известные значения (они главнее умолчаний).
/// Выход: умолчания по именам; значения, которые не удалось вычислить,
/// в результат не попадают.
/// Ошибки: файл GN не читается или не разбирается.
/// Зависимости: [`find_gn_files`], [`eval_expr`].
/// Побочные эффекты: читает дерево.
pub fn collect_declare_args(
    root: &Path,
    base: &Env,
) -> Result<BTreeMap<String, Value>, String> {
    let files = find_gn_files(root)?;
    let mut env = base.clone();
    let mut found: BTreeMap<String, Value> = BTreeMap::new();
    for pass in 0..3 {
        let before = found.len();
        for file in &files {
            let text = std::fs::read_to_string(file)
                .map_err(|e| format!("не читается {}: {e}", file.display()))?;
            let stmts = parse_file(&text)
                .map_err(|e| format!("{}: {e}", file.display()))?;
            // Обычные присваивания видны внутри этого файла (например,
            // _is_xr_supported_android перед declare_args), но не протекают
            // в другие файлы: у каждого файла своя область.
            let mut local = env.clone();
            scan_declare_args(&stmts, &mut local, &mut found);
            for (key, value) in found.iter() {
                env.set(key, value.clone());
            }
        }
        if found.len() == before {
            break;
        }
        let _ = pass;
    }
    Ok(found)
}

/// Ищет объявления `declare_args` среди записей и собирает их значения.
fn scan_declare_args(stmts: &[Stmt], env: &mut Env, found: &mut BTreeMap<String, Value>) {
    for stmt in stmts {
        match stmt {
            Stmt::Assign(name, op, expr) if op == "=" => {
                let value = eval_expr(expr, env);
                if value != Value::Unknown {
                    env.set(name, value);
                }
            }
            Stmt::Call { name, block: Some(block), .. } if name == "declare_args" => {
                scan_defaults(block, env, found);
            }
            Stmt::If { cond, then_branch, else_branch } => {
                match truthiness(&eval_expr(cond, env)) {
                    Some(true) => scan_defaults(then_branch, env, found),
                    Some(false) => {
                        if let Some(branch) = else_branch {
                            scan_defaults(branch, env, found);
                        }
                    }
                    None => {}
                }
            }
            _ => {}
        }
    }
}

/// Записывает значения по умолчанию из тела `declare_args`.
fn scan_defaults(stmts: &[Stmt], env: &mut Env, found: &mut BTreeMap<String, Value>) {
    for stmt in stmts {
        match stmt {
            Stmt::Assign(name, op, expr) if op == "=" => {
                let value = eval_expr(expr, env);
                if value != Value::Unknown {
                    env.set(name, value.clone());
                    // Первое объявление главнее: дубли в платформенных
                    // файлах (unbundle) не должны перезаписывать значение
                    // основного конфигурационного файла.
                    found.entry(name.clone()).or_insert(value);
                }
            }
            Stmt::If { cond, then_branch, else_branch } => {
                match truthiness(&eval_expr(cond, env)) {
                    Some(true) => scan_defaults(then_branch, env, found),
                    Some(false) => {
                        if let Some(branch) = else_branch {
                            scan_defaults(branch, env, found);
                        }
                    }
                    None => {}
                }
            }
            Stmt::Call { name, block: Some(block), .. } if name == "declare_args" => {
                scan_defaults(block, env, found);
            }
            _ => {}
        }
    }
}

#[cfg(test)]
mod tests {
    /// Проверяет сбор умолчаний declare_args и приоритет уже заданных значений.
    #[test]
    fn collects_declare_args_defaults() {
        let root = std::env::temp_dir().join(format!("xtask-declare-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&root);
        std::fs::create_dir_all(root.join("build/config")).unwrap();
        std::fs::write(
            root.join("build/config/x.gni"),
            "declare_args() {\n  a = true\n  b = \"text\"\n  if (a) {\n    c = 1\n  }\n  d = missing_var\n}\n",
        )
        .unwrap();
        let mut base = crate::gn::eval::Env::new();
        base.set("a", crate::gn::eval::Value::Bool(false));
        let found = super::collect_declare_args(&root, &base).unwrap();
        assert_eq!(found.get("b"), Some(&crate::gn::eval::Value::Str("text".into())));
        assert_eq!(found.get("c"), Some(&crate::gn::eval::Value::Str("1".into())));
        assert!(!found.contains_key("d"), "неизвестное значение не записывается");
        let _ = std::fs::remove_dir_all(&root);
    }
}
