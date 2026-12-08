//! # Урок 129. Типизированная модель SSE-событий
//!
//! SSE передаёт последовательность текстовых событий по HTTP.
//! Один ответ модели может состоять из начала сообщения,
//! начала блока, нескольких изменений блока (delta), окончания
//! блока, статистики и завершения сообщения. Delta — приращение,
//! а не обязательно полный ответ или корректный JSON аргументов.
//!
//! AnthropicStreamEvent — enum с полями. #[serde(tag = "type",
//! rename_all = "snake_case")] означает внутренне тегированный
//! JSON: поле type определяет вариант enum, например
//! content_block_delta. Остальные поля десериализуются
//! в данные выбранного варианта. Неизвестный тег не имеет
//! fallback-варианта serde(other) и вызывает ошибку разбора.
//! MessageStop и Ping не содержат дополнительных полей.
//! Error использует flatten для сбора оставшихся полей объекта
//! в динамический serde_json::Value. Это не обработчик ошибки,
//! а только её представление; интерпретация находится в адаптере.
//!
//! AnthropicMessage содержит id, роль, модель, content и usage.
//! Поле message_type имеет внешнее имя type через serde(rename).
//! Vec<Value> позволяет хранить разные блоки без отдельного
//! типизированного enum для каждого из них.
//! AnthropicContentBlock хранит только block_type и Option<String>
//! text: дополнительные поля, например id и имя tool_use,
//! в этой структуре не сохраняются.
//! index: u32 идентифицирует блок содержимого, а не позицию
//! символа в тексте или индекс альтернативы ответа.
//!
//! AnthropicDelta различает TextDelta, InputJsonDelta и ThinkingDelta.
//! partial_json — строка-фрагмент: до накопления всех частей она
//! может быть синтаксически неполным JSON. Для корректного
//! streaming tool calling нужно сохранять состояние по index,
//! а не независимо исполнять каждый delta.
//! ThinkingDelta представляет текст, фактически переданный
//! провайдером; он не открывает доступ к скрытым вычислениям модели.
//! Другие возможные виды delta не предусмотрены этим enum.
//!
//! AnthropicUsage содержит необязательное число input_tokens
//! и обязательное output_tokens. skip_serializing_if исключает
//! None из исходящего JSON, но не делает output_tokens
//! необязательным. Токены измеряются провайдером, а не String::len().
//! Clone копирует владеющие поля; Debug выводит содержимое,
//! которое может включать чувствительный текст.
//! Константа ANTHROPIC_API_BASE задаёт адрес в текущем коде.
//! Все DTO и настройки сохранены.

use serde::{Deserialize, Serialize};

// Anthropic-specific streaming event types
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(tag = "type", rename_all = "snake_case")]
// JSON-поле type выбирает конкретный вариант события.
pub enum AnthropicStreamEvent {
    MessageStart {
        message: AnthropicMessage,
    },
    ContentBlockStart {
        index: u32,
        content_block: AnthropicContentBlock,
    },
    ContentBlockDelta {
        index: u32,
        delta: AnthropicDelta,
    },
    ContentBlockStop {
        index: u32,
    },
    MessageDelta {
        delta: AnthropicMessageDelta,
        usage: Option<AnthropicUsage>,
    },
    MessageStop,
    Ping,
    Error {
        #[serde(flatten)]
        error: serde_json::Value,
    },
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct AnthropicMessage {
    pub id: String,
    #[serde(rename = "type")]
    pub message_type: String,
    pub role: String,
    pub content: Vec<serde_json::Value>,
    pub model: String,
    pub stop_reason: Option<String>,
    pub stop_sequence: Option<String>,
    pub usage: AnthropicUsage,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
// Упрощённое представление: дополнительные поля tool_use не сохраняются.
pub struct AnthropicContentBlock {
    #[serde(rename = "type")]
    pub block_type: String,
    pub text: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(tag = "type", rename_all = "snake_case")]
// Delta может быть неполной частью текста или JSON.
pub enum AnthropicDelta {
    TextDelta { text: String },
    InputJsonDelta { partial_json: String },
    ThinkingDelta { thinking: String },
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct AnthropicMessageDelta {
    pub stop_reason: Option<String>,
    pub stop_sequence: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
// Статистика провайдера, не размер строки Rust.
pub struct AnthropicUsage {
    #[serde(skip_serializing_if = "Option::is_none")]
    pub input_tokens: Option<u32>,
    pub output_tokens: u32,
}

pub const ANTHROPIC_API_BASE: &str = "https://api.anthropic.com/v1";
