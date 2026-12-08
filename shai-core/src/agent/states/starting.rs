//! # Урок 08. Инициализация и первые переходы
//!
//! use импортирует имена: super — родительский модуль, crate — корень
//! библиотеки. Внешние crates здесь предоставляют ChatMessage и logging.
//! impl AgentCore добавляет методы к существующему типу AgentCore.
//! async fn возвращает Future; .await ожидает его завершения и может
//! приостановить выполнение текущей задачи, не блокируя поток ожиданием.
//! &mut self — исключительное изменяемое заимствование экземпляра.
//! Result<(), AgentError> означает успех без полезного значения (())
//! или ошибку типа AgentError.
//!
//! let PATTERN = VALUE else { ... }; проверяет ожидаемый вариант enum.
//! Если он не Starting, возвращается InvalidState. match затем обрабатывает
//! AgentInitialized; остальные события журналируются, но не дают Err.
//!
//! handle_agent_initialized берёт clone() поля trace, затем read().await
//! получает guard чтения. guard.last() возвращает Option со ссылкой
//! на последнее сообщение (None, если история пуста). if let проверяет,
//! что последнее сообщение существует и имеет вариант ChatMessage::User.
//! Тогда выбирается Running; иначе Paused. Это проверка именно последнего
//! сообщения, а не поиск пользователя во всей истории.
//!
//! Не путать clone() дескриптора общего trace с копированием всей истории.
//! Guard чтения остаётся в области видимости метода, включая вызов set_state;
//! при анализе блокировок это важно учитывать.

use super::InternalAgentState;
use crate::agent::{AgentCore, AgentError, InternalAgentEvent};
use openai_dive::v1::resources::chat::ChatMessage;
use tracing::error;

impl AgentCore {
    pub async fn state_starting_handle_event(
        &mut self,
        event: InternalAgentEvent,
    ) -> Result<(), AgentError> {
        // Заимствуем состояние, проверяя инвариант входа в обработчик.
        let InternalAgentState::Starting = &self.state else {
            return Err(AgentError::InvalidState(format!(
                "state Starting expected but current state is : {:?}",
                self.state.to_public()
            )));
        };

        match event {
            InternalAgentEvent::AgentInitialized => {
                self.handle_agent_initialized().await;
            }
            _ => {
                // ignore all events but log error
                error!(
                    "event {:?} unexpected in state {:?}",
                    event,
                    self.state.to_public()
                );
            }
        }
        Ok(())
    }

    /// Handle agent initialization - move from Starting to Running or Paused based on goal
    async fn handle_agent_initialized(&mut self) {
        // Отдельное имя для общего дескриптора истории; затем берём guard.
        let trace = self.tool_ctx.trace.clone();
        let guard = trace.read().await;
        // Пустая история или последний ответ не от User ведут к паузе.
        if let Some(ChatMessage::User { .. }) = guard.last() {
            self.set_state(InternalAgentState::Running).await;
        } else {
            self.set_state(InternalAgentState::Paused).await;
        }
    }
}
