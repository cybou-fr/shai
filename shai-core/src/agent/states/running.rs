//! # Урок 09. Running: запуск следующего шага
//!
//! Обработчик работает с изменяемым AgentCore и событием, переданным
//! по значению. let ... else проверяет внутреннее состояние; &self.state
//! заимствует его и не перемещает enum из структуры. В ветви else
//! format! строит String, который передаётся в AgentError::InvalidState.
//!
//! match event различает три случая: CancelTask игнорируется;
//! ThinkingStart вызывает spawn_next_step().await; _ соответствует всем
//! оставшимся вариантам и записывает диагностическое сообщение.
//! error! — макрос tracing, он журналирует ошибку, а не возвращает её
//! автоматически и не прекращает исполнение метода.
//!
//! В конце Ok(()) сообщает, что обработка завершилась без возвращённой
//! ошибки. Это не утверждение, что вся задача агента успешно выполнена.
//! Running и Processing — разные состояния: здесь выбирается запуск
//! следующего шага, а не обработка результата модели или инструментов.

use super::InternalAgentState;
use crate::agent::{AgentCore, AgentError, InternalAgentEvent};
use tracing::error;

impl AgentCore {
    pub async fn state_running_handle_event(
        &mut self,
        event: InternalAgentEvent,
    ) -> Result<(), AgentError> {
        // Несоответствие состояния — ошибка вызывающей логики.
        let InternalAgentState::Running = &self.state else {
            return Err(AgentError::InvalidState(format!(
                "state Running expected but current state is : {:?}",
                self.state.to_public()
            )));
        };

        match event {
            InternalAgentEvent::CancelTask => {
                // Silently ignore
            }
            InternalAgentEvent::ThinkingStart => {
                // Асинхронно инициируем следующий шаг агентного цикла.
                self.spawn_next_step().await;
            }
            _ => {
                // Running state: Most other events should be handled by main loop or are illegal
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
}
