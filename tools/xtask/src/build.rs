//! Минимальный инструмент строительства проекта и проверка чистой повторной сборки.
//!
//! Сборка выполняется штатным `cargo build`. Чистая повторная сборка:
//! `cargo clean`, две сборки подряд с нуля, отпечатки исполняемых файлов
//! сравниваются между собой (детерминированность).
//!
//! Сравнение выполняется на выпускной сборке (`--release`): проверено, что
//! отладочная сборка не совпадает побитово между двумя прогонами из-за
//! служебных данных отладки, а выпускная совпадает. Побитовая воспроизводимость
//! отладочных файлов отдельным требованием не является.

use std::collections::BTreeMap;
use std::path::{Path, PathBuf};
use std::process::Command;

use crate::hash::sha256_hex;

/// Собирает всё рабочее пространство проекта.
///
/// Вход: `root` — корень проекта.
/// Ошибки: `cargo` не запустился либо сборка завершилась неуспешно.
/// Зависимости: `cargo`. Побочные эффекты: пишет каталог сборки.
pub fn build(root: &Path) -> Result<(), String> {
    let status = Command::new("cargo")
        .args(["build", "--workspace"])
        .current_dir(root)
        .status()
        .map_err(|e| format!("не удалось запустить cargo: {e}"))?;
    if !status.success() {
        return Err(format!("сборка завершилась с кодом {status}"));
    }
    Ok(())
}

/// Собирает выпускную версию проекта с нуля и возвращает отпечатки исполняемых файлов.
///
/// Вход: `root` — корень проекта.
/// Выход: карта `<имя файла> -> sha256>`.
/// Ошибки: очистка или сборка неуспешны.
/// Зависимости: `cargo`, [`hash_files`]. Побочные эффекты: удаляет каталог сборки.
pub fn clean_build(root: &Path) -> Result<BTreeMap<String, String>, String> {
    let status = Command::new("cargo")
        .arg("clean")
        .current_dir(root)
        .status()
        .map_err(|e| format!("не удалось запустить cargo clean: {e}"))?;
    if !status.success() {
        return Err(format!("cargo clean завершился с кодом {status}"));
    }
    let status = Command::new("cargo")
        .args(["build", "--release", "--workspace"])
        .current_dir(root)
        .status()
        .map_err(|e| format!("не удалось запустить cargo: {e}"))?;
    if !status.success() {
        return Err(format!("сборка завершилась с кодом {status}"));
    }
    let binaries = workspace_binaries(root)?;
    hash_files(&binaries)
}

/// Считает отпечатки перечисленных файлов.
///
/// Вход: `paths` — файлы.
/// Выход: карта `<путь -> sha256>`.
/// Ошибки: файл не читается.
/// Зависимости: [`sha256_hex`]. Побочные эффекты: читает файлы.
pub fn hash_files(paths: &[PathBuf]) -> Result<BTreeMap<String, String>, String> {
    let mut map = BTreeMap::new();
    for p in paths {
        let data = std::fs::read(p).map_err(|e| format!("не читается {}: {e}", p.display()))?;
        map.insert(p.display().to_string(), sha256_hex(&data));
    }
    Ok(map)
}

/// Сравнивает две карты отпечатков сборок.
///
/// Вход: `first`, `second` — отпечатки двух чистых сборок.
/// Выход: `Ok(())`, если набор файлов и их отпечатки совпадают; иначе перечень расхождений.
/// Ошибки: ни одного исполняемого файла не найдено, состав различается или
/// отпечаток файла не совпал.
/// Зависимости: [`BTreeMap`]. Побочные эффекты: нет.
pub fn compare_rebuilds(
    first: &BTreeMap<String, String>,
    second: &BTreeMap<String, String>,
) -> Result<(), Vec<String>> {
    if first.is_empty() {
        return Err(vec!["ни одного исполняемого файла не найдено".to_string()]);
    }
    let mut diffs = Vec::new();
    for (name, hash) in first {
        match second.get(name) {
            None => diffs.push(format!("{name}: нет во второй сборке")),
            Some(h2) if h2 != hash => diffs.push(format!("{name}: отпечатки различаются")),
            Some(_) => {}
        }
    }
    for name in second.keys() {
        if !first.contains_key(name) {
            diffs.push(format!("{name}: нет в первой сборке"));
        }
    }
    if diffs.is_empty() { Ok(()) } else { Err(diffs) }
}

/// Находит исполняемые файлы рабочего пространства в выпускном каталоге сборки.
///
/// Вход: `root` — корень проекта; каталог сборки `target/release`.
/// Выход: пути к исполняемым файлам без расширения.
/// Ошибки: каталог сборки не читается.
/// Побочные эффекты: читает каталог.
fn workspace_binaries(root: &Path) -> Result<Vec<PathBuf>, String> {
    let dir = root.join("target").join("release");
    let entries = std::fs::read_dir(&dir)
        .map_err(|e| format!("не читается {}: {e}", dir.display()))?;
    let mut out = Vec::new();
    for e in entries {
        let path = e.map_err(|e| e.to_string())?.path();
        if path.is_file() && path.extension().is_none() {
            out.push(path);
        }
    }
    out.sort();
    Ok(out)
}

#[cfg(test)]
mod tests {
    use super::compare_rebuilds;
    use std::collections::BTreeMap;

    /// Собирает карту отпечатков из пар «имя, значение» для проверок.
    fn map(pairs: &[(&str, &str)]) -> BTreeMap<String, String> {
        pairs.iter().map(|(k, v)| (k.to_string(), v.to_string())).collect()
    }

    /// Проверяет, что одинаковые карты отпечатков проходят.
    #[test]
    fn equal_maps_pass() {
        let m = map(&[("a", "1"), ("b", "2")]);
        assert_eq!(compare_rebuilds(&m, &m.clone()), Ok(()));
    }

    /// Проверяет, что пустая сборка отвергается.
    #[test]
    fn empty_is_rejected() {
        let empty = BTreeMap::new();
        assert!(compare_rebuilds(&empty, &empty).is_err());
    }

    /// Проверяет, что разный отпечаток файла попадает в расхождения.
    #[test]
    fn differing_hash_is_reported() {
        let a = map(&[("a", "1")]);
        let b = map(&[("a", "2")]);
        let diffs = compare_rebuilds(&a, &b).unwrap_err();
        assert_eq!(diffs.len(), 1);
        assert!(diffs[0].contains("отпечатки различаются"));
    }

    /// Проверяет, что файл, отсутствующий во второй сборке, попадает в расхождения.
    #[test]
    fn missing_files_are_reported() {
        let a = map(&[("a", "1"), ("b", "2")]);
        let b = map(&[("a", "1")]);
        let diffs = compare_rebuilds(&a, &b).unwrap_err();
        assert_eq!(diffs.len(), 1);
        assert!(diffs[0].contains("нет во второй"));
    }
}
