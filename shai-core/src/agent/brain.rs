//! # Урок 15. Brain: контракт принятия решений
//!
//! Brain — не конкретная языковая модель и не реализация HTTP-клиента.
//! Это trait, описывающий операцию принятия очередного решения агента.
//! Реализации можно искать в runners/. Отделение контракта от реализации
//! позволяет подменять стратегию, в том числе в тестах.
//!
//! ThinkerContext передаёт историю, доступные инструменты, способ вызова
//! инструментов, настройки сжатия контекста, temperature, режим планирования
//! и активные промпты. max_trace_chars — лимит символов по названию поля,
//! не число токенов LLM. f32 — 32-битное число с плавающей точкой;
//! bool — true/false. Arc<RwLock<HashMap<...>>> объединяет общее владение,
//! асинхронную блокировку читателей/писателя и словарь метаданных по строковому
//! ключу. Поэтому контекст не целиком независимая неизменяемая копия.
//!
//! ToolBudgetRef, несмотря на Ref в имени, не ссылка Rust: это struct
//! со значениями счётчиков и Option<usize>. Copy разрешает неявное
//! копирование при присваивании. Clone предоставляет явный clone().
//! Бюджет является снимком; фактическое изменение счётчика здесь не происходит.
//!
//! ThinkerDecision содержит сообщение, управление потоком и необязательный
//! кортеж трёх счётчиков токенов. Кортеж использует позиционные поля,
//! поэтому порядок важен: входные, выходные, кэшированные. new по умолчанию
//! выбирает паузу. Именованные конструкторы позволяют выражать намерение.
//! Если есть tool calls, управление потоком интерпретируется агентом отдельно
//! (см. actions/brain.rs). unwrap(self) здесь — собственный метод,
//! извлекающий сообщение; это не Option::unwrap и он не вызывает panic.
//!
//! next_step принимает &mut self, поэтому реализация может хранить и менять
//! своё состояние. ThinkerContext передаётся по значению. Result позволяет
//! сообщить об ошибке без паники. async_trait — атрибутный макрос внешнего
//! crate, а Send + Sync — требования к реализациям Brain.

use async_trait::async_trait;
use openai_dive::v1::resources::chat::ChatMessage;
use shai_llm::ToolCallMethod;
use std::sync::Arc;
use tokio::sync::RwLock;

use super::error::AgentError;
use crate::tools::types::AnyToolBox;

/// ThinkerContext is the agent internal state
// Контекст передаётся одним объектом вместо длинного списка аргументов.
pub struct ThinkerContext {
    pub trace: Vec<ChatMessage>,
    pub available_tools: AnyToolBox,
    pub method: ToolCallMethod,
    pub max_trace_chars: usize,
    pub temperature: f32,
    pub is_plan_mode: bool,
    pub active_prompts: Vec<String>,
    // Разделяемый словарь: доступ к данным требует блокировки.
    pub tool_call_metadata:
        Arc<RwLock<std::collections::HashMap<String, crate::agent::agent::ToolCallInfo>>>,
}

/// Read-only snapshot of tool call budget state, passed to the brain
/// alongside ThinkerContext so it can make budget-aware decisions.
#[derive(Clone, Copy)]
// Суффикс Ref — лишь имя; сам тип не содержит ссылки &T.
pub struct ToolBudgetRef {
    /// Number of tool calls made in the current turn
    pub count: usize,
    /// Maximum tool calls per turn (None = unlimited)
    pub max_calls: Option<usize>,
    /// Soft budget threshold (max_calls / 2). Warnings and critical notices are based on this.
    pub soft_limit: Option<usize>,
}

/// ThinkerFlowControl drives the agentic flow
#[derive(Debug, Clone)]
// Два варианта без полей выражают намерение продолжить или приостановить.
pub enum ThinkerFlowControl {
    AgentContinue,
    AgentPause,
}

/// This structure pilot the flow of the Agent
/// If tool_call are present in the chat message, the flow attribute is ignored
/// If no tool_call is present in the chat message, flow will pilot wether the agent pause or continue
#[derive(Debug, Clone)]
// Решение объединяет сообщение и управляющие метаданные.
pub struct ThinkerDecision {
    pub message: ChatMessage,
    pub flow: ThinkerFlowControl,
    pub token_usage: Option<(u32, u32, u32)>, // (input_tokens, output_tokens, cached_tokens)
}

impl ThinkerDecision {
    // Self — сокращение имени типа, для которого написан impl.
    pub fn new(message: ChatMessage) -> Self {
        ThinkerDecision {
            message,
            flow: ThinkerFlowControl::AgentPause,
            token_usage: None,
        }
    }

    pub fn agent_continue(message: ChatMessage) -> Self {
        ThinkerDecision {
            message,
            flow: ThinkerFlowControl::AgentContinue,
            token_usage: None,
        }
    }

    pub fn agent_pause(message: ChatMessage) -> Self {
        ThinkerDecision {
            message,
            flow: ThinkerFlowControl::AgentPause,
            token_usage: None,
        }
    }

    // Some((...)) — Option, внутри которого лежит кортеж из трёх u32.
    pub fn agent_continue_with_tokens(
        message: ChatMessage,
        input_tokens: u32,
        output_tokens: u32,
        cached_tokens: u32,
    ) -> Self {
        ThinkerDecision {
            message,
            flow: ThinkerFlowControl::AgentContinue,
            token_usage: Some((input_tokens, output_tokens, cached_tokens)),
        }
    }

    pub fn agent_pause_with_tokens(
        message: ChatMessage,
        input_tokens: u32,
        output_tokens: u32,
        cached_tokens: u32,
    ) -> Self {
        ThinkerDecision {
            message,
            flow: ThinkerFlowControl::AgentPause,
            token_usage: Some((input_tokens, output_tokens, cached_tokens)),
        }
    }

    // self по значению потребляет весь объект и перемещает его поле.
    pub fn unwrap(self) -> ChatMessage {
        self.message
    }
}

/// Core thinking interface - pure decision making
#[async_trait]
// Интерфейс не предписывает конкретного провайдера модели.
pub trait Brain: Send + Sync {
    /// This method is called at every step of the agent to decide next step
    /// note that if the message contains toolcall, it will always continue
    async fn next_step(
        &mut self,
        context: ThinkerContext,
        budget: ToolBudgetRef,
    ) -> Result<ThinkerDecision, AgentError>;
}
