//! # Урок 204. AgentHandler: единый интерфейс потребителей событий
//!
//! Trait объявляет async fn handle_event(&mut self, event: &AgentEvent).
//! &mut self разрешает изменять локальную проекцию, &AgentEvent
//! позволяет нескольким обработчикам последовательно читать событие
//! без передачи владения. async_trait преобразует async-сигнатуру
//! в Future, пригодную для общего trait-контракта.
//! Сам trait не создаёт очередь, task или параллельный исполнитель.
//! Реализации AgentState и RenderManager вызываются в App через await
//! одна за другой. Возвращаемый unit не предоставляет Result,
//! поэтому ошибки должны обрабатываться внутри реализации
//! или передаваться другим механизмом.
//! Не путайте его с AgentEventHandler ядра, получающим событие
//! по значению. Это отдельная граница интерфейса CLI.

use shai_core::agent::events::AgentEvent;

#[async_trait::async_trait]
pub trait AgentHandler {
    async fn handle_event(&mut self, event: &AgentEvent);
}
