//! Работа с метками GN: приведение к полному виду, нормализация путей,
//! разбор составных частей и печать выражений для условий-стражей.

use crate::gn::parser::Expr;

/// Каталог метки: часть пути до двоеточия.
///
/// Вход: `label` вида `//a/b:c`.
/// Выход: `a/b`; пустая строка для `//:c`.
/// Зависимости: нет. Побочные эффекты: нет.
pub fn label_dir(label: &str) -> &str {
    let rest = label.strip_prefix("//").unwrap_or(label);
    rest.rsplit_once(':').map(|(d, _)| d).unwrap_or(rest)
}

/// Приводит метку зависимости к полному виду.
///
/// Вход: `current_dir` — каталог файла относительно корня; `label` — запись из
/// `deps` (`//a/b`, `//a/b:c`, `:c`).
/// Выход: полная метка `//путь:имя`.
/// Зависимости: [`normalize_path`]. Побочные эффекты: нет.
pub fn resolve_label(current_dir: &str, label: &str) -> String {
    // Одна ведущая косая черта - абсолютный путь модели (корень = "/").
    if let Some(rest) = label.strip_prefix('/') {
        if !label.starts_with("//") {
            let (path, name) = match rest.split_once(':') {
                Some((p, n)) => (p.to_string(), Some(n.to_string())),
                None => (rest.to_string(), None),
            };
            let path = normalize_path(&path);
            let name =
                name.filter(|n| !n.is_empty()).unwrap_or_else(|| path.rsplit('/').next().unwrap_or(&path).to_string());
            return format!("//{path}:{name}");
        }
    }
    let (path, name) = if let Some(rest) = label.strip_prefix("//") {
        match rest.split_once(':') {
            Some((p, n)) => (p.to_string(), Some(n.to_string())),
            None => (rest.to_string(), None),
        }
    } else if let Some(n) = label.strip_prefix(':') {
        (current_dir.to_string(), Some(n.to_string()))
    } else {
        // Относительная запись: путь от текущего каталога.
        let joined = if current_dir.is_empty() {
            label.to_string()
        } else {
            format!("{current_dir}/{label}")
        };
        match joined.split_once(':') {
            Some((p, n)) => (p.to_string(), Some(n.to_string())),
            None => (joined, None),
        }
    };
    let path = normalize_path(&path);
    let name = name.filter(|n| !n.is_empty()).unwrap_or_else(|| path.rsplit('/').next().unwrap_or(&path).to_string());
    format!("//{path}:{name}")
}

/// Приводит путь метки к обычному виду: без `.`, без `..` и без пустых частей.
///
/// Вход: `path` — путь через косую черту, возможно с хвостами `../`.
/// Выход: нормализованный путь. Переход выше корня сохраняется как есть,
/// чтобы не менять смысл молча.
/// Зависимости: нет. Побочные эффекты: нет.
pub fn normalize_path(path: &str) -> String {
    let mut parts: Vec<&str> = Vec::new();
    for component in path.split('/') {
        match component {
            "" | "." => {}
            ".." => match parts.last() {
                Some(last) if *last != ".." => {
                    parts.pop();
                }
                _ => parts.push(".."),
            },
            other => parts.push(other),
        }
    }
    parts.join("/")
}

/// Печатает выражение обратно в вид условия-стража.
///
/// Вход: `expr`.
/// Выход: короткая запись, например `is_mac && !is_win`.
/// Зависимости: нет. Побочные эффекты: нет.
pub fn render(expr: &Expr) -> String {
    match expr {
        Expr::Bool(b) => b.to_string(),
        Expr::Str(s) => format!("\"{s}\""),
        Expr::Ident(i) => i.clone(),
        Expr::Num(n) => n.clone(),
        Expr::List(items) => {
            let inner: Vec<String> = items.iter().map(render).collect();
            format!("[{}]", inner.join(", "))
        }
        Expr::Scope(_) => "{ ... }".to_string(),
        Expr::Call(name, args) => {
            let inner: Vec<String> = args.iter().map(render).collect();
            format!("{name}({})", inner.join(", "))
        }
        Expr::Binary(op, l, r) => format!("{} {op} {}", render(l), render(r)),
        Expr::Unary(op, e) => format!("{op}{}", render(e)),
    }
}

#[cfg(test)]
mod tests {
    use super::{label_dir, normalize_path, render, resolve_label};
    use crate::gn::parser::Expr;

    #[test]
    /// Проверяет, что метка с одной ведущей косой чертой считается от корня модели.
    fn absolute_labels() {
        assert_eq!(resolve_label("any/dir", "/base/x:y"), "//base/x:y");
        assert_eq!(resolve_label("any/dir", "/base/x"), "//base/x:x");
    }

    #[test]
    /// Проверяет нормализацию путей меток.
    fn paths_are_normalized() {
        assert_eq!(normalize_path("a/b/../c"), "a/c");
        assert_eq!(normalize_path("a/./b"), "a/b");
        assert_eq!(normalize_path("a//b"), "a/b");
        assert_eq!(normalize_path("a/../.."), "..");
        assert_eq!(
            resolve_label(
                "third_party/pdfium",
                "testing/pdfium_test/../png_codec/../../core/fxcrt"
            ),
            "//third_party/pdfium/core/fxcrt:fxcrt"
        );
    }

    #[test]
    /// Проверяет приведение меток к полному виду.
    fn labels() {
        assert_eq!(resolve_label("chrome", "//base"), "//base:base");
        assert_eq!(resolve_label("chrome", "//base:memory"), "//base:memory");
        assert_eq!(resolve_label("chrome/browser", ":x"), "//chrome/browser:x");
        assert_eq!(resolve_label("chrome", "foo/bar"), "//chrome/foo/bar:bar");
    }

    #[test]
    /// Проверяет выделение каталога из метки.
    fn dir_of_label() {
        assert_eq!(label_dir("//a/b:c"), "a/b");
        assert_eq!(label_dir("//:c"), "");
    }

    #[test]
    /// Проверяет печать выражения в читаемое условие.
    fn renders_expressions() {
        let expr = Expr::Binary(
            "&&".into(),
            Box::new(Expr::Ident("is_mac".into())),
            Box::new(Expr::Call("defined".into(), vec![Expr::Ident("x".into())])),
        );
        assert_eq!(render(&expr), "is_mac && defined(x)");
    }
}
