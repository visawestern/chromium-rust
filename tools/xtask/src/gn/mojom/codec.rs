//! Эмиссия encode/decode проводного формата Mojom для сгенерированных структур.

use super::gen::{field_type, variant_name};
use super::{Decl, TypeRef};
use std::collections::BTreeSet;

/// Одна упакованная запись поля для раскладки проводного формата.
struct PackEntry {
    /// Индекс исходного поля.
    field_idx: usize,
    /// Подпорядковый номер: 0 — bool-флаг nullable, 1 — значение, 2 — обычное поле.
    sub: u8,
    /// Размер на проводе.
    size: usize,
    /// Выравнивание.
    align: usize,
    /// Является ли bool (битфилд-упаковка).
    is_bool: bool,
}

/// Размер и выравнивание скалярного типа Mojom.
fn scalar_size(name: &str) -> Option<(usize, usize)> {
    Some(match name {
        "bool" | "int8" | "uint8" => (1, 1),
        "int16" | "uint16" => (2, 2),
        "int32" | "uint32" | "float" => (4, 4),
        "int64" | "uint64" | "double" => (8, 8),
        _ => return None,
    })
}

/// Является ли тип листовым (скаляр или локальное перечисление).
fn is_leaf(ty: &TypeRef, index: &std::collections::BTreeMap<String, Decl>) -> bool {
    if scalar_size(&ty.name).is_some() {
        return true;
    }
    matches!(index.get(&ty.name), Some(Decl::Enum { .. }))
}

/// Размер и выравнивание поля на проводе по правилам pack.py.
fn entry_size_align(ty: &TypeRef, index: &std::collections::BTreeMap<String, Decl>, self_name: &str) -> Result<(usize, usize), String> {
    if let Some(pair) = scalar_size(&ty.name) {
        return Ok(pair);
    }
    match ty.name.as_str() {
        "string" | "array" => Ok((8, 8)),
        "map" => Err("map пока не поддерживается кодеком".into()),
        "handle" | "mojo_handle" | "pending_receiver" | "pending_remote" | "associated" => {
            Err(format!("тип {} пока не поддерживается кодеком", ty.name))
        }
        _ => match index.get(&ty.name) {
            Some(Decl::Enum { .. }) => Ok((4, 4)),
            Some(Decl::Struct { .. }) => {
                if ty.name == self_name {
                    Err(format!("рекурсивная структура {self_name} пока не поддерживается кодеком"))
                } else {
                    Ok((8, 8))
                }
            }
            Some(Decl::Union { .. }) => Err("union-поле пока не поддерживается кодеком".into()),
            Some(Decl::Interface { .. }) => Err("интерфейс как поле пока не поддерживается кодеком".into()),
            Some(Decl::Const { .. }) => Err("константа не может быть полем".into()),
            None => {
                if ty.name.contains('.') {
                    // Внешний ссылочный тип считаем указателем (структура/строка/массив).
                    Ok((8, 8))
                } else {
                    Err(format!("неизвестный тип {}", ty.name))
                }
            }
        },
    }
}

/// Строит упакованные записи полей с разворотом nullable-листовых в пару.
fn packed_entries(
    fields: &[super::Field],
    index: &std::collections::BTreeMap<String, Decl>,
    self_name: &str,
) -> Result<Vec<PackEntry>, String> {
    let mut out = Vec::new();
    for (idx, f) in fields.iter().enumerate() {
        if f.ty.nullable && is_leaf(&f.ty, index) {
            let (size, align) = entry_size_align(&f.ty, index, self_name)?;
            out.push(PackEntry { field_idx: idx, sub: 0, size: 1, align: 1, is_bool: true });
            out.push(PackEntry {
                field_idx: idx,
                sub: 1,
                size,
                align,
                is_bool: f.ty.name == "bool",
            });
        } else {
            let (size, align) = entry_size_align(&f.ty, index, self_name)?;
            out.push(PackEntry {
                field_idx: idx,
                sub: 2,
                size,
                align,
                is_bool: !f.ty.nullable && f.ty.name == "bool",
            });
        }
    }
    Ok(out)
}

/// Запись скалярного значения выражением в сгенерированный кодек.
///
/// Вход: `expr` — выражение значения; `ty` — тип; `pos` — позиция записи.
/// Выход: строка кода записи.
/// Зависимости: нет. Побочные эффекты: нет.
fn scalar_write(expr: &str, ty: &TypeRef, pos: &str) -> String {
    match ty.name.as_str() {
        "float" => format!("w.write_u32_at({pos}, {expr}.to_bits());"),
        "double" => format!("w.write_f64_at({pos}, {expr});"),
        _ => format!("w.write_bytes_at({pos}, &{expr}.to_le_bytes());"),
    }
}

/// Чтение скалярного значения выражением в сгенерированный кодек.
///
/// Вход: `ty` — тип; `pos` — позиция чтения.
/// Выход: выражение чтения с `?`.
/// Зависимости: нет. Побочные эффекты: нет.
fn scalar_read(ty: &TypeRef, pos: &str) -> String {
    match ty.name.as_str() {
        "int8" => format!("r.i8_at({pos})?"),
        "uint8" => format!("r.u8_at({pos})?"),
        "int16" => format!("r.i16_at({pos})?"),
        "uint16" => format!("r.u16_at({pos})?"),
        "int32" => format!("r.i32_at({pos})?"),
        "uint32" => format!("r.u32_at({pos})?"),
        "int64" => format!("r.i64_at({pos})?"),
        "uint64" => format!("r.u64_at({pos})?"),
        "float" => format!("r.f32_at({pos})?"),
        "double" => format!("r.f64_at({pos})?"),
        _ => format!("r.u32_at({pos})?"),
    }
}

/// Генерирует encode/decode для структуры в блок impl.
///
/// Вход: `out`; `name`; `fields`; `index` — объявления файла.
/// Выход: результат с ошибкой для неподдерживаемых кодеком полей.
/// Зависимости: [`packed_entries`]. Побочные эффекты: дописывает `out`.
pub(super) fn emit_codec(
    out: &mut String,
    name: &str,
    fields: &[super::Field],
    index: &std::collections::BTreeMap<String, Decl>,
    locals: &BTreeSet<String>,
    interfaces: &BTreeSet<String>,
) -> Result<(), String> {
    let entries = packed_entries(fields, index, name)?;
    let descs: Vec<(usize, usize, bool)> =
        entries.iter().map(|e| (e.size, e.align, e.is_bool)).collect();
    let (layout, payload) = spike_wire::pack_layout(&descs);
    let pos_of = |entry_idx: usize, _entries: &[PackEntry]| {
        format!("start + 8 + {}", layout[entry_idx].offset)
    };
    let _ = entries.len();
    out.push_str("    /// Кодирует значение в проводной формат Mojom.\n    pub fn encode(&self) -> Vec<u8> {\n        let mut w = spike_wire::Writer::new();\n");
    out.push_str(&format!("        let start = w.begin_struct({payload});\n"));
    // Проход 1: листовые значения и флаги nullable в порядке записей.
    for (ei, entry) in entries.iter().enumerate() {
        let f = &fields[entry.field_idx];
        let pos = pos_of(ei, &entries);
        match entry.sub {
            0 => {
                out.push_str(&format!(
                    "        w.write_bool_at({pos}, {}, self.{}.is_some());\n",
                    layout[ei].bit,
                    f.name
                ));
            }
            1 => {
                if f.ty.name == "bool" {
                    out.push_str(&format!(
                        "        if let Some(v) = self.{} {{ w.write_bool_at({pos}, {}, *v); }}\n",
                        f.name, layout[ei].bit
                    ));
                } else if matches!(index.get(&f.ty.name), Some(Decl::Enum { .. })) {
                    out.push_str(&format!(
                        "        if let Some(v) = self.{} {{ w.write_u32_at({pos}, *v as u32); }}\n",
                        f.name
                    ));
                } else {
                    out.push_str(&format!(
                        "        if let Some(v) = &self.{} {{ {} }}\n",
                        f.name,
                        scalar_write("(*v)", &f.ty, &pos)
                    ));
                }
            }
            _ => {
                if f.ty.name == "bool" {
                    out.push_str(&format!(
                        "        w.write_bool_at({pos}, {}, self.{});\n",
                        layout[ei].bit,
                        f.name
                    ));
                } else if matches!(index.get(&f.ty.name), Some(Decl::Enum { .. })) {
                    out.push_str(&format!(
                        "        w.write_u32_at({pos}, self.{} as u32);\n",
                        f.name
                    ));
                } else if scalar_size(&f.ty.name).is_some() {
                    let wline = scalar_write(&format!("self.{}", f.name), &f.ty, &pos);
                    out.push_str(&format!("        {wline}\n"));
                }
            }
        }
    }
    // Проход 2: хвосты ссылочных полей в порядке их смещений в теле.
    let mut refs: Vec<usize> = entries
        .iter()
        .enumerate()
        .filter(|(_ei, e)| {
            e.sub == 2
                && (fields[e.field_idx].ty.name == "string"
                    || fields[e.field_idx].ty.name == "array"
                    || matches!(index.get(&fields[e.field_idx].ty.name), Some(Decl::Struct { .. }))
                    || fields[e.field_idx].ty.name.contains('.'))
        })
        .map(|(ei, _)| ei)
        .collect();
    refs.sort_by_key(|&ei| layout[ei].offset);
    for ei in refs {
        let f = &fields[entries[ei].field_idx];
        let pos = pos_of(ei, &entries);
        let body = encode_ref_body(f, &pos, index, locals, interfaces)?;
        out.push_str(&body);
    }
    out.push_str("        w.finish_struct(start, ");
    out.push_str(&payload.to_string());
    out.push_str(");\n        w.into_vec()\n    }\n\n");
    // Декодирование.
    out.push_str("    /// Декодирует значение из проводного формата Mojom.\n    pub fn decode(bytes: &[u8]) -> Option<Self> {\n        let r = spike_wire::Reader::new(bytes);\n");
    out.push_str(&format!("        r.check_struct(0, {payload})?;\n        Some(Self {{\n"));
    for (fi, f) in fields.iter().enumerate() {
        let expr = decode_field_expr(f, fi, &entries, &layout, index, locals, interfaces)?;
        out.push_str(&format!("            {}: {expr},\n", f.name));
    }
    out.push_str("        })\n    }\n");
    Ok(())
}

/// Код хвоста одного ссылочного поля при кодировании.
///
/// Вход: `f`; `pos` — позиция поля; `index`; `locals`; `interfaces`.
/// Выход: строки кода с append_tail и patch_pointer.
/// Ошибки: неподдерживаемый вид поля.
/// Зависимости: нет. Побочные эффекты: нет.
fn encode_ref_body(
    f: &super::Field,
    pos: &str,
    _index: &std::collections::BTreeMap<String, Decl>,
    _locals: &BTreeSet<String>,
    _interfaces: &BTreeSet<String>,
) -> Result<String, String> {
    let fname = &f.name;
    if f.ty.name == "string" {
        return if f.ty.nullable {
            Ok(format!(
                "        if let Some(s) = &self.{fname} {{ let tail = w.append_tail(&spike_wire::encode_byte_array(s.as_bytes())); w.patch_pointer({pos}, tail); }}\n"
            ))
        } else {
            Ok(format!(
                "        {{ let tail = w.append_tail(&spike_wire::encode_byte_array(self.{fname}.as_bytes())); w.patch_pointer({pos}, tail); }}\n"
            ))
        };
    }
    if f.ty.name == "array" {
        let elem = f.ty.args.first().ok_or("array без элемента")?;
        if elem.name == "uint8" || elem.name == "byte" {
            let bytes_expr = if f.ty.nullable {
                format!("if let Some(v) = &self.{fname} {{ let tail = w.append_tail(&spike_wire::encode_byte_array(v)); w.patch_pointer({pos}, tail); }}\n")
            } else {
                format!("{{ let tail = w.append_tail(&spike_wire::encode_byte_array(&self.{fname})); w.patch_pointer({pos}, tail); }}\n")
            };
            return Ok(bytes_expr);
        }
        return Err(format!("массив {} пока не поддерживается кодеком", elem.name));
    }
    // Структурное поле (локальное или внешнее): значение кодирует само себя.
    if f.ty.nullable {
        Ok(format!(
            "        if let Some(v) = &self.{fname} {{ let tail = w.append_tail(&v.encode()); w.patch_pointer({pos}, tail); }}\n"
        ))
    } else {
        Ok(format!(
            "        {{ let tail = w.append_tail(&self.{fname}.encode()); w.patch_pointer({pos}, tail); }}\n"
        ))
    }
}

/// Выражение чтения одного поля при декодировании.
///
/// Вход: `f`; `fi` — индекс поля; `entries`; `layout`; `index`; `locals`; `interfaces`.
/// Выход: выражение значения поля.
/// Ошибки: неподдерживаемый вид поля.
/// Зависимости: нет. Побочные эффекты: нет.
fn decode_field_expr(
    f: &super::Field,
    fi: usize,
    entries: &[PackEntry],
    layout: &[spike_wire::FieldLayout],
    index: &std::collections::BTreeMap<String, Decl>,
    locals: &BTreeSet<String>,
    interfaces: &BTreeSet<String>,
) -> Result<String, String> {
    let entry_pos: Vec<usize> = entries
        .iter()
        .enumerate()
        .filter(|(_, e)| e.field_idx == fi)
        .map(|(ei, _)| ei)
        .collect();
    let pos = |ei: usize| format!("8 + {}", layout[ei].offset);
    let ty = &f.ty;
    // Nullable-листовое: пара флаг+значение.
    if entry_pos.len() == 2 {
        let (flag_ei, value_ei) = (entry_pos[0], entry_pos[1]);
        let flag_pos = pos(flag_ei);
        let value_pos = pos(value_ei);
        let value_expr = if ty.name == "bool" {
            format!("r.bool_at({value_pos}, {})?", layout[value_ei].bit)
        } else if let Some(Decl::Enum { name: ename, variants }) = index.get(&ty.name) {
            let arms: Vec<String> = enum_arms(ename, variants);
            format!("match r.i32_at({value_pos})? {{ {}, _ => return None }}", arms.join(", "))
        } else {
            scalar_read(ty, &value_pos)
        };
        return Ok(format!(
            "match r.bool_at({flag_pos}, {})? {{ true => Some({value_expr}), false => None }}",
            layout[flag_ei].bit
        ));
    }
    let ei = entry_pos[0];
    let p = pos(ei);
    if ty.name == "bool" {
        return Ok(format!("r.bool_at({p}, {})?", layout[ei].bit));
    }
    if let Some(scalar) = scalar_size(&ty.name) {
        let _ = scalar;
        return Ok(scalar_read(ty, &p));
    }
    if ty.name == "string" {
        return if ty.nullable {
            Ok(format!(
                "match r.u64_at({p})? {{ 0 => None, _ => Some(String::from_utf8(r.byte_array_at({p})?).ok()?) }}"
            ))
        } else {
            Ok(format!("String::from_utf8(r.byte_array_at({p})?).ok()?"))
        };
    }
    if ty.name == "array" {
        let elem = ty.args.first().ok_or("array без элемента")?;
        if elem.name == "uint8" || elem.name == "byte" {
            return if ty.nullable {
                Ok(format!(
                    "match r.u64_at({p})? {{ 0 => None, _ => Some(r.byte_array_at({p})?) }}"
                ))
            } else {
                Ok(format!("r.byte_array_at({p})?"))
            };
        }
        return Err(format!("массив {} пока не поддерживается кодеком", elem.name));
    }
    if let Some(Decl::Enum { name: ename, variants }) = index.get(&ty.name) {
        let arms: Vec<String> = enum_arms(ename, variants);
        return Ok(format!(
            "match r.i32_at({p})? {{ {}, _ => return None }}",
            arms.join(", ")
        ));
    }
    if matches!(index.get(&ty.name), Some(Decl::Struct { .. })) || ty.name.contains('.') {
        let type_expr = field_type(ty, locals, interfaces);
        let base = type_expr.strip_prefix("Option<").and_then(|s| s.strip_suffix('>')).unwrap_or(&type_expr);
        return if ty.nullable {
            Ok(format!(
                "match r.u64_at({p})? {{ 0 => None, _ => Some({base}::decode(r.slice_at({p})?)?) }}"
            ))
        } else {
            Ok(format!("{base}::decode(r.slice_at({p})?)?"))
        };
    }
    Err(format!("неподдерживаемый тип поля {}", ty.name))
}

/// Рукава match по дискриминантам локального перечисления.
///
/// Вход: `ename`; `variants`.
/// Выход: строки рукавов `значение => Имя::Вариант`.
/// Зависимости: нет. Побочные эффекты: нет.
fn enum_arms(ename: &str, variants: &[super::EnumVariant]) -> Vec<String> {
    let mut next: i64 = 0;
    variants
        .iter()
        .map(|v| {
            let value = v.value.unwrap_or(next);
            next = value + 1;
            format!("{value} => {ename}::{}", variant_name(&v.name))
        })
        .collect()
}
