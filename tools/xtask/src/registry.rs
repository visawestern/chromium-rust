//! Инвентарный реестр эталона R0 (этап v2.2.2).
//!
//! Каждому отслеживаемому файлу эталона назначается постоянный идентификатор
//! `<хранилище>@<ревизия>:<путь>` вместе с исходным модулем, категорией
//! соответствия и применимой платформой. Правило устранения дублирующего
//! учёта: путь принадлежит ближайшему объемлющему хранилищу; файлы под
//! вложенным хранилищем исключаются из учёта внешнего.
//!
//! Формат строки реестра: `<идент>\t<модуль>\t<категория>\t<платформа>\t<конфигурация>`.

use std::collections::BTreeMap;
use std::path::{Path, PathBuf};
use std::process::Command;

/// Категория соответствия файла из технического задания §3.1.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Category {
    /// Собственная реализация на Rust.
    Source,
    /// Данные.
    Data,
    /// Проверочный образец.
    Sample,
}

impl Category {
    /// Короткая запись категории для реестра.
    pub fn as_str(self) -> &'static str {
        match self {
            Category::Source => "source",
            Category::Data => "data",
            Category::Sample => "sample",
        }
    }
}

/// Применимая платформа файла.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Platform {
    /// Все платформы.
    All,
    Mac,
    Windows,
    Linux,
    Android,
    Ios,
    ChromeOs,
    Fuchsia,
}

impl Platform {
    /// Короткая запись платформы для реестра.
    pub fn as_str(self) -> &'static str {
        match self {
            Platform::All => "all",
            Platform::Mac => "mac",
            Platform::Windows => "windows",
            Platform::Linux => "linux",
            Platform::Android => "android",
            Platform::Ios => "ios",
            Platform::ChromeOs => "chromeos",
            Platform::Fuchsia => "fuchsia",
        }
    }
}

/// Постоянный идентификатор файла.
///
/// Вход: имя хранилища, ревизия, путь внутри хранилища.
/// Выход: строка `<хранилище>@<ревизия>:<путь>`.
pub fn file_id(repo: &str, revision: &str, path: &str) -> String {
    format!("{repo}@{revision}:{path}")
}

/// Категория файла по регистрируемым правилам путей.
///
/// Порядок правил важен: проверочный образец, затем данные, затем схема,
/// иначе собственная реализация. Расширение само по себе не делает файл
/// данными, кроме известных видов ресурсов из списка. Схемы описаний
/// (mojom, proto, idl) считаются данными: по ТЗ §2.4 они допускаются как
/// входные схемы генераторов. Категория `Generated` в исходном дереве не
/// назначается: это только выход собственных генераторов, и он учитывается
/// отдельным учётом производных артефактов.
pub fn categorize(path: &str) -> Category {
    if is_sample(path) {
        return Category::Sample;
    }
    if is_data(path) || is_schema(path) {
        return Category::Data;
    }
    Category::Source
}

/// Проверочный образец: страницы, ожидаемые результаты и данные проверок.
fn is_sample(path: &str) -> bool {
    path.starts_with("third_party/blink/web_tests/")
        || path.starts_with("third_party/blink/perf_tests/")
        || path.starts_with("third_party/blink/manual_tests/")
        || path.contains("/test/data/")
        || path.contains("/testdata/")
        || path.starts_with("chrome/test/data/")
        || path.starts_with("tools/clang/blink_gc_plugin/tests/")
}

/// Известные виды ресурсов-данных. Исполняемый файл нельзя объявить данными
/// по имени или расширению: этот список ограничен ресурсами изображений,
/// шрифтов, переводов и словарей, а происхождение всё равно проверяется.
fn is_data(path: &str) -> bool {
    const DATA_EXT: &[&str] = &[
        "png", "jpg", "jpeg", "gif", "webp", "avif", "ico", "icns", "svg", "ttf", "otf", "woff",
        "woff2", "xtb", "pak", "grd", "grdp", "sha1", "dic", "aff", "pfm",
    ];
    path.rsplit_once('.')
        .map(|(_, ext)| DATA_EXT.contains(&ext))
        .unwrap_or(false)
}

/// Описание формата или интерфейса, которое использует генератор.
fn is_schema(path: &str) -> bool {
    ["mojom", "proto", "idl", "typemap"]
        .iter()
        .any(|ext| path.ends_with(&format!(".{ext}")))
}

/// Исходный модуль по первому значимому каталогу пути.
///
/// Вход: путь внутри хранилища.
/// Выход: имя модуля или части проекта.
/// Зависимости: нет. Побочные эффекты: нет.
pub fn module_for(path: &str) -> String {
    let (prefix, rest) = match path.split_once('/') {
        Some(x) => x,
        None => return "root".to_string(),
    };
    let pair = format!("{prefix}/{rest}");
    let _ = pair;
    match prefix {
        "third_party" => match rest.split('/').next().unwrap_or("") {
            "blink" => "blink",
            "skia" => "skia",
            "pdfium" => "pdfium",
            "angle" => "angle",
            "dawn" => "dawn",
            "webrtc" => "webrtc",
            _ => "third_party",
        },
        other => other,
    }
    .to_string()
}

/// Применимая платформа по документированным префиксам путей.
///
/// По умолчанию все платформы: файл общего ядра не привязан к системе.
pub fn platform_for(path: &str) -> Platform {
    const RULES: &[(&str, Platform)] = &[
        ("android_webview/", Platform::Android),
        ("third_party/android", Platform::Android),
        ("third_party/arcore", Platform::Android),
        ("third_party/cardboard", Platform::Android),
        ("third_party/jni_zero", Platform::Android),
        ("third_party/kotlin", Platform::Android),
        ("ios/", Platform::Ios),
        ("ios_internal/", Platform::Ios),
        ("chromeos/", Platform::ChromeOs),
        ("ash/", Platform::ChromeOs),
        ("fuchsia_web/", Platform::Fuchsia),
        ("third_party/fuchsia", Platform::Fuchsia),
        ("third_party/win_", Platform::Windows),
        ("third_party/microsoft_", Platform::Windows),
        ("third_party/wtl", Platform::Windows),
        ("third_party/webview2", Platform::Windows),
        ("third_party/agility-sdk", Platform::Windows),
        ("third_party/apple_apsl", Platform::Mac),
        ("third_party/mac", Platform::Mac),
        ("third_party/core_foundation", Platform::Mac),
        ("third_party/swift-toolchain", Platform::Mac),
        ("third_party/wayland", Platform::Linux),
        ("third_party/xcb", Platform::Linux),
        ("third_party/x11", Platform::Linux),
        ("third_party/libx", Platform::Linux),
        ("third_party/libva", Platform::Linux),
        ("third_party/pipewire", Platform::Linux),
        ("third_party/wireplumber", Platform::Linux),
        ("third_party/weston", Platform::Linux),
        ("third_party/mutter", Platform::Linux),
        ("third_party/glib", Platform::Linux),
        ("third_party/dbus", Platform::Linux),
        ("third_party/fontconfig", Platform::Linux),
        ("third_party/libinput", Platform::Linux),
        ("third_party/libdrm", Platform::Linux),
        ("third_party/minigbm", Platform::Linux),
        ("third_party/v4l-utils", Platform::Linux),
        ("third_party/gsettings", Platform::Linux),
        ("third_party/libsecret", Platform::Linux),
        ("third_party/libei", Platform::Linux),
        ("third_party/libdisplay-info", Platform::Linux),
        ("third_party/libgudev", Platform::Linux),
        ("third_party/libbrlapi", Platform::Linux),
        ("third_party/speech-dispatcher", Platform::Linux),
    ];
    for (prefix, platform) in RULES {
        if path.starts_with(prefix) {
            return *platform;
        }
    }
    Platform::All
}

/// Одна строка реестра.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Entry {
    pub id: String,
    pub module: String,
    pub category: Category,
    pub platform: Platform,
    pub config: String,
}

impl Entry {
    /// Собирает строку реестра из идентификатора и правил.
    ///
    /// Вход: идентификатор и путь внутри хранилища.
    /// Выход: строка реестра.
    /// Зависимости: [`module_for`], [`categorize`], [`platform_for`].
    pub fn build(id: String, path: &str) -> Self {
        Entry {
            id,
            module: module_for(path),
            category: categorize(path),
            platform: platform_for(path),
            // Конфигурации сборки назначаются после графа зависимостей (пункт 2.4),
            // до этого честная отметка «ещё не назначено» вместо выдуманной.
            config: "pending-2.4".to_string(),
        }
    }

    /// Записывает строку реестра.
    pub fn to_line(&self) -> String {
        format!(
            "{}\t{}\t{}\t{}\t{}",
            self.id,
            self.module,
            self.category.as_str(),
            self.platform.as_str(),
            self.config
        )
    }
}

/// Находит все хранилища в пространстве эталона обходом каталогов.
///
/// Хранилищем считается каталог, содержащий `.git` (каталог или файл).
/// Вход: `root` — корень пространства эталона.
/// Выход: корни хранилищ, включая вложенные.
/// Ошибки: каталог не читается.
/// Побочные эффекты: читает дерево.
pub fn find_repo_roots(root: &Path) -> Result<Vec<PathBuf>, String> {
    let mut roots = Vec::new();
    let mut stack = vec![root.to_path_buf()];
    while let Some(dir) = stack.pop() {
        let entries = std::fs::read_dir(&dir)
            .map_err(|e| format!("не читается {}: {e}", dir.display()))?;
        let mut has_git = false;
        for entry in entries {
            let entry = entry.map_err(|e| e.to_string())?;
            let file_name = entry.file_name();
            if file_name == ".git" {
                has_git = true;
            } else if entry.file_type().map_err(|e| e.to_string())?.is_dir() {
                stack.push(entry.path());
            }
        }
        if has_git {
            roots.push(dir);
        }
    }
    roots.sort();
    Ok(roots)
}

/// Читает ревизию хранилища.
///
/// Вход: корень хранилища.
/// Выход: полный идентификатор закреплённой ревизии HEAD.
/// Ошибки: git не запустился либо хранилище без ревизии.
pub fn revision_of(root: &Path) -> Result<String, String> {
    let out = Command::new("git")
        .args(["rev-parse", "HEAD"])
        .current_dir(root)
        .output()
        .map_err(|e| format!("не удалось запустить git: {e}"))?;
    if !out.status.success() {
        return Err(format!(
            "{}: ревизия не получена ({})",
            root.display(),
            String::from_utf8_lossy(&out.stderr).trim()
        ));
    }
    Ok(String::from_utf8_lossy(&out.stdout).trim().to_string())
}

/// Перечисляет отслеживаемые файлы хранилища.
///
/// Вход: корень хранилища.
/// Выход: пути отслеживаемых файлов без записей подмодулей.
/// Ошибки: git не запустился.
/// Побочные эффекты: читает индекс хранилища.
pub fn tracked_files(root: &Path) -> Result<Vec<String>, String> {
    let out = Command::new("git")
        .args(["ls-files", "-z", "--stage"])
        .current_dir(root)
        .output()
        .map_err(|e| format!("не удалось запустить git: {e}"))?;
    if !out.status.success() {
        return Err(format!(
            "{}: список файлов не получен ({})",
            root.display(),
            String::from_utf8_lossy(&out.stderr).trim()
        ));
    }
    let text = String::from_utf8_lossy(&out.stdout);
    let mut files = Vec::new();
    for record in text.split('\0') {
        if record.is_empty() {
            continue;
        }
        // Запись: `<режим> <объект> <этап>\t<путь>`.
        let (meta, path) = record.split_once('\t').ok_or("неверная запись ls-files")?;
        if meta.starts_with("160000") {
            continue; // подмодуль, не файл
        }
        files.push(path.to_string());
    }
    Ok(files)
}

/// Путь `path` лежит глубже каталога `dir`.
fn starts_with_component(path: &Path, dir: &Path) -> bool {
    path.starts_with(dir)
}

/// Строит реестр пространства эталона.
///
/// Вход: `root` — корень пространства эталона.
/// Выход: строки реестра по всем хранилищам и сводка `<имя хранилища> -> число файлов>`.
/// Ошибки: хранилище не читается, ревизия или список файлов не получены.
/// Зависимости: [`find_repo_roots`], [`revision_of`], [`tracked_files`], [`Entry::build`].
/// Побочные эффекты: запускает git в каждом хранилище.
pub fn build_registry(root: &Path) -> Result<(Vec<Entry>, BTreeMap<String, usize>), String> {
    let roots = find_repo_roots(root)?;
    let mut entries = Vec::new();
    let mut per_repo = BTreeMap::new();
    // От самого вложенного к внешнему: путь принадлежит ближайшему хранилищу.
    let mut sorted = roots.clone();
    sorted.sort_by_key(|p| std::cmp::Reverse(p.components().count()));
    for repo_root in &roots {
        let name = repo_root
            .strip_prefix(root)
            .map_err(|e| e.to_string())?
            .to_string_lossy()
            .to_string();
        let name = if name.is_empty() { "src".to_string() } else { name };
        let revision = revision_of(repo_root)?;
        let files = tracked_files(repo_root)?;
        let mut kept = 0;
        for file in files {
            let abs = repo_root.join(&file);
            // Правило устранения дублирования: не учитывать файл, если он лежит
            // внутри другого, более вложенного хранилища.
            let nested = sorted.iter().any(|other| {
                other != repo_root
                    && other.components().count() > repo_root.components().count()
                    && starts_with_component(&abs, other)
            });
            if nested {
                continue;
            }
            entries.push(Entry::build(file_id(&name, &revision, &file), &file));
            kept += 1;
        }
        per_repo.insert(name, kept);
    }
    entries.sort_by(|a, b| a.id.cmp(&b.id));
    Ok((entries, per_repo))
}

/// Сверяет реестр хранилища с независимым обходом его рабочего дерева.
///
/// Вход: `repo_root`; `tracked` — отслеживаемые пути из git;
/// `nested_roots` — корни всех хранилищ (пути внутри вложенных принадлежат им
/// по правилу устранения дублирования и лишними не считаются).
/// Выход: отсутствующие на диске и лишние на диске (кроме служебных `.DS_Store`).
/// Ошибки: каталог не читается.
/// Зависимости: [`walk_files`], [`diff_paths`]. Побочные эффекты: читает дерево.
pub fn cross_check(
    repo_root: &Path,
    tracked: &[String],
    nested_roots: &[PathBuf],
) -> Result<(Vec<String>, Vec<String>), String> {
    let mut on_disk = Vec::new();
    walk_files(repo_root, &mut on_disk)?;
    let disk: std::collections::BTreeSet<String> = on_disk
        .into_iter()
        .filter_map(|p| p.strip_prefix(repo_root).ok().map(|r| r.to_string_lossy().to_string()))
        .collect();
    let tracked_set: std::collections::BTreeSet<String> = tracked.iter().cloned().collect();
    let nested: Vec<String> = nested_roots
        .iter()
        .filter(|n| n.as_path() != repo_root)
        .filter_map(|n| n.strip_prefix(repo_root).ok())
        .map(|r| format!("{}/", r.to_string_lossy()))
        .filter(|r| r != "./")
        .collect();
    Ok(diff_paths(&tracked_set, &disk, &nested))
}

/// Чистое сравнение множеств путей.
///
/// Вход: `tracked` — отслеживаемые; `disk` — найденные на диске;
/// `nested_prefixes` — префиксы путей вложенных хранилищ (с косой чертой в конце).
/// Выход: отсутствующие (в tracked, нет на диске) и лишние (на диске, нет в tracked,
/// не под вложенным хранилищем, не `.DS_Store`).
/// Зависимости: нет. Побочные эффекты: нет.
pub fn diff_paths(
    tracked: &std::collections::BTreeSet<String>,
    disk: &std::collections::BTreeSet<String>,
    nested_prefixes: &[String],
) -> (Vec<String>, Vec<String>) {
    let missing = tracked.difference(disk).cloned().collect();
    let extra = disk
        .difference(tracked)
        .filter(|p| !p.ends_with(".DS_Store"))
        .filter(|p| !nested_prefixes.iter().any(|pre| p.starts_with(pre)))
        .cloned()
        .collect();
    (missing, extra)
}

/// Обходит рабочее дерево и собирает пути обычных файлов и ссылок.
///
/// Вход: `dir` и `out`; служебные каталоги `.git` пропускаются.
/// Ошибки: каталог не читается.
/// Побочные эффекты: читает дерево.
fn walk_files(dir: &Path, out: &mut Vec<PathBuf>) -> Result<(), String> {
    let entries =
        std::fs::read_dir(dir).map_err(|e| format!("не читается {}: {e}", dir.display()))?;
    for entry in entries {
        let entry = entry.map_err(|e| e.to_string())?;
        let name = entry.file_name();
        if name == ".git" {
            continue;
        }
        let path = entry.path();
        let kind = entry.file_type().map_err(|e| e.to_string())?;
        if kind.is_dir() {
            walk_files(&path, out)?;
        } else if kind.is_file() || kind.is_symlink() {
            out.push(path);
        }
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::{
        categorize, file_id, module_for, platform_for, Category, Platform,
    };

    /// Проверяет вид постоянного идентификатора файла.
    #[test]
    fn id_format() {
        assert_eq!(
            file_id("src", "abc123", "base/strings/split.cc"),
            "src@abc123:base/strings/split.cc"
        );
    }

    /// Проверяет отнесение образцов проверок.
    #[test]
    fn sample_rules() {
        assert_eq!(
            categorize("third_party/blink/web_tests/fast/dom/a.html"),
            Category::Sample
        );
        assert_eq!(categorize("chrome/test/data/navigation/x.html"), Category::Sample);
        assert_eq!(categorize("net/testdata/gost/cert.pem"), Category::Sample);
    }

    /// Проверяет отнесение данных.
    #[test]
    fn data_rules() {
        assert_eq!(categorize("ui/resources/logo.png"), Category::Data);
        assert_eq!(categorize("third_party/blink/x.woff2"), Category::Data);
        assert_eq!(categorize("chrome/app/strings/uk.xtb"), Category::Data);
    }

    /// Проверяет отнесение схем описаний к данным.
    #[test]
    fn schema_rules() {
        assert_eq!(categorize("content/common/page_state.mojom"), Category::Data);
        assert_eq!(categorize("net/base/x.proto"), Category::Data);
        assert_eq!(categorize("third_party/blink/public/web/x.idl"), Category::Data);
    }

    /// Проверяет отнесение обычного исходника.
    #[test]
    fn source_by_default() {
        assert_eq!(categorize("base/strings/split.cc"), Category::Source);
        assert_eq!(categorize("v8/src/execution/isolate.cc"), Category::Source);
        assert_eq!(categorize("tools/unknown.bin"), Category::Source);
    }

    /// Проверяет назначение модуля по первому каталогу.
    #[test]
    fn module_rules() {
        assert_eq!(module_for("base/x/y.cc"), "base");
        assert_eq!(module_for("third_party/blink/renderer/core/dom/node.cc"), "blink");
        assert_eq!(module_for("third_party/skia/src/core/x.cpp"), "skia");
        assert_eq!(module_for("v8/src/heap/a.cc"), "v8");
        assert_eq!(module_for("components/policy/x.cc"), "components");
        assert_eq!(module_for("chrome/browser/x.cc"), "chrome");
        assert_eq!(module_for("some_new_dir/x.cc"), "some_new_dir");
    }

    /// Проверяет исключение путей вложенных хранилищ из сверки.
    #[test]
    fn diff_paths_respects_nested_repos() {
        use super::diff_paths;
        use std::collections::BTreeSet;
        let tracked: BTreeSet<String> =
            ["a.cc", "sub/x.cc"].iter().map(|s| s.to_string()).collect();
        let disk: BTreeSet<String> = ["a.cc", "sub/x.cc", "sub/deep/y.cc", "other.cc", "sub2/z"]
            .iter()
            .map(|s| s.to_string())
            .collect();
        let (missing, extra) = diff_paths(&tracked, &disk, &["sub/".to_string()]);
        assert!(missing.is_empty());
        assert_eq!(extra, vec!["other.cc".to_string(), "sub2/z".to_string()]);
    }

    /// Проверяет правила платформ по путям.
    #[test]
    fn platform_rules() {
        assert_eq!(platform_for("base/x.cc"), Platform::All);
        assert_eq!(platform_for("third_party/win_virtual_display/x.cc"), Platform::Windows);
        assert_eq!(platform_for("ios/chrome/x.mm"), Platform::Ios);
        assert_eq!(platform_for("android_webview/x.java"), Platform::Android);
        assert_eq!(platform_for("third_party/wayland/x.cc"), Platform::Linux);
        assert_eq!(platform_for("chromeos/ash/x.cc"), Platform::ChromeOs);
        assert_eq!(platform_for("third_party/fuchsia-sdk/x.cc"), Platform::Fuchsia);
        assert_eq!(platform_for("third_party/mac_alias/x.cc"), Platform::Mac);
    }
}
