//! Порт `v8/src/base/logging.h` и `logging.cc` эталона R0 (подмножество).
//!
//! Форматы сообщений и ветвления режимов повторяют оригинал; немедленный
//! крэш ImmediateCrash представляется SIGTRAP через libc::raise.

use std::sync::atomic::{AtomicBool, AtomicU8, Ordering};
use std::sync::Mutex;
use std::sync::OnceLock;

/// Режим завершения при фатальных ошибках (AbortMode из abort-mode.h).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[repr(u8)]
pub enum AbortMode {
    /// Успешный выход и игнорирование падений DCHECK.
    ExitWithSuccessAndIgnoreDcheckFailures = 0,
    /// Неуспешный выход и игнорирование падений DCHECK.
    ExitWithFailureAndIgnoreDcheckFailures = 1,
    /// Выход только для ошибок без последствий для безопасности.
    ExitIfNoSecurityImpact = 2,
    /// Немедленный крэш трапом.
    ImmediateCrash = 3,
    /// Обычный abort.
    Default = 4,
}

static ABORT_MODE: AtomicU8 = AtomicU8::new(AbortMode::Default as u8);

/// Устанавливает глобальный режим завершения.
///
/// Вход: `mode`.
/// Выход: нет.
/// Зависимости: нет. Побочные эффекты: глобальное состояние режима.
pub fn set_abort_mode(mode: AbortMode) {
    ABORT_MODE.store(mode as u8, Ordering::Relaxed);
}

/// Текущий режим завершения.
///
/// Вход: нет.
/// Выход: режим.
/// Зависимости: нет. Побочные эффекты: нет.
pub fn abort_mode() -> AbortMode {
    match ABORT_MODE.load(Ordering::Relaxed) {
        0 => AbortMode::ExitWithSuccessAndIgnoreDcheckFailures,
        1 => AbortMode::ExitWithFailureAndIgnoreDcheckFailures,
        2 => AbortMode::ExitIfNoSecurityImpact,
        3 => AbortMode::ImmediateCrash,
        _ => AbortMode::Default,
    }
}

/// Контролируемые аварийные завершения считаются безвредными.
pub fn controlled_crashes_are_harmless() -> bool {
    matches!(
        abort_mode(),
        AbortMode::ExitWithSuccessAndIgnoreDcheckFailures
            | AbortMode::ExitWithFailureAndIgnoreDcheckFailures
    )
}

/// Падения DCHECK игнорируются (не завершают процесс).
pub fn dcheck_failures_are_ignored() -> bool {
    controlled_crashes_are_harmless()
}

/// Фатальные ошибки без последствий для безопасности завершаются выходом.
pub fn fatal_no_security_should_exit() -> bool {
    abort_mode() == AbortMode::ExitIfNoSecurityImpact
}

type Handler = fn(&str, u32, &str);

static FATAL_HOOK: OnceLock<Mutex<Option<Handler>>> = OnceLock::new();
static DCHECK_HOOK: OnceLock<Mutex<Option<Handler>>> = OnceLock::new();
type StackHook = fn();
static STACK_HOOK: OnceLock<Mutex<Option<StackHook>>> = OnceLock::new();

/// Ячейка fatal-хука.
///
/// Вход: нет.
/// Выход: ссылка на мьютекс ячейки.
/// Зависимости: нет. Побочные эффекты: нет.
fn fatal_hook_cell() -> &'static Mutex<Option<Handler>> {
    FATAL_HOOK.get_or_init(|| Mutex::new(None))
}

/// Ячейка dcheck-хука.
///
/// Вход: нет.
/// Выход: ссылка на мьютекс ячейки.
/// Зависимости: нет. Побочные эффекты: нет.
fn dcheck_hook_cell() -> &'static Mutex<Option<Handler>> {
    DCHECK_HOOK.get_or_init(|| Mutex::new(None))
}

/// Устанавливает перехватчик фатальных ошибок (SetFatalFunction).
///
/// Вход: `hook` — вызываемый перед печатью и завершением.
/// Выход: нет.
/// Зависимости: нет. Побочные эффекты: глобальное состояние.
pub fn set_fatal_function(hook: Option<Handler>) {
    *fatal_hook_cell().lock().unwrap() = hook;
}

/// Устанавливает перехватчик DCHECK (SetDcheckFunction); None — умолчание.
pub fn set_dcheck_function(hook: Option<Handler>) {
    *dcheck_hook_cell().lock().unwrap() = hook;
}

/// Устанавливает печать трассировки стека (SetPrintStackTrace).
pub fn set_print_stack_trace(hook: Option<fn()>) {
    *STACK_HOOK.get_or_init(|| Mutex::new(None)).lock().unwrap() = hook;
}

/// Печатает трассировку, если установлен хук.
///
/// Вход: нет.
/// Выход: нет.
/// Зависимости: нет. Побочные эффекты: вызов хука.
pub fn print_stack_trace_if_available() {
    let hook = *STACK_HOOK.get_or_init(|| Mutex::new(None)).lock().unwrap();
    if let Some(f) = hook {
        f();
    }
}

/// Завершает процесс по режиму: трап, выход или abort.
///
/// Вход: нет.
/// Выход: никогда не возвращается.
/// Зависимости: нет. Побочные эффекты: завершение процесса.
fn terminate() -> ! {
    use std::io::Write;
    let _ = std::io::stderr().flush();
    if abort_mode() == AbortMode::ImmediateCrash {
        // SAFETY: raise с корректным номером сигнала — процесс завершается сигналом.
        unsafe { libc::raise(libc::SIGTRAP) };
    }
    // SAFETY: abort библиотеки libc всегда доступен и не возвращает управление.
    unsafe { libc::abort() }
}

/// Фатальная ошибка с местом и сообщением (V8_Fatal, уровень логирования 2).
///
/// Вход: `file`; `line`; `message`.
/// Выход: никогда не возвращается.
/// Зависимости: нет. Побочные эффекты: печать в stderr, завершение процесса.
pub fn fatal(file: &str, line: u32, message: &str) -> ! {
    let hook = *fatal_hook_cell().lock().unwrap();
    if let Some(f) = hook {
        f(file, line, message);
    }
    if controlled_crashes_are_harmless() {
        eprint!("\n\n#\n# Safely terminating process due to error in {file}, line {line}\n# ");
        eprint!("The following harmless error was encountered: ");
    } else {
        eprint!("\n\n#\n# Fatal error in {file}, line {line}\n# ");
    }
    eprintln!("{message}");
    print_stack_trace_if_available();
    terminate();
}

/// Обработчик DCHECK по умолчанию: фатальная ошибка с текстом оригинала.
///
/// Вход: `file`; `line`; `message`.
/// Выход: никогда не возвращается.
/// Зависимости: [`fatal`]. Побочные эффекты: печать, завершение.
fn default_dcheck_handler(file: &str, line: u32, message: &str) -> ! {
    fatal(file, line, &format!("Debug check failed: {message}."))
}

/// Проверка в отладочном режиме (V8_Dcheck): игнорируемая или фатальная.
///
/// Вход: `file`; `line`; `message`.
/// Выход: возврат только при игнорируемых падениях или пользовательском хуке.
/// Зависимости: нет. Побочные эффекты: печать, возможное завершение.
pub fn dcheck(file: &str, line: u32, message: &str) {
    if dcheck_failures_are_ignored() {
        eprintln!("# Ignoring debug check failure in {file}, line {line}: {message}");
        return;
    }
    let hook = *dcheck_hook_cell().lock().unwrap();
    match hook {
        Some(f) => f(file, line, message),
        None => default_dcheck_handler(file, line, message),
    }
}

/// Тип исчерпания памяти (OOMType из logging.h).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum OomType {
    /// Куча JavaScript.
    JavaScript,
    /// Весь процесс.
    Process,
}

/// Фатальное исчерпание памяти (FatalOOM).
///
/// Вход: `ty`; `message`.
/// Выход: никогда не возвращается.
/// Зависимости: нет. Побочные эффекты: печать, завершение.
pub fn fatal_oom(ty: OomType, message: &str) -> ! {
    let type_str = if ty == OomType::Process { "process" } else { "JavaScript" };
    eprint!("\n\n#\n# Fatal {type_str} out of memory: {message}\n#");
    print_stack_trace_if_available();
    if fatal_no_security_should_exit() {
        std::process::exit(-1);
    }
    terminate();
}

/// Фатальная ошибка без последствий для безопасности (FatalNoSecurityImpact).
///
/// Вход: `message`.
/// Выход: никогда не возвращается.
/// Зависимости: нет. Побочные эффекты: печать, завершение.
pub fn fatal_no_security_impact(message: &str) -> ! {
    eprint!("\n\n#\n# Fatal error with no security impact:\n# {message}\n#\n");
    print_stack_trace_if_available();
    if fatal_no_security_should_exit() {
        std::process::exit(-1);
    }
    terminate();
}

/// Сообщение UNIMPLEMENTED из эталона.
pub const K_UNIMPLEMENTED_CODE_MESSAGE: &str = "unimplemented code";
/// Сообщение UNREACHABLE из эталона.
pub const K_UNREACHABLE_CODE_MESSAGE: &str = "unreachable code";

/// Включены ли DCHECK в этой сборке (соответствует DEBUG у эталона).
pub const DCHECK_ENABLED: bool = cfg!(debug_assertions);

static DFLAG: AtomicBool = AtomicBool::new(DCHECK_ENABLED);

/// Текущее состояние включения DCHECK (может переопределяться для тестов).
pub fn dcheck_enabled() -> bool {
    DFLAG.load(Ordering::Relaxed)
}

/// Переопределяет включённость DCHECK (для тестов режимов).
pub fn set_dcheck_enabled(on: bool) {
    DFLAG.store(on, Ordering::Relaxed);
}

/// Проверяет условие CHECK: при ложном — фатальная ошибка с сообщением.
///
/// Вход: `cond` — результат условия; `message` — текст для фатальной ошибки;
/// `file`; `line`.
/// Выход: нет при успехе.
/// Зависимости: [`fatal`]. Побочные эффекты: при ложном условии — завершение.
pub fn check_with_msg(cond: bool, message: &str, file: &str, line: u32) {
    if !cond {
        fatal(file, line, &format!("Check failed: {message}."));
    }
}

/// Макрос CHECK в стиле эталона.
///
/// Вход: условие выражением.
/// Выход: нет при успехе.
/// Зависимости: [`check_with_msg`]. Побочные эффекты: завершение при ложном условии.
#[macro_export]
macro_rules! v8_check {
    ($cond:expr) => {
        $crate::base::logging::check_with_msg($cond, stringify!($cond), file!(), line!())
    };
}

/// Макрос CHECK с сообщением.
///
/// Вход: условие; сообщение.
/// Выход: нет при успехе.
/// Зависимости: [`check_with_msg`]. Побочные эффекты: завершение при ложном условии.
#[macro_export]
macro_rules! v8_check_msg {
    ($cond:expr, $msg:expr) => {
        $crate::base::logging::check_with_msg($cond, $msg, file!(), line!())
    };
}

/// Макрос DCHECK: активен при включённых отладочных проверках.
///
/// Вход: условие выражением.
/// Выход: нет.
/// Зависимости: [`dcheck`]. Побочные эффекты: завершение при ложном условии в отладке.
#[macro_export]
macro_rules! v8_dcheck {
    ($cond:expr) => {
        if $crate::base::logging::dcheck_enabled() && !($cond) {
            $crate::base::logging::dcheck(
                file!(),
                line!(),
                &format!("Debug check failed: {}.", stringify!($cond)),
            );
        }
    };
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::sync::atomic::{AtomicBool, Ordering};

    static DCHECK_RECORDED: AtomicBool = AtomicBool::new(false);

    /// Записывает факт вызова перехватчика DCHECK для проверки.
    fn recording_hook(_file: &str, _line: u32, _message: &str) {
        DCHECK_RECORDED.store(true, Ordering::Relaxed);
    }

    /// Проверяет пути CHECK/DCHECK без аварийного завершения процесса:
    /// успешные проверки, хук DCHECK и игнорирующий режим.
    #[test]
    fn checks_and_dcheck_modes() {
        crate::v8_check!(true);
        crate::v8_check_msg!(1 + 1 == 2, "математика");
        crate::v8_dcheck!(true);
        set_dcheck_function(Some(recording_hook));
        dcheck("f", 1, "сообщение");
        assert!(DCHECK_RECORDED.load(Ordering::Relaxed));
        set_dcheck_function(None);
        set_abort_mode(AbortMode::ExitWithSuccessAndIgnoreDcheckFailures);
        assert!(controlled_crashes_are_harmless());
        assert!(dcheck_failures_are_ignored());
        dcheck("f", 2, "игнорируется");
        set_abort_mode(AbortMode::Default);
        assert!(!controlled_crashes_are_harmless());
    }
}
