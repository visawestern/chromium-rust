//! Генерация Rust из разобранного proto3 (спайк В).

use super::{ProtoEnum, ProtoFile, ProtoItem, ProtoMessage};

/// Скалярный тип proto3 и его Rust-соответствие.
fn scalar(ty: &str) -> Option<&'static str> {
    Some(match ty {
        "double" => "f64",
        "float" => "f32",
        "int32" => "i32",
        "int64" => "i64",
        "uint32" => "u32",
        "uint64" => "u64",
        "sint32" => "i32",
        "sint64" => "i64",
        "fixed32" => "u32",
        "fixed64" => "u64",
        "sfixed32" => "i32",
        "sfixed64" => "i64",
        "bool" => "bool",
        "string" => "String",
        "bytes" => "Vec<u8>",
        _ => return None,
    })
}

/// Полное Rust-имя вложенного типа: родитель с префиксом, как в C++ proto.
fn flattened(parent: &str, name: &str) -> String {
    if parent.is_empty() {
        name.to_string()
    } else {
        format!("{parent}{name}")
    }
}

/// Генерирует перечисление с проверками резервов и первого варианта.
fn gen_enum(out: &mut String, en: &ProtoEnum, parent: &str) -> Result<(), String> {
    if en.variants.is_empty() {
        return Err(format!("перечисление {} без вариантов", en.name));
    }
    if en.variants[0].value != 0 {
        return Err(format!(
            "первый вариант {} обязан быть 0 в proto3, получено {}",
            en.variants[0].name, en.variants[0].value
        ));
    }
    for v in &en.variants {
        if en.reserved_numbers.contains(&v.value) {
            return Err(format!("вариант {} пересекается с резервом чисел", v.name));
        }
        if en.reserved_names.iter().any(|r| r == &v.name) {
            return Err(format!("вариант {} пересекается с резервом имён", v.name));
        }
    }
    let name = flattened(parent, &en.name);
    out.push_str("#[repr(i32)]\n#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]\npub enum ");
    out.push_str(&name);
    out.push_str(" {\n");
    for (i, v) in en.variants.iter().enumerate() {
        if i == 0 {
            out.push_str("    #[default]\n");
        }
        out.push_str(&format!("    {} = {},\n", v.name, v.value));
    }
    out.push_str("}\n\n");
    Ok(())
}

/// Тип поля с учётом повторяемости, присутствия и вложенности.
fn field_rust_type(
    ty: &str,
    parent: &str,
    locals: &std::collections::BTreeSet<String>,
    messages: &std::collections::BTreeSet<String>,
    repeated: bool,
    optional: bool,
) -> String {
    let flat = flattened(parent, ty);
    let resolved = if locals.contains(&flat) {
        flat
    } else if locals.contains(ty) {
        ty.to_string()
    } else if ty.contains('.') {
        let parts: Vec<&str> = ty.split('.').collect();
        let (module, type_name) = parts.split_at(parts.len() - 1);
        format!("crate::{}::{}", module.join("_"), type_name[0])
    } else {
        ty.to_string()
    };
    let base = if let Some(s) = scalar(ty) {
        s.to_string()
    } else if messages.contains(&resolved) {
        // Сообщения оборачиваются в Box: иначе саморекурсивные типы не соберутся.
        format!("Box<{resolved}>")
    } else {
        resolved
    };
    if repeated {
        return format!("Vec<{base}>");
    }
    if optional {
        return format!("Option<{base}>");
    }
    base
}

/// Генерирует сообщение и его вложенные типы (вложенные — перед сообщением).
fn gen_message(
    out: &mut String,
    msg: &ProtoMessage,
    parent: &str,
    locals: &std::collections::BTreeSet<String>,
    messages: &std::collections::BTreeSet<String>,
) -> Result<(), String> {
    let name = flattened(parent, &msg.name);
    for item in &msg.items {
        match item {
            ProtoItem::Message(inner) => gen_message(out, inner, &name, locals, messages)?,
            ProtoItem::Enum(en) => gen_enum(out, en, &name)?,
        }
    }
    out.push_str("#[derive(Debug, Clone, PartialEq, Default)]\npub struct ");
    out.push_str(&name);
    out.push_str(" {\n");
    for f in &msg.fields {
        let ty = field_rust_type(&f.ty, &name, locals, messages, f.repeated, f.optional);
        out.push_str(&format!("    pub {}: {},\n", f.name, ty));
    }
    out.push_str("}\n\n");
    Ok(())
}

/// Собирает плоские имена всех типов файла для проверки ссылок.
fn collect_locals(
    items: &[ProtoItem],
    parent: &str,
    out: &mut std::collections::BTreeSet<String>,
    messages: &mut std::collections::BTreeSet<String>,
) {
    for item in items {
        match item {
            ProtoItem::Message(m) => {
                let flat = flattened(parent, &m.name);
                out.insert(flat.clone());
                out.insert(m.name.clone());
                messages.insert(flat.clone());
                messages.insert(m.name.clone());
                collect_locals(&m.items, &flat, out, messages);
            }
            ProtoItem::Enum(e) => {
                out.insert(flattened(parent, &e.name));
                out.insert(e.name.clone());
            }
        }
    }
}

/// Генерирует Rust-код для разобранного файла proto3.
///
/// Вход: `file`; `source_name` — имя исходного файла для заголовка.
/// Выход: текст Rust-модуля.
/// Ошибки: первое значение перечисления не ноль или пересечение с резервом.
/// Зависимости: нет. Побочные эффекты: нет.
pub fn generate_rust(file: &ProtoFile, source_name: &str) -> Result<String, String> {
    let mut locals = std::collections::BTreeSet::new();
    let mut messages = std::collections::BTreeSet::new();
    collect_locals(&file.items, "", &mut locals, &mut messages);
    let mut out = String::new();
    out.push_str(&format!("//! Сгенерировано генератором спайка В из {source_name}; не править вручную.\n\n"));
    if let Some(package) = &file.package {
        out.push_str(&format!("// Пакет proto: {package}\n\n"));
    }
    for item in &file.items {
        match item {
            ProtoItem::Message(m) => gen_message(&mut out, m, "", &locals, &messages)?,
            ProtoItem::Enum(e) => gen_enum(&mut out, e, "")?,
        }
    }
    Ok(out)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::gn::proto::parse_proto;

    /// Проверяет генерацию сообщения с вложенным типом и перечислением.
    #[test]
    fn generates_nested_types() {
        let text = "syntax = \"proto3\";\nmessage Outer {\n  message Inner { string host = 1; }\n  Inner inner = 1;\n  repeated bytes chunks = 2;\n  enum Status { NONE = 0; OK = 1; }\n  Status status = 3;\n}\n";
        let file = parse_proto(text).unwrap();
        let code = generate_rust(&file, "outer.proto").unwrap();
        assert!(code.contains("pub struct OuterInner"));
        assert!(code.contains("pub struct Outer"));
        assert!(code.contains("pub enum OuterStatus"));
        assert!(code.contains("chunks: Vec<Vec<u8>>"));
    }

    /// Проверяет отказ, когда вариант пересекается с резервом.
    #[test]
    fn rejects_reserved_conflict() {
        let text = "syntax = \"proto3\";\nenum E { NONE = 0; reserved 1; ONE = 1; }\n";
        let file = parse_proto(text).unwrap();
        assert!(generate_rust(&file, "e.proto").is_err());
    }
}
