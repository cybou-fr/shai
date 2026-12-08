//! # Урок 10. Paused: ожидание внешнего действия
//!
//! impl добавляет метод к AgentCore даже в отдельном файле: Rust разрешает
//! несколько блоков impl одного типа. &mut self — изменяемая ссылка;
//! event передаётся по значению, Result<(), AgentError> — тип результата.
//!
//! match является выражением: здесь он расположен последним в функции,
//! поэтому результат выбранной ветви становится результатом метода.
//! CancelTask тихо игнорируется, остальные внутренние события попадают
//! в ветку _ и журналируются через tracing::error!.
//!
//! В обеих ветвях возвращается Ok(()). В отличие от starting.rs и running.rs
//! здесь нет явной проверки self.state на Paused. Обработчик сам не
//! переключает состояние и не возобновляет агент. Для понимания того,
//! как пользовательский запрос возобновляет работу, нужно читать
//! основной цикл и protocol.rs. Логирование не равно возврату Err.

use crate::agent::{AgentCore, AgentError, InternalAgentEvent};
use tracing::error;

impl AgentCore {
    pub async fn state_pause_handle_event(
        &mut self,
        event: InternalAgentEvent,
    ) -> Result<(), AgentError> {
        // Каждая ветвь возвращает Result; точка с запятой не нужна.
        match event {
            InternalAgentEvent::CancelTask => {
                // Silently ignore
                Ok(())
            }
            _ => {
                // Paused state: All other events are illegal until user send something
                // ignore all events but log error
                error!(
                    "event {:?} unexpected in state {:?}",
                    event,
                    self.state.to_public()
                );
                Ok(())
            }
        }
    }
}
