//! Генерация Rust из разобранного WebIDL (спайк В).

use super::{Decl, ExtAttr, IdlFile, IdlType, Member};

/// Rust-тип скаляра WebIDL или None для составных и внешних имён.
fn scalar(ty: &str) -> Option<&'static str> {
    Some(match ty {
        "boolean" => "bool",
        "byte" => "i8",
        "octet" => "u8",
        "short" => "i16",
        "unsigned short" => "u16",
        "long" => "i32",
        "unsigned long" => "u32",
        "long long" => "i64",
        "unsigned long long" => "u64",
        "float" => "f32",
        "double" => "f64",
        "DOMString" | "USVString" | "ByteString" => "String",
        "DOMHighResTimeStamp" => "f64",
        "unrestricted double" => "f64",
        "unrestricted float" => "f32",
        _ => return None,
    })
}

/// Имя метода или атрибута в snake_case с суффиксом при Rust-ключевых словах.
fn snake_name(raw: &str) -> String {
    let mut out = String::new();
    for (i, c) in raw.chars().enumerate() {
        if c.is_ascii_uppercase() && i > 0 {
            out.push('_');
        }
        out.push(c.to_ascii_lowercase());
    }
    if matches!(
        out.as_str(),
        "type" | "ref" | "box" | "self" | "crate" | "super" | "move" | "loop" | "match"
    ) {
        out.push('_');
    }
    out
}

/// Вариант перечисления из строкового значения (`"strict"` → `Strict`).
fn enum_variant(raw: &str) -> String {
    let mut out = String::new();
    let mut upper = true;
    for c in raw.chars() {
        if c.is_ascii_alphanumeric() {
            if upper {
                out.push(c.to_ascii_uppercase());
                upper = false;
            } else {
                out.push(c);
            }
        } else {
            upper = true;
        }
    }
    if out.is_empty() {
        "Empty".into()
    } else {
        out
    }
}

/// Rust-тип WebIDL-типа с учётом nullable и объединений.
fn rust_type(ty: &IdlType, locals: &std::collections::BTreeSet<String>) -> String {
    match ty {
        IdlType::Union(parts) => {
            // Объединение из двух разных типов не различаем по смыслу спайка:
            // представляем внешним типом-предком Object с документированием.
            let _ = parts;
            "crate::JsValue".into()
        }
        IdlType::Named { name, args, nullable } => {
            let base = match name.as_str() {
                "void" | "undefined" => "()".to_string(),
                "sequence" => {
                    let inner = args.first().map(|t| rust_type(t, locals)).unwrap_or_else(|| "u8".into());
                    format!("Vec<{inner}>")
                }
                "Promise" => {
                    let inner = args.first().map(|t| rust_type(t, locals)).unwrap_or_else(|| "()".into());
                    format!("crate::Promise<{inner}>")
                }
                "object" => "crate::JsObject".to_string(),
                "any" => "crate::JsValue".to_string(),
                _ => match scalar(name) {
                    Some(s) => s.to_string(),
                    None => {
                        if args.is_empty() {
                            if locals.contains(name) {
                                name.clone()
                            } else {
                                // Внешний тип потребляющего крейта — в его корне.
                                format!("crate::{name}")
                            }
                        } else {
                            let joined: Vec<String> = args.iter().map(|t| rust_type(t, locals)).collect();
                            format!("{name}<{}>", joined.join(", "))
                        }
                    }
                },
            };
            if *nullable && base != "()" {
                format!("Option<{base}>")
            } else {
                base
            }
        }
    }
}

/// Литерал умолчания словаря в Rust-синтаксисе по типу поля.
fn default_literal(raw: &str, ty: &IdlType) -> String {
    match raw {
        "true" | "false" => raw.to_string(),
        "null" => "None".to_string(),
        _ if raw.starts_with('"') => {
            if let IdlType::Named { name, .. } = ty {
                if scalar(name).is_none() {
                    let inner = raw.trim_matches('"');
                    return format!("{}::{}", name, enum_variant(inner));
                }
            }
            format!("{raw}.to_string()")
        }
        _ if raw.starts_with('[') => "Vec::new()".to_string(),
        _ => {
            // Строковое значение перечисления приходит кавычками выше;
            // числа остаются как есть, для float добавляем точку.
            if let IdlType::Named { name, .. } = ty {
                if matches!(name.as_str(), "float" | "double" | "unrestricted float" | "unrestricted double")
                    && !raw.contains('.')
                    && !raw.contains('e')
                {
                    return format!("{raw}.0");
                }
            }
            raw.to_string()
        }
    }
}

/// Есть ли расширенный атрибут с именем у члена или объявления.
fn has_attr(attrs: &[ExtAttr], name: &str) -> bool {
    attrs.iter().any(|a| a.name == name)
}

/// Генерирует интерфейс как trait с ассоциированными константами.
fn gen_interface(out: &mut String, name: &str, parent: &Option<String>, attrs: &[ExtAttr], members: &[Member], locals: &std::collections::BTreeSet<String>) {
    if let Some(implemented) = attrs.iter().find(|a| a.name == "ImplementedAs") {
        if let Some(arg) = &implemented.arg {
            out.push_str(&format!("// ImplementedAs: {arg}\n"));
        }
    }
    let parent_part = match parent {
        Some(p) => format!(": {p}"),
        None => String::new(),
    };
    out.push_str(&format!("pub trait {name}{parent_part} {{\n"));
    for member in members {
        match member {
            Member::Const { ty, name: cname, value, .. } => {
                out.push_str(&format!(
                    "    const {}: {} = {};\n",
                    cname,
                    rust_type(ty, locals),
                    value
                ));
            }
            Member::Attribute { ty, name: aname, readonly, .. } => {
                let getter = snake_name(aname);
                out.push_str(&format!("    /// Геттер атрибута {aname}.\n    fn {getter}(&self) -> {};\n", rust_type(ty, locals)));
                if !readonly {
                    out.push_str(&format!(
                        "    /// Сеттер атрибута {aname}.\n    fn set_{getter}(&mut self, value: {});\n",
                        rust_type(ty, locals)
                    ));
                }
            }
            Member::Operation { ret, name: mname, params, attrs: mattrs } => {
                let params_text: Vec<String> = params
                    .iter()
                    .map(|(n, t)| format!("{}: {}", snake_name(n), rust_type(t, locals)))
                    .collect();
                let ret_ty = rust_type(ret, locals);
                let signature = if has_attr(mattrs, "RaisesException") {
                    format!("Result<{ret_ty}, crate::IdlError>")
                } else {
                    ret_ty
                };
                out.push_str(&format!(
                    "    /// Метод {} из описания WebIDL.\n    fn {}(&mut self{}) -> {};\n",
                    mname,
                    snake_name(mname),
                    if params_text.is_empty() {
                        String::new()
                    } else {
                        format!(", {}", params_text.join(", "))
                    },
                    signature
                ));
            }
            Member::DictField { .. } => {}
        }
    }
    out.push_str("}\n\n");
}

/// Генерирует словарь как структуру с методом умолчаний.
fn gen_dictionary(out: &mut String, name: &str, parent: &Option<String>, _attrs: &[ExtAttr], members: &[Member], locals: &std::collections::BTreeSet<String>) {
    if let Some(p) = parent {
        out.push_str(&format!("// Родительский словарь: {p}\n"));
    }
    out.push_str("#[derive(Debug, Clone, PartialEq, Default)]\npub struct ");
    out.push_str(name);
    out.push_str(" {\n");
    for member in members {
        if let Member::DictField { ty, name: fname, .. } = member {
            out.push_str(&format!("    pub {}: {},\n", snake_name(fname), rust_type(ty, locals)));
        }
    }
    out.push_str("}\n\n");
    let has_defaults = members.iter().any(|m| matches!(m, Member::DictField { default: Some(_), .. }));
    if has_defaults {
        out.push_str(&format!("impl {name} {{\n    /// Создаёт значение с умолчаниями из описания словаря.\n    pub fn with_defaults() -> Self {{\n        Self {{\n"));
        for member in members {
            if let Member::DictField { ty, name: fname, default, .. } = member {
                let init = match default {
                    Some(raw) => default_literal(raw, ty),
                    None => {
                        if let IdlType::Named { nullable: true, .. } = ty {
                            "None".to_string()
                        } else {
                            "Default::default()".to_string()
                        }
                    }
                };
                out.push_str(&format!("            {}: {init},\n", snake_name(fname)));
            }
        }
        out.push_str("        }\n    }\n}\n\n");
    }
}

/// Генерирует строковое перечисление.
fn gen_enum(out: &mut String, name: &str, values: &[String]) {
    out.push_str("#[repr(u32)]\n#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]\npub enum ");
    out.push_str(name);
    out.push_str(" {\n");
    for (i, v) in values.iter().enumerate() {
        if i == 0 {
            out.push_str("    #[default]\n");
        }
        out.push_str(&format!("    {} = {},\n", enum_variant(v), i));
    }
    out.push_str("}\n\n");
}

/// Генерирует Rust-код для разобранного WebIDL.
///
/// Вход: `file`; `source_name` — имя исходного файла для заголовка.
/// Выход: текст Rust-модуля.
/// Ошибки: нет (неизвестные типы остаются именами для потребляющего крейта).
/// Зависимости: нет. Побочные эффекты: нет.
pub fn generate_rust(file: &IdlFile, source_name: &str) -> Result<String, String> {
    let locals: std::collections::BTreeSet<String> = file
        .decls
        .iter()
        .map(|d| match d {
            Decl::Interface { name, .. }
            | Decl::Dictionary { name, .. }
            | Decl::Enum { name, .. }
            | Decl::Typedef { name, .. } => name.clone(),
        })
        .collect();
    let mut out = String::new();
    out.push_str(&format!("//! Сгенерировано генератором спайка В из {source_name}; не править вручную.\n\n"));
    for decl in &file.decls {
        match decl {
            Decl::Interface { name, parent, attrs, members } => {
                gen_interface(&mut out, name, parent, attrs, members, &locals)
            }
            Decl::Dictionary { name, parent, attrs, members } => {
                gen_dictionary(&mut out, name, parent, attrs, members, &locals)
            }
            Decl::Enum { name, values } => gen_enum(&mut out, name, values),
            Decl::Typedef { name, ty } => {
                out.push_str(&format!("pub type {} = {};\n\n", name, rust_type(ty, &locals)));
            }
        }
    }
    Ok(out)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::gn::idl::parse_idl;

    /// Проверяет генерацию словаря с умолчаниями и перечисления строк.
    #[test]
    fn generates_dictionary_and_enum() {
        let text = "enum Durability { \"strict\", \"relaxed\" };\ndictionary Options { boolean persisted; Durability durability = \"strict\"; };\n";
        let file = parse_idl(text).unwrap();
        let code = generate_rust(&file, "options.idl").unwrap();
        assert!(code.contains("pub enum Durability"));
        assert!(code.contains("Strict = 0"));
        assert!(code.contains("pub struct Options"));
        assert!(code.contains("durability: Durability"));
        assert!(code.contains("Durability::Strict"));
    }

    /// Проверяет генерацию интерфейса с константами и RaisesException.
    #[test]
    fn generates_interface() {
        let text = "interface T {\n const unsigned short UNKNOWN = 0;\n readonly attribute unsigned short type;\n [RaisesException] void setTranslate(float tx, float ty);\n};\n";
        let file = parse_idl(text).unwrap();
        let code = generate_rust(&file, "t.idl").unwrap();
        assert!(code.contains("pub trait T"));
        assert!(code.contains("const UNKNOWN: u16 = 0;"));
        assert!(code.contains("fn type_(&self) -> u16;"));
        assert!(code.contains("Result<(), crate::IdlError>"));
    }
}
