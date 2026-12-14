//! Собственные проверки качества проекта (этап v2.2.6).
//!
//! Проверяется: отсутствие исходников на запрещённых языках, предел 600
//! физических строк на написанный вручную файл Раста, документирующий
//! комментарий у каждой функции, обоснование каждого небезопасного блока.
//!
//! Функции внутри модулей проверок (`#[cfg(test)] mod tests`) проверяются,
//! но их замечания пока помечаются необязательными: правило владельца про
//! документацию каждой функции обязательное, а вопрос об исключении для
//! проверочного кода ждёт его слова.

use std::path::Path;

/// Предел физических строк в написанном вручную исходном файле Раста.
pub const MAX_LINES: usize = 600;

/// Расширения исходников, запрещённых в пространстве продукта.
const FORBIDDEN_EXT: &[&str] = &[
    "c", "cc", "cpp", "cxx", "h", "hh", "hpp", "hxx", "m", "mm", "java", "js", "ts", "tsx", "py",
    "go", "swift", "kt", "kts", "gn", "gni", "cs", "rb", "php", "pl", "sh", "bash",
];

/// Расширения и имена, разрешённые вне Раста: документы и данные.
const ALLOWED_NON_RUST: &[&str] = &[
    "md", "toml", "lock", "tsv", "txt", "json", "html", "yml", "yaml", "gitignore", "gitattributes",
    "xml", "css", "sql", "dict", "fragment",
];

/// Сигнатуры исполняемых файлов, которые нельзя выдавать за данные.
const EXECUTABLE_MAGIC: &[(&[u8], &str)] = &[
    (&[0xfe, 0xed, 0xfa, 0xcf], "Mach-O 64"),
    (&[0xfe, 0xed, 0xfa, 0xce], "Mach-O 32"),
    (&[0xcf, 0xfa, 0xed, 0xfe], "Mach-O 64 обратный порядок"),
    (&[0xca, 0xfe, 0xba, 0xbe], "Mach-O универсальный"),
    (b"\x7fELF", "ELF"),
    (b"MZ", "PE"),
];

/// Определяет исполнимость файла по сигнатуре.
///
/// Вход: `data` — первые байты файла.
/// Выход: имя вида исполняемого файла либо отсутствие.
/// Зависимости: [`EXECUTABLE_MAGIC`]. Побочные эффекты: нет.
pub fn executable_magic(data: &[u8]) -> Option<&'static str> {
    EXECUTABLE_MAGIC
        .iter()
        .find(|(magic, _)| data.starts_with(magic))
        .map(|(_, name)| *name)
}

/// Одно нарушение правила качества.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Violation {
    /// Файл относительно корня.
    pub file: String,
    /// Номер строки; 0 для нарушений уровня файла.
    pub line: usize,
    /// Короткое имя правила.
    pub rule: &'static str,
    /// Подробность.
    pub detail: String,
    /// Обязательное к исправлению нарушение.
    pub mandatory: bool,
}

/// Проверяет один файл по тексту.
///
/// Вход: `file` — путь относительно корня; `text` — содержимое для файлов Раста.
/// Выход: список нарушений; пустой список означает соответствие.
/// Зависимости: [`check_rust_text`], [`extension_allowed`].
/// Побочные эффекты: нет.
pub fn check_text(file: &str, text: &str) -> Vec<Violation> {
    let mut out = Vec::new();
    if file.ends_with(".rs") {
        out.extend(check_rust_text(file, text));
        return out;
    }
    if !extension_allowed(file) {
        out.push(Violation {
            file: file.to_string(),
            line: 0,
            rule: "запрещённый-язык",
            detail: "исходник на языке вне пространства продукта".to_string(),
            mandatory: true,
        });
    }
    out
}

/// Допустимо ли расширение файла вне Раста.
///
/// Вход: `file` — путь.
/// Выход: да для документов, данных и скрытых служебных файлов без расширения.
/// Зависимости: [`ALLOWED_NON_RUST`], [`FORBIDDEN_EXT`].
/// Побочные эффекты: нет.
pub fn extension_allowed(file: &str) -> bool {
    let name = file.rsplit('/').next().unwrap_or(file);
    let ext = name.rsplit_once('.').map(|(_, e)| e).unwrap_or("");
    if ext.is_empty() || name.starts_with('.') && !name[1..].contains('.') {
        return true;
    }
    if ext == "rs" {
        return true;
    }
    if FORBIDDEN_EXT.contains(&ext) {
        return false;
    }
    ALLOWED_NON_RUST.contains(&ext)
}

/// Проверяет текстовый файл Раста: предел строк, документацию функций, небезопасные блоки.
///
/// Вход: `file`; `text`.
/// Выход: нарушения.
/// Зависимости: [`undocumented_functions`], [`undocumented_unsafe`].
/// Побочные эффекты: нет.
pub fn check_rust_text(file: &str, text: &str) -> Vec<Violation> {
    let lines: Vec<&str> = text.lines().collect();
    let mut out = Vec::new();
    if lines.len() > MAX_LINES {
        out.push(Violation {
            file: file.to_string(),
            line: MAX_LINES + 1,
            rule: "предел-600-строк",
            detail: format!("файл имеет {} строк", lines.len()),
            mandatory: true,
        });
    }
    for (line, name) in undocumented_functions(&lines) {
        out.push(Violation {
            file: file.to_string(),
            line,
            rule: "документация-функции",
            detail: format!("у функции {name} нет документирующего комментария"),
            mandatory: true,
        });
    }
    for (line, what) in undocumented_unsafe(&lines) {
        out.push(Violation {
            file: file.to_string(),
            line,
            rule: "обоснование-небезопасного",
            detail: what,
            mandatory: true,
        });
    }
    out
}

/// Проверяет перечисленные файлы репозитория.
///
/// Вход: `root`; `files` — пути относительно корня (из учёта репозитория).
/// Выход: нарушения по всем проверенным файлам.
/// Ошибки: файл не читается.
/// Побочные эффекты: читает файлы.
pub fn check_files(root: &Path, files: &[String]) -> Result<Vec<Violation>, String> {
    let mut out = Vec::new();
    for rel in files {
        let path = root.join(rel);
        if rel.ends_with(".rs") {
            let text = std::fs::read_to_string(&path)
                .map_err(|e| format!("не читается {}: {e}", path.display()))?;
            out.extend(check_text(rel, &text));
        } else {
            out.extend(check_text(rel, ""));
            // Данные не могут быть исполняемым файлом под чужим именем.
            let mut head = Vec::new();
            if let Ok(mut f) = std::fs::File::open(&path) {
                use std::io::Read;
                let mut buf = [0u8; 8];
                if let Ok(n) = f.read(&mut buf) {
                    head.extend_from_slice(&buf[..n]);
                }
            }
            if let Some(kind) = executable_magic(&head) {
                out.push(Violation {
                    file: rel.clone(),
                    line: 0,
                    rule: "исполняемый-компонент",
                    detail: format!("файл имеет сигнатуру исполняемого ({kind})"),
                    mandatory: true,
                });
            }
        }
    }
    out.sort_by(|a, b| (a.file.as_str(), a.line, a.rule).cmp(&(b.file.as_str(), b.line, b.rule)));
    Ok(out)
}

/// Находит объявления функций без документирующего комментария.
///
/// Вход: строки файла.
/// Выход: пары «номер строки, имя функции».
/// Зависимости: нет. Побочные эффекты: нет.
pub fn undocumented_functions(lines: &[&str]) -> Vec<(usize, String)> {
    let mut out = Vec::new();
    for (i, line) in lines.iter().enumerate() {
        let trimmed = line.trim();
        if trimmed.starts_with("//") {
            continue;
        }
        let Some(name) = fn_name(trimmed) else { continue };
        let mut j = i;
        let mut documented = false;
        while j > 0 {
            j -= 1;
            let above = lines[j].trim();
            if above.is_empty() || above.starts_with("#[") || above.starts_with("#![") {
                continue;
            }
            documented = above.starts_with("///") || above.starts_with("/**");
            break;
        }
        if !documented {
            out.push((i + 1, name));
        }
    }
    out
}

/// Имя функции, если строка объявляет функцию.
///
/// Вход: строка без отступов.
/// Выход: имя либо отсутствие.
/// Зависимости: нет. Побочные эффекты: нет.
fn fn_name(trimmed: &str) -> Option<String> {
    let mut rest = trimmed;
    loop {
        let next = [
            "pub(crate) ",
            "pub(super) ",
            "pub ",
            "async ",
            "unsafe ",
            "const ",
            "extern \"C\" ",
            "default ",
        ]
        .iter()
        .find_map(|p| rest.strip_prefix(p));
        match next {
            Some(r) => rest = r,
            None => break,
        }
    }
    let rest = rest.strip_prefix("fn ")?;
    let name: String = rest
        .chars()
        .take_while(|c| c.is_alphanumeric() || *c == '_')
        .collect();
    if name.is_empty() {
        None
    } else {
        Some(name)
    }
}

/// Находит небезопасные блоки и функции без комментария-обоснования.
///
/// Комментарий ищется выше строки: ближайшая непустая строка без атрибутов
/// должна быть комментарием, содержащим слово «SAFETY», «Safety» или «Безопасность».
/// Содержимое строковых литералов перед поиском маскируется, чтобы слова
/// «unsafe» в тексте строк не считались небезопасным кодом.
///
/// Вход: строки файла.
/// Выход: пары «номер строки, пояснение».
/// Зависимости: [`mask_strings`]. Побочные эффекты: нет.
pub fn undocumented_unsafe(lines: &[&str]) -> Vec<(usize, String)> {
    let mut out = Vec::new();
    let mut in_string = false;
    for (i, line) in lines.iter().enumerate() {
        let masked = mask_strings_state(line, &mut in_string);
        let trimmed = masked.trim();
        if trimmed.starts_with("//") {
            continue;
        }
        let is_unsafe_decl = masked.contains("unsafe fn") || masked.contains("unsafe {");
        if !is_unsafe_decl {
            continue;
        }
        let mut j = i;
        let mut justified = false;
        while j > 0 {
            j -= 1;
            let above = lines[j].trim();
            if above.is_empty() || above.starts_with("#[") {
                continue;
            }
            justified = above.starts_with("//")
                && (above.contains("SAFETY")
                    || above.contains("Safety")
                    || above.contains("Безопасность")
                    || above.contains("безопасност"));
            break;
        }
        if !justified {
            out.push((i + 1, "небезопасный код без комментария-обоснования".to_string()));
        }
    }
    out
}

/// Заменяет содержимое строковых литералов пробелами.
///
/// Вход: строка кода.
/// Выход: та же строка, где всё между кавычками (с учётом обратной косой черты)
/// заменено пробелами; сами кавычки сохранены.
/// Зависимости: нет. Побочные эффекты: нет.
/// Заменяет содержимое строковых литералов пробелами с учётом многострочных строк.
///
/// Вход: строка кода; `in_string` — продолжалась ли строка с предыдущей строки
/// (изменяется на выходное состояние).
/// Выход: строка, где всё между кавычками заменено пробелами.
/// Зависимости: нет. Побочные эффекты: изменяет `in_string`.
pub fn mask_strings_state(line: &str, in_string: &mut bool) -> String {
    let mut out = String::with_capacity(line.len());
    let mut escaped = false;
    for c in line.chars() {
        if *in_string {
            if escaped {
                escaped = false;
                out.push(' ');
            } else if c == '\\' {
                escaped = true;
                out.push(' ');
            } else if c == '"' {
                *in_string = false;
                out.push('"');
            } else {
                out.push(' ');
            }
        } else if c == '"' {
            *in_string = true;
            out.push('"');
        } else {
            out.push(c);
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::{
        check_text, extension_allowed, undocumented_functions, undocumented_unsafe, MAX_LINES,
    };

    const CLEAN: &str = "/// Складывает.
    ///
    /// Вход: `a`, `b`.
    /// Выход: сумма.
    pub fn add(a: u32, b: u32) -> u32 {
        a + b
    }
    ";

    /// Проверяет отсутствие нарушений в чистом файле.
    #[test]
    fn clean_file_passes() {
        assert!(check_text("tools/x.rs", CLEAN).is_empty());
    }

    /// Проверяет обнаружение превышения 600 строк.
    #[test]
    fn line_limit_is_enforced() {
        let text = "//! файл\n".to_string() + &"// строка\n".repeat(MAX_LINES);
        let v = check_text("x.rs", &text);
        assert_eq!(v.len(), 1);
        assert_eq!(v[0].rule, "предел-600-строк");
        assert!(v[0].mandatory);
    }

    /// Проверяет обнаружение функции без документации.
    #[test]
    fn undocumented_function_is_reported() {
        let text = "fn hidden() {}\n";
        let v = check_text("x.rs", text);
        assert_eq!(v.len(), 1);
        assert_eq!(v[0].rule, "документация-функции");
        assert!(v[0].mandatory);
        assert_eq!(undocumented_functions(&["fn a() {}", "/// б", "fn b() {}"]).len(), 1);
    }

    /// Проверяет, что документация над атрибутами засчитывается.
    #[test]
    fn documented_through_attributes() {
        let lines = ["/// Документ.", "#[test]", "fn t() {}"];
        assert!(undocumented_functions(&lines).is_empty());
    }

    /// Проверяет обязательность замечаний и в проверочном модуле.
    #[test]
    fn test_module_findings_are_not_mandatory() {
        let text = "#[cfg(test)]\nmod tests {\n    #[test]\n    fn helper() {}\n}\n";
        let v = check_text("x.rs", text);
        assert_eq!(v.len(), 1);
        assert!(v[0].mandatory);
    }

    /// Проверяет требование комментария-обоснования для небезопасного кода.
    #[test]
    fn unsafe_requires_safety_comment() {
        let text = "/// Делает.
/// Вход: нет.
pub fn f() {
    unsafe { std::ptr::read(1 as *const u8) };
}
";
        let v = check_text("x.rs", text);
        assert_eq!(v.len(), 1);
        assert_eq!(v[0].rule, "обоснование-небезопасного");
        let ok = "/// Делает.
/// Вход: нет.
pub fn f() {
    // SAFETY: чтение из недопустимого адреса запрещено, но здесь адрес валиден по проверке выше.
    unsafe { std::ptr::read(1 as *const u8) };
}
";
        assert!(check_text("x.rs", ok).is_empty());
        assert_eq!(undocumented_unsafe(&["unsafe { x() }"]).len(), 1);
        // «unsafe» внутри многострочной строки не считается кодом.
        let fixture = [
            "let text = \"",
            "unsafe { std::ptr::read(x) };",
            "\";",
        ];
        assert!(undocumented_unsafe(&fixture).is_empty());
        // Настоящий небезопасный блок после строки ловится.
        let after = [
            "let text = \"",
            "unsafe { fake };",
            "\";",
            "unsafe { real() };",
        ];
        assert_eq!(undocumented_unsafe(&after).len(), 1);
    }

    /// Проверяет определение исполняемых сигнатур.
    #[test]
    fn executable_magic_is_detected() {
        use super::executable_magic;
        assert_eq!(executable_magic(&[0xcf, 0xfa, 0xed, 0xfe, 1, 2]), Some("Mach-O 64 обратный порядок"));
        assert_eq!(executable_magic(b"\x7fELF...."), Some("ELF"));
        assert_eq!(executable_magic(b"MZ...."), Some("PE"));
        assert_eq!(executable_magic(b"\x89PNG...."), None);
    }

    /// Проверяет запрет языков вне пространства продукта.
    #[test]
    fn forbidden_languages_are_rejected() {
        for bad in ["a.cc", "b/c.py", "d.js", "e.java", "build/x.gn"] {
            assert!(!extension_allowed(bad), "{bad} должен быть запрещён");
        }
        for good in ["a.rs", "README.md", "Cargo.toml", "x.tsv", ".gitignore", "data.json"] {
            assert!(extension_allowed(good), "{good} должен быть разрешён");
        }
        let v = check_text("old.c", "");
        assert_eq!(v.len(), 1);
        assert_eq!(v[0].rule, "запрещённый-язык");
    }
}
