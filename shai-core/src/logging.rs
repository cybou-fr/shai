//! # Урок 151. Tracing: события, spans, фильтры и ротация логов
//!
//! tracing разделяет Event (отдельное событие), Span (контекст
//! операции во времени) и Subscriber (получатель событий).
//! Layer добавляет фильтрацию/форматирование/вывод к registry.
//! Это структурированная диагностика, а не история ChatMessage
//! и не файловый журнал ошибок из shai-llm/src/logging.rs.
//!
//! ## Пользовательский форматтер
//!
//! ColoredFormatter — unit-like тип, реализующий FormatEvent<S,N>.
//! where ограничивает S интерфейсом Subscriber и LookupSpan,
//! N — FormatFields и 'static. for<'a> — higher-ranked bound:
//! соответствующий trait должен работать для любого lifetime 'a.
//! FmtContext предоставляет контекст форматирования, Writer<'_>
//! заимствует место вывода, Event<'_> — данные события.
//! fmt::Result позволяет распространять ошибки write! через ?.
//!
//! metadata.target() обозначает категорию/модуль события,
//! metadata.level() — уровень ERROR/WARN/INFO/DEBUG/TRACE.
//! Разные категории и уровни получают ANSI escape sequences.
//! ESC и код SGR изменяют цвет терминала, ESC[0m сбрасывает его.
//! UTC timestamp форматируется с миллисекундами.
//! ctx.format_fields(writer.by_ref(), event) передаёт поля
//! события стандартному форматтеру, не перемещая writer целиком.
//! Здесь нет отдельного удаления чувствительных полей или
//! санитизации всех управляющих символов в сообщениях.
//! Цвет — представление, а не степень достоверности события.
//!
//! ## Конфигурация
//!
//! LoggingConfig содержит уровень, необязательный путь,
//! флаги spans и JSON. Default задаёт off, None, false, false.
//! from_env читает SHAI_LOG_LEVEL, SHAI_LOG_FILE,
//! SHAI_LOG_SPANS, SHAI_LOG_JSON. Последние сравниваются с
//! точной строкой "true" без lowercase.
//! Методы level<S: Into<String>>, file_path<P: Into<PathBuf>>,
//! with_spans и json_format принимают mut self и возвращают Self.
//! Это consuming builder: передаём владение в цепочке,
//! а Into позволяет передать различные совместимые типы.
//! Отдельного build не требуется, init потребляет конфигурацию.
//!
//! ## Инициализация
//!
//! EnvFilter::from_default_env учитывает стандартное окружение
//! tracing, затем добавляется глобальный warn и директивы
//! конкретных целей SHAI с self.level.
//! parse выводит тип директивы из add_directive и возвращает
//! ошибку при неправильном синтаксисе. off для перечисленных
//! целей не обязательно означает отсутствие всех логов:
//! остальные цели могут оставаться на warn или под другими
//! директивами. FmtSpan::NEW | FmtSpan::CLOSE объединяет
//! флаги событий жизненного цикла spans; NONE отключает их.
//!
//! При Some(file_path) создаётся RollingFileAppender с DAILY,
//! родительским каталогом и именем файла. Это ежедневная
//! ротация, не автоматически ограниченный срок хранения.
//! Явного retention, лимита размера и отдельной политики
//! прав доступа здесь нет. Используется непосредственно
//! file_appender, без отдельной очереди non_blocking.
//! JSON-ветка использует .json(), текстовая отключает ANSI.
//! При None вывод идёт через стандартный writer fmt layer;
//! для текста используется ColoredFormatter и ANSI.
//!
//! try_init регистрирует глобальный subscriber.
//! Несмотря на комментарий о безопасных повторных вызовах,
//! повторная инициализация возвращает Err, а не успешный no-op.
//! Это глобальное состояние процесса, а не логгер на агента.
//! Логи могут содержать команды, данные файлов, параметры
//! инструментов и ошибки API. Ротация не заменяет redaction,
//! контроль доступа и политику хранения.
//! Исходный формат и логика сохранены.

use chrono;
use std::fmt;
use std::path::PathBuf;
use tracing::{Event, Subscriber};
use tracing_appender::rolling::{RollingFileAppender, Rotation};
use tracing_subscriber::{
    fmt::format::FmtSpan,
    fmt::{format::Writer, FormatEvent, FormatFields},
    layer::SubscriberExt,
    registry::LookupSpan,
    util::SubscriberInitExt,
    EnvFilter,
};

/// Custom formatter that colors different event types
struct ColoredFormatter;

// Generic-форматтер с ограничениями на subscriber и поля события.
impl<S, N> FormatEvent<S, N> for ColoredFormatter
where
    S: Subscriber + for<'a> LookupSpan<'a>,
    N: for<'a> FormatFields<'a> + 'static,
{
    fn format_event(
        &self,
        ctx: &tracing_subscriber::fmt::FmtContext<'_, S, N>,
        mut writer: Writer<'_>,
        event: &Event<'_>,
    ) -> fmt::Result {
        // Target и level — разные категории метаданных.
        let metadata = event.metadata();

        // Target colors (different from log level colors)
        let (target_color, message_color) = if metadata.target() == "agent::command" {
            ("\x1b[38;5;213m", "") // Bright pink for commands, normal message
        } else if metadata.target() == "agent::internal_event" {
            ("\x1b[38;5;51m", "") // Bright cyan for internal events, normal message
        } else if metadata.target() == "agent::public_event" {
            ("\x1b[38;5;226m", "") // Bright yellow for public events, normal message
        } else if metadata.target() == "agent::status" {
            ("\x1b[38;5;82m", "") // Bright lime green for status changes, normal message
        } else if metadata.target() == "misc" {
            ("\x1b[38;5;208m", "") // Bright orange for misc debugging, normal message
        } else if metadata.target() == "brain::coder" {
            ("\x1b[38;5;128m", "")
        } else {
            ("\x1b[2m", "\x1b[2m") // Dim for both target and message for other logs
        };

        // Level colors (standard tracing colors)
        let level_color = match *metadata.level() {
            tracing::Level::ERROR => "\x1b[31m", // Red
            tracing::Level::WARN => "\x1b[33m",  // Yellow
            tracing::Level::INFO => "\x1b[32m",  // Green
            tracing::Level::DEBUG => "\x1b[34m", // Blue
            tracing::Level::TRACE => "\x1b[35m", // Purple
        };

        // Format: [timestamp] [colored_level] [colored_target] colored_or_dim_message
        write!(
            writer,
            "{} ",
            chrono::Utc::now().format("%Y-%m-%dT%H:%M:%S%.3fZ")
        )?;
        write!(writer, "{}{:5}\x1b[0m ", level_color, metadata.level())?;
        write!(writer, "{}[{}]\x1b[0m ", target_color, metadata.target())?;
        write!(writer, "{}", message_color)?;
        // Переиспользуем writer через изменяемое заимствование.
        ctx.format_fields(writer.by_ref(), event)?;
        writeln!(writer, "\x1b[0m")?;

        Ok(())
    }
}

/// Logging configuration for the agent
#[derive(Debug, Clone)]
pub struct LoggingConfig {
    /// Log level filter (e.g., "debug", "info", "warn", "error")
    pub level: String,
    /// Optional file path for log output. If None, logs to stdout
    pub file_path: Option<PathBuf>,
    /// Whether to include spans in logs (for debugging performance)
    pub include_spans: bool,
    /// JSON format instead of human-readable
    pub json_format: bool,
}

impl Default for LoggingConfig {
    fn default() -> Self {
        Self {
            level: "off".to_string(),
            file_path: None,
            include_spans: false,
            json_format: false,
        }
    }
}

impl LoggingConfig {
    /// Create config from environment variables
    pub fn from_env() -> Self {
        Self {
            level: std::env::var("SHAI_LOG_LEVEL").unwrap_or_else(|_| "off".to_string()),
            file_path: std::env::var("SHAI_LOG_FILE").ok().map(PathBuf::from),
            include_spans: std::env::var("SHAI_LOG_SPANS")
                .map(|v| v == "true")
                .unwrap_or(false),
            json_format: std::env::var("SHAI_LOG_JSON")
                .map(|v| v == "true")
                .unwrap_or(false),
        }
    }

    /// Set log level
    pub fn level<S: Into<String>>(mut self, level: S) -> Self {
        self.level = level.into();
        self
    }

    /// Set log file path
    pub fn file_path<P: Into<PathBuf>>(mut self, path: P) -> Self {
        self.file_path = Some(path.into());
        self
    }

    /// Enable span logging
    pub fn with_spans(mut self, enable: bool) -> Self {
        self.include_spans = enable;
        self
    }

    /// Enable JSON format
    pub fn json_format(mut self, enable: bool) -> Self {
        self.json_format = enable;
        self
    }

    /// Initialize the global tracing subscriber (safe for multiple calls)
    pub fn init(self) -> Result<(), Box<dyn std::error::Error + Send + Sync>> {
        // Set default level for all modules, then override specific shai modules
        // Общие и целевые директивы фильтра применяются совместно.
        let filter = EnvFilter::from_default_env()
            .add_directive("warn".parse()?)
            .add_directive(format!("shai_core={}", self.level).parse()?)
            .add_directive(format!("brain::coder={}", self.level).parse()?)
            .add_directive(format!("brain::searcher={}", self.level).parse()?)
            .add_directive(format!("agent::command={}", self.level).parse()?)
            .add_directive(format!("agent::tool_completed={}", self.level).parse()?)
            .add_directive(format!("agent::internal_event={}", self.level).parse()?)
            .add_directive(format!("agent::public_event={}", self.level).parse()?)
            .add_directive(format!("agent::status={}", self.level).parse()?)
            .add_directive(format!("agent::loop={}", self.level).parse()?)
            .add_directive(format!("misc={}", self.level).parse()?);

        // Флаги создания и закрытия spans объединяются оператором OR.
        let span_events = if self.include_spans {
            FmtSpan::NEW | FmtSpan::CLOSE
        } else {
            FmtSpan::NONE
        };

        match self.file_path {
            Some(path) => {
                // Ежедневная ротация без отдельного retention в этом коде.
                let file_appender = RollingFileAppender::new(
                    Rotation::DAILY,
                    path.parent().unwrap_or_else(|| std::path::Path::new(".")),
                    path.file_name()
                        .unwrap_or_else(|| std::ffi::OsStr::new("agent.log")),
                );

                if self.json_format {
                    tracing_subscriber::registry()
                        .with(filter)
                        .with(
                            tracing_subscriber::fmt::layer()
                                .json()
                                .with_writer(file_appender)
                                .with_span_events(span_events),
                        )
                        .try_init()
                        .map_err(|_| "Failed to initialize subscriber (already set)")?;
                } else {
                    // File output without colors (colors don't work well in files)
                    tracing_subscriber::registry()
                        .with(filter)
                        .with(
                            tracing_subscriber::fmt::layer()
                                .with_writer(file_appender)
                                .with_span_events(span_events)
                                .with_ansi(false),
                        )
                        .try_init()
                        .map_err(|_| "Failed to initialize subscriber (already set)")?;
                }
            }
            None => {
                if self.json_format {
                    tracing_subscriber::registry()
                        .with(filter)
                        .with(
                            tracing_subscriber::fmt::layer()
                                .json()
                                .with_span_events(span_events),
                        )
                        .try_init()
                        .map_err(|_| "Failed to initialize subscriber (already set)")?;
                } else {
                    // Console output with custom colors
                    tracing_subscriber::registry()
                        .with(filter)
                        .with(
                            tracing_subscriber::fmt::layer()
                                .event_format(ColoredFormatter)
                                .with_ansi(true),
                        )
                        .try_init()
                        .map_err(|_| "Failed to initialize subscriber (already set)")?;
                }
            }
        }

        Ok(())
    }
}
