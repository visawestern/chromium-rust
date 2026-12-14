//! Разворачивание укрупнённых записей реестра сторонних библиотек.
//!
//! Укрупнённые записи строк реестра владельца (пункты плана 2.3.6–2.3.8)
//! раскладываются по модулям, фактически лежащим в эталоне R0. Каждая
//! развёрнутая запись сохраняет связь с исходным решением: её решение
//! дословно наследуется от строки реестра, к которой она привязана.
//!
//! Формат строки `third_party_expanded.tsv`:
//! `<номер родителя>\t<имя родителя>\t<развёрнутая запись>\t<решение родителя>`.

use std::path::Path;

use crate::libs::{Decision, Row};

/// Развёрнутая запись модуля с привязкой к исходному решению владельца.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Expanded {
    /// Номер строки исходного решения в реестре.
    pub parent_number: u32,
    /// Имя исходной строки без изменений.
    pub parent_name: String,
    /// Путь модуля относительно корня эталона.
    pub path: String,
    /// Решение, унаследованное от исходной строки.
    pub decision: Decision,
}

/// Какие каталоги эталона разворачивает каждая укрупнённая строка.
///
/// Вход: номер строки реестра.
/// Выход: пути эталона, подкаталоги которых являются модулями строки.
/// Строки 7 (проверочные образцы) и 10 (пока не распределено) не разворачиваются.
pub fn parent_paths(number: u32) -> Option<&'static [&'static str]> {
    match number {
        1 => Some(&["third_party/blink/renderer/core"]),
        2 => Some(&["third_party/blink/renderer/modules"]),
        3 => Some(&["third_party/blink/renderer/platform"]),
        4 => Some(&["third_party/blink/renderer/bindings"]),
        5 => Some(&["third_party/blink/public", "third_party/blink/common"]),
        6 => Some(&[
            "third_party/blink/renderer/build",
            "third_party/blink/renderer/controller",
            "third_party/blink/renderer/extensions",
        ]),
        8 => Some(&["third_party/rust"]),
        9 => Some(&["third_party/rust"]),
        _ => None,
    }
}

/// К какой строке относится готовая часть Раста.
///
/// Вход: имя каталога готовой части в папке `third_party/rust`.
/// Выход: 9 для семейства сборки и мостов между языками (cc, cxx и сгенерированные),
/// 8 для остальных готовых рабочих модулей.
pub fn rust_parent_for(crate_name: &str) -> u32 {
    match crate_name {
        "cc" | "cxx" | "cxxbridge_cmd" | "cxxbridge_flags" | "cxxbridge_macro" => 9,
        _ => 8,
    }
}

/// Перечисляет подкаталоги каталога.
///
/// Вход: `dir` — каталог эталона.
/// Выход: имена подкаталогов по алфавиту.
/// Ошибки: каталог не читается.
/// Зависимости: файловая система. Побочные эффекты: читает дерево.
pub fn list_subdirs(dir: &Path) -> Result<Vec<String>, String> {
    let entries =
        std::fs::read_dir(dir).map_err(|e| format!("не читается {}: {e}", dir.display()))?;
    let mut names = Vec::new();
    for entry in entries {
        let entry = entry.map_err(|e| e.to_string())?;
        if entry.file_type().map_err(|e| e.to_string())?.is_dir() {
            names.push(entry.file_name().to_string_lossy().to_string());
        }
    }
    names.sort();
    Ok(names)
}

/// Строит развёрнутый список по реестру решений и дереву эталона.
///
/// Вход: `registry` — строки реестра; `reference` — корень эталона R0.
/// Выход: развёрнутые записи в порядке строк реестра и путей.
/// Ошибки: реестр без нужных строк, каталог эталона не читается.
/// Зависимости: [`parent_paths`], [`rust_parent_for`], [`list_subdirs`].
/// Побочные эффекты: читает дерево эталона.
pub fn expand(registry: &[Row], reference: &Path) -> Result<Vec<Expanded>, String> {
    let mut out = Vec::new();
    for row in registry {
        let Some(paths) = parent_paths(row.number) else { continue };
        for path in paths {
            let dir = reference.join(path);
            for name in list_subdirs(&dir)? {
                if row.number == 8 && rust_parent_for(&name) != 8 {
                    continue;
                }
                if row.number == 9 && rust_parent_for(&name) != 9 {
                    continue;
                }
                out.push(Expanded {
                    parent_number: row.number,
                    parent_name: row.name.clone(),
                    path: format!("{path}/{name}"),
                    decision: row.decision,
                });
            }
        }
    }
    Ok(out)
}

/// Записывает развёрнутые записи в текстовый вид.
///
/// Вход: `expanded` — записи.
/// Выход: текст, по строке на запись.
/// Зависимости: [`Decision::as_str`]. Побочные эффекты: нет.
pub fn to_tsv(expanded: &[Expanded]) -> String {
    let mut text = String::new();
    for e in expanded {
        text.push_str(&format!(
            "{}\t{}\t{}\t{}\n",
            e.parent_number,
            e.parent_name,
            e.path,
            e.decision.as_str()
        ));
    }
    text
}

/// Разбирает текстовый вид развёрнутого списка.
///
/// Вход: `text` из [`to_tsv`].
/// Выход: записи.
/// Ошибки: неверное число полей, неизвестное решение.
/// Зависимости: [`Decision::parse`]. Побочные эффекты: нет.
pub fn parse_tsv(text: &str) -> Result<Vec<Expanded>, String> {
    let mut out = Vec::new();
    for (n, line) in text.lines().enumerate() {
        if line.trim().is_empty() {
            continue;
        }
        let fields: Vec<&str> = line.split('\t').collect();
        if fields.len() != 4 {
            return Err(format!("строка {}: неверное число полей", n + 1));
        }
        let parent_number = fields[0]
            .parse()
            .map_err(|_| format!("строка {}: неверный номер родителя", n + 1))?;
        let decision = Decision::parse(fields[3])
            .ok_or_else(|| format!("строка {}: неизвестное решение", n + 1))?;
        out.push(Expanded {
            parent_number,
            parent_name: fields[1].to_string(),
            path: fields[2].to_string(),
            decision,
        });
    }
    Ok(out)
}

/// Сводка развёрнутого списка.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ExpandSummary {
    /// Всего развёрнутых записей.
    pub total: usize,
    /// Записей по каждой строке реестра.
    pub per_parent: std::collections::BTreeMap<u32, usize>,
}

/// Проверяет связь развёрнутых записей с исходными решениями.
///
/// Вход: `registry`; `expanded`.
/// Выход: сводка.
/// Ошибки: неизвестный родитель, имя родителя изменено, решение не совпадает
/// с исходным, повтор записи, у обязательной строки нет развёрнутых записей.
/// Зависимости: [`parent_paths`]. Побочные эффекты: нет.
pub fn verify(
    registry: &[Row],
    expanded: &[Expanded],
) -> Result<ExpandSummary, String> {
    let by_number: std::collections::BTreeMap<u32, &Row> =
        registry.iter().map(|r| (r.number, r)).collect();
    let mut seen = std::collections::BTreeSet::new();
    let mut per_parent: std::collections::BTreeMap<u32, usize> =
        std::collections::BTreeMap::new();
    for e in expanded {
        let parent = by_number
            .get(&e.parent_number)
            .ok_or_else(|| format!("неизвестный родитель {}", e.parent_number))?;
        if parent.name != e.parent_name {
            return Err(format!("строка {}: имя родителя изменено", e.parent_number));
        }
        if parent.decision != e.decision {
            return Err(format!(
                "строка {}: решение записи не совпадает с исходным",
                e.parent_number
            ));
        }
        if !seen.insert((e.parent_number, e.path.clone())) {
            return Err(format!(
                "повтор записи {} для строки {}",
                e.path, e.parent_number
            ));
        }
        *per_parent.entry(e.parent_number).or_insert(0) += 1;
    }
    for row in registry {
        if parent_paths(row.number).is_some() && !per_parent.contains_key(&row.number) {
            return Err(format!("строка {}: нет развёрнутых записей", row.number));
        }
    }
    Ok(ExpandSummary { total: expanded.len(), per_parent })
}

#[cfg(test)]
mod tests {
    use super::{expand, parse_tsv, rust_parent_for, to_tsv, verify, Expanded};
    use crate::libs::{Decision, Row};

    /// Создаёт строку реестра для проверок.
    fn row(number: u32, name: &str, decision: Decision) -> Row {
        Row { number, name: name.to_string(), decision, note: String::new() }
    }

    /// Создаёт образец реестра решений для проверок.
    fn sample_registry() -> Vec<Row> {
        vec![
            row(1, "blink/renderer/core", Decision::Yes),
            row(7, "blink/папки проверок", Decision::No),
            row(8, "rust (готовые рабочие модули)", Decision::Yes),
            row(9, "rust (служебные мосты и сборка: cc, cxx)", Decision::No),
        ]
    }

    /// Проверяет распределение готовых частей Раста по строкам 8 и 9.
    #[test]
    fn rust_parent_split() {
        assert_eq!(rust_parent_for("serde"), 8);
        assert_eq!(rust_parent_for("cc"), 9);
        assert_eq!(rust_parent_for("cxx"), 9);
        assert_eq!(rust_parent_for("cxxbridge_cmd"), 9);
    }

    /// Проверяет приём наследованных решений при верных связях.
    #[test]
    fn verify_accepts_inherited_decisions() {
        let reg = sample_registry();
        let exp = vec![
            Expanded { parent_number: 1, parent_name: "blink/renderer/core".into(), path: "third_party/blink/renderer/core/css".into(), decision: Decision::Yes },
            Expanded { parent_number: 8, parent_name: "rust (готовые рабочие модули)".into(), path: "third_party/rust/serde".into(), decision: Decision::Yes },
            Expanded { parent_number: 9, parent_name: "rust (служебные мосты и сборка: cc, cxx)".into(), path: "third_party/rust/cc".into(), decision: Decision::No },
        ];
        let summary = verify(&reg, &exp).unwrap();
        assert_eq!(summary.total, 3);
        assert_eq!(summary.per_parent.get(&1), Some(&1));
        assert_eq!(summary.per_parent.get(&8), Some(&1));
    }

    /// Проверяет отказ при неверном решении, родителе, имени или повторе.
    #[test]
    fn verify_rejects_wrong_decision_or_parent() {
        let reg = sample_registry();
        let wrong_decision = vec![Expanded { parent_number: 1, parent_name: "blink/renderer/core".into(), path: "x".into(), decision: Decision::No }];
        assert!(verify(&reg, &wrong_decision).is_err());
        let wrong_parent = vec![Expanded { parent_number: 99, parent_name: "нет".into(), path: "x".into(), decision: Decision::Yes }];
        assert!(verify(&reg, &wrong_parent).is_err());
        let wrong_name = vec![Expanded { parent_number: 1, parent_name: "переименовано".into(), path: "x".into(), decision: Decision::Yes }];
        assert!(verify(&reg, &wrong_name).is_err());
        let duplicate = vec![
            Expanded { parent_number: 1, parent_name: "blink/renderer/core".into(), path: "x".into(), decision: Decision::Yes },
            Expanded { parent_number: 1, parent_name: "blink/renderer/core".into(), path: "x".into(), decision: Decision::Yes },
        ];
        assert!(verify(&reg, &duplicate).is_err());
    }

    /// Проверяет, что разворачиваемая строка без записей считается ошибкой.
    #[test]
    fn verify_requires_expansion_for_every_expandable_row() {
        let reg = sample_registry();
        let empty: Vec<Expanded> = vec![];
        assert!(verify(&reg, &empty).is_err());
    }

    /// Проверяет разворачивание по реальным подкаталогам учебного дерева.
    #[test]
    fn expand_reads_real_subdirectories() {
        let root = std::env::temp_dir().join(format!("xtask-expand-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&root);
        std::fs::create_dir_all(root.join("third_party/blink/renderer/core/css")).unwrap();
        std::fs::create_dir_all(root.join("third_party/blink/renderer/core/dom")).unwrap();
        std::fs::create_dir_all(root.join("third_party/rust/serde")).unwrap();
        std::fs::create_dir_all(root.join("third_party/rust/cc")).unwrap();
        let reg = sample_registry();
        let expanded = expand(&reg, &root).unwrap();
        let paths: Vec<&str> = expanded.iter().map(|e| e.path.as_str()).collect();
        assert_eq!(
            paths,
            vec![
                "third_party/blink/renderer/core/css",
                "third_party/blink/renderer/core/dom",
                "third_party/rust/serde",
                "third_party/rust/cc"
            ]
        );
        let summary = verify(&reg, &expanded).unwrap();
        assert_eq!(summary.total, 4);
        let text = to_tsv(&expanded);
        assert_eq!(parse_tsv(&text).unwrap(), expanded);
        let _ = std::fs::remove_dir_all(&root);
    }
}
