//! Генерация Rust из разобранного Mojom (спайк В).

use super::codec::emit_codec;
use super::{index_decls, Decl, DefaultValue, MojomFile, TypeRef};
use std::collections::BTreeSet;

/// Примитивные типы Mojom и их Rust-соответствия.
fn primitive(ty: &TypeRef) -> Option<String> {
    if !ty.args.is_empty() {
        return None;
    }
    Some(match ty.name.as_str() {
        "bool" => "bool",
        "int8" => "i8",
        "int16" => "i16",
        "int32" => "i32",
        "int64" => "i64",
        "uint8" => "u8",
        "uint16" => "u16",
        "uint32" => "u32",
        "uint64" => "u64",
        "float" => "f32",
        "double" => "f64",
        "string" => "String",
        _ => return None,
    }.to_string())
}

/// Преобразует qualified-имя Mojom в путь Rust по соглашению спайка:
/// модуль `a.b.Type` → `a_b::Type`, локальный тип → просто `Type`.
fn rust_type_path(ty: &TypeRef, locals: &BTreeSet<String>, interfaces: &BTreeSet<String>) -> String {
    if let Some(p) = primitive(ty) {
        return p;
    }
    match ty.name.as_str() {
        "handle" => return "crate::Handle".into(),
        "array" => {
            let inner = ty.args.first().map(|a| rust_type_path(a, locals, interfaces)).unwrap_or_else(|| "u8".into());
            return format!("Vec<{inner}>");
        }
        "map" => {
            let k = ty.args.first().map(|a| rust_type_path(a, locals, interfaces)).unwrap_or_else(|| "String".into());
            let v = ty.args.get(1).map(|a| rust_type_path(a, locals, interfaces)).unwrap_or_else(|| "String".into());
            return format!("std::collections::HashMap<{k}, {v}>");
        }
        "pending_receiver" | "pending_remote" => {
            let inner = ty
                .args
                .first()
                .map(|a| {
                    let base = rust_type_path(a, locals, interfaces);
                    if interfaces.contains(&a.name) {
                        format!("dyn {base}")
                    } else {
                        base
                    }
                })
                .unwrap_or_else(|| "Box<dyn std::any::Any>".into());
            let wrap = if ty.name == "pending_receiver" { "PendingReceiver" } else { "PendingRemote" };
            return format!("crate::{wrap}<{inner}>");
        }
        "associated" => {
            if let Some(inner) = ty.args.get(1) {
                return rust_type_path(inner, locals, interfaces);
            }
        }
        _ => {}
    }
    // Квалифицированное имя внешнего модуля: a.b.Type -> a_b::Type.
    if let Some((module, type_name)) = ty.name.rsplit_once('.') {
        // Локальная ссылка вида Тип.Вариант в умолчаниях сюда не попадает;
        // здесь только типы полей.
        let module_rust = module.replace('.', "_");
        return format!("crate::{module_rust}::{type_name}");
    }
    let _ = locals;
    ty.name.clone()
}

/// Rust-тип поля с учётом nullable.
pub(super) fn field_type(ty: &TypeRef, locals: &BTreeSet<String>, interfaces: &BTreeSet<String>) -> String {
    let base = rust_type_path(ty, locals, interfaces);
    if ty.nullable {
        format!("Option<{base}>")
    } else {
        base
    }
}

/// Имя варианта Rust из имени Mojom-перечисления (`kRequireCorp` → `RequireCorp`).
pub(super) fn variant_name(raw: &str) -> String {
    raw.strip_prefix('k')
        .filter(|rest| rest.chars().next().is_some_and(|c| c.is_ascii_uppercase()))
        .unwrap_or(raw)
        .to_string()
}

/// Имя поля/метода Rust из имени Mojom (snake_case из PascalCase).
fn snake_name(raw: &str) -> String {
    let mut out = String::new();
    for (i, c) in raw.chars().enumerate() {
        if c.is_ascii_uppercase() && i > 0 {
            out.push('_');
        }
        out.push(c.to_ascii_lowercase());
    }
    out
}

/// Имя варианта объединения из имени поля (PascalCase).
fn union_variant(raw: &str) -> String {
    let mut out = String::new();
    let mut upper = true;
    for c in raw.chars() {
        if c == '_' {
            upper = true;
            continue;
        }
        if upper {
            out.push(c.to_ascii_uppercase());
            upper = false;
        } else {
            out.push(c);
        }
    }
    out
}

/// Rust-литерал значения по умолчанию для поля.
fn default_literal(value: &DefaultValue, ty: &TypeRef, locals: &BTreeSet<String>) -> String {
    let _ = locals;
    match value {
        DefaultValue::Int(v) => v.to_string(),
        DefaultValue::Float(f) => {
            if f.contains('.') || f.contains('e') || f.contains('E') {
                f.clone()
            } else {
                format!("{f}.0")
            }
        }
        DefaultValue::Bool(b) => b.to_string(),
        DefaultValue::Str(s) => format!("{s:?}.to_string()"),
        DefaultValue::EnumRef(reference) => {
            // `Тип.Вариант` локального перечисления.
            match reference.rsplit_once('.') {
                Some((_ty, variant)) => format!("{}::{}", ty.name, variant_name(variant)),
                None => reference.clone(),
            }
        }
        DefaultValue::EmptyList => "Vec::new()".to_string(),
    }
}

/// Проверяет, что все типы полей объявлены локально, примитивны или импортированы.
fn validate_types(file: &MojomFile, locals: &BTreeSet<String>) -> Result<(), String> {
    /// Проверяет один тип рекурсивно по доводам.
    fn check(ty: &TypeRef, locals: &BTreeSet<String>, file: &MojomFile) -> Result<(), String> {
        for arg in &ty.args {
            check(arg, locals, file)?;
        }
        if primitive(ty).is_some() {
            return Ok(());
        }
        match ty.name.as_str() {
            "handle" | "array" | "map" | "pending_receiver" | "pending_remote" | "associated"
            | "mojo_handle" => return Ok(()),
            _ => {}
        }
        if ty.name.contains('.') {
            // Внешний тип: модуль должен быть среди импортов по суффиксу пути.
            let module = ty.name.rsplit_once('.').map(|(m, _)| m).unwrap_or("");
            let last = module.rsplit('.').next().unwrap_or(module);
            let same_module = file.module.as_deref() == Some(module);
            let imported = same_module
                || file.imports.iter().any(|i| {
                    i.contains(&format!("{last}.mojom")) || i.contains(&module.replace('.', "/"))
                });
            return if imported || module.is_empty() {
                Ok(())
            } else {
                Err(format!("неизвестный внешний тип {}", ty.name))
            };
        }
        if locals.contains(&ty.name) {
            Ok(())
        } else {
            Err(format!("неизвестный тип {}", ty.name))
        }
    }
    for decl in &file.decls {
        match decl {
            Decl::Struct { fields, .. } | Decl::Union { fields, .. } => {
                for f in fields {
                    check(&f.ty, locals, file)?;
                }
            }
            Decl::Interface { methods, .. } => {
                for m in methods {
                    for f in m.params.iter().chain(m.responses.iter()) {
                        check(&f.ty, locals, file)?;
                    }
                }
            }
            Decl::Const { ty, .. } => check(ty, locals, file)?,
            Decl::Enum { .. } => {}
        }
    }
    Ok(())
}

/// Генерирует Rust-код для разобранного файла Mojom.
///
/// Вход: `file` — разобранный Mojom; `source_name` — имя исходного файла для заголовка.
/// Выход: текст Rust-модуля.
/// Ошибки: неизвестные типы полей.
/// Зависимости: [`index_decls`]. Побочные эффекты: нет.
pub fn generate_rust(file: &MojomFile, source_name: &str) -> Result<String, String> {
    let index = index_decls(file);
    let locals: BTreeSet<String> = index.keys().cloned().collect();
    let interfaces: BTreeSet<String> = index.iter().filter(|(_, d)| matches!(d, Decl::Interface { .. })).map(|(n, _)| n.clone()).collect();
    validate_types(file, &locals)?;
    let mut out = String::new();
    out.push_str(&format!("//! Сгенерировано генератором спайка В из {source_name}; не править вручную.\n\n"));
    for decl in &file.decls {
        match decl {
            Decl::Enum { name, variants } => {
                out.push_str(&format!("#[repr(u32)]\n#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]\npub enum {name} {{\n"));
                let mut next: i64 = 0;
                for (i, v) in variants.iter().enumerate() {
                    let value = v.value.unwrap_or(next);
                    next = value + 1;
                    if i == 0 {
                        out.push_str("    #[default]\n");
                    }
                    out.push_str(&format!("    {} = {value},\n", variant_name(&v.name)));
                }
                out.push_str("}\n\n");
            }
            Decl::Struct { name, fields } => {
                out.push_str(&format!("#[derive(Debug, Clone, PartialEq, Default)]\npub struct {name} {{\n"));
                for f in fields {
                    out.push_str(&format!("    pub {}: {},\n", f.name, field_type(&f.ty, &locals, &interfaces)));
                }
                out.push_str("}\n\n");
                let custom = fields.iter().any(|f| f.default.is_some());
                out.push_str(&format!("impl {name} {{\n"));
                if custom {
                    out.push_str("    /// Создаёт значение с умолчаниями из описания Mojom.\n    pub fn with_defaults() -> Self {\n        Self {\n");
                    for f in fields {
                        let init = match (&f.default, f.ty.nullable) {
                            (Some(d), _) => default_literal(d, &f.ty, &locals),
                            (None, true) => "None".to_string(),
                            _ => "Default::default()".to_string(),
                        };
                        out.push_str(&format!("            {}: {init},\n", f.name));
                    }
                    out.push_str("        }\n    }\n\n");
                }
                emit_codec(&mut out, name, fields, &index, &locals, &interfaces)?;
                out.push_str("}\n\n");
            }
            Decl::Union { name, fields } => {
                out.push_str(&format!("#[derive(Debug, Clone, PartialEq)]\npub enum {name} {{\n"));
                for f in fields {
                    out.push_str(&format!("    {}({}),\n", union_variant(&f.name), field_type(&f.ty, &locals, &interfaces)));
                }
                out.push_str("}\n\n");
            }
            Decl::Interface { name, methods } => {
                out.push_str(&format!("pub trait {name} {{\n"));
                for m in methods {
                    let params: Vec<String> = m
                        .params
                        .iter()
                        .map(|p| format!("{}: {}", p.name, field_type(&p.ty, &locals, &interfaces)))
                        .collect();
                    let ret = if m.responses.is_empty() {
                        "()".to_string()
                    } else if m.responses.len() == 1 {
                        field_type(&m.responses[0].ty, &locals, &interfaces)
                    } else {
                        let parts: Vec<String> =
                            m.responses.iter().map(|r| field_type(&r.ty, &locals, &interfaces)).collect();
                        format!("({})", parts.join(", "))
                    };
                    let ret_part = if m.responses.is_empty() {
                        String::new()
                    } else {
                        format!(" -> {ret}")
                    };
                    out.push_str(&format!(
                        "    fn {}(&mut self{}){ret_part};\n",
                        snake_name(&m.name),
                        if params.is_empty() {
                            String::new()
                        } else {
                            format!(", {}", params.join(", "))
                        }
                    ));
                }
                out.push_str("}\n\n");
            }
            Decl::Const { name, ty, value } => {
                out.push_str(&format!(
                    "pub const {name}: {} = {};\n\n",
                    field_type(ty, &locals, &interfaces),
                    default_literal(value, ty, &locals)
                ));
            }
        }
    }
    Ok(out)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::gn::mojom::parse_mojom;

    /// Проверяет генерацию перечисления, структуры с умолчанием и трейта.
    #[test]
    fn generates_policy_module() {
        let text = "module network.mojom;\nimport \"url/mojom/url.mojom\";\nenum PolicyValue { kNone, kRequireCorp, kCredentialless };\ninterface Reporter { Queue(url.mojom.Url blocked_url, bool report_only); };\nstruct Policy { PolicyValue value = PolicyValue.kNone; string? endpoint; };\n";
        let file = parse_mojom(text).unwrap();
        let code = generate_rust(&file, "policy.mojom").unwrap();
        assert!(code.contains("pub enum PolicyValue"));
        assert!(code.contains("None = 0"));
        assert!(code.contains("RequireCorp = 1"));
        assert!(code.contains("pub struct Policy"));
        assert!(code.contains("value: PolicyValue"));
        assert!(code.contains("endpoint: Option<String>"));
        assert!(code.contains("fn queue("));
        assert!(code.contains("url_mojom::Url"));
    }

    /// Проверяет отказ генератора на неизвестном типе поля.
    #[test]
    fn rejects_unknown_field_type() {
        let file = parse_mojom("module m.mojom;\nstruct S { Mystery field; };\n").unwrap();
        assert!(generate_rust(&file, "s.mojom").is_err());
    }
}
