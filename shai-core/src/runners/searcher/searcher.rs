//! # Урок 109. SearcherBrain: исследовательский агент и границы возможностей
//!
//! SearcherBrain содержит Arc<LlmClient> и String model.
//! Clone разделяет владение клиентом, копируя имя модели.
//! new переносит аргументы в поля. Это более простая конфигурация
//! чем у CoderBrain: нет поля cached_prompt или temperature.
//!
//! ## Запрос к модели
//!
//! Внутренний chat_with_tools получает Vec<ChatMessage> по значению,
//! ссылку на Vec<Arc<dyn AnyTool>> и ChatCompletionToolChoice.
//! Для просмотра коллекции было бы достаточно &[Arc<dyn AnyTool>],
//! но текущая сигнатура принимает &Vec. map вызывает to_openai
//! у каждого инструмента, collect::<Vec<_>>() собирает схемы.
//! Схемы описывают параметры модели, не исполняют инструменты.
//! Builder задаёт фиксированную temperature 0.1, режим выбора
//! инструментов, историю и модель. Ошибки build преобразуются
//! в AgentError::LlmError через map_err и ?.
//!
//! Метод вызывает llm.chat(request), а не внешний интерфейс
//! LlmClient::chat_with_tools, используемый CoderBrain.
//! Совместимость форматов и конкретных провайдеров зависит
//! от реализации LlmClient и их поддержки tool calling.
//! choices[0].message.clone() предполагает непустой ответ:
//! пустой choices может вызвать panic.
//! Возвращаемый ChatMessage содержит решение модели, но не usage,
//! поэтому данный путь не добавляет статистику токенов в решение.
//!
//! ## Brain::next_step
//!
//! #[async_trait] реализует общий асинхронный контракт Brain.
//! &mut self соответствует trait, даже если локальный кэш отсутствует.
//! Контекст передаётся по значению, trace.clone создаёт локальную
//! копию истории. При max_trace_chars > 0 карта метаданных
//! клонируется из RwLock и применяется Compacter.
//! Сокращение старых результатов не гарантирует размер полного
//! запроса в токенах, как описано в compacter/trace.rs.
//!
//! trace.insert(0, System { ... }) добавляет вновь сформированный
//! поисковый промпт перед историей. В отличие от CoderBrain,
//! searcher_next_step вызывается на каждом шаге и заново собирает
//! окружение. В chat_with_tools используется Auto: модель сама
//! решает, запрашивать ли инструмент.
//! Если Assistant не содержит tool calls, возвращается agent_pause;
//! в ином случае agent_continue. Наличие или отсутствие вызовов
//! не является независимой проверкой достижения цели.
//!
//! _budget не используется в этом Brain. Также данный путь не
//! подставляет context.temperature, method, active_prompts,
//! is_plan_mode или динамический блок Todo в системный промпт.
//! Это не означает, что весь AgentCore игнорирует бюджет
//! или режим планирования: исполнитель имеет свои проверки.
//! Здесь сравнивается только подготовка решения Searcher и Coder.
//!
//! ## Фабрика и полномочия
//!
//! searcher возвращает impl Agent — непрозрачный конкретный тип,
//! реализующий общий интерфейс, а не Box<dyn Agent>.
//! Создаётся Arc<TodoStorage>; оба Todo-инструмента получают клон
//! этого Arc, поэтому разделяют список задач.
//! ReadTool получает собственный FsOperationLog.
//! Vec<Box<dyn AnyTool>> хранит разнородные объекты за trait object.
//! AgentBuilder связывает Brain и toolbox, затем build создаёт агента.
//!
//! В фабрике есть Fetch, Find, Ls, Read, TodoRead, TodoWrite.
//! Bash, Edit и Write отсутствуют. Это уменьшает доступную
//! поверхность действий, но Fetch поддерживает POST/PUT/DELETE,
//! а TodoWrite меняет состояние процесса. Следовательно,
//! комментарий "Only read-only tools" не является строгой
//! гарантией отсутствия побочных эффектов.
//! Нужны правила доступа на уровне конкретной операции.
//! Данные файлов и сетевых ответов могут быть недоверенными;
//! они не должны расширять полномочия агента.
//! Код в этом проходе только документирован.

use std::sync::Arc;

use async_trait::async_trait;
use openai_dive::v1::resources::chat::{
    ChatCompletionParametersBuilder, ChatCompletionToolChoice, ChatMessage, ChatMessageContent,
};
use shai_llm::client::LlmClient;

use crate::agent::brain::ThinkerDecision;
use crate::agent::{Agent, AgentBuilder, AgentError, Brain, ThinkerContext};
use crate::runners::compacter::compact_trace_if_needed;
use crate::tools::{
    AnyTool, FetchTool, FindTool, LsTool, ReadTool, TodoReadTool, TodoStorage, TodoWriteTool,
};

use super::prompt::searcher_next_step;

#[derive(Clone)]
// Общее владение API-клиентом и идентификатор выбранной модели.
pub struct SearcherBrain {
    pub llm: Arc<LlmClient>,
    pub model: String,
}

impl SearcherBrain {
    pub fn new(llm: Arc<LlmClient>, model: String) -> Self {
        Self { llm, model }
    }

    /// Generic method to make LLM requests with custom system prompts and tools
    // Внутренний helper строит запрос с доступными схемами инструментов.
    async fn chat_with_tools(
        &self,
        messages: Vec<ChatMessage>,
        tools: &Vec<Arc<dyn AnyTool>>,
        tool_choice: ChatCompletionToolChoice,
    ) -> Result<ChatMessage, AgentError> {
        let request = ChatCompletionParametersBuilder::default()
            .model(&self.model)
            .messages(messages)
            // Преобразуем описания инструментов в формат Chat API.
            .tools(tools.iter().map(|t| t.to_openai()).collect::<Vec<_>>())
            .tool_choice(tool_choice)
            // Фиксированная температура данного runner.
            .temperature(0.1f32)
            .build()
            .map_err(|e| AgentError::LlmError(e.to_string()))?;

        let response = self
            .llm
            .chat(request)
            .await
            .map_err(|e| AgentError::LlmError(shai_llm::describe_llm_error(&e.to_string())))?;

        // Предполагаем, что провайдер вернул хотя бы один вариант.
        Ok(response.choices[0].message.clone())
    }
}

#[async_trait]
impl Brain for SearcherBrain {
    async fn next_step(
        &mut self,
        context: ThinkerContext,
        _budget: crate::agent::brain::ToolBudgetRef,
    ) -> Result<ThinkerDecision, AgentError> {
        // Подготавливаем локальную копию истории для запроса.
        let mut trace = context.trace.clone();

        // Same session-level compaction as CoderBrain so max_trace_chars applies
        // to searcher LLM requests.
        if context.max_trace_chars > 0 {
            // Снимок метаданных для связи результатов с их вызовами.
            let metadata = context.tool_call_metadata.read().await.clone();
            compact_trace_if_needed(&mut trace, context.max_trace_chars, &metadata);
        }

        // Системный промпт вычисляется заново на каждом шаге.
        trace.insert(
            0,
            ChatMessage::System {
                content: ChatMessageContent::Text(searcher_next_step()),
                name: None,
            },
        );
        let brain_decision = self
            .chat_with_tools(
                trace,
                &context.available_tools,
                // Auto не требует обязательного вызова инструмента.
                ChatCompletionToolChoice::Auto,
            )
            .await?;

        // stop here if there's no other tool calls
        if let ChatMessage::Assistant { tool_calls, .. } = &brain_decision {
            // Отсутствие tool calls ведёт к паузе, не доказывая завершение цели.
            if tool_calls.as_ref().is_none_or(|calls| calls.is_empty()) {
                return Ok(ThinkerDecision::agent_pause(brain_decision));
            }
        }

        Ok(ThinkerDecision::agent_continue(brain_decision))
    }
}

// Фабрика возвращает конкретный тип, скрытый за impl Agent.
pub fn searcher(llm: Arc<LlmClient>, model: String) -> impl Agent {
    // Create shared storage for todo tools
    // Один список задач для обоих Todo-инструментов.
    let todo_storage = Arc::new(TodoStorage::new());

    // Only read-only tools for the searcher
    // Fetch умеет менять удалённое состояние; read-only здесь не строгий запрет.
    let fetch = Box::new(FetchTool::new());
    let find = Box::new(FindTool::new());
    let ls = Box::new(LsTool::new());
    let read = Box::new(ReadTool::new(Arc::new(crate::tools::FsOperationLog::new())));
    let todoread = Box::new(TodoReadTool::new(todo_storage.clone()));
    let todowrite = Box::new(TodoWriteTool::new(todo_storage.clone()));
    // Гетерогенная коллекция инструментов через динамический интерфейс.
    let toolbox: Vec<Box<dyn AnyTool>> = vec![fetch, find, ls, read, todoread, todowrite];

    AgentBuilder::with_brain(Box::new(SearcherBrain {
        llm: llm.clone(),
        model,
    }))
    .tools(toolbox)
    .build()
}
