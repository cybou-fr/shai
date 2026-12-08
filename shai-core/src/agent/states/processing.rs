//! # Урок 11. Processing: результаты модели, инструменты и отмена
//!
//! InternalAgentEvent — enum событий. match позволяет извлечь поля
//! вариантов: BrainResult { result } и ToolsCompleted { any_denied }.
//! При CancelTask вызывается отдельный метод отмены; при BrainResult
//! управление передаётся process_next_step. В этих ветвях Result
//! возвращается непосредственно из вызванного async-метода.
//!
//! При завершении инструментов, если не было отказов, агент извлекает
//! список изменённых файлов через drain_edited_files().await. drain
//! по смыслу интерфейса забирает накопленные записи. is_empty() проверяет,
//! есть ли файлы для проверки. run_verification получает ссылки на
//! список, рабочий каталог и конфигурацию — владение ими не передаётся.
//!
//! if let Some(diagnostics) обрабатывает только наличие диагностики.
//! trace.write().await получает доступ для записи, push добавляет
//! системное сообщение в историю. Tool-сообщение здесь не используется:
//! ему потребовался бы соответствующий идентификатор вызова инструмента.
//! Системное сообщение сообщает модели результаты проверки; это не
//! автоматическое исправление файлов и не гарантия их корректности.
//!
//! Если хотя бы один инструмент получил отказ, состояние становится
//! Paused, иначе Running. Остальные события возвращают Ok(()) без действий.
//! cancel_task сопоставляет Processing и извлекает cancellation_token
//! по ссылке. cancel() подаёт сигнал кооперативной отмены, но не гарантирует
//! мгновенной остановки каждой задачи; её код должен учитывать этот сигнал.
//! Здесь не происходит явного перехода в Cancelled.

use super::InternalAgentState;
use crate::agent::{AgentCore, AgentError, InternalAgentEvent};
use crate::tools::fs::verification::run_verification;
use openai_dive::v1::resources::chat::{ChatMessage, ChatMessageContent};

impl AgentCore {
    pub async fn state_processing_handle_event(
        &mut self,
        event: InternalAgentEvent,
    ) -> Result<(), AgentError> {
        // Результат match является результатом всего метода.
        match event {
            InternalAgentEvent::CancelTask => self.cancel_task().await,
            InternalAgentEvent::BrainResult { result } => self.process_next_step(result).await,
            InternalAgentEvent::ToolsCompleted { any_denied } => {
                // После отказа не запускаем этот блок проверки файлов.
                if !any_denied {
                    let edited_files = self.tool_ctx.fs_operation_log.drain_edited_files().await;
                    if !edited_files.is_empty() {
                        if let Some(diagnostics) = run_verification(
                            &edited_files,
                            &self.tool_ctx.working_dir,
                            &self.tool_ctx.verification_config,
                        )
                        .await
                        {
                            // Inject as a System message: a Tool message would need a
                            // matching assistant tool_call id, which providers validate
                            // Добавляем диагностику в контекст следующего шага модели.
                            self.tool_ctx.trace.write().await.push(ChatMessage::System {
                                content: ChatMessageContent::Text(format!(
                                    "Post-edit verification reported diagnostics:\n\n{}",
                                    diagnostics
                                )),
                                name: None,
                            });
                        }
                    }
                }
                if any_denied {
                    self.set_state(InternalAgentState::Paused).await;
                } else {
                    self.set_state(InternalAgentState::Running).await;
                }
                Ok(())
            }
            _ => Ok(()),
        }
    }

    /// cancel all pending tasks
    async fn cancel_task(&mut self) -> Result<(), AgentError> {
        let InternalAgentState::Processing {
            cancellation_token, ..
        } = &self.state
        else {
            return Err(AgentError::InvalidState(format!(
                "state Processing expected but current state is : {:?}",
                self.state.to_public()
            )));
        };

        // Сигнал отмены, а не принудительное уничтожение задачи.
        cancellation_token.cancel();
        Ok(())
    }
}
