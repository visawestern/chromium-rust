//! Спайк B (v2.3.2): контракты системного слоя на macOS.
//!
//! Дочерний процесс запускается тем же исполняемым файлом с флагом
//! `--spike-child`; канал — сокетная пара, второй конец дублируется
//! в дочерний процесс на дескриптор 3 через preexec. Кадры протокола:
//! 4 байта длины little-endian и тело сообщения.

use std::io::{self, Read, Write};
use std::os::fd::{AsRawFd, BorrowedFd};
use std::os::unix::net::UnixStream;
use std::path::Path;
use std::process::{Child, Command, ExitStatus, Stdio};

/// Аргумент режима дочернего процесса спайка.
pub const CHILD_ARG: &str = "--spike-child";

/// Дескриптор канала в дочернем процессе.
const CHILD_FD: i32 = 3;

/// Предельный размер одного сообщения канала.
const MAX_MESSAGE: usize = 1 << 20;

/// Ошибка канала связи с дочерним процессом.
#[derive(Debug)]
pub enum ChannelError {
    /// Запись не удалась (канал оборван или закрыт).
    WriteFailed(io::Error),
    /// Чтение не удалось: канал оборван другой стороной.
    Broken,
    /// Чтение не удалось по иной причине ОС.
    ReadFailed(io::Error),
    /// Сообщение больше предельного размера.
    TooLarge(u32),
}

impl std::fmt::Display for ChannelError {
    /// Форматирует ошибку канала одной строкой.
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            ChannelError::WriteFailed(e) => write!(f, "запись в канал: {e}"),
            ChannelError::Broken => write!(f, "канал оборван другой стороной"),
            ChannelError::ReadFailed(e) => write!(f, "чтение из канала: {e}"),
            ChannelError::TooLarge(n) => write!(f, "сообщение слишком велико: {n} байт"),
        }
    }
}

impl std::error::Error for ChannelError {}

/// Канал к дочернему процессу поверх сокетной пары.
pub struct Channel {
    stream: UnixStream,
}

impl Channel {
    /// Отправляет одно сообщение кадром.
    ///
    /// Вход: `payload` — тело сообщения.
    /// Выход: успех или ошибка канала.
    /// Зависимости: нет. Побочные эффекты: запись в сокет.
    pub fn send(&mut self, payload: &[u8]) -> Result<(), ChannelError> {
        let len = u32::try_from(payload.len()).map_err(|_| ChannelError::TooLarge(u32::MAX))?;
        if len as usize > MAX_MESSAGE {
            return Err(ChannelError::TooLarge(len));
        }
        self.stream
            .write_all(&len.to_le_bytes())
            .and_then(|()| self.stream.write_all(payload))
            .and_then(|()| self.stream.flush())
            .map_err(ChannelError::WriteFailed)
    }

    /// Принимает одно сообщение кадром.
    ///
    /// Вход: нет.
    /// Выход: тело сообщения или ошибка канала.
    /// Зависимости: нет. Побочные эффекты: чтение из сокета.
    pub fn recv(&mut self) -> Result<Vec<u8>, ChannelError> {
        let mut header = [0u8; 4];
        self.stream
            .read_exact(&mut header)
            .map_err(|e| match e.kind() {
                io::ErrorKind::UnexpectedEof => ChannelError::Broken,
                _ => ChannelError::ReadFailed(e),
            })?;
        let len = u32::from_le_bytes(header);
        if len as usize > MAX_MESSAGE {
            return Err(ChannelError::TooLarge(len));
        }
        let mut payload = vec![0u8; len as usize];
        self.stream.read_exact(&mut payload).map_err(|e| match e.kind() {
            io::ErrorKind::UnexpectedEof => ChannelError::Broken,
            _ => ChannelError::ReadFailed(e),
        })?;
        Ok(payload)
    }
}

/// Ошибка запуска дочернего процесса.
#[derive(Debug)]
pub enum SpawnError {
    /// Создание сокетной пары не удалось.
    SocketPair(io::Error),
    /// Запуск программы не удался.
    Launch(io::Error),
}

impl std::fmt::Display for SpawnError {
    /// Форматирует ошибку запуска одной строкой.
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            SpawnError::SocketPair(e) => write!(f, "сокетная пара: {e}"),
            SpawnError::Launch(e) => write!(f, "запуск процесса: {e}"),
        }
    }
}

impl std::error::Error for SpawnError {}

/// Дочерний процесс и его канал связи.
pub struct ChildProcess {
    child: Child,
    channel: Channel,
}

impl ChildProcess {
    /// Запускает программу как дочерний процесс спайка с каналом.
    ///
    /// Вход: `program` — путь исполняемого файла; второй конец канала
    /// дублируется в него на дескриптор 3.
    /// Выход: процесс и родительский конец канала.
    /// Зависимости: нет. Побочные эффекты: создание процесса и сокетной пары.
    pub fn spawn(program: &Path) -> Result<Self, SpawnError> {
        let (parent, child_end) = UnixStream::pair().map_err(SpawnError::SocketPair)?;
        let child_fd = child_end.as_raw_fd();
        let mut command = Command::new(program);
        command
            .arg(CHILD_ARG)
            .stdin(Stdio::null())
            .stdout(Stdio::inherit())
            .stderr(Stdio::inherit());
        // SAFETY: dup2 в preexec — асинхронно-безопасный системный вызов;
        // замыкание не захватывает ничего, кроме примитивного дескриптора.
        unsafe {
            use std::os::unix::process::CommandExt;
            command.pre_exec(move || {
                if libc::dup2(child_fd, CHILD_FD) < 0 {
                    return Err(io::Error::last_os_error());
                }
                Ok(())
            });
        }
        let child = command.spawn().map_err(SpawnError::Launch)?;
        drop(child_end);
        Ok(ChildProcess {
            child,
            channel: Channel { stream: parent },
        })
    }

    /// Запускает текущий исполняемый файл как дочерний процесс спайка.
    ///
    /// Вход: нет.
    /// Выход: процесс и родительский конец канала.
    /// Зависимости: [`ChildProcess::spawn`]. Побочные эффекты: создание процесса.
    pub fn spawn_self() -> Result<Self, SpawnError> {
        let exe = std::env::current_exe().map_err(SpawnError::Launch)?;
        Self::spawn(&exe)
    }

    /// Канал к дочернему процессу.
    ///
    /// Вход: нет.
    /// Выход: изменяемая ссылка на канал.
    /// Зависимости: нет. Побочные эффекты: нет.
    pub fn channel(&mut self) -> &mut Channel {
        &mut self.channel
    }

    /// Прекращает дочерний процесс (жёсткое завершение) и ждёт его.
    ///
    /// Вход: нет.
    /// Выход: статус завершения.
    /// Зависимости: нет. Побочные эффекты: завершение процесса.
    pub fn kill_and_wait(&mut self) -> io::Result<ExitStatus> {
        self.child.kill()?;
        self.child.wait()
    }

    /// Ждёт естественного завершения дочернего процесса.
    ///
    /// Вход: нет.
    /// Выход: статус завершения.
    /// Зависимости: нет. Побочные эффекты: ожидание процесса.
    pub fn wait(&mut self) -> io::Result<ExitStatus> {
        self.child.wait()
    }

    /// Проверяет, завершился ли дочерний процесс, не блокируясь.
    ///
    /// Вход: нет.
    /// Выход: статус, если завершился.
    /// Зависимости: нет. Побочные эффекты: нет.
    pub fn try_wait(&mut self) -> io::Result<Option<ExitStatus>> {
        self.child.try_wait()
    }
}

/// Точка входа дочернего процесса: эхо с префиксом `pong:` и авария по запросу.
///
/// Вход: нет (канал уже на дескрипторе 3).
/// Выход: при обрыве канала — завершение с кодом 0; на сообщение `crash` —
/// аварийное завершение процесса.
/// Зависимости: нет. Побочные эффекты: чтение и запись канала.
pub fn run_child() -> ! {
    // SAFETY: дескриптор 3 уставлен родительским preexec до exec; dup
    // даёт собственную копию для владения потоком.
    let dup = unsafe { libc::dup(CHILD_FD) };
    if dup < 0 {
        std::process::exit(2);
    }
    let borrowed = unsafe { BorrowedFd::borrow_raw(dup) };
    let owned = match borrowed.try_clone_to_owned() {
        Ok(fd) => fd,
        Err(_) => std::process::exit(2),
    };
    let _ = unsafe { libc::close(dup) };
    let mut channel = Channel {
        stream: UnixStream::from(owned),
    };
    while let Ok(payload) = channel.recv() {
        if payload == b"crash" {
            // SAFETY: abort — намеренная авария для проверки живучести хозяина.
            unsafe { libc::abort() };
        }
        let mut reply = b"pong:".to_vec();
        reply.extend_from_slice(&payload);
        if channel.send(&reply).is_err() {
            break;
        }
    }
    std::process::exit(0);
}
