//! # Урок 154. FileEventLogger: подписчик событий и файловый журнал
//!
//! FileEventLogger хранит владеющий String с путём журнала.
//! new принимает impl Into<String>: вызывающий может передать
//! String или строковый литерал. Default выбирает agent_events.log.
//! Это отдельный потребитель AgentEvent, а не глобальный
//! tracing subscriber из logging.rs и не SessionPersist.
//!
//! write_event заимствует событие через &AgentEvent.
//! match исчерпывающе сопоставляет варианты enum и превращает
//! каждый из них в String. Поля извлекаются по ссылке благодаря
//! match ergonomics; .. позволяет не перечислять остальные поля.
//! format! создаёт владеющую строку, {:?} использует Debug,
//! {} использует Display. Формат зависит от реализации типов.
//! BrainResult содержит результат решения Brain; Debug может
//! показать полный ответ модели и аргументы инструментов.
//! ToolCallCompleted сохраняет имя, длительность и результат.
//! TokenUsage складывает input и output; cached показывается
//! отдельно, не прибавляется второй раз. Это арифметика u32,
//! а не вычисление стоимости запроса.
//! TodoUpdated сохраняет только число элементов списка.
//! Лог не является полной сериализацией всех полей AgentEvent.
//!
//! Utc::now фиксирует время записи, которое может отличаться
//! от timestamp внутри исходного события. Строка имеет точность
//! до миллисекунд, но не содержит явного суффикса часового пояса.
//! System clock может измениться; для измерения длительности
//! обычно используется Instant или другой монотонный источник.
//!
//! OpenOptions — builder для открытия файла. create(true)
//! создаёт отсутствующий файл, append(true) дописывает в конец,
//! не очищая предыдущие записи. Родительский каталог отдельно
//! не создаётся. as_bytes заимствует UTF-8 представление строки.
//! write_all пытается записать весь буфер, flush передаёт
//! буферизированные данные дальше, но не равен fsync.
//! let _ = ... намеренно игнорирует Result обеих операций.
//! Ошибка open также подавляется веткой if let Ok.
//! Поэтому журнал best-effort: он не гарантирует доставку
//! или сохранность каждого события. Нет блокировки, ротации,
//! лимита размера, явных прав файла или redaction.
//!
//! #[async_trait] реализует AgentEventHandler. handle_event
//! получает событие по значению и вызывает синхронный write_event.
//! Несмотря на async-сигнатуру, std::fs и std::io могут блокировать
//! поток runtime. Параллельные подписчики и записи не дают
//! строгой гарантии глобального порядка событий.
//! Вход пользователя, команды и результаты могут содержать
//! секреты; многострочные значения могут нарушать структуру
//! текстового журнала. Не следует считать этот файл безопасным
//! аудит-логом без отдельной политики доступа и хранения.
//! Исходная логика сохранена, запись реальных логов не выполнялась.

use crate::agent::{AgentEvent, AgentEventHandler};
use async_trait::async_trait;
use chrono::Utc;
use std::fs::OpenOptions;
use std::io::Write;

/// File logger that writes all agent events to a debug log file
pub struct FileEventLogger {
    log_path: String,
}

impl FileEventLogger {
    pub fn new(log_path: impl Into<String>) -> Self {
        Self {
            log_path: log_path.into(),
        }
    }

    fn write_event(&self, event: &AgentEvent) {
        // Время записи, не обязательно время возникновения события.
        let timestamp = Utc::now();
        let event_str = match event {
            AgentEvent::StatusChanged {
                old_status,
                new_status,
            } => {
                format!("StatusChanged: {:?} -> {:?}", old_status, new_status)
            }
            AgentEvent::ThinkingStart => "ThinkingStart".to_string(),
            AgentEvent::BrainResult {
                timestamp: event_time,
                thought,
            } => {
                format!("BrainResult: {:?} - {:?}", event_time, thought)
            }
            AgentEvent::ToolCallStarted {
                timestamp: event_time,
                call,
            } => {
                format!("ToolCallStarted: {:?} - {}", event_time, call.tool_name)
            }
            AgentEvent::ToolCallCompleted {
                duration,
                call,
                result,
                ..
            } => {
                format!(
                    "ToolCallCompleted: {} in {:?} - {:?}",
                    call.tool_name, duration, result
                )
            }
            AgentEvent::UserInput { input } => {
                format!("UserInput: {}", input)
            }
            AgentEvent::UserInputRequired {
                request_id,
                request,
            } => {
                format!("UserInputRequired: {} - {:?}", request_id, request)
            }
            AgentEvent::PermissionRequired {
                request_id,
                request,
            } => {
                format!("PermissionRequired: {} - {}", request_id, request.operation)
            }
            AgentEvent::Error { error } => {
                format!("Error: {}", error)
            }
            AgentEvent::Completed { success, message } => {
                format!("Completed: success={} - {}", success, message)
            }
            AgentEvent::TokenUsage {
                input_tokens,
                output_tokens,
                cached_tokens,
            } => {
                format!(
                    "Token Usage: input={} output={} cached={} total={}",
                    input_tokens,
                    output_tokens,
                    cached_tokens,
                    input_tokens + output_tokens
                )
            }
            AgentEvent::TodoUpdated { todos } => {
                format!("TodoUpdated: {} item(s)", todos.len())
            }
        };

        let log_line = format!(
            "[{}] {}\n",
            timestamp.format("%Y-%m-%d %H:%M:%S%.3f"),
            event_str
        );

        // Append-журнал best-effort: ошибка открытия не возвращается.
        if let Ok(mut file) = OpenOptions::new()
            .create(true)
            .append(true)
            .open(&self.log_path)
        {
            // Ошибки записи и flush намеренно игнорируются.
            let _ = file.write_all(log_line.as_bytes());
            let _ = file.flush();
        }
    }
}

#[async_trait]
impl AgentEventHandler for FileEventLogger {
    async fn handle_event(&self, event: AgentEvent) {
        self.write_event(&event);
    }
}

impl Default for FileEventLogger {
    fn default() -> Self {
        Self::new("agent_events.log")
    }
}
