//! Интеграционные проверки спайка B против настоящего дочернего процесса.

use spike_system::{ChannelError, ChildProcess};
use std::os::unix::process::ExitStatusExt;
use std::path::PathBuf;

/// Путь к бинарнику спайка, собранному cargo для интеграционных тестов.
///
/// Вход: нет.
/// Выход: путь исполняемого файла спайка.
/// Зависимости: нет. Побочные эффекты: нет.
fn spike_binary() -> PathBuf {
    PathBuf::from(env!("CARGO_BIN_EXE_spike-system"))
}

/// Проверяет запуск, эхо, обрыв канала, аварию потомка и 30 циклов
/// (пункты 3.2.8–3.2.13).
#[test]
fn child_lifecycle_and_channel() {
    let mut child = ChildProcess::spawn(&spike_binary()).expect("spawn");
    child.channel().send(b"hello").expect("send");
    let reply = child.channel().recv().expect("recv");
    assert_eq!(reply, b"pong:hello");

    // Авария дочернего процесса по запросу; хозяин жив и работает дальше.
    child.channel().send(b"crash").expect("send crash");
    let status = child.wait().expect("wait crashed");
    assert_eq!(status.signal(), Some(6));

    let mut again = ChildProcess::spawn(&spike_binary()).expect("respawn");
    again.channel().send(b"again").expect("send again");
    assert_eq!(again.channel().recv().expect("recv again"), b"pong:again");

    // Обрыв канала: завершение потомка, чтение даёт Broken, не панику.
    again.kill_and_wait().expect("kill");
    match again.channel().recv() {
        Err(ChannelError::Broken) => {}
        other => panic!("ожидался Broken, получено: {other:?}"),
    }

    // Песочница: эхо работает, чтение запрещённого файла закрыто профилем,
    // а без профиля проба проходит (3.2.9).
    let mut sandboxed = ChildProcess::spawn_sandboxed(&spike_binary()).expect("sandbox spawn");
    sandboxed.channel().send(b"hello").expect("sandbox send");
    assert_eq!(sandboxed.channel().recv().expect("sandbox recv"), b"pong:hello");
    sandboxed.channel().send(b"probe").expect("sandbox probe send");
    assert_eq!(
        sandboxed.channel().recv().expect("sandbox probe recv"),
        b"probe:denied"
    );
    sandboxed.kill_and_wait().expect("sandbox kill");

    let mut plain = ChildProcess::spawn(&spike_binary()).expect("plain spawn");
    plain.channel().send(b"probe").expect("plain probe send");
    assert_eq!(plain.channel().recv().expect("plain probe recv"), b"probe:ok");
    plain.kill_and_wait().expect("plain kill");

    // Тридцать циклов запуска и завершения.
    for _ in 0..30 {
        let mut c = ChildProcess::spawn(&spike_binary()).expect("cycle spawn");
        c.channel().send(b"x").expect("cycle send");
        assert_eq!(c.channel().recv().expect("cycle recv"), b"pong:x");
        c.kill_and_wait().expect("cycle kill");
    }
}
