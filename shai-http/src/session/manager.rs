//! # Урок 167. SessionManager: реестр агентов, конкуренция и лимиты
//!
//! SessionManagerConfig по умолчанию задаёт Some(100) активных
//! сессий и ephemeral=false. SessionManager содержит
//! Arc<tokio::sync::Mutex<HashMap<String, Arc<AgentSession>>>>.
//! Внешний Arc разделяет владение реестром с cleanup-задачами,
//! Mutex сериализует доступ к карте, внутренний Arc сохраняет
//! конкретную сессию при выдаче ссылки вызывающему.
//! Удаление из HashMap не обязательно уничтожает объект,
//! пока существуют другие Arc. Лимит считает записи карты,
//! не обязательно все выполняющиеся задачи и сетевые запросы.
//!
//! ## Создание агента
//!
//! create_session вызывает асинхронный AgentBuilder::create,
//! filter исключает имя "default", передавая None для
//! стандартного профиля. clone сохраняет имя для метаданных.
//! map_err превращает ошибку в AgentError::ExecutionError.
//! .sudo() включает прикладной режим разрешений агента;
//! это не root ОС, но существенная граница безопасности.
//! Если передана история, with_traces загружает её в builder.
//! После build получаются controller и broadcast receiver.
//!
//! logging_task подписывается через resubscribe и читает
//! while let Ok(event) = recv().await. Любая ошибка, включая
//! Lagged, завершает журналирование. agent_task запускает
//! agent.run().await и затем удаляет запись из реестра.
//! Обе задачи создаются до вставки AgentSession в HashMap.
//! При завершении слишком раннего агента или повторном
//! создании того же ID cleanup требует аккуратной проверки
//! идентичности объекта; код удаляет по имени, без проверки
//! поколения сессии.
//!
//! Вызов AgentSession::new передаёт logging_task перед agent_task,
//! тогда как сигнатура принимает agent_task перед logging_task.
//! Оба имеют JoinHandle<()>, поэтому компилятор не различит их.
//! Сейчас Drop прерывает оба, но имена полей оказываются
//! перепутаны; это риск при будущей раздельной обработке.
//!
//! ## Поиск и восстановление
//!
//! get_session сначала берёт Mutex карты, get находит ID,
//! clone возвращает Arc. Область фигурных скобок освобождает
//! guard до файлового чтения и создания нового агента.
//! При отсутствии записи SessionPersist::load_session читает
//! историю синхронно внутри async-функции.
//! Восстановление создаёт агента из переданного agent_name
//! и сохранённого trace с ephemeral=false, затем вставляет
//! его в карту. DTO сессии не сохраняет исходный профиль агента.
//! Параллельные восстановления одного ID могут одновременно
//! пройти проверку, создать несколько агентов и перезаписать
//! запись: нет повторной проверки или single-flight.
//! В этой ветке также не проверяются max_sessions и
//! ephemeral-only режим. Лимиты create_new_session поэтому
//! не являются глобальным инвариантом менеджера.
//! Ошибка чтения, отключённое persistence и неверный ID
//! сводятся к общему ExecutionError "Session not found".
//!
//! ## Создание новой сессии и отмена
//!
//! create_new_session проверяет ephemeral-only, затем берёт
//! Mutex и проверяет contains_key и max_sessions.
//! Guard удерживается через await create_session.
//! Это предотвращает гонку между обычными созданиями,
//! но длительная инициализация LLM/MCP задерживает
//! остальные операции с картой.
//! Проверяется только наличие ID в памяти; существование
//! сохранённого JSON с таким ID отдельно не проверяется.
//! Нет отдельной проверки допустимого формата ID на этом
//! уровне. SessionPersist проверяет ID при файловой операции.
//!
//! cancel_session клонирует Arc под lock карты и освобождает guard
//! до session.cancel().await. Другие сессии не блокируются этой операцией.
//! Отдельный Mutex контроллера остаётся: отмена активной сессии всё ещё
//! может ждать окончания текущего запроса. Новый тест проверяет реестр
//! во время ожидания подтверждения Terminate. Неизвестный ID возвращает Ok.
//! Несмотря на комментарий access control, реестр не связывает
//! сессию с пользователем или токеном доступа.
//! Нужны отдельная проверка владельца, квоты восстановления,
//! ограничение ожидания и согласованный cleanup.
//! Исправление освобождает реестр, но не меняет остальную семантику отмены.

use openai_dive::v1::resources::chat::ChatMessage;
use shai_core::agent::{Agent, AgentError};
use std::collections::HashMap;
use std::sync::Arc;
use tokio::sync::Mutex;
use tracing::{error, info};

use crate::session::{log_event, logger::colored_session_id};
use shai_core::agent::AgentBuilder;
use shai_core::session::SessionPersist;

use super::AgentSession;

/// Configuration for the session manager
#[derive(Clone, Debug)]
pub struct SessionManagerConfig {
    /// Maximum number of concurrent sessions (None = unlimited)
    pub max_sessions: Option<usize>,
    /// Whether sessions are ephemeral or background (ephemeral session is destroyed after a single query)
    pub ephemeral: bool,
}

impl Default for SessionManagerConfig {
    fn default() -> Self {
        Self {
            max_sessions: Some(100),
            ephemeral: false,
        }
    }
}

/// Session manager - manages multiple agent sessions by ID
/// Handles creation, deletion, and access control for sessions
pub struct SessionManager {
    sessions: Arc<Mutex<HashMap<String, Arc<AgentSession>>>>,
    max_sessions: Option<usize>,
    ephemeral: bool,
}

impl SessionManager {
    pub fn new(config: SessionManagerConfig) -> Self {
        Self {
            sessions: Arc::new(Mutex::new(HashMap::new())),
            max_sessions: config.max_sessions,
            ephemeral: config.ephemeral,
        }
    }

    async fn create_session(
        &self,
        http_request_id: &String,
        session_id: &str,
        agent_name: Option<String>,
        ephemeral: bool,
        trace: Option<Vec<ChatMessage>>,
    ) -> Result<Arc<AgentSession>, AgentError> {
        info!(
            "[{}] - {} Creating new session",
            http_request_id,
            colored_session_id(session_id)
        );

        // Build the agent with optional trace
        let mut builder = AgentBuilder::create(agent_name.clone().filter(|name| name != "default"))
            .await
            .map_err(|e| AgentError::ExecutionError(format!("Failed to create agent: {}", e)))?
            // Прикладной sudo не повышает права ОС, но снимает часть проверок агента.
            .sudo();

        if let Some(trace) = trace {
            builder = builder.with_traces(trace);
        }

        let mut agent = builder.build();

        let controller = agent.controller();
        let event_rx = agent.watch();

        // Spawn logging task alongside agent
        let mut event_for_logger = event_rx.resubscribe();
        let sid_for_logger = session_id.to_string();
        let logging_task = tokio::spawn(async move {
            // Любая ошибка recv завершает задачу логирования.
            while let Ok(event) = event_for_logger.recv().await {
                log_event(&event, &sid_for_logger);
            }
        });

        // Spawn agent task with cleanup logic
        let sessions_for_cleanup = self.sessions.clone();
        let sid_for_cleanup = session_id.to_string();
        let agent_task = tokio::spawn(async move {
            match agent.run().await {
                Ok(_) => {
                    info!(
                        "{} - Agent Terminated",
                        colored_session_id(&sid_for_cleanup)
                    );
                }
                Err(e) => {
                    error!(
                        "{} - Agent execution error: {}",
                        colored_session_id(&sid_for_cleanup),
                        e
                    );
                }
            }
            sessions_for_cleanup.lock().await.remove(&sid_for_cleanup);
            info!(
                "{} - Session removed from manager",
                colored_session_id(&sid_for_cleanup)
            );
        });

        let session = Arc::new(AgentSession::new(
            session_id.to_string(),
            controller,
            event_rx,
            // В сигнатуре new первым ожидается agent_task; типы совпадают.
            logging_task,
            agent_task,
            agent_name,
            ephemeral,
        ));

        Ok(session)
    }

    /// Get an existing session by ID
    /// If not in memory, attempts to load from disk using the provided agent_name
    /// Returns error if session doesn't exist in memory or on disk
    pub async fn get_session(
        &self,
        http_request_id: &str,
        session_id: &str,
        agent_name: String,
    ) -> Result<Arc<AgentSession>, AgentError> {
        // First check in-memory sessions
        {
            let sessions = self.sessions.lock().await;
            if let Some(session) = sessions.get(session_id) {
                info!(
                    "[{}] - {} Using existing in-memory session",
                    http_request_id,
                    colored_session_id(session_id)
                );
                return Ok(session.clone());
            }
        }

        // Try to load from disk
        // Восстановление с диска не проходит все проверки create_new_session.
        match SessionPersist::load_session(session_id) {
            Ok(session_data) => {
                info!(
                    "[{}] - {} Loading session from disk",
                    http_request_id,
                    colored_session_id(session_id)
                );

                // Restore the session with the saved trace
                let session = self
                    .create_session(
                        &http_request_id.to_string(),
                        session_id,
                        Some(agent_name),
                        false,                    // Loaded sessions are not ephemeral
                        Some(session_data.trace), // Initialize with saved trace
                    )
                    .await?;

                // Store in manager
                let mut sessions = self.sessions.lock().await;
                sessions.insert(session_id.to_string(), session.clone());

                Ok(session)
            }
            Err(e) => {
                error!("Failed to load session {} from disk: {}", session_id, e);
                Err(AgentError::ExecutionError(format!(
                    "Session not found: {}",
                    session_id
                )))
            }
        }
    }

    /// Create a new session with the given ID
    /// Returns error if session already exists
    pub async fn create_new_session(
        &self,
        http_request_id: &str,
        session_id: &str,
        agent_name: Option<String>,
        ephemeral: bool,
    ) -> Result<Arc<AgentSession>, AgentError> {
        // Check if ephemeral-only mode is enforced
        if self.ephemeral && !ephemeral {
            return Err(AgentError::ExecutionError(
                "Only Ephemeral session are authorized on this server".to_string(),
            ));
        }

        // Эксклюзивный доступ к реестру.
        let mut sessions = self.sessions.lock().await;

        // Check if session already exists
        if sessions.contains_key(session_id) {
            return Err(AgentError::ExecutionError(format!(
                "Session already exists: {}",
                session_id
            )));
        }

        // Check max sessions limit (counts both ephemeral and non-ephemeral)
        if let Some(max) = self.max_sessions {
            if sessions.len() >= max {
                return Err(AgentError::ExecutionError(format!(
                    "Maximum number of sessions reached: {}",
                    max
                )));
            }
        }

        let session = self
            .create_session(
                &http_request_id.to_string(),
                session_id,
                agent_name,
                ephemeral,
                None,
            )
            .await?;

        // Store all sessions in hashmap (ephemeral sessions will be automatically cleaned up when agent terminates)
        sessions.insert(session_id.to_string(), session.clone());

        Ok(session)
    }

    /// Cancel a session (stop the agent)
    pub async fn cancel_session(
        &self,
        http_request_id: &String,
        session_id: &str,
    ) -> Result<(), AgentError> {
        // Клонирование Arc освобождает Mutex реестра до await отмены.
        // Do not hold the registry lock while waiting for the agent to stop.
        let session = self.sessions.lock().await.get(session_id).cloned();
        if let Some(session) = session {
            session.cancel(http_request_id).await?;
        }
        Ok(())
    }

    /// Get the number of active sessions
    pub async fn session_count(&self) -> usize {
        self.sessions.lock().await.len()
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use shai_core::agent::{AgentController, AgentRequest, AgentResponse};
    use tokio::sync::{broadcast, mpsc};

    #[tokio::test]
    async fn cancellation_releases_registry_before_waiting_for_agent() {
        let manager = SessionManager::new(SessionManagerConfig::default());
        let (txcmd, mut rxcmd) = mpsc::unbounded_channel();
        let (_event_tx, event_rx) = broadcast::channel(1);

        let session = Arc::new(AgentSession::new(
            "test-session".to_string(),
            AgentController { txcmd },
            event_rx,
            tokio::spawn(std::future::pending::<()>()),
            tokio::spawn(std::future::pending::<()>()),
            None,
            false,
        ));
        manager
            .sessions
            .lock()
            .await
            .insert(session.session_id.clone(), session);

        let request_id = "test-request".to_string();
        let cancellation = manager.cancel_session(&request_id, "test-session");
        futures::pin_mut!(cancellation);

        // Poll until the controller is waiting for the termination acknowledgement.
        assert!(futures::poll!(&mut cancellation).is_pending());
        let command = rxcmd.try_recv().expect("expected termination command");
        assert!(matches!(command.command, AgentRequest::Terminate));

        // The global registry must remain available while termination is pending.
        assert!(manager.sessions.try_lock().is_ok());
        assert_eq!(manager.session_count().await, 1);

        command.backchannel.send(AgentResponse::Ack).unwrap();
        cancellation.await.unwrap();
    }

    #[tokio::test]
    async fn cancelling_an_unknown_session_remains_a_no_op() {
        let manager = SessionManager::new(SessionManagerConfig::default());
        manager
            .cancel_session(&"test-request".to_string(), "unknown-session")
            .await
            .unwrap();
        assert_eq!(manager.session_count().await, 0);
    }
}
