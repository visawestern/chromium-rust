//! Испытания самих проверяющих инструментов на учебных копиях (этап v2.2.7).
//!
//! Каждый пункт 2.7.1–2.7.7 подкладывает в отдельную учебную копию заранее
//! известное нарушение либо контрольный чистый набор и подтверждает, что
//! соответствующий инструмент обнаруживает нарушение (или не выдумывает
//! ложных нарушений на чистом наборе).

use std::path::{Path, PathBuf};

use crate::compare::{compare, parse_expected};
use crate::gates::metrics;
use crate::quality::check_files;
use crate::results::{CheckResult, Status};

/// Итог одного испытания.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Item {
    /// Номер пункта плана.
    pub id: &'static str,
    /// Что проверялось.
    pub what: &'static str,
    /// Инструмент обнаружил ожидаемое.
    pub detected: bool,
}

/// Создаёт учебную копию с заданным файлом.
///
/// Вход: `base`; `name` — имя копии; `files` — пары «путь, байты».
/// Выход: корень учебной копии.
/// Ошибки: каталог не создаётся или файл не записывается.
/// Побочные эффекты: пишет во временный каталог.
fn training_copy(base: &Path, name: &str, files: &[(&str, &[u8])]) -> Result<PathBuf, String> {
    let root = base.join(name);
    let _ = std::fs::remove_dir_all(&root);
    for (path, bytes) in files {
        let full = root.join(path);
        if let Some(parent) = full.parent() {
            std::fs::create_dir_all(parent)
                .map_err(|e| format!("не создаётся {}: {e}", parent.display()))?;
        }
        std::fs::write(&full, bytes)
            .map_err(|e| format!("не записывается {}: {e}", full.display()))?;
    }
    Ok(root)
}

/// Проверяет один файл учебной копии собственными проверками качества.
///
/// Вход: `root`; `file`; `rule` — имя ожидаемого нарушения; `mandatory` — обязательно ли оно.
/// Выход: обнаружено ли нарушение.
/// Ошибки: файл не читается.
fn quality_detects(root: &Path, file: &str, rule: &str, mandatory: bool) -> Result<bool, String> {
    let violations = check_files(root, &[file.to_string()])?;
    Ok(violations
        .iter()
        .any(|v| v.rule == rule && v.mandatory == mandatory))
}

/// Выполняет все испытания.
///
/// Вход: нет.
/// Выход: итоги по пунктам 2.7.1–2.7.7.
/// Ошибки: учебная копия не создаётся, проверка падает по внутренней ошибке.
/// Зависимости: [`training_copy`], [`quality_detects`], [`metrics`], [`compare`].
/// Побочные эффекты: временные файлы в системном временном каталоге, удаляются в конце.
pub fn run() -> Result<Vec<Item>, String> {
    let base = std::env::temp_dir().join(format!("xtask-selfcheck-{}", std::process::id()));
    let mut items = Vec::new();
    let result = (|| {
        // 2.7.1. Незарегистрированный исходный файл.
        let root = training_copy(&base, "t1", &[("old.py", b"print(1)\n")])?;
        items.push(Item {
            id: "2.7.1",
            what: "незарегистрированный исходный файл",
            detected: quality_detects(&root, "old.py", "запрещённый-язык", true)?,
        });
        // 2.7.2. Запрещённый исполняемый компонент под видом данных.
        let root = training_copy(
            &base,
            "t2",
            &[("logo.png", &[0xcf, 0xfa, 0xed, 0xfe, 0, 0, 0, 0])],
        )?;
        items.push(Item {
            id: "2.7.2",
            what: "запрещённый исполняемый компонент",
            detected: quality_detects(&root, "logo.png", "исполняемый-компонент", true)?,
        });
        // 2.7.3. Превышение 600 строк.
        let long = format!("//! длинный файл\n{}", "// строка\n".repeat(600));
        let root = training_copy(&base, "t3", &[("long.rs", long.as_bytes())])?;
        items.push(Item {
            id: "2.7.3",
            what: "превышение 600 строк",
            detected: quality_detects(&root, "long.rs", "предел-600-строк", true)?,
        });
        // 2.7.4. Отсутствующий обязательный комментарий.
        let root = training_copy(&base, "t4", &[("nodoc.rs", b"fn hidden() {}\n")])?;
        items.push(Item {
            id: "2.7.4",
            what: "отсутствующий обязательный комментарий",
            detected: quality_detects(&root, "nodoc.rs", "документация-функции", true)?,
        });
        // 2.7.5. Пропущенная обязательная проверка.
        let expected = parse_expected("a\tpassed\nb\tpassed\n")?;
        let actual = vec![CheckResult::new("a", "p", Status::Passed, "")];
        let m = metrics(&expected, &actual);
        items.push(Item {
            id: "2.7.5",
            what: "пропущенная обязательная проверка",
            detected: m.missing == vec!["b".to_string()],
        });
        // 2.7.6. Разные результаты при одинаковом числе успешных проверок.
        let expected = parse_expected("a\tpassed\nb\tfailed\n")?;
        let actual = vec![
            CheckResult::new("a", "p", Status::Failed, ""),
            CheckResult::new("b", "p", Status::Passed, ""),
        ];
        let report = compare(&expected, &actual);
        items.push(Item {
            id: "2.7.6",
            what: "разные результаты при одинаковом числе успешных",
            detected: report.mismatched.len() == 2 && report.matched == 0,
        });
        // 2.7.7. Отсутствие ложных нарушений на контрольном наборе.
        let control = "//! Контрольный файл.\n\n/// Складывает.\n///\n/// Вход: `a`, `b`.\n/// Выход: сумма.\npub fn add(a: u32, b: u32) -> u32 {\n    a + b\n}\n";
        let root = training_copy(
            &base,
            "t7",
            &[

                ("control.rs", control.as_bytes()),

                ("README.md", "# Документ\n".as_bytes()),

            ],
        )?;
        let violations = check_files(&root, &["control.rs".to_string(), "README.md".to_string()])?;
        items.push(Item {
            id: "2.7.7",
            what: "ложные нарушения на контрольном наборе",
            detected: violations.is_empty(),
        });
        Ok(())
    })();
    let _ = std::fs::remove_dir_all(&base);
    result.map(|()| items)
}

#[cfg(test)]
mod tests {
    /// Проверяет, что все учебные нарушения обнаружены инструментами.
    #[test]
    fn all_training_items_are_detected() {
        let items = super::run().unwrap();
        assert_eq!(items.len(), 7);
        for item in &items {
            assert!(item.detected, "{} {}: не обнаружено", item.id, item.what);
        }
    }
}
