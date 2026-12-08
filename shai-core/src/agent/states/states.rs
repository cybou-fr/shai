//! # Урок 07. Enum, состояние и граница публичного API
//!
//! enum — тип с конечным набором вариантов. Вариант может содержать
//! собственные поля, например Processing хранит имя задачи, отметку
//! времени и токен отмены. В каждый момент значение enum имеет один вариант.
//! DateTime<Utc> — обобщённый тип времени с зоной UTC. CancellationToken
//! позволяет кооперативно сигнализировать асинхронной работе об отмене.
//!
//! InternalAgentState хранит рабочие данные. PublicAgentState — снимок
//! для внешних наблюдателей, без токена отмены. У публичного enum есть
//! Cancelled, но текущий to_public не производит его из внутреннего enum.
//! Не следует путать этот факт с доказательством, что отмена невозможна.
//!
//! #[derive(Debug, Clone)] просит компилятор сгенерировать реализации
//! стандартных traits. Debug нужен для диагностического форматирования
//! {:?}; Clone позволяет явно получить копию значения, включая String.
//! Display реализуется вручную: форматирование {} даёт короткие английские
//! метки, не полное диагностическое представление.
//!
//! to_public принимает &self — заимствует объект для чтения, не перемещая
//! его. match сопоставляет варианты; { .. } игнорирует ненужные поля.
//! clone() создаёт независимую строку; *success разыменовывает &bool,
//! а *tools_exec_at копирует значение времени. Это позволяет сохранить
//! исходное внутреннее состояние у агента.
//!
//! Важно: Completed { success: false } и Failed отображаются как "failed",
//! хотя варианты enum различаются. Строка Display не заменяет сам enum.

use chrono::{DateTime, Utc};
use tokio_util::sync::CancellationToken;

/// Internal agent status (contains channels and sync primitives)
// Внутренний тип намеренно не обязан реализовывать Clone.
#[derive(Debug)]
pub enum InternalAgentState {
    /// Agent is starting up
    Starting,
    /// Agent is actively running,
    Running,
    /// Executing, might be doing multiple things at once
    // Именованные поля варианта существуют только в состоянии Processing.
    Processing {
        task_name: String,
        tools_exec_at: DateTime<Utc>,
        cancellation_token: CancellationToken,
    },
    /// Agent execution is paused
    Paused,
    /// Agent completed successfully
    Completed { success: bool },
    /// Agent failed with error
    Failed { error: String },
}

/// Public agent status (clean version without internal channels/sync primitives)
#[derive(Debug, Clone)]
pub enum PublicAgentState {
    /// Agent is starting up
    Starting,
    /// Agent is actively running
    Running,
    /// Agent is thinking
    Processing {
        task_name: String,
        tools_exec_at: DateTime<Utc>,
    },
    /// Agent execution is paused
    Paused,
    /// Agent completed successfully
    Completed { success: bool },
    /// Agent was cancelled
    Cancelled,
    /// Agent failed with error
    Failed { error: String },
}

// Trait Display связывает тип с пользовательским форматированием {}.
impl std::fmt::Display for PublicAgentState {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            PublicAgentState::Starting => write!(f, "starting"),
            PublicAgentState::Running => write!(f, "running"),
            PublicAgentState::Processing { .. } => write!(f, "processing"),
            PublicAgentState::Paused => write!(f, "paused"),
            PublicAgentState::Completed { success } => {
                write!(f, "{}", if *success { "completed" } else { "failed" })
            }
            PublicAgentState::Cancelled => write!(f, "cancelled"),
            PublicAgentState::Failed { .. } => write!(f, "failed"),
        }
    }
}

impl InternalAgentState {
    /// Convert internal status to public status (removing channels and sync primitives)
    pub fn to_public(&self) -> PublicAgentState {
        // Сопоставление исчерпывающее: новый вариант потребует обновить match.
        match self {
            InternalAgentState::Starting => PublicAgentState::Starting,
            InternalAgentState::Running => PublicAgentState::Running,
            InternalAgentState::Processing {
                task_name,
                tools_exec_at,
                ..
            } => PublicAgentState::Processing {
                task_name: task_name.clone(),
                tools_exec_at: *tools_exec_at,
            },
            InternalAgentState::Paused => PublicAgentState::Paused,
            InternalAgentState::Completed { success } => {
                PublicAgentState::Completed { success: *success }
            }
            InternalAgentState::Failed { error } => PublicAgentState::Failed {
                error: error.clone(),
            },
        }
    }
}
