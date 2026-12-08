//! # Урок 16. Ошибки как данные: thiserror, Display и From
//!
//! Rust различает ожидаемые ошибки (Result) и аварийное завершение (panic).
//! Здесь AgentError — перечисление категорий ошибок агента: LLM, инструменты,
//! закрытая сессия, неверный ответ, отказ в разрешении, тайм-аут, конфигурация
//! и нарушение машины состояний. Некоторые варианты хранят String, а другие
//! не содержат дополнительной информации. Объявление enum не генерирует
//! ошибки само по себе: вызывающий код должен вернуть Err(...).
//!
//! #[derive(Error, Debug, Clone)] использует derive-макрос thiserror для
//! реализации стандартного Error и отображения через #[error(...)].
//! {0} в шаблоне сообщения обозначает первый позиционный аргумент варианта.
//! Debug предназначен для диагностики, Display — для человекочитаемого текста.
//! Clone нужен, в частности, чтобы сохранить возможность передать ошибку
//! и в событие, и в возвращаемый Result.
//!
//! AgentExecutionError — другой тип, сохраняющий LlmError как значение,
//! а не строку. Display реализован вручную через match и write!.
//! Formatter<'_> содержит выведенный компилятором lifetime; fmt::Result —
//! результат операции форматирования, не результат выполнения агента.
//! Пустой impl std::error::Error использует стандартные реализации методов:
//! source() здесь отдельно не переопределён, поэтому наличие вложенного
//! LlmError не означает автоматическое построение цепочки причин.
//!
//! From<LlmError> задаёт безопасное по типам преобразование через .into()
//! или через ? при подходящем Result. Это не преобразование автоматически
//! во все существующие типы ошибок. Сохранение категории важно для
//! обработчиков: PermissionDenied и TimeoutError требуют разных решений.

use shai_llm::provider::LlmError;
use thiserror::Error;

#[derive(Error, Debug, Clone)]
// Варианты без полезной нагрузки не требуют String при создании ошибки.
pub enum AgentError {
    #[error("Agent execution error: {0}")]
    ExecutionError(String),
    #[error("LLM error: {0}")]
    LlmError(String),
    #[error("Tool error: {0}")]
    ToolError(String),
    #[error("Agent session has been closed")]
    SessionClosed,
    #[error("Invalid response: {0}")]
    InvalidResponse(String),
    #[error("User interaction timeout")]
    UserTimeout,
    #[error("Permission denied")]
    PermissionDenied,
    #[error("User input cancelled")]
    UserInputCancelled,
    #[error("Configuration error: {0}")]
    ConfigurationError(String),
    #[error("Agent execution timed out")]
    TimeoutError,
    #[error("Maximum iterations reached")]
    MaxIterationsReached,
    #[error("Invalid state: {0}")]
    InvalidState(String),
    #[error("Invalid state transition: {0}")]
    InvalidStateTransition(String),
}

#[derive(Debug)]
// Здесь ошибка провайдера хранится как исходный тип LlmError.
pub enum AgentExecutionError {
    LlmError(LlmError),
    ToolError(String),
    TimeoutError,
    MaxIterationsReached,
    ConfigurationError(String),
}

// Реализация внешнего trait для собственного локального типа.
impl std::fmt::Display for AgentExecutionError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            AgentExecutionError::LlmError(e) => write!(f, "LLM error: {}", e),
            AgentExecutionError::ToolError(e) => write!(f, "Tool error: {}", e),
            AgentExecutionError::TimeoutError => write!(f, "Agent execution timed out"),
            AgentExecutionError::MaxIterationsReached => write!(f, "Maximum iterations reached"),
            AgentExecutionError::ConfigurationError(e) => write!(f, "Configuration error: {}", e),
        }
    }
}

// Marker-подобная реализация с методами по умолчанию, без собственного source().
impl std::error::Error for AgentExecutionError {}

// From определяет направление преобразования: LlmError → AgentExecutionError.
impl From<LlmError> for AgentExecutionError {
    fn from(error: LlmError) -> Self {
        AgentExecutionError::LlmError(error)
    }
}
