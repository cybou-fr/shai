#![allow(clippy::module_inception)]
// async_trait-generated futures trip double_must_use on methods returning Result
#![allow(clippy::double_must_use)]
//! # Урок 184. Точка входа SHAI: Clap, режимы запуска и управление терминалом
//!
//! main.rs — корень бинарного crate. В отличие от lib.rs,
//! здесь находится точка входа приложения. Внутренние атрибуты
//! #![allow(...)] отключают два lint Clippy для всего crate,
//! но не меняют алгоритм. mod объявляет дочерние модули;
//! #[cfg(unix)] исключает fc, shell и связанные импорты
//! на других платформах ещё при компиляции.
//! Это отличается от if cfg!(unix), где обе ветки должны
//! оставаться корректным Rust-кодом для целевой платформы.
//!
//! ## Clap: декларативная грамматика команд
//!
//! derive Parser читает аргументы в Cli; derive Subcommand
//! описывает варианты Commands и ListTarget.
//! Option<Commands> означает отсутствие обязательной подкоманды.
//! bool-флаг по умолчанию false, Option<T> позволяет отличать
//! неуказанное значение от указанного.
//! #[arg(short, long)] создаёт короткую и длинную форму,
//! global=true у trace допускает использование с подкомандами,
//! но это не гарантирует, что каждая ветка его применяет.
//! restore использует num_args=0..=1 и default_missing_value:
//! None — флаг отсутствует; Some("@picker") — флаг без ID;
//! Some(id) — явный идентификатор. Sentinel — служебное значение,
//! а не типизированный отдельный вариант enum.
//! trailing_var_arg и allow_hyphen_values помогают передавать
//! аргументы shell hook, включая похожие на флаги строки.
//! hide=true скрывает внутренние команды из справки,
//! но не ограничивает право их вызвать.
//! u16 у port ограничивает числовой диапазон 0..65535,
//! а не подтверждает доступность порта.
//! Unix-команды On/Off/Status/Precmd/Postcmd условно компилируются.
//!
//! ## Инициализация и диспетчеризация
//!
//! #[tokio::main] создаёт async runtime, Cli::parse читает
//! CLI, затем default_config вызывается до match команд.
//! Следовательно, даже list/version и shell hooks могут
//! инициализировать конфигурацию и обратиться к сети,
//! если локальный config отсутствует.
//! default_config сначала пробует ShaiConfig::load.
//! При ошибке нового существующего файла выводит warning,
//! но не перезаписывает его. При отсутствии нового файла
//! выбирает указанный URL либо адрес upstream main.
//! URL разбирается через parse, pull_from_url загружает JSON,
//! при ошибке используется ShaiConfig::default.
//! save выполняется best-effort: результат игнорируется.
//! Нет закрепления версии удалённой конфигурации, проверки
//! подписи или отдельного запроса согласия на её загрузку.
//! Это потенциальная граница доверия: профиль содержит
//! endpoint, настройки окружения и MCP-конфигурации.
//!
//! match cli.command выбирает одну ветку. Agent без имени
//! открывает picker, list перечисляет профили, имя запускает TUI.
//! Session latest читает отсортированные SessionPersist записи,
//! а без ID открывает picker. ListTarget разделяет агенты,
//! сессии и skills. Import делегирует отдельному модулю.
//! Serve запускает HTTP-сервер.
//!
//! ## Ветвь без подкоманды
//!
//! IsTerminal проверяет, связан ли stdin с терминалом.
//! Если нет, read_to_string синхронно читает до EOF, trim
//! удаляет внешние пробелы, filter отбрасывает пустую строку.
//! Весь поток накапливается в памяти; отдельного лимита нет.
//! Чтение выполняется до обработки --list-tools и --version,
//! поэтому эти флаги тоже могут ждать EOF.
//! При --prompt создаётся Vec из prompt и, если есть, stdin.
//! handle_fix превращает каждую строку в User-сообщение.
//! Если есть только stdin, --interactive открывает TUI
//! с начальным prompt, иначе выбирается headless.
//! Без ввода открывается TUI; bare --restore открывает picker,
//! а --latest выбирает первую сохранённую сессию.
//! В headless-ветках bare --restore отклоняется сообщением,
//! но явный --restore <id> и --latest не передаются handle_fix.
//! В результате заявленные варианты восстановления не работают
//! в этих путях. --prompt также имеет приоритет над interactive.
//! Ошибки handle_fix подавляются через let _ = ..., а main
//! возвращает Ok, что затрудняет надёжную автоматизацию.
//!
//! ## TUI и конфигурация
//!
//! handle_main создаёт App и опционально задаёт initial_modal.
//! handle_main_with_prompt устанавливает initial_prompt.
//! Ошибки app.run выводятся в stderr, но функции возвращают Ok.
//! handle_config запускает AppAuth, затем показывает курсор
//! и отключает raw mode. Эти операции best-effort.
//! Встроенный /auth использует другой жизненный цикл терминала.
//! show_version использует env! с переменными Cargo,
//! подставляемыми во время компиляции, не runtime env::var.
//!
//! ## Unix: PTY и shell hooks
//!
//! run_pty проверяет SHAI_SESSION_ID, создаёт менеджер PTY,
//! выбирает shell и запускает сессию. Переменная окружения —
//! признак режима, не проверка существования процесса.
//! kill_pty использует unsafe libc::getppid и kill(SIGHUP).
//! Системный вызов не проверяет в этой функции, действительно
//! ли родитель является ожидаемым PTY-менеджером; результат
//! kill игнорируется. exit(0) завершает процесс без обычного
//! раскручивания всех локальных RAII-ресурсов.
//! pty_status также проверяет лишь наличие переменной.
//! handle_precmd/postcmd сообщают серверу историю команды;
//! результаты IPC в этих выражениях не распространяются.
//! join(" ") восстанавливает текст аргументов, но не гарантирует
//! точное исходное shell quoting.
//!
//! ## Помощь при ошибке команды
//!
//! Postcmd пропускает exit code 0 и >=128. Для остальных
//! получает до 50 последних команд через локальный клиент,
//! формирует User с экспортом истории и выбирает LLM.
//! История и вывод терминала могут содержать конфиденциальные
//! данные; передача модели требует соответствующей политики.
//! Raw mode меняет способ обработки клавиш терминалом.
//! tokio::spawn выполняет clifix, tokio::select! ждёт
//! его завершение, событие клавиатуры или тик interval.
//! Esc запрашивает abort задачи; это не подтверждает отмену
//! уже принятого внешним провайдером HTTP-запроса.
//! Тик обновляет spinner по индексу modulo длины массива.
//! Ошибка JoinHandle через unwrap может вызвать panic.
//! При закрытии EventStream ветка next может постоянно
//! возвращать None; явной обработки закрытия нет.
//! Raw mode отключается в обычных ветках, но не охраняется
//! единым RAII guard на случай panic/ранней ошибки.
//!
//! При успешном clifix выводится пояснение и предложенная команда.
//! Пользователь выбирает Enter для запуска или Esc/Ctrl+C
//! для отказа. Команда запускается через sh -c с окружением
//! процесса; это исполнение с полномочиями пользователя,
//! не sandbox. Не следует подтверждать команду без проверки.
//! Успешная команда добавляется в shell history.
//! Cursor позиционируется по len() строки: это байты UTF-8,
//! не ширина терминального текста; cast u16 тоже не проверяется.
//! Синхронное event::read и cmd.status могут блокировать поток.
//!
//! ## HTTP и списки
//!
//! handle_serve формирует host:port и ServerConfig.
//! _agent пока не применяется. with_max_sessions(None)
//! перезаписывает default Some(100) менеджера, то есть
//! без CLI-флага предел становится не заданным.
//! По умолчанию bind loopback, но внешний адрес требует
//! отдельной аутентификации и изоляции серверных tools.
//! tracing init глобален, без обработки повторной регистрации.
//! Списки профилей/сессий/skills печатают результаты чтения,
//! а ошибки часто только выводятся. list_sessions режет ID
//! по первым восьми байтам; для корректного ASCII id безопасно,
//! но повреждённый или вручную изменённый DTO может содержать
//! Unicode и вызвать panic на границе символа.
//! list_agents рассчитывает ширину по байтам, а не колонкам.
//! В данном проходе поведение и настройки не изменены;
//! CLI, сеть, shell hooks и тесты не запускались.

use clap::{Parser, Subcommand};
use crossterm::{
    cursor,
    event::{self, Event, EventStream, KeyCode, KeyEvent, KeyModifiers},
    terminal::{disable_raw_mode, enable_raw_mode},
    ExecutableCommand,
};
use headless::app::AppHeadless;

use console::strip_ansi_codes;
use futures::StreamExt;
use openai_dive::v1::resources::chat::{ChatMessage, ChatMessageContent};
use ringbuffer::RingBuffer;
use shai_core::agent::builder::AgentBuilder;
use shai_core::agent::LoggingConfig;
use shai_core::config::agent::AgentConfig;
use shai_core::config::config::ShaiConfig;
use shai_core::runners::clifixer::fix::clifix;
use shai_llm::LlmClient;
use std::env;
use std::io::{self, IsTerminal, Read, Write};
use std::process::Command;
use std::sync::Arc;
use std::time::Duration;
use tokio::time::{interval, sleep};
use tui::auth::AppAuth;
use tui::theme::logo_cyan;
use tui::App;

#[cfg(unix)]
mod fc;
mod headless;
mod import;
#[cfg(unix)]
mod shell;

#[cfg(unix)]
use fc::history::CommandHistoryExt;
mod tui;

#[cfg(unix)]
use fc::client::ShaiSessionClient;
#[cfg(unix)]
use shell::pty::ShaiPtyManager;
#[cfg(unix)]
use shell::rc::{get_shell, ShellType};

use crate::headless::tools::list_all_tools;

/// Sentinel value for `--restore` used without a session ID (opens the picker).
const RESTORE_PICKER_SENTINEL: &str = "@picker";

#[derive(Parser)]
#[command(name = "shai")]
#[command(about = "SHAI - Smart terminal wrapper with advanced features")]
#[command(subcommand_required = false)]
struct Cli {
    #[command(subcommand)]
    command: Option<Commands>,
    /// Dump entire trace upon completion (headless mode only)
    #[arg(long, global = true)]
    trace: bool,
    /// the url to pull the default shai config
    #[arg(long)]
    default_shai_config_url: Option<String>,
    /// List all available tools
    #[arg(long)]
    list_tools: bool,
    /// Specify which tools to use (comma-separated)
    #[arg(long)]
    tools: Option<String>,
    /// Remove specific tools from the default set (comma-separated)
    #[arg(long)]
    remove: Option<String>,
    /// Set the LLM sampling temperature (default: 0.0)
    #[arg(long)]
    temperature: Option<f32>,
    /// Show version information
    #[arg(short, long)]
    version: bool,
    /// Restore a previous session by session ID.
    /// Without an ID, opens the session picker (TUI only).
    #[arg(short, long, num_args = 0..=1, default_missing_value = "@picker")]
    restore: Option<String>,
    /// Restore the most recent session automatically
    #[arg(long)]
    latest: bool,
    /// Headless mode with prompt
    #[arg(short, long)]
    prompt: Option<String>,
    /// Use specific agent
    #[arg(short, long)]
    agent: Option<String>,
    /// Interactive mode: pipe input then show TUI with context
    #[arg(short, long)]
    interactive: bool,
}

#[derive(Subcommand)]
enum Commands {
    #[cfg(unix)]
    /// Start a PTY session with the specified shell
    On {
        /// Shell to run (defaults to $SHELL or /bin/sh)
        #[arg(short, long)]
        shell: Option<ShellType>,
        /// Suppress shell session restoration messages
        #[arg(long, default_value_t = true)]
        quiet: bool,
    },
    #[cfg(unix)]
    /// Exit the current PTY session
    Off,
    #[cfg(unix)]
    /// Is the session on or not
    Status,
    /// Configure SHAI with your AI provider
    Auth,
    /// Agent management commands
    Agent {
        /// Agent name or "list" to list agents
        name: Option<String>,
    },
    /// Session management commands
    Session {
        /// Session ID or "latest" to restore the most recent session
        id: Option<String>,
    },
    /// List agents, sessions, or skills
    List {
        #[command(subcommand)]
        what: Option<ListTarget>,
    },
    #[cfg(unix)]
    /// Send pre-command hook (before command execution)
    #[command(hide = true)]
    Precmd {
        /// The command that is about to be executed
        #[arg(trailing_var_arg = true, allow_hyphen_values = true)]
        command: Vec<String>,
    },
    #[cfg(unix)]
    /// Send post-command hook (analyze last command)
    #[command(hide = true)]
    Postcmd {
        /// Exit code of the last command
        exit_code: i32,
        /// The command that was executed (optional)
        #[arg(trailing_var_arg = true, allow_hyphen_values = true)]
        command: Vec<String>,
    },
    /// Start HTTP server with SSE streaming
    Serve {
        /// Host to bind to (0.0.0.0 for all interfaces, 127.0.0.1 for localhost only)
        #[arg(long, default_value = "127.0.0.1")]
        host: String,
        /// Port to bind to
        #[arg(short, long, default_value = "3000")]
        port: u16,
        /// Agent name to serve (optional)
        agent: Option<String>,
        /// Use ephemeral mode (spawn new agent per request)
        #[arg(long)]
        ephemeral: bool,
        /// Maximum number of concurrent sessions (None = unlimited)
        #[arg(long)]
        max_sessions: Option<usize>,
    },
    /// Import configuration from .claude or .cursor into AGENTS.md
    Import {
        /// Overwrite existing AGENTS.md instead of appending
        #[arg(long)]
        overwrite: bool,
    },
}

#[derive(Subcommand)]
enum ListTarget {
    /// List available agents
    Agent,
    /// List saved sessions
    Session,
    /// List available skills
    Skills,
}

#[tokio::main]
async fn main() -> Result<(), Box<dyn std::error::Error>> {
    // Clap формирует типизированные аргументы до выбора режима.
    let cli = Cli::parse();
    // Инициализация выполняется даже перед командами list/version.
    default_config(cli.default_shai_config_url).await;

    match cli.command {
        #[cfg(unix)]
        Some(Commands::On { shell, quiet }) => {
            run_pty(shell, quiet)?;
        }
        #[cfg(unix)]
        Some(Commands::Off) => {
            kill_pty()?;
        }
        #[cfg(unix)]
        Some(Commands::Status) => {
            pty_status()?;
        }
        Some(Commands::Auth) => {
            handle_config().await?;
        }
        Some(Commands::Agent { name }) => match name.as_deref() {
            Some("list") => {
                list_agents();
            }
            Some(name) => {
                handle_main(Some(name.to_string()), None, None).await?;
            }
            None => {
                handle_main(None, None, Some(tui::app::InitialModal::AgentPicker)).await?;
            }
        },
        Some(Commands::Session { id }) => match id.as_deref() {
            Some("latest") => {
                let restore_id = match shai_core::session::SessionPersist::list_sessions() {
                    Ok(sessions) if !sessions.is_empty() => Some(sessions[0].session_id.clone()),
                    _ => {
                        eprintln!("No previous session found.");
                        return Ok(());
                    }
                };
                handle_main(None, restore_id, None).await?;
            }
            Some(id) => {
                handle_main(None, Some(id.to_string()), None).await?;
            }
            None => {
                handle_main(None, None, Some(tui::app::InitialModal::SessionPicker)).await?;
            }
        },
        Some(Commands::List { what }) => match what {
            Some(ListTarget::Agent) => list_agents(),
            Some(ListTarget::Session) => list_sessions(),
            Some(ListTarget::Skills) => list_skills(),
            None => {
                list_agents();
                println!();
                list_sessions();
                println!();
                list_skills();
            }
        },
        #[cfg(unix)]
        Some(Commands::Precmd { command }) => {
            let command_str = command.join(" ");
            handle_precmd(command_str)?;
        }
        #[cfg(unix)]
        Some(Commands::Postcmd { exit_code, command }) => {
            let command_str = command.join(" ");
            handle_postcmd(exit_code, command_str).await?;
        }
        Some(Commands::Serve {
            host,
            port,
            agent,
            ephemeral,
            max_sessions,
        }) => {
            handle_serve(host, port, agent, ephemeral, max_sessions).await?;
        }
        Some(Commands::Import { overwrite }) => {
            handle_import(overwrite)?;
        }
        None => {
            // Check for stdin input
            // Читаем неинтерактивный stdin до EOF, до проверки флагов списка.
            let stdin_input = if !io::stdin().is_terminal() {
                let mut buffer = String::new();
                io::stdin().read_to_string(&mut buffer)?;
                Some(buffer.trim().to_string()).filter(|s| !s.is_empty())
            } else {
                None
            };

            // Handle --list-tools flag
            if cli.list_tools {
                list_all_tools();
                return Ok(());
            }

            // Handle --version flag
            if cli.version {
                show_version()?;
                return Ok(());
            }

            // Handle --prompt flag (headless mode)
            if let Some(prompt) = cli.prompt {
                if cli.restore.as_deref() == Some(RESTORE_PICKER_SENTINEL) {
                    eprintln!(
                        "--restore without a session ID requires the TUI. \
                         Use --restore <id>, --latest, or `shai session`."
                    );
                    return Ok(());
                }
                let mut messages = vec![prompt];
                if let Some(ref stdin_content) = stdin_input {
                    messages.push(stdin_content.clone());
                }
                // Ошибка headless-пути здесь не влияет на Result main.
                let _ = handle_fix(
                    messages,
                    cli.tools,
                    cli.remove,
                    cli.trace,
                    cli.agent,
                    cli.temperature,
                )
                .await;
                return Ok(());
            }

            // Handle piped stdin without --prompt
            if let Some(stdin_content) = stdin_input {
                if cli.restore.as_deref() == Some(RESTORE_PICKER_SENTINEL) {
                    eprintln!(
                        "--restore without a session ID requires the TUI. \
                         Use --restore <id>, --latest, or `shai session`."
                    );
                    return Ok(());
                }
                if cli.interactive {
                    // Interactive mode: show TUI with piped content as initial prompt
                    handle_main_with_prompt(cli.agent.clone(), stdin_content).await?;
                    return Ok(());
                } else {
                    // Headless mode from pipe
                    let _ = handle_fix(
                        vec![stdin_content],
                        cli.tools,
                        cli.remove,
                        cli.trace,
                        cli.agent,
                        cli.temperature,
                    )
                    .await;
                    return Ok(());
                }
            }

            // No input, show TUI
            if cli.restore.as_deref() == Some(RESTORE_PICKER_SENTINEL) {
                // Bare `--restore`: open the session picker
                handle_main(
                    cli.agent.clone(),
                    None,
                    Some(tui::app::InitialModal::SessionPicker),
                )
                .await?;
                return Ok(());
            }
            let restore_id = if cli.latest {
                match shai_core::session::SessionPersist::list_sessions() {
                    Ok(sessions) if !sessions.is_empty() => Some(sessions[0].session_id.clone()),
                    _ => {
                        eprintln!("No previous session found.");
                        return Ok(());
                    }
                }
            } else {
                cli.restore.clone()
            };
            handle_main(cli.agent.clone(), restore_id, None).await?;
        }
    }

    Ok(())
}

async fn default_config(default_config_url: Option<String>) {
    match ShaiConfig::load() {
        Ok(_) => return,
        Err(e) => {
            if let Ok(path) = ShaiConfig::config_path() {
                if path.exists() {
                    eprintln!(
                        "Warning: failed to parse config at {}: {}",
                        path.display(),
                        e
                    );
                    return;
                }
            }
        }
    }

    let default_url = match default_config_url {
        Some(url) => url,
        None => {
            "https://raw.githubusercontent.com/ovh/shai/refs/heads/main/.shai.config".to_string()
        }
    };

    let config = if let Ok(parsed_url) = default_url.parse() {
        ShaiConfig::pull_from_url(parsed_url)
            .await
            .unwrap_or_else(|_| ShaiConfig::default())
    } else {
        ShaiConfig::default()
    };

    // Сохранение best-effort: результат не проверяется.
    let _ = config.save();
}

async fn handle_main(
    agent_name: Option<String>,
    restore_session_id: Option<String>,
    initial_modal: Option<tui::app::InitialModal>,
) -> Result<(), Box<dyn std::error::Error>> {
    let mut app = App::new();
    if let Some(modal) = initial_modal {
        app.initial_modal = modal;
    }
    if let Err(e) = app.run(agent_name, restore_session_id).await {
        eprintln!("error: {}", e)
    }
    Ok(())
}

async fn handle_main_with_prompt(
    agent_name: Option<String>,
    prompt: String,
) -> Result<(), Box<dyn std::error::Error>> {
    let mut app = App::new();
    app.initial_prompt = Some(prompt);
    if let Err(e) = app.run(agent_name, None).await {
        eprintln!("error: {}", e)
    }
    Ok(())
}

async fn handle_config() -> Result<(), Box<dyn std::error::Error>> {
    let mut auth = AppAuth::new();
    auth.run().await;

    // Standalone entry point: the auth view enabled raw mode and hid the
    // cursor, restore both before handing the terminal back to the shell.
    // (When the auth view runs embedded via /auth, the main TUI owns those.)
    let _ = io::stdout().execute(cursor::Show);
    let _ = disable_raw_mode();
    Ok(())
}

async fn handle_fix(
    prompt: Vec<String>,
    tools: Option<String>,
    remove: Option<String>,
    trace: bool,
    agent_name: Option<String>,
    temperature: Option<f32>,
) -> Result<(), Box<dyn std::error::Error>> {
    let initial_trace: Vec<ChatMessage> = prompt
        .into_iter()
        .map(|p| ChatMessage::User {
            content: ChatMessageContent::Text(p),
            name: None,
        })
        .collect();

    let mut app = AppHeadless::new();
    if let Some(temp) = temperature {
        app.set_temperature(temp);
    }
    app.run(initial_trace, tools, remove, trace, agent_name)
        .await
}

fn show_version() -> Result<(), Box<dyn std::error::Error>> {
    println!(
        "{} version {}",
        env!("CARGO_PKG_NAME"),
        env!("CARGO_PKG_VERSION")
    );
    Ok(())
}

#[cfg(unix)]
fn run_pty(shell: Option<ShellType>, quiet: bool) -> Result<(), Box<dyn std::error::Error>> {
    if env::var("SHAI_SESSION_ID").is_ok() {
        eprintln!("Already inside a SHAI session");
        return Ok(());
    }

    let mut pty = ShaiPtyManager::new()?;
    let shell = get_shell(shell)?;
    pty.start_session(shell, quiet)?;
    Ok(())
}

#[cfg(unix)]
fn kill_pty() -> Result<(), Box<dyn std::error::Error>> {
    if env::var("SHAI_SESSION_ID").is_err() {
        eprintln!("Not currently inside a SHAI session");
        return Ok(());
    }

    // Unix FFI: PID родителя не проверяется на принадлежность SHAI.
    let ppid = unsafe { libc::getppid() };
    unsafe {
        libc::kill(ppid, libc::SIGHUP);
    }
    std::process::exit(0);
}

#[cfg(unix)]
fn pty_status() -> Result<(), Box<dyn std::error::Error>> {
    if env::var("SHAI_SESSION_ID").is_ok() {
        eprintln!("shAI is enabled");
    } else {
        eprintln!("shAI is disabled");
    }
    Ok(())
}

#[cfg(unix)]
pub fn handle_precmd(command: String) -> Result<(), Box<dyn std::error::Error>> {
    env::var("SHAI_SESSION_ID").ok().and_then(|session_id| {
        let client = ShaiSessionClient::new(&session_id);
        client
            .session_exists()
            .then(|| client.pre_command(&command))
    });
    Ok(())
}

#[cfg(unix)]
pub async fn handle_postcmd(
    exit_code: i32,
    command: String,
) -> Result<(), Box<dyn std::error::Error>> {
    env::var("SHAI_SESSION_ID").ok().and_then(|session_id| {
        let client = ShaiSessionClient::new(&session_id);
        client
            .session_exists()
            .then(|| client.post_command(exit_code, &command))
    });

    match exit_code {
        0 => {
            return Ok(());
        }
        code if code >= 128 => {
            return Ok(());
        }
        _ => {
            let last_terminal_output = env::var("SHAI_SESSION_ID").ok().and_then(|session_id| {
                let client = ShaiSessionClient::new(&session_id);
                client.session_exists().then(|| {
                    client
                        .get_last_commands(50)
                        .unwrap_or_else(|_| vec![].into())
                })
            });

            if let Some(cmd) = last_terminal_output {
                let trace = vec![ChatMessage::User {
                    content: ChatMessageContent::Text(cmd.export_as_text()),
                    name: None,
                }];

                let (llm, model) = ShaiConfig::get_llm().await?;

                enable_raw_mode().unwrap();
                let mut events = EventStream::new();
                let mut ticker = interval(Duration::from_millis(100));
                let spinner_chars = ['⠋', '⠙', '⠹', '⠸', '⠼', '⠴', '⠦', '⠧', '⠇', '⠏'];
                let mut spinner_index = 0;

                let mut clifix_task =
                    tokio::spawn(async move { clifix(Arc::new(llm), model, trace).await });

                // Одновременно ожидаем LLM-задачу, клавиатуру и тик spinner.
                let result = loop {
                    tokio::select! {
                        result = &mut clifix_task => {
                            break result.unwrap();
                        }

                        maybe_event = events.next() => {
                            if let Some(Ok(Event::Key(KeyEvent { code: KeyCode::Esc, .. }))) = maybe_event {
                                clifix_task.abort();
                                disable_raw_mode().unwrap();
                                eprintln!("\r\x1b[2K\x1b[2mCancelled.\x1b[0m");
                                return Ok(());
                            }
                        }

                        _ = ticker.tick() => {
                            eprint!("\r\x1b[2mAnalyzing command... {} (Press ESC to cancel)\x1b[0m", spinner_chars[spinner_index]);
                            io::stdout().flush().unwrap();
                            spinner_index = (spinner_index + 1) % spinner_chars.len();
                        }
                    }
                };

                disable_raw_mode().unwrap();
                eprint!("\r\x1b[2K");

                if let Ok(res) = result {
                    if let Some(rational) = &res.short_rational {
                        eprintln!("\n\x1b[2m{}\x1b[0m\n", rational);
                    }
                    eprintln!("\x1b[38;5;206m❯\x1b[0m \x1b[1m{}\x1b[0m", res.fixed_cli);
                    eprintln!("\n\x1b[2m ↵ Run • Esc / Ctrl+C Cancel\x1b[0m");

                    io::stdout().execute(cursor::MoveUp(3)).unwrap();
                    io::stdout()
                        .execute(cursor::MoveToColumn((res.fixed_cli.len() + 3) as u16))
                        .unwrap();
                    io::stdout().flush().unwrap();
                    enable_raw_mode().unwrap();

                    loop {
                        if let Ok(Event::Key(KeyEvent {
                            code, modifiers, ..
                        })) = event::read()
                        {
                            match (code, modifiers) {
                                (KeyCode::Enter, _) => {
                                    disable_raw_mode().unwrap();
                                    io::stdout().execute(cursor::MoveDown(3)).unwrap();
                                    io::stdout().execute(cursor::MoveToColumn(0)).unwrap();
                                    println!();

                                    // Исполняем предложенный текст только после Enter, с правами процесса.
                                    let mut cmd = Command::new("sh");
                                    cmd.arg("-c").arg(&res.fixed_cli);
                                    cmd.envs(env::vars());

                                    match cmd.status() {
                                        Ok(status) => {
                                            if status.success() {
                                                shell::rc::write_to_shell_history(&res.fixed_cli);
                                            }
                                        }
                                        Err(e) => eprintln!("Failed to execute command: {}\n", e),
                                    }
                                    break;
                                }
                                (KeyCode::Esc, _) => {
                                    disable_raw_mode().unwrap();
                                    println!();
                                    break;
                                }
                                (KeyCode::Char('c'), KeyModifiers::CONTROL) => {
                                    disable_raw_mode().unwrap();
                                    println!();
                                    eprintln!("Exiting...");
                                    std::process::exit(0);
                                }
                                _ => {}
                            }
                        }
                    }
                }
            }
        }
    }

    Ok(())
}

fn handle_import(overwrite: bool) -> Result<(), Box<dyn std::error::Error>> {
    let base = std::env::current_dir()?;
    match import::import_to_agents_md(&base, overwrite) {
        Ok((path, count)) => {
            println!(
                "\x1b[32m✓\x1b[0m Imported {} config(s) into {}",
                count,
                path.display()
            );
            Ok(())
        }
        Err(e) => {
            eprintln!("\x1b[31m✗\x1b[0m {}", e);
            std::process::exit(1);
        }
    }
}

async fn handle_serve(
    host: String,
    port: u16,
    // TODO: wire `--agent` to ServerConfig so the HTTP server uses it as default agent name
    _agent: Option<String>,
    ephemeral: bool,
    max_sessions: Option<usize>,
) -> Result<(), Box<dyn std::error::Error>> {
    // Initialize tracing for HTTP server logs
    tracing_subscriber::fmt()
        .with_target(false)
        .with_level(true)
        .with_env_filter("shai_http=debug")
        .init();

    println!("{}", logo_cyan());

    let addr = format!("{}:{}", host, port);
    let config = shai_http::ServerConfig::new(addr)
        .with_ephemeral(ephemeral)
        // None из CLI заменяет default Some(100) менеджера.
        .with_max_sessions(max_sessions);

    shai_http::start_server(config).await?;

    Ok(())
}

fn list_agents() {
    let agents = match AgentConfig::list_agents() {
        Ok(a) => a,
        Err(e) => {
            eprintln!("Failed to list agents: {}", e);
            return;
        }
    };

    if agents.is_empty() {
        println!("No custom agents found.");
        println!("Create agent configs in ~/.config/shai/agents/");
        return;
    }

    println!("Available agents:");
    let max_name_len = agents.iter().map(|name| name.len()).max().unwrap_or(0);

    for agent in agents {
        match AgentConfig::load(&agent) {
            Ok(config) => {
                println!(
                    "  \x1b[1m{:<width$}\x1b[0m \x1b[2m{}\x1b[0m",
                    agent,
                    config.description,
                    width = max_name_len
                );
            }
            Err(e) => {
                eprintln!(
                    "  \x1b[1m{:<width$}\x1b[0m \x1b[2m(config error: {})\x1b[0m",
                    agent,
                    e,
                    width = max_name_len
                );
            }
        }
    }
}

fn list_sessions() {
    match shai_core::session::SessionPersist::list_sessions() {
        Ok(sessions) => {
            if sessions.is_empty() {
                println!("No saved sessions found.");
                return;
            }

            println!("Saved sessions:");
            for session in &sessions {
                let id_short = &session.session_id[..8.min(session.session_id.len())];
                let name = session.name.as_deref().unwrap_or("unnamed");
                println!("  \x1b[1m{:<20}\x1b[0m \x1b[2m({})\x1b[0m", name, id_short);
            }
        }
        Err(e) => {
            eprintln!("Failed to list sessions: {}", e);
        }
    }
}

fn list_skills() {
    let skills = shai_core::tools::skills::discovery::discover_skills();
    if skills.is_empty() {
        println!("No skills found.");
        return;
    }

    println!("Available skills:");
    for skill in &skills {
        if skill.description.is_empty() {
            println!(
                "  \x1b[36m\u{2022}\x1b[0m {} \x1b[90m({})\x1b[0m",
                skill.name,
                skill.source()
            );
        } else {
            println!(
                "  \x1b[36m\u{2022}\x1b[0m \x1b[1m{}\x1b[0m \u{2014} {} \x1b[90m({})\x1b[0m",
                skill.name,
                skill.description,
                skill.source()
            );
        }
    }
}
