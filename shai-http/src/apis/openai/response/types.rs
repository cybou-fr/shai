//! # Урок 180. Responses API: типы событий и преобразование input
//!
//! ResponseStreamEvent содержит event_type с JSON-именем type
//! и data, помеченное serde(flatten). Flatten помещает поля
//! в тот же JSON-объект вместо вложенного data.
//! ResponseEventType — enum шести вариантов; serde(rename)
//! задаёт точные имена с точками, переопределяя snake_case.
//! ResponseEventData — untagged enum из Response, OutputItem
//! и TextDelta. Он определяется по форме полей, а не связывается
//! типовой системой с event_type. При ручном создании struct
//! возможна несогласованная пара вида события и данных.
//! Конструкторы created/in_progress/output_item_added/
//! output_item_done/output_text_delta/completed формируют
//! правильные пары по соглашению.
//! sequence_number передаётся вызывающим, здесь не проверяется
//! его возрастание или уникальность.
//! output_index — позиция элемента в выходном списке,
//! content_index — позиция части содержимого, item_id —
//! идентификатор элемента. Это разные уровни адресации.
//!
//! event_name возвращает &'static str с именем SSE-события.
//! В текущем streaming.rs EventFormatter::event_name не вызывается,
//! поэтому поле type внутри JSON и SSE-поле event — не одно и то же.
//! Объявленные типы событий ещё не доказывают, что formatter
//! генерирует каждый из них. Сравните с formatter.rs.
//!
//! ## Входная история
//!
//! build_message_trace принимает &ResponseParameters.
//! instructions при Some копируется в System-сообщение.
//! ResponseInput::Text становится одним User.
//! ResponseInput::List перебирает только ResponseInputItem::Message.
//! Из Role::User и Assistant извлекается текст: ContentInput::Text
//! клонируется, List фильтруется по ContentItem::Text и
//! объединяется через LF. Другие модальности игнорируются.
//! Пустой результат всё равно добавляется как сообщение.
//! Для Assistant поля tool_calls, audio, reasoning и прочие
//! устанавливаются None. Другие роли и не-Message input items
//! не переносятся, включая структурированные результаты функций,
//! если они представлены отдельным вариантом входного enum.
//! Это преобразование с потерями; существование DTO SDK
//! не означает полную поддержку всех его вариантов.
//! Ни настройки tools, ни ограничения генерации здесь
//! не передаются в trace. Внешние instructions — содержимое
//! запроса, не авторизация исполнения инструментов.
//! Код сохранён.

use openai_dive::v1::resources::chat::{ChatMessage, ChatMessageContent};
use openai_dive::v1::resources::response::{
    request::{ContentInput, ContentItem, ResponseInput, ResponseInputItem, ResponseParameters},
    response::{ResponseObject, ResponseOutput, Role},
};
/// Streaming event types for OpenAI Response API
/// These types are not yet available in openai_dive, so we define them locally.
///
/// Reference: https://platform.openai.com/docs/api-reference/responses-streaming
use serde::{Deserialize, Serialize};

/// Base streaming event structure
#[derive(Serialize, Deserialize, Debug, Clone)]
// Flatten объединяет поля data с внешним объектом события.
pub struct ResponseStreamEvent {
    #[serde(rename = "type")]
    pub event_type: ResponseEventType,
    #[serde(flatten)]
    pub data: ResponseEventData,
}

/// Event types for Response API streaming
#[derive(Serialize, Deserialize, Debug, Clone, PartialEq)]
#[serde(rename_all = "snake_case")]
pub enum ResponseEventType {
    #[serde(rename = "response.created")]
    ResponseCreated,
    #[serde(rename = "response.in_progress")]
    ResponseInProgress,
    #[serde(rename = "response.output_item.added")]
    ResponseOutputItemAdded,
    #[serde(rename = "response.output_item.done")]
    ResponseOutputItemDone,
    #[serde(rename = "response.output_text.delta")]
    ResponseOutputTextDelta,
    #[serde(rename = "response.completed")]
    ResponseCompleted,
}

/// Event data for streaming events
#[derive(Serialize, Deserialize, Debug, Clone)]
#[serde(untagged)]
#[allow(clippy::large_enum_variant)]
// Untagged DTO: связь варианта с event_type поддерживается конструкторами.
pub enum ResponseEventData {
    /// response.created, response.in_progress, response.completed
    Response {
        sequence_number: u32,
        response: ResponseObject,
    },
    /// response.output_item.added, response.output_item.done
    OutputItem {
        sequence_number: u32,
        output_index: usize,
        item: ResponseOutput,
    },
    /// response.output_text.delta
    TextDelta {
        sequence_number: u32,
        item_id: String,
        output_index: usize,
        content_index: usize,
        delta: String,
    },
}

impl ResponseStreamEvent {
    /// Create a response.created event
    pub fn created(sequence_number: u32, response: ResponseObject) -> Self {
        Self {
            event_type: ResponseEventType::ResponseCreated,
            data: ResponseEventData::Response {
                sequence_number,
                response,
            },
        }
    }

    /// Create a response.in_progress event
    pub fn in_progress(sequence_number: u32, response: ResponseObject) -> Self {
        Self {
            event_type: ResponseEventType::ResponseInProgress,
            data: ResponseEventData::Response {
                sequence_number,
                response,
            },
        }
    }

    /// Create a response.output_item.added event
    pub fn output_item_added(
        sequence_number: u32,
        output_index: usize,
        item: ResponseOutput,
    ) -> Self {
        Self {
            event_type: ResponseEventType::ResponseOutputItemAdded,
            data: ResponseEventData::OutputItem {
                sequence_number,
                output_index,
                item,
            },
        }
    }

    /// Create a response.output_item.done event
    pub fn output_item_done(
        sequence_number: u32,
        output_index: usize,
        item: ResponseOutput,
    ) -> Self {
        Self {
            event_type: ResponseEventType::ResponseOutputItemDone,
            data: ResponseEventData::OutputItem {
                sequence_number,
                output_index,
                item,
            },
        }
    }

    /// Create a response.output_text.delta event
    pub fn output_text_delta(
        sequence_number: u32,
        item_id: String,
        output_index: usize,
        content_index: usize,
        delta: String,
    ) -> Self {
        Self {
            event_type: ResponseEventType::ResponseOutputTextDelta,
            data: ResponseEventData::TextDelta {
                sequence_number,
                item_id,
                output_index,
                content_index,
                delta,
            },
        }
    }

    /// Create a response.completed event
    pub fn completed(sequence_number: u32, response: ResponseObject) -> Self {
        Self {
            event_type: ResponseEventType::ResponseCompleted,
            data: ResponseEventData::Response {
                sequence_number,
                response,
            },
        }
    }

    /// Get the SSE event name for this event
    pub fn event_name(&self) -> &'static str {
        match self.event_type {
            ResponseEventType::ResponseCreated => "response.created",
            ResponseEventType::ResponseInProgress => "response.in_progress",
            ResponseEventType::ResponseOutputItemAdded => "response.output_item.added",
            ResponseEventType::ResponseOutputItemDone => "response.output_item.done",
            ResponseEventType::ResponseOutputTextDelta => "response.output_text.delta",
            ResponseEventType::ResponseCompleted => "response.completed",
        }
    }
}

/// Convert OpenAI Response API input to ChatMessage trace
pub fn build_message_trace(params: &ResponseParameters) -> Vec<ChatMessage> {
    let mut trace = Vec::new();

    // Add instructions as system message if present
    if let Some(instructions) = &params.instructions {
        trace.push(ChatMessage::System {
            content: ChatMessageContent::Text(instructions.clone()),
            name: None,
        });
    }

    // Convert input messages
    match &params.input {
        ResponseInput::Text(text) => {
            trace.push(ChatMessage::User {
                content: ChatMessageContent::Text(text.clone()),
                name: None,
            });
        }
        ResponseInput::List(items) => {
            for item in items {
                // Обрабатываем только сообщения, другие input items пропускаются.
                if let ResponseInputItem::Message(msg) = item {
                    match &msg.role {
                        Role::User => {
                            // Convert content to text (simplified for now)
                            let text = match &msg.content {
                                ContentInput::Text(t) => t.clone(),
                                ContentInput::List(items) => {
                                    // For now, just extract text items
                                    items
                                        .iter()
                                        .filter_map(|item| {
                                            if let ContentItem::Text { text } = item {
                                                Some(text.clone())
                                            } else {
                                                None
                                            }
                                        })
                                        .collect::<Vec<_>>()
                                        .join("\n")
                                }
                            };
                            trace.push(ChatMessage::User {
                                content: ChatMessageContent::Text(text),
                                name: None,
                            });
                        }
                        Role::Assistant => {
                            let text = match &msg.content {
                                ContentInput::Text(t) => t.clone(),
                                ContentInput::List(items) => items
                                    .iter()
                                    .filter_map(|item| {
                                        if let ContentItem::Text { text } = item {
                                            Some(text.clone())
                                        } else {
                                            None
                                        }
                                    })
                                    .collect::<Vec<_>>()
                                    .join("\n"),
                            };
                            trace.push(ChatMessage::Assistant {
                                content: Some(ChatMessageContent::Text(text)),
                                tool_calls: None,
                                name: None,
                                audio: None,
                                reasoning: None,
                                reasoning_content: None,
                                refusal: None,
                            });
                        }
                        _ => {}
                    }
                }
            }
        }
    }

    trace
}
