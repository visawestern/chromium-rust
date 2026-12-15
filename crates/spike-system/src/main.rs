//! Исполняемый спайк B: само-проверка процессов и канала без аргументов,
//! режим дочернего процесса — по флагу `--spike-child`.

use spike_system::{run_child, ChildProcess, CHILD_ARG};
use std::os::unix::process::ExitStatusExt;

/// Проверяет обмен с дочерним процессом и возвращает текст ошибки.
///
/// Вход: `child` — запущенный процесс; `payload`.
/// Выход: ответ дочернего процесса.
/// Зависимости: нет. Побочные эффекты: запись и чтение канала.
fn echo(child: &mut ChildProcess, payload: &[u8]) -> Result<Vec<u8>, String> {
    child
        .channel()
        .send(payload)
        .map_err(|e| format!("send: {e}"))?;
    child.channel().recv().map_err(|e| format!("recv: {e}"))
}

/// Последовательность самопроверок спайка B.
///
/// Вход: нет.
/// Выход: код завершения: 0 при всех PASS, 1 иначе.
/// Зависимости: [`ChildProcess`]. Побочные эффекты: дочерние процессы, вывод.
fn self_check() -> i32 {
    let mut failures = 0;
    /// Печатает итог проверки и увеличивает счётчик неудач.
    ///
    /// Вход: `name`; `ok` — результат; `failures` — счётчик неудач.
    /// Выход: нет. Зависимости: нет. Побочные эффекты: вывод, счётчик.
    fn check(name: &str, ok: bool, failures: &mut i32) {
        if ok {
            println!("PASS {name}");
        } else {
            eprintln!("FAIL {name}");
            *failures += 1;
        }
    }
    match ChildProcess::spawn_self() {
        Ok(mut child) => {
            let echoed = echo(&mut child, b"ping");
            check("echo", echoed.as_deref() == Ok(&b"pong:ping"[..]), &mut failures);
            let _ = child.channel().send(b"crash");
            let status = child.wait();
            let crashed = matches!(status, Ok(s) if s.signal() == Some(6));
            check("child-abort-observed", crashed, &mut failures);
        }
        Err(e) => {
            eprintln!("FAIL spawn: {e}");
            return 1;
        }
    }
    match ChildProcess::spawn_self() {
        Ok(mut child) => {
            let echoed = echo(&mut child, b"again");
            check("restart-after-crash", echoed.as_deref() == Ok(&b"pong:again"[..]), &mut failures);
            let killed = child.kill_and_wait();
            check("kill-and-wait", killed.is_ok(), &mut failures);
        }
        Err(e) => {
            eprintln!("FAIL respawn: {e}");
            failures += 1;
        }
    }
    match ChildProcess::spawn_sandboxed(
        &std::env::current_exe().expect("current exe"),
    ) {
        Ok(mut child) => {
            let echoed = echo(&mut child, b"sandboxed");
            check("sandbox-echo", echoed.as_deref() == Ok(&b"pong:sandboxed"[..]), &mut failures);
            let probed = echo(&mut child, b"probe");
            check("sandbox-probe-denied", probed.as_deref() == Ok(&b"probe:denied"[..]), &mut failures);
            let _ = child.kill_and_wait();
        }
        Err(e) => {
            eprintln!("FAIL sandbox spawn: {e}");
            failures += 1;
        }
    }
    let mut cycles_ok = true;
    for _ in 0..30 {
        match ChildProcess::spawn_self() {
            Ok(mut child) => {
                if echo(&mut child, b"x").is_err() || child.kill_and_wait().is_err() {
                    cycles_ok = false;
                    break;
                }
            }
            Err(_) => {
                cycles_ok = false;
                break;
            }
        }
    }
    check("cycles-30", cycles_ok, &mut failures);
    if failures == 0 { 0 } else { 1 }
}

/// Точка входа: режим дочернего процесса или самопроверка.
///
/// Вход: аргументы командной строки.
/// Выход: код завершения самопроверки; в дочернем режиме — никогда не возвращается.
/// Зависимости: [`run_child`], [`self_check`]. Побочные эффекты: вывод, процессы.
fn main() {
    if std::env::args().any(|a| a == CHILD_ARG) {
        run_child();
    }
    std::process::exit(self_check());
}
