//! # Урок 178. SimpleFormatter: сериализация событий и потеря типов
//!
//! SimpleFormatter хранит model и реализует EventFormatter
//! с Output=MultiModalStreamingResponse. Каждое событие
//! получает session_id и метку модели. Это идентификатор
//! сессии, не уникальный ID отдельного события.
//!
//! BrainResult с Assistant Text возвращает assistant.
//! Другие роли и нетекстовые части пропускаются.
//! Ошибка Brain превращается в assistant="Error: ...",
//! тогда как AgentEvent::Error заполняет result.error.
//! Completed возвращает message без проверки success.
//! Клиенту нужно учитывать, что текст может быть повторным,
//! а не очередной токенной delta. Paused не форматируется,
//! но общий helper может завершить поток при этом статусе.
//!
//! ToolCallStarted содержит имя и args, без результата.
//! ToolCallCompleted сопоставляет Success/Error/Denied:
//! Success копирует output одновременно в call.output
//! и result.text, что дублирует данные в JSON.
//! Error и Denied помещают текст ошибки в result.error
//! и пустую строку в call.output. Нет исходного tool_call_id:
//! если несколько одноимённых вызовов выполняются параллельно,
//! сопоставление старта и результата может быть неоднозначным.
//! Поля image/speech/text_stream/other/extra остаются None.
//! Нет переноса длительности, usage и признака success
//! терминального события.
//!
//! parameters_to_args принимает &Value. Для Object перебирает
//! пары, сохраняет строку без внешних JSON-кавычек,
//! а другие значения сериализует через serde_json::to_string.
//! Необъектный аргумент помещается под ключом "params".
//! HashMap не гарантирует порядок ключей; результат типизирован
//! как String, поэтому обратное преобразование не сохраняет
//! исходные типы JSON. Например true и "true" могут стать
//! одинаковым текстом. Это удобный display-контракт,
//! но не обратимое кодирование аргументов.
//! Передача параметров и полного результата наружу может
//! раскрывать чувствительные данные. Redaction здесь нет.
//! Код сохранён; сетевые запросы не выполнялись.

use async_trait::async_trait;
use openai_dive::v1::resources::chat::{ChatMessage, ChatMessageContent};
use shai_core::agent::AgentEvent;
use std::collections::HashMap;

use super::types::{MultiModalStreamingResponse, ToolCall, ToolCallResult};
use crate::streaming::EventFormatter;

/// Formatter for Simple API multimodal responses
pub struct SimpleFormatter {
    pub model: String,
}

impl SimpleFormatter {
    pub fn new(model: String) -> Self {
        Self { model }
    }
}

#[async_trait]
impl EventFormatter for SimpleFormatter {
    type Output = MultiModalStreamingResponse;

    async fn format_event(&mut self, event: AgentEvent, session_id: &str) -> Option<Self::Output> {
        match event {
            AgentEvent::BrainResult { thought, .. } => {
                match thought {
                    Ok(msg) => {
                        // Extract text content from the ChatMessage
                        let text_content = match &msg {
                            ChatMessage::Assistant {
                                content: Some(ChatMessageContent::Text(text)),
                                ..
                            } => Some(text.clone()),
                            _ => None,
                        };

                        if let Some(text) = text_content {
                            return Some(MultiModalStreamingResponse {
                                id: session_id.to_string(),
                                model: self.model.clone(),
                                assistant: Some(text),
                                call: None,
                                result: None,
                            });
                        }
                        None
                    }
                    Err(err) => {
                        // Format error as assistant message
                        Some(MultiModalStreamingResponse {
                            id: session_id.to_string(),
                            model: self.model.clone(),
                            assistant: Some(format!("Error: {}", err)),
                            call: None,
                            result: None,
                        })
                    }
                }
            }
            AgentEvent::ToolCallStarted { call, .. } => Some(MultiModalStreamingResponse {
                id: session_id.to_string(),
                model: self.model.clone(),
                assistant: None,
                call: Some(ToolCall {
                    tool: call.tool_name.clone(),
                    args: parameters_to_args(&call.parameters),
                    output: None,
                }),
                result: None,
            }),
            AgentEvent::ToolCallCompleted { call, result, .. } => {
                use shai_core::tools::ToolResult;

                // Переводим статус и текст в собственный DTO Simple API.
                let (tool_result, output_str) = match &result {
                    ToolResult::Success { output, .. } => (
                        ToolCallResult {
                            text: Some(output.clone()),
                            text_stream: None,
                            image: None,
                            speech: None,
                            other: None,
                            error: None,
                            extra: None,
                        },
                        output.clone(),
                    ),
                    ToolResult::Error { error, .. } => (
                        ToolCallResult {
                            text: None,
                            text_stream: None,
                            image: None,
                            speech: None,
                            other: None,
                            error: Some(error.clone()),
                            extra: None,
                        },
                        String::new(),
                    ),
                    ToolResult::Denied => (
                        ToolCallResult {
                            text: None,
                            text_stream: None,
                            image: None,
                            speech: None,
                            other: None,
                            error: Some("Tool call denied".to_string()),
                            extra: None,
                        },
                        String::new(),
                    ),
                };

                Some(MultiModalStreamingResponse {
                    id: session_id.to_string(),
                    model: self.model.clone(),
                    assistant: None,
                    call: Some(ToolCall {
                        tool: call.tool_name.clone(),
                        args: parameters_to_args(&call.parameters),
                        output: Some(output_str),
                    }),
                    result: Some(tool_result),
                })
            }
            AgentEvent::Completed { message, .. } => Some(MultiModalStreamingResponse {
                id: session_id.to_string(),
                model: self.model.clone(),
                assistant: Some(message),
                call: None,
                result: None,
            }),
            AgentEvent::Error { error } => Some(MultiModalStreamingResponse {
                id: session_id.to_string(),
                model: self.model.clone(),
                assistant: None,
                call: None,
                result: Some(ToolCallResult {
                    text: None,
                    text_stream: None,
                    image: None,
                    speech: None,
                    other: None,
                    error: Some(error),
                    extra: None,
                }),
            }),
            _ => None,
        }
    }
}

/// Convert serde_json::Value parameters to HashMap<String, String>
fn parameters_to_args(params: &serde_json::Value) -> HashMap<String, String> {
    let mut args = HashMap::new();

    match params {
        serde_json::Value::Object(map) => {
            for (key, value) in map {
                let value_str = match value {
                    serde_json::Value::String(s) => s.clone(),
                    // Числа, bool и объекты становятся строками, теряя исходный тип.
                    other => serde_json::to_string(other).unwrap_or_default(),
                };
                args.insert(key.clone(), value_str);
            }
        }
        _ => {
            // If it's not an object, store the entire thing as a single "params" entry
            args.insert("params".to_string(), params.to_string());
        }
    }

    args
}
