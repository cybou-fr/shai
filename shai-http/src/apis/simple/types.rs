//! # Урок 176. Simple API: DTO, tagged и untagged enum
//!
//! Все структуры выводят Debug, Clone, Serialize и Deserialize.
//! Это внешние форматы данных, не реализации инструментов.
//! ToolCall содержит имя tool, args: HashMap<String,String>
//! и необязательный output. Отсутствие args при чтении
//! даёт пустую карту через serde(default).
//! Строковая карта теряет различие между JSON-числом 42,
//! строкой "42" и текстовым представлением сложного объекта.
//! ToolCallResult содержит независимые Option-поля для text,
//! text_stream, image, speech, other, error и extra.
//! Тип разрешает одновременно несколько полей либо ни одного.
//! skip_serializing_if исключает None при сериализации,
//! но не проверяет взаимоисключение или содержимое данных.
//!
//! PreviousCall объединяет вызов и результат. В DTO нет
//! отдельного идентификатора корреляции для каждого tool call.
//! UserMessage содержит message и optional attached_files:
//! комментарий описывает base64, но String сама не проверяет
//! base64, MIME-тип, размер или безопасное имя файла.
//! AssistantMessage содержит assistant: String.
//!
//! Message использует serde(untagged): внешнего тега role
//! нет, Serde пробует варианты по форме в порядке объявления.
//! Объект с полями нескольких вариантов может быть принят
//! первым подходящим вариантом, поскольку deny_unknown_fields
//! не включён. Это отличается от enum с явным дискриминатором.
//! allow(clippy::large_enum_variant) отключает предупреждение
//! о размере вариантов, не меняет их память или сериализацию.
//!
//! AgentCapability, OpenAiApi и McpTool — самостоятельные
//! структуры с переименованием tool_type в JSON type.
//! Комментарий о фиксированном значении не валидирует String.
//! AgentTool, напротив, использует #[serde(tag = "type")]
//! и явные значения capability/openai/mcp для вариантов.
//! Capability имеет необязательные булевы возможности:
//! None, Some(false) и Some(true) — разные значения.
//! URL хранится как строка, не проверяется на доверенность.
//!
//! MultiModalQuery содержит model, stream (default false),
//! optional messages/tools. Однако текущий handler всегда
//! возвращает SSE и не применяет tools.
//! MultiModalStreamingResponse повторяет id и model,
//! optional assistant/call/result. MultiModalResponse содержит
//! список ResponseMessage, но простой handler не использует
//! этот полный непотоковый DTO.
//! Поля изображений и речи описаны в схеме, но в formatter
//! заполняются None. Сериализация не равна реализации функции.
//! Исходный контракт сохранён.

use serde::{Deserialize, Serialize};
use std::collections::HashMap;

#[derive(Debug, Clone, Serialize, Deserialize)]
// Строковый args не сохраняет все исходные типы JSON.
pub struct ToolCall {
    pub tool: String,
    #[serde(default)]
    pub args: HashMap<String, String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub output: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ToolCallResult {
    #[serde(skip_serializing_if = "Option::is_none")]
    pub text: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub text_stream: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub image: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub speech: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub other: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub error: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub extra: Option<HashMap<String, String>>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct PreviousCall {
    pub call: ToolCall,
    pub result: ToolCallResult,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct UserMessage {
    pub message: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub attached_files: Option<HashMap<String, String>>, // { filename: base64file, ... }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct AssistantMessage {
    pub assistant: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(untagged)]
#[allow(clippy::large_enum_variant)]
// Untagged: Serde определяет вариант по форме объекта.
pub enum Message {
    User(UserMessage),
    Assistant(AssistantMessage),
    PreviousCall(PreviousCall),
}

/// Agent capability configuration
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct AgentCapability {
    #[serde(rename = "type")]
    pub tool_type: String, // "capability"
    #[serde(skip_serializing_if = "Option::is_none")]
    pub thinking: Option<bool>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub internet: Option<bool>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub image: Option<bool>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub speech: Option<bool>,
}

/// OpenAI API tool configuration
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct OpenAiApi {
    #[serde(rename = "type")]
    pub tool_type: String, // "openai"
    pub url: String,
    pub description: String,
    pub model: String,
}

/// MCP tool configuration
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct McpTool {
    #[serde(rename = "type")]
    pub tool_type: String, // "mcp"
    pub url: String,
}

/// Discriminated union of tool types
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(tag = "type")]
// В отличие от Message, вариант определяется полем type.
pub enum AgentTool {
    #[serde(rename = "capability")]
    Capability {
        #[serde(skip_serializing_if = "Option::is_none")]
        thinking: Option<bool>,
        #[serde(skip_serializing_if = "Option::is_none")]
        internet: Option<bool>,
        #[serde(skip_serializing_if = "Option::is_none")]
        image: Option<bool>,
        #[serde(skip_serializing_if = "Option::is_none")]
        speech: Option<bool>,
    },
    #[serde(rename = "openai")]
    OpenAi {
        url: String,
        description: String,
        model: String,
    },
    #[serde(rename = "mcp")]
    Mcp { url: String },
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct MultiModalQuery {
    pub model: String,
    #[serde(default)]
    pub stream: bool,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub messages: Option<Vec<Message>>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub tools: Option<Vec<AgentTool>>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct MultiModalStreamingResponse {
    pub id: String,
    pub model: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub assistant: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub call: Option<ToolCall>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub result: Option<ToolCallResult>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(untagged)]
#[allow(clippy::large_enum_variant)]
pub enum ResponseMessage {
    Assistant(AssistantMessage),
    PreviousCall(PreviousCall),
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct MultiModalResponse {
    pub id: String,
    pub model: String,
    pub result: Vec<ResponseMessage>,
}
