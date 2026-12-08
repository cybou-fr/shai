//! # Урок 05. Публичный интерфейс агента
//!
//! Этот mod.rs объединяет подсистемы агента. actions — действия;
//! agent — основная реализация; brain — интерфейс принятия решений;
//! builder — построение агента; claims — разрешения; error — ошибки;
//! events — события; output — вывод; protocol — команды и ответы;
//! states — машина состояний.
//!
//! #[cfg(test)] — условная компиляция: модуль tests включается при сборке
//! тестового варианта crate. В отличие от обычного if, решение принимается
//! компилятором, до запуска программы.
//!
//! pub use открывает удобные пути к существующим типам. Например,
//! shai_core::agent::AgentBuilder вместо более длинного пути через builder.
//! crate::logging начинается от корня текущего crate, а не от каталога
//! текущего файла. Повторный экспорт сохраняет идентичность типа.
//!
//! Различайте Agent/AgentCore (работа агента), AgentController/Request/Response
//! (управление им), AgentEvent (события), ClaimManager (разрешения) и
//! PublicAgentState (наблюдаемое состояние). Это не пять разных агентов:
//! это разные роли и границы взаимодействия.
//!
//! Порядок изучения: states/states.rs → protocol.rs → events.rs →
//! brain.rs → builder.rs → agent.rs → actions/.

pub mod actions;
pub mod agent;
pub mod brain;
pub mod builder;
pub mod claims;
pub mod error;
pub mod events;
pub mod output;
pub mod protocol;
pub mod states;

#[cfg(test)]
mod tests;

pub use agent::{Agent, AgentCore, AgentResult, TaskAgentResponse};
pub use agent::{ToolBudget, ToolCache, ToolCallInfo};
pub use states::{InternalAgentState, PublicAgentState};

pub use protocol::{AgentController, AgentRequest, AgentResponse};

pub use events::{
    closure_handler, AgentEvent, AgentEventHandler, ClosureHandler, DynEventHandler,
    InternalAgentEvent, PermissionRequest, PermissionResponse, UserRequest, UserResponse,
};
pub use output::StdoutEventManager;

pub use crate::logging::LoggingConfig;
pub use brain::{Brain, ThinkerContext, ThinkerDecision, ThinkerFlowControl, ToolBudgetRef};
pub use builder::AgentBuilder;
pub use claims::{ClaimManager, PermissionError};
pub use error::{AgentError, AgentExecutionError};
