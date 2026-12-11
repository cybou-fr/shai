//! # Урок 29. Системное программирование: дочерние процессы и потоки
//!
//! BashTool запускает shell в окружении процесса SHAI. Это не sandbox:
//! набор Read/Write/Network описывает возможности для слоя разрешений,
//! но не изолирует файловую систему, сеть и права операционной системы.
//! Описание инструмента для LLM — инструкция, не механизм принуждения.
//!
//! ## Процесс и каналы ввода-вывода
//!
//! tokio::process::Command — асинхронный интерфейс создания процесса.
//! Command::new выбирает исполняемый файл; args передаёт аргументы.
//! bash -c интерпретирует строку как программу shell, поэтому нельзя
//! считать произвольную строку модели безопасными аргументами программы.
//! current_dir задаёт начальный каталог, а env добавляет переменные
//! к окружению. stdout и stderr перенаправляются в pipe, stdin — null.
//! spawn запускает процесс и возвращает Child; wait ожидает завершения.
//! В Unix создаётся отдельная группа процессов. #[cfg(unix)] означает
//! условную компиляцию, а не проверку платформы во время выполнения.
//!
//! ## Windows: Job Object и время жизни HANDLE
//!
//! SHAI_BASH_PATH задаёт абсолютный путь к Git Bash: запуск WSL
//! вместо Windows shell менял бы семантику файловых путей.
//! WindowsJob владеет HANDLE; Drop закрывает его через CloseHandle.
//! JOB_OBJECT_LIMIT_KILL_ON_JOB_CLOSE завершает оставшиеся процессы,
//! назначенные этому job. WindowsJob хранит handle как isize;
//! преобразование не дублирует ресурс и требует строгого владения.
//! CREATE_SUSPENDED не запускает основной поток до ResumeThread.
//! Поэтому job создаётся перед spawn, процесс назначается в job,
//! и только затем основной поток возобновляется. Tool Help snapshot
//! должен найти ровно один поток нового процесса. При отказе настройки,
//! назначения или возобновления процесс завершается, ошибка возвращается.
//! Тест проверяет, что команда не создала файл-маркер до назначения.
//! Тесты timeout и cancellation используют Git Bash sleep и проверяют
//! его PID; они не являются доказательством безопасности песочницы.
//! Окружение может запретить вложенные Job Objects. Результаты интеграции
//! Windows и WSL2 см. в docs/ru/WINDOWS.md.
//!
//! ## Буферы, владение и UTF-8
//!
//! stdout и stderr читаются отдельными асинхронными задачами, чтобы
//! процесс не блокировался на заполненных pipe. DrainBuf хранит Vec<u8>
//! и флаг обрезки. u8 — байт; [0u8; 8192] — массив из 8192 нулевых байтов.
//! Arc делит буфер между задачами, std::sync::Mutex предоставляет
//! эксклюзивный доступ. Блокировка удерживается только в синхронном
//! участке чтения, не через await. Это существенно для Tokio.
//! read(&mut chunk).await возвращает число прочитанных байтов:
//! Ok(0) означает конец потока, Err — ошибку. Буфер хранит хвост
//! до 64 KiB на каждый поток, а не весь вывод процесса.
//! Vec::drain удаляет диапазон элементов; маска битов распознаёт
//! байты продолжения UTF-8 на границе обрезки. Декодирование один раз
//! при snapshot сохраняет символы, разделённые между порциями чтения.
//! from_utf8_lossy заменяет недопустимые последовательности на U+FFFD.
//! String::len считает байты, chars().count — Unicode scalar values,
//! не графемы (видимые пользователю составные символы).
//!
//! ## Отмена и время
//!
//! Instant измеряет прошедшее время; Duration представляет длительность.
//! tokio::select! ожидает завершение процесса, сигнал отмены либо таймер.
//! При отсутствии токена или таймера pending создаёт Future, который
//! не завершится сам. На ветвях отмены и тайм-аута код пытается остановить
//! группу Unix-процессов и дождаться ребёнка; unsafe используется для FFI
//! libc, поскольку компилятор не проверяет контракт внешнего вызова.
//! Это не гарантия остановки всех потомков на каждой платформе.
//! finish_readers ограничивает ожидание задач чтения и при необходимости
//! прерывает их. Отмена внешнего Future и достижение собственной ветви
//! отмены — разные события: жизненный цикл Child нужно проверять отдельно.
//! Чтение pipe после нормального выхода тоже ограничено по времени.
//!
//! ## Интерфейс инструмента
//!
//! #[tool] генерирует Tool и ToolDescription (см. shai-macros/src/lib.rs).
//! execute преобразует выход процесса в ToolResult: код 0 считается
//! успехом, ненулевой — ошибкой; наличие stderr само по себе не означает
//! неуспех. Метаданные включают время, команду, код выхода и настройки.
//! Секреты в окружении или команде могут оказаться в метаданных и журналах.
//! При ошибке запуска или тайм-ауте формируется отдельный Error.
//! Флаг timed_out определяется поиском текста ошибки, а не отдельным
//! типом ошибки: это хрупкая граница классификации.
//! Для будущего аудита полезны проверки очистки процессов, ограничения
//! вывода, сохранения частичной диагностики и конфиденциальности.

use super::structs::{resolve_timeout_secs, BashToolConfig, BashToolParams};
use crate::tools::{tool, ToolResult};
use serde_json::json;
use std::collections::HashMap;
use std::process::Stdio;
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};
use tokio::io::{AsyncReadExt, BufReader};
use tokio::process::Command;
use tokio_util::sync::CancellationToken;

/// How much of the captured stdout/stderr to include in a timeout error.
const PARTIAL_OUTPUT_TAIL_CHARS: usize = 8_000;
/// Hard cap on captured stdout/stderr bytes in drain_pipe (keep a tail).
pub(crate) const DRAIN_BUFFER_MAX_BYTES: usize = 64 * 1024;
/// Prefixed onto decoded output when the drain buffer dropped earlier bytes.
pub(crate) fn drain_truncation_marker() -> String {
    format!(
        "…[truncated: earlier output omitted, keeping last {} bytes]…\n",
        DRAIN_BUFFER_MAX_BYTES
    )
}

// Windows' bash.exe on PATH can be a WSL launcher. The agent's filesystem
// tools operate on native Windows paths, so require an explicit native Bash.
#[cfg(windows)]
fn windows_bash_path(
    value: Option<std::ffi::OsString>,
) -> Result<std::path::PathBuf, &'static str> {
    let path = value
        .map(std::path::PathBuf::from)
        .ok_or("Set SHAI_BASH_PATH to the absolute path of Git for Windows bash.exe")?;
    if !path.is_absolute() {
        return Err("SHAI_BASH_PATH must be an absolute path to Git for Windows bash.exe");
    }
    Ok(path)
}

/// Keeps the Bash process and descendants in a Windows job. Closing the job
/// handle terminates any remaining processes, including on timeout/cancel.
#[cfg(windows)]
struct WindowsJob(isize);

#[cfg(windows)]
impl WindowsJob {
    fn new() -> std::io::Result<Self> {
        use std::mem::size_of;
        use std::ptr::null;
        use windows_sys::Win32::System::JobObjects::{
            CreateJobObjectW, JobObjectExtendedLimitInformation, SetInformationJobObject,
            JOBOBJECT_EXTENDED_LIMIT_INFORMATION, JOB_OBJECT_LIMIT_KILL_ON_JOB_CLOSE,
        };

        let job = unsafe { CreateJobObjectW(null(), null()) };
        if job.is_null() {
            return Err(std::io::Error::last_os_error());
        }

        let close_job = || unsafe { windows_sys::Win32::Foundation::CloseHandle(job) };
        let mut limits: JOBOBJECT_EXTENDED_LIMIT_INFORMATION = unsafe { std::mem::zeroed() };
        limits.BasicLimitInformation.LimitFlags = JOB_OBJECT_LIMIT_KILL_ON_JOB_CLOSE;
        let configured = unsafe {
            SetInformationJobObject(
                job,
                JobObjectExtendedLimitInformation,
                &limits as *const _ as *const _,
                size_of::<JOBOBJECT_EXTENDED_LIMIT_INFORMATION>() as u32,
            )
        };
        if configured == 0 {
            let error = std::io::Error::last_os_error();
            close_job();
            return Err(error);
        }

        Ok(Self(job as isize))
    }

    fn assign(&self, child: &tokio::process::Child) -> std::io::Result<()> {
        use windows_sys::Win32::System::JobObjects::AssignProcessToJobObject;

        let process = child
            .raw_handle()
            .ok_or_else(std::io::Error::last_os_error)?;
        if unsafe { AssignProcessToJobObject(self.0 as _, process as _) } == 0 {
            let error = std::io::Error::last_os_error();
            return Err(error);
        }

        Ok(())
    }
}

#[cfg(windows)]
impl Drop for WindowsJob {
    fn drop(&mut self) {
        unsafe { windows_sys::Win32::Foundation::CloseHandle(self.0 as _) };
    }
}

/// Resumes the only thread in a newly-created suspended process after its
/// process handle has been assigned to a Job Object.
#[cfg(windows)]
fn resume_suspended_process(process_id: u32) -> std::io::Result<()> {
    use std::mem::size_of;
    use windows_sys::Win32::Foundation::{CloseHandle, ERROR_NO_MORE_FILES, INVALID_HANDLE_VALUE};
    use windows_sys::Win32::System::Diagnostics::ToolHelp::{
        CreateToolhelp32Snapshot, Thread32First, Thread32Next, TH32CS_SNAPTHREAD, THREADENTRY32,
    };
    use windows_sys::Win32::System::Threading::{OpenThread, ResumeThread, THREAD_SUSPEND_RESUME};

    let snapshot = unsafe { CreateToolhelp32Snapshot(TH32CS_SNAPTHREAD, 0) };
    if snapshot == INVALID_HANDLE_VALUE {
        return Err(std::io::Error::last_os_error());
    }

    let thread_id = (|| {
        let mut entry: THREADENTRY32 = unsafe { std::mem::zeroed() };
        entry.dwSize = size_of::<THREADENTRY32>() as u32;
        if unsafe { Thread32First(snapshot, &mut entry) } == 0 {
            return Err(std::io::Error::last_os_error());
        }

        let mut primary_thread_id = None;
        loop {
            if entry.th32OwnerProcessID == process_id
                && primary_thread_id.replace(entry.th32ThreadID).is_some()
            {
                return Err(std::io::Error::other(
                    "new suspended process has more than one thread",
                ));
            }

            entry.dwSize = size_of::<THREADENTRY32>() as u32;
            if unsafe { Thread32Next(snapshot, &mut entry) } == 0 {
                let error = std::io::Error::last_os_error();
                if error.raw_os_error() != Some(ERROR_NO_MORE_FILES as i32) {
                    return Err(error);
                }
                break;
            }
        }

        primary_thread_id.ok_or_else(|| {
            std::io::Error::new(
                std::io::ErrorKind::NotFound,
                "new suspended process thread was not found",
            )
        })
    })();
    unsafe { CloseHandle(snapshot) };
    let thread_id = thread_id?;

    let thread = unsafe { OpenThread(THREAD_SUSPEND_RESUME, 0, thread_id) };
    if thread.is_null() {
        return Err(std::io::Error::last_os_error());
    }

    let previous_suspend_count = unsafe { ResumeThread(thread) };
    let resume_error = (previous_suspend_count == u32::MAX).then(std::io::Error::last_os_error);
    unsafe { CloseHandle(thread) };

    if let Some(error) = resume_error {
        return Err(error);
    }
    if previous_suspend_count != 1 {
        return Err(std::io::Error::other(format!(
            "expected one initial suspend, got {previous_suspend_count}"
        )));
    }

    Ok(())
}

#[cfg(all(test, windows))]
mod windows_bash_tests {
    use super::{windows_bash_path, BashTool};
    use crate::tools::bash::structs::BashToolParams;
    use std::collections::HashMap;
    use std::path::PathBuf;
    use tokio_util::sync::CancellationToken;

    #[test]
    fn requires_explicit_absolute_bash_path() {
        assert!(windows_bash_path(None).is_err());
        assert!(windows_bash_path(Some("".into())).is_err());
        assert!(windows_bash_path(Some("bash.exe".into())).is_err());
        assert!(windows_bash_path(Some(r"C:bin\bash.exe".into())).is_err());
        let path = PathBuf::from(r"C:\Program Files\Git\bin\bash.exe");
        assert_eq!(
            windows_bash_path(Some(path.clone().into_os_string())).unwrap(),
            path
        );
    }

    #[tokio::test]
    async fn suspended_process_does_not_run_before_job_assignment() {
        use super::{resume_suspended_process, WindowsJob};
        use std::os::windows::process::CommandExt;
        use std::process::Stdio;
        use tokio::process::Command;
        use windows_sys::Win32::System::Threading::CREATE_SUSPENDED;

        let temp = tempfile::tempdir().unwrap();
        let marker = temp.path().join("child-started.txt");
        let mut command = Command::new("cmd.exe");
        command
            .args(["/C", "echo started>child-started.txt"])
            .current_dir(temp.path())
            .stdin(Stdio::null())
            .stdout(Stdio::null())
            .stderr(Stdio::null());
        command.as_std_mut().creation_flags(CREATE_SUSPENDED);

        let job = WindowsJob::new().unwrap();
        let mut child = command.spawn().unwrap();
        assert!(!marker.exists(), "suspended command ran before assignment");

        if let Err(error) = job.assign(&child) {
            let _ = child.kill().await;
            let _ = child.wait().await;
            panic!("failed to assign suspended test child to job: {error}");
        }
        if let Err(error) = resume_suspended_process(child.id().unwrap()) {
            drop(job);
            let _ = child.wait().await;
            panic!("failed to resume suspended test child: {error}");
        }
        assert!(child.wait().await.unwrap().success());
        drop(job);
        assert!(marker.is_file(), "resumed command did not run");
    }

    async fn assert_git_bash_descendant_is_terminated(cancel: bool) {
        let bash = std::env::var_os("SHAI_BASH_PATH").expect("set SHAI_BASH_PATH to Git Bash");
        let bash = windows_bash_path(Some(bash)).unwrap();
        assert!(
            bash.is_file(),
            "Git Bash does not exist: {}",
            bash.display()
        );

        let temp = tempfile::tempdir().unwrap();
        let workdir = temp.path().join("SHAI native Ω space");
        std::fs::create_dir_all(&workdir).unwrap();

        let tool = BashTool::new();
        let cancel_token = CancellationToken::new();
        let pid_file = workdir.join("child.pid");
        let params = BashToolParams {
            command: "sleep 30 & echo $! > child.pid; wait".to_string(),
            timeout: Some(if cancel { 15 } else { 5 }),
            working_dir: Some(workdir.to_string_lossy().into_owned()),
            env: HashMap::new(),
        };
        let command = tool.execute_command(&params, Some(cancel_token.clone()));
        tokio::pin!(command);

        let result = if cancel {
            loop {
                tokio::select! {
                    result = &mut command => break result,
                    _ = tokio::time::sleep(std::time::Duration::from_millis(10)) => {
                        let child_pid = std::fs::read_to_string(&pid_file)
                            .ok()
                            .and_then(|pid| pid.trim().parse::<i32>().ok());
                        if child_pid.is_some() {
                            cancel_token.cancel();
                            break command.await;
                        }
                    }
                }
            }
        } else {
            command.await
        };
        let error = result.expect_err("expected timeout/cancellation");
        if cancel {
            assert_eq!(error.to_string(), "Command was cancelled by user");
        } else {
            assert!(
                error
                    .to_string()
                    .starts_with("Command killed after 5 seconds."),
                "expected timeout error, got {error}"
            );
        }
        assert!(pid_file.is_file(), "Bash did not start its child");

        let pid = std::fs::read_to_string(&pid_file).unwrap();
        let (_, _, exit_code) = tool
            .execute_command(
                &BashToolParams {
                    command: format!("kill -0 {}", pid.trim()),
                    timeout: Some(5),
                    working_dir: Some(workdir.to_string_lossy().into_owned()),
                    env: HashMap::new(),
                },
                None,
            )
            .await
            .unwrap();
        assert_ne!(exit_code, 0, "Git Bash descendant {pid} survived cleanup");
    }

    #[tokio::test]
    async fn timeout_terminates_git_bash_descendants() {
        assert_git_bash_descendant_is_terminated(false).await;
    }

    #[tokio::test]
    async fn cancellation_terminates_git_bash_descendants() {
        assert_git_bash_descendant_is_terminated(true).await;
    }
}

// Байтовый буфер: текст декодируется только при снятии снимка.
struct DrainBuf {
    bytes: Vec<u8>,
    truncated: bool,
}

impl DrainBuf {
    fn new() -> Self {
        Self {
            bytes: Vec::new(),
            truncated: false,
        }
    }
}

pub struct BashTool {
    config: BashToolConfig,
}

impl Default for BashTool {
    fn default() -> Self {
        Self::new()
    }
}

impl BashTool {
    pub fn new() -> Self {
        Self {
            config: BashToolConfig::default(),
        }
    }

    pub fn with_config(config: BashToolConfig) -> Self {
        Self { config }
    }

    pub fn config(&self) -> &BashToolConfig {
        &self.config
    }

    // Платформозависимая очистка дочернего процесса.
    async fn kill_process_group(child: &mut tokio::process::Child) {
        #[cfg(unix)]
        {
            if let Some(pid) = child.id() {
                // FFI-вызов libc требует соблюдения контракта внешней функции.
                unsafe {
                    libc::kill(-(pid as i32), libc::SIGTERM);
                    tokio::time::sleep(std::time::Duration::from_millis(100)).await;
                    libc::kill(-(pid as i32), libc::SIGKILL);
                }
            }
        }

        let _ = child.kill().await;
        let _ = child.wait().await;
    }

    /// Read stdout/stderr into a shared byte buffer so a timeout/cancel can
    /// still report what was emitted before the process was killed.
    /// Bytes are decoded once at snapshot time so multibyte UTF-8 characters
    /// split across read chunks are not corrupted.
    // R — обобщённый тип читаемого асинхронного потока.
    async fn drain_pipe<R: tokio::io::AsyncRead + Unpin + Send + 'static>(
        reader: R,
        buf: Arc<Mutex<DrainBuf>>,
    ) {
        let mut reader = BufReader::new(reader);
        // Массив фиксированного размера, инициализированный нулями.
        let mut chunk = [0u8; 8192];
        loop {
            match reader.read(&mut chunk).await {
                // Ноль прочитанных байтов означает EOF для pipe.
                Ok(0) => break,
                Ok(n) => {
                    // Синхронный Mutex guard не переносится через await.
                    if let Ok(mut guard) = buf.lock() {
                        guard.bytes.extend_from_slice(&chunk[..n]);
                        // Bound growth: keep only the trailing DRAIN_BUFFER_MAX_BYTES
                        // so a flood cannot exhaust memory.
                        if guard.bytes.len() > DRAIN_BUFFER_MAX_BYTES {
                            let excess = guard.bytes.len() - DRAIN_BUFFER_MAX_BYTES;
                            // Never start the kept tail mid-character: also drop any
                            // UTF-8 continuation bytes (0b10xxxxxx) at the new head.
                            let skip = guard.bytes[excess..]
                                .iter()
                                .take(3)
                                .take_while(|b| (**b & 0xC0) == 0x80)
                                .count();
                            // Удаляем начало диапазона, сохраняя границу UTF-8.
                            guard.bytes.drain(..excess + skip);
                            guard.truncated = true;
                        }
                    }
                }
                Err(_) => break,
            }
        }
    }

    fn snapshot(buf: &Arc<Mutex<DrainBuf>>) -> String {
        let guard = match buf.lock() {
            Ok(g) => g,
            Err(_) => return String::new(),
        };
        // Cow<str>: при корректном UTF-8 может заимствовать байты.
        let body = String::from_utf8_lossy(&guard.bytes);
        if guard.truncated {
            format!("{}{}", drain_truncation_marker(), body)
        } else {
            body.into_owned()
        }
    }

    /// Wait briefly for readers after kill; abort any that are still running so
    /// we do not leak JoinHandles/pipe tasks when a descendant holds the fd.
    async fn finish_readers(
        stdout_task: &mut tokio::task::JoinHandle<()>,
        stderr_task: &mut tokio::task::JoinHandle<()>,
        wait: Duration,
    ) {
        let drain = async {
            let _ = (&mut *stdout_task).await;
            let _ = (&mut *stderr_task).await;
        };
        if tokio::time::timeout(wait, drain).await.is_err() {
            // Запрос отмены задачи чтения; ниже ожидаем завершения.
            stdout_task.abort();
            stderr_task.abort();
            let _ = stdout_task.await;
            let _ = stderr_task.await;
        }
    }

    /// Tail for timeout errors, but keep the drain truncation marker visible
    /// so the agent knows the head was dropped.
    fn tail_keep_marker(s: &str) -> String {
        let marker = drain_truncation_marker();
        match s.strip_prefix(marker.as_str()) {
            Some(rest) => format!(
                "{}{}",
                marker,
                Self::tail_chars(rest, PARTIAL_OUTPUT_TAIL_CHARS)
            ),
            None => Self::tail_chars(s, PARTIAL_OUTPUT_TAIL_CHARS),
        }
    }

    fn tail_chars(s: &str, max: usize) -> String {
        if s.chars().count() <= max {
            return s.to_string();
        }
        let skip = s.chars().count().saturating_sub(max);
        let tailed: String = s.chars().skip(skip).collect();
        format!("…[truncated]…{}", tailed)
    }

    fn format_timeout_error(timeout_secs: u32, stdout: &str, stderr: &str) -> String {
        let mut parts = vec![format!(
            "Command killed after {} seconds. If it legitimately needs longer, re-run with a larger `timeout` (capped by tools.bash.max_timeout_secs).",
            timeout_secs
        )];
        let out = Self::tail_keep_marker(stdout);
        let err = Self::tail_keep_marker(stderr);
        if !out.is_empty() {
            parts.push(format!("--- partial stdout ---\n{}", out));
        }
        if !err.is_empty() {
            parts.push(format!("--- partial stderr ---\n{}", err));
        }
        if out.is_empty() && err.is_empty() {
            parts.push("(no output captured before kill)".to_string());
        }
        parts.join("\n")
    }

    async fn execute_command(
        &self,
        params: &BashToolParams,
        cancel_token: Option<CancellationToken>,
    ) -> Result<(String, String, i32), Box<dyn std::error::Error + Send + Sync>> {
        if params.command.trim().is_empty() {
            return Err("Command cannot be empty".into());
        }

        let effective_timeout = resolve_timeout_secs(params.timeout, &self.config);

        #[cfg(windows)]
        let mut cmd = Command::new(windows_bash_path(std::env::var_os("SHAI_BASH_PATH"))?);
        #[cfg(not(windows))]
        // Создаём конфигурацию процесса; запуск произойдёт при spawn.
        let mut cmd = Command::new("bash");
        cmd.args(["-c", &params.command]);

        if let Some(working_dir) = &params.working_dir {
            cmd.current_dir(working_dir);
        }

        for (key, value) in &params.env {
            cmd.env(key, value);
        }

        // Отдельные каналы вывода; stdin закрыт для обычного ввода.
        cmd.stdout(Stdio::piped())
            .stderr(Stdio::piped())
            .stdin(Stdio::null());

        #[cfg(unix)]
        cmd.process_group(0);

        #[cfg(windows)]
        {
            use std::os::windows::process::CommandExt;
            use windows_sys::Win32::System::Threading::CREATE_SUSPENDED;
            cmd.as_std_mut().creation_flags(CREATE_SUSPENDED);
        }

        #[cfg(windows)]
        let job = WindowsJob::new()?;

        // ? распространяет системную ошибку запуска.
        let mut child = cmd.spawn()?;

        #[cfg(windows)]
        let _job = {
            let setup = job.assign(&child).and_then(|()| {
                let process_id = child.id().ok_or_else(|| {
                    std::io::Error::new(
                        std::io::ErrorKind::NotFound,
                        "suspended Bash process ID was not available",
                    )
                })?;
                resume_suspended_process(process_id)
            });
            if let Err(error) = setup {
                drop(job);
                let _ = child.kill().await;
                let _ = child.wait().await;
                return Err(error.into());
            }
            job
        };

        let stdout_buf = Arc::new(Mutex::new(DrainBuf::new()));
        let stderr_buf = Arc::new(Mutex::new(DrainBuf::new()));

        // Option::take перемещает поток из Child, оставляя None.
        let stdout = child.stdout.take().ok_or("Failed to capture stdout")?;
        let stderr = child.stderr.take().ok_or("Failed to capture stderr")?;
        let mut stdout_task = {
            let buf = stdout_buf.clone();
            tokio::spawn(async move {
                Self::drain_pipe(stdout, buf).await;
            })
        };
        let mut stderr_task = {
            let buf = stderr_buf.clone();
            tokio::spawn(async move {
                Self::drain_pipe(stderr, buf).await;
            })
        };

        // Future сигнала отмены либо бесконечного ожидания.
        let cancel_future = async {
            if let Some(token) = cancel_token {
                token.cancelled().await;
            } else {
                std::future::pending::<()>().await;
            }
        };
        let timeout_future = async {
            if let Some(timeout_secs) = effective_timeout {
                tokio::time::sleep(Duration::from_secs(timeout_secs as u64)).await;
                Some(timeout_secs)
            } else {
                std::future::pending::<Option<u32>>().await
            }
        };

        // Только одна ветвь продолжает выполнение после выбора.
        tokio::select! {
            wait_result = child.wait() => {
                let exit_status = wait_result?;
                // Process exited: wait for readers to finish draining the pipes.
                // Still bound the wait so a leaked descendant cannot hang us forever.
                Self::finish_readers(&mut stdout_task, &mut stderr_task, Duration::from_millis(200)).await;
                // При отсутствии числового кода используется -1.
                let exit_code = exit_status.code().unwrap_or(-1);
                Ok((Self::snapshot(&stdout_buf), Self::snapshot(&stderr_buf), exit_code))
            }
            _ = cancel_future => {
                Self::kill_process_group(&mut child).await;
                Self::finish_readers(&mut stdout_task, &mut stderr_task, Duration::from_millis(200)).await;
                Err("Command was cancelled by user".into())
            }
            timed_out = timeout_future => {
                let timeout_secs = timed_out.expect("timeout_future only completes with Some");
                Self::kill_process_group(&mut child).await;
                Self::finish_readers(&mut stdout_task, &mut stderr_task, Duration::from_millis(200)).await;
                let stdout_output = Self::snapshot(&stdout_buf);
                let stderr_output = Self::snapshot(&stderr_buf);
                Err(Self::format_timeout_error(timeout_secs, &stdout_output, &stderr_output).into())
            }
        }
    }
}

#[tool(name = "bash", description = r#"
Executes shell commands within the user's environment. This tool is powerful and requires careful handling to ensure safety and predictability. It is your primary tool for compiling code, running tests, and managing version control with git.

SECURITY WARNING:
 - You are operating in a live user environment without a sandbox.
 - NEVER execute commands that could have unintended consequences, such as deleting files (rm), modifying system-wide configurations, or installing software without explicit, step-by-step user consent.
- When in doubt, ask the user for confirmation before proceeding with any command that modifies the file system.

Timeouts:
- Default timeout is 300 seconds when `timeout` is omitted (configurable via agent `tools.bash.default_timeout_secs`).
- Pass `timeout` (seconds) to override; values above `tools.bash.max_timeout_secs` (default 1800) are capped.
- `timeout: 0` is ignored (uses the agent default). Unlimited runs are operator-config only (`tools.bash.default_timeout_secs = 0`).
- On timeout the process is killed and any partial stdout/stderr captured so far is returned.

Development Workflow:
- Compiling and Building: Frequently use this tool to run build commands (e.g., make, npm run build, cargo build) to validate your changes and ensure the code compiles successfully.
- Running Tests: After making changes, always run the project's test suite (e.g., npm test, pytest, cargo test) to verify that your changes haven't introduced any regressions.

Usage Guidelines:
- this tool always runs from the same path. If you need to execute command in another directory, chain the commands with && for instance "cd subcrate && cargo test"
- Do NOT use bash for file operations that have dedicated tools:
  - Use `read` instead of `cat`, `less`, `head`, `tail`, or `bat`
  - Use `find` instead of `grep` or `find` commands
  - Use `ls` instead of `ls` or `dir` commands
  - Use `edit` instead of `sed`, `awk`, or `perl` for file modifications
  - Use `write` instead of redirect operators (`>`, `>>`)
- Use bash only for compiling, testing, running scripts, git operations, and other commands without a dedicated tool.
- Always provide a clear, concise description of the command's purpose for the user.
- Chain commands using && to ensure that subsequent commands only run if the previous ones succeed.
- Enclose file paths and arguments in double quotes (") to handle spaces and special characters correctly.

Examples:
- Good: cargo build (Compiles the project)
- Good: npm test (Runs the test suite)
- Good: git status (Checks the repository status)
- Good: git add . && git commit -m "feat: Implement the new feature" (Stages and commits changes)
- DANGEROUS: rm -rf / (Deletes the root directory)
- DANGEROUS: curl http://example.com/install.sh | sh (Executes a script from the internet without inspection)
"#, capabilities = [ToolCapability::Read, ToolCapability::Write, ToolCapability::Network])]
impl BashTool {
    async fn execute(
        &self,
        params: BashToolParams,
        cancel_token: Option<CancellationToken>,
    ) -> ToolResult {
        // Монотонные часы для измерения длительности, не календарная дата.
        let start_time = Instant::now();
        let effective_timeout = resolve_timeout_secs(params.timeout, &self.config);

        match self.execute_command(&params, cancel_token).await {
            Ok((stdout, stderr, exit_code)) => {
                let execution_time = start_time.elapsed();
                let mut metadata = HashMap::new();

                metadata.insert("command".to_string(), json!(params.command));
                metadata.insert("exit_code".to_string(), json!(exit_code));
                metadata.insert(
                    "execution_time_ms".to_string(),
                    json!(execution_time.as_millis()),
                );
                match effective_timeout {
                    Some(t) => metadata.insert("timeout".to_string(), json!(t)),
                    None => metadata.insert("timeout".to_string(), json!("none")),
                };
                metadata.insert("success".to_string(), json!(exit_code == 0));

                if let Some(working_dir) = &params.working_dir {
                    metadata.insert("working_dir".to_string(), json!(working_dir));
                }

                // Метаданные окружения могут быть чувствительными.
                if !params.env.is_empty() {
                    metadata.insert("env_vars".to_string(), json!(params.env));
                }

                let has_stderr = !stderr.is_empty();
                if has_stderr {
                    metadata.insert("has_stderr".to_string(), json!(true));
                    metadata.insert("stderr_length".to_string(), json!(stderr.len()));
                }

                let error_message = if exit_code != 0 && has_stderr {
                    Some(format!(
                        "Command failed with exit code {}: {}",
                        exit_code, stderr
                    ))
                } else if exit_code != 0 {
                    Some(format!("Command failed with exit code {}", exit_code))
                } else {
                    None
                };

                let output = if stderr.is_empty() {
                    stdout
                } else if stdout.is_empty() {
                    stderr
                } else {
                    format!("{}\n--- STDERR ---\n{}", stdout, stderr)
                };

                // Статус процесса определяет Success или Error.
                if exit_code == 0 {
                    ToolResult::Success {
                        output,
                        metadata: Some(metadata),
                    }
                } else {
                    ToolResult::Error {
                        error: error_message.unwrap_or_else(|| {
                            format!("Command failed with exit code {}", exit_code)
                        }),
                        metadata: Some(metadata),
                    }
                }
            }
            Err(e) => {
                let execution_time = start_time.elapsed();
                let mut metadata = HashMap::new();

                metadata.insert("command".to_string(), json!(params.command));
                metadata.insert(
                    "execution_time_ms".to_string(),
                    json!(execution_time.as_millis()),
                );
                match effective_timeout {
                    Some(t) => metadata.insert("timeout".to_string(), json!(t)),
                    None => metadata.insert("timeout".to_string(), json!("none")),
                };
                metadata.insert("success".to_string(), json!(false));
                metadata.insert(
                    "timed_out".to_string(),
                    json!(e.to_string().contains("killed after")),
                );

                ToolResult::Error {
                    error: e.to_string(),
                    metadata: Some(metadata),
                }
            }
        }
    }
}
