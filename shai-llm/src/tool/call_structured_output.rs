//! # Урок 138. Structured Output: динамическая схема и эмуляция tool calls
//!
//! Structured Output запрашивает у модели JSON заданной структуры.
//! Вместо нативного массива tool_calls модель может вернуть
//! объект с content, reasoning_content и tools, который клиент
//! затем переводит в общий ChatMessage.
//! Это альтернативный протокол представления решения,
//! не выполнение функции средствами JSON Schema.
//!
//! ## Структуры ответа
//!
//! Локальный ToolCall содержит tool_name: String и
//! tool_parameter: serde_json::Value. Импорт ToolCall as LlmToolCall
//! отличает его от одноимённого типа SDK.
//! AssistantResponse содержит обязательный content и два Option:
//! reasoning_content и список локальных ToolCall.
//! Serialize/Deserialize работают с JSON, JsonSchema генерирует
//! описание типа через schemars.
//! #[schemars(deny_unknown_fields)] ограничивает создаваемую
//! схему, но не добавляет отдельное serde(deny_unknown_fields)
//! к десериализации Rust. skip_serializing_if исключает None
//! из исходящего JSON, а не валидирует ответ провайдера.
//! Value позволяет хранить произвольную JSON-структуру.
//!
//! ## Построение схемы в runtime
//!
//! with_structured_output — extension trait для builder.
//! schema_for!(AssistantResponse) создаёт базовую JSON Schema
//! из Rust-типов, to_value превращает её в изменяемый Value.
//! unwrap предполагает успешную сериализацию этой структуры.
//! Для непустого toolbox map формирует отдельную схему каждого
//! инструмента. parameters_schema возвращает схему аргументов.
//! as_object_mut даёт изменяемую ссылку на JSON-объект;
//! если это объект, в него вставляется additionalProperties=false.
//! Это ограничение корневого уровня параметров, а не рекурсивное
//! запрещение лишних свойств во всех вложенных объектах.
//! Булевы и иные формы схем не нормализуются этим шагом.
//!
//! Для каждой альтернативы создаётся объект с обязательными
//! tool_name и tool_parameter. const фиксирует точное имя
//! инструмента. oneOf означает соответствие ровно одной
//! альтернативе, а не произвольному их объединению.
//! Дубли имён и пересекающиеся схемы могут привести к неоднозначности.
//! Поле tools заменяется схемой array или null с items.oneOf.
//! При пустом toolbox такая замена не выполняется, и базовая
//! схема не запрещает любые имена инструментов сама по себе.
//! Вложенные $ref и $defs из разных схем не объединяются здесь
//! в единый реестр; совместимость зависит от исходных схем.
//! На уровне корневого объекта также задаётся
//! additionalProperties=false.
//!
//! JsonSchemaBuilder задаёт имя assistant_response, схему
//! и strict(true). Это просьба к поддерживающему провайдеру
//! ограничить генерацию. Не все API принимают oneOf, const,
//! nullable и необязательные свойства в строгом режиме.
//! build().unwrap() предполагает корректность построения.
//! response_format регистрирует схему в параметрах запроса,
//! но не вызывает локальную проверку фактического JSON.
//!
//! ## Подготовка документации инструментов
//!
//! chat_with_tools_so строит Markdown-описание доступных tools:
//! имя, описание и сериализованная JSON Schema.
//! String::from создаёт владеющую строку, push_str дописывает
//! фрагменты. format! формирует очередные строки.
//! Схемы и описания могут происходить из внешних источников;
//! они не являются автоматически доверенными инструкциями.
//! Размер документации здесь явно не ограничивается.
//!
//! Затем request.messages.clone() создаёт изменяемую копию,
//! а get_mut(0) проверяет только первое сообщение.
//! Если это System с Text, ref mut позволяет заменить его текст
//! на исходный текст плюс tools_doc. При отсутствии первого
//! System никакое новое сообщение не вставляется.
//! Важное расхождение: ниже builder получает request.messages,
//! а не изменённую переменную messages. Поэтому подготовленная
//! документация не попадает в фактический запрос этим путём.
//! Она вычисляется и затем отбрасывается. Это наблюдение по коду,
//! а не изменение его логики.
//!
//! Новый builder сохраняет model и исходную историю,
//! устанавливает temperature=0.3 и response_format.
//! Лимиты и остальные настройки исходного запроса теряются,
//! как и в двух нативных стратегиях.
//!
//! ## Разбор ответа
//!
//! self.chat выполняет запрос и нормализует ответ общего клиента.
//! response.choices[0] предполагает существование первого choice.
//! Из Assistant с Some(Text) через serde_json::from_str получается
//! AssistantResponse. Ошибка JSON преобразуется в LlmError.
//! Для другой роли или формы содержимого возвращается ошибка.
//! Парсер проверяет Rust-структуру, но здесь нет проверки
//! ответа по динамической схеме oneOf: имя и tool_parameter
//! могут не соответствовать доступному инструменту.
//! Десериализация Value не проверяет конкретные типы аргументов.
//!
//! into_chatmessage потребляет AssistantResponse, преобразует
//! Option<Vec<ToolCall>> через map и into_iter.
//! Для каждого вызова создаётся идентификатор call_ плюс девять
//! случайных ASCII-букв. fastrand::usize выбирает индекс
//! из диапазона, as char преобразует ASCII-байт в char.
//! Это случайный корреляционный ID, не криптографический
//! токен; уникальность не проверяется.
//! tool_parameter при String перемещается как готовые аргументы,
//! иначе Value::to_string сериализует JSON. Строка может
//! содержать невалидный JSON — отдельная проверка отсутствует.
//! Some(empty Vec) сохраняется как Some пустого списка.
//!
//! Создаётся Assistant с текстом, reasoning_content и
//! нормализованными ToolCall. Поле reasoning_content содержит
//! данные, предоставленные моделью в JSON, а не независимо
//! проверенные скрытые вычисления.
//! Первый choice заменяется целиком; исходные дополнительные
//! поля Assistant не сохраняются. Остальные choices и метаданные
//! ответа не изменяются, поэтому finish_reason может не отражать
//! появившиеся синтетические tool calls.
//! Фактические действия выполняются только управляющим слоем.
//! В данном учебном проходе все преобразования сохранены.

use crate::provider::LlmError;
use crate::tool::ToolBox;
use crate::LlmClient;
use async_trait::async_trait;
use openai_dive::v1::resources::chat::{
    ChatCompletionParameters, ChatCompletionParametersBuilder, ChatCompletionResponse,
    ChatCompletionResponseFormat, ChatMessage, ChatMessageContent, Function, JsonSchemaBuilder,
    ToolCall as LlmToolCall,
};
use schemars::JsonSchema;
use serde::{Deserialize, Serialize};
use serde_json::Value;
use std::sync::Arc;

/// Tool call structure for structured output JSON schema
#[derive(Debug, Clone, Serialize, Deserialize, JsonSchema)]
#[schemars(deny_unknown_fields)]
// Локальный JSON-контракт до преобразования в формат SDK.
pub struct ToolCall {
    pub tool_name: String,
    pub tool_parameter: Value,
}

/// Response structure for structured output JSON schema
#[derive(Debug, Clone, Serialize, Deserialize, JsonSchema)]
#[schemars(deny_unknown_fields)]
// Обязательный текст и необязательные данные reasoning/tools.
pub struct AssistantResponse {
    pub content: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub reasoning_content: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub tools: Option<Vec<ToolCall>>,
}

/// Utility functions for structured output with tools
pub trait StructuredOutputBuilder {
    fn with_structured_output(&mut self, tools: &ToolBox) -> &mut Self;
}

impl StructuredOutputBuilder for ChatCompletionParametersBuilder {
    /// Add structured output response format to a ChatCompletionParametersBuilder
    /// This enforces the model to respond with the AssistantResponse schema including
    /// tool-specific parameter validation
    fn with_structured_output(&mut self, tools: &ToolBox) -> &mut ChatCompletionParametersBuilder {
        // Generate base schema from the struct
        // Базовая схема автоматически выводится из Rust-типа.
        let base_schema = schemars::schema_for!(AssistantResponse);
        let mut schema_value = serde_json::to_value(base_schema).unwrap();

        // Dynamically build the tools schema with specific parameter schemas for each tool
        if !tools.is_empty() {
            let tool_schemas: Vec<Value> = tools
                .iter()
                .map(|tool| {
                    let mut param_schema = tool.parameters_schema();

                    // Ensure the parameter schema has additionalProperties: false
                    // Ограничиваем дополнительные свойства только этого объекта.
                    if let Some(param_obj) = param_schema.as_object_mut() {
                        param_obj.insert(
                            "additionalProperties".to_string(),
                            serde_json::Value::Bool(false),
                        );
                    }

                    serde_json::json!({
                        "type": "object",
                        "properties": {
                            "tool_name": {
                                "type": "string",
                                "const": tool.name()
                            },
                            "tool_parameter": param_schema
                        },
                        "required": ["tool_name", "tool_parameter"],
                        "additionalProperties": false
                    })
                })
                .collect();

            // Update the schema with the specific tools definition
            if let Some(properties) = schema_value["properties"].as_object_mut() {
                if let Some(tools_prop) = properties.get_mut("tools") {
                    // Replace the entire tools property definition
                    // Динамическая схема связывает имя инструмента и его параметры.
                    *tools_prop = serde_json::json!({
                        "type": ["array", "null"],
                        "items": {
                            "oneOf": tool_schemas
                        }
                    });
                }
            }
        }

        // Ensure additionalProperties is false for the root schema
        if let Some(schema_obj) = schema_value.as_object_mut() {
            schema_obj.insert(
                "additionalProperties".to_string(),
                serde_json::Value::Bool(false),
            );
        }

        let json_schema = JsonSchemaBuilder::default()
            .name("assistant_response")
            .schema(schema_value)
            // Строгий формат запрашивается у провайдера, а не проверяется локально.
            .strict(true)
            .build()
            .unwrap();

        self.response_format(ChatCompletionResponseFormat::JsonSchema { json_schema })
    }
}

#[async_trait]
pub trait ToolCallStructuredOutput {
    async fn chat_with_tools_so(
        &self,
        request: ChatCompletionParameters,
        tools: &ToolBox,
    ) -> Result<ChatCompletionResponse, LlmError>;
}

#[async_trait]
impl ToolCallStructuredOutput for LlmClient {
    async fn chat_with_tools_so(
        &self,
        request: ChatCompletionParameters,
        tools: &ToolBox,
    ) -> Result<ChatCompletionResponse, LlmError> {
        // Generate tool documentation to prepend to system message
        // Формируем текстовый каталог описаний и схем.
        let tools_doc = if !tools.is_empty() {
            let mut doc = String::from(
                "\n\n# Available Tools\n\nYou have access to the following tools:\n\n",
            );

            for tool in tools {
                doc.push_str(&format!("## {}\n", tool.name()));
                doc.push_str(&format!("**Description**: {}\n\n", tool.description()));
                doc.push_str("**Parameters Schema**:\n```json\n");
                doc.push_str(
                    &serde_json::to_string_pretty(&tool.parameters_schema()).unwrap_or_default(),
                );
                doc.push_str("\n```\n\n");
            }
            doc
        } else {
            String::new()
        };

        // Prepend tools documentation to the first system message
        // Изменяем копию истории, которая ниже не используется builder.
        let mut messages = request.messages.clone();
        if let Some(ChatMessage::System {
            content: ChatMessageContent::Text(ref mut system_text),
            ..
        }) = messages.get_mut(0)
        {
            *system_text = format!("{}{}", system_text, tools_doc);
        }

        let request = ChatCompletionParametersBuilder::default()
            .model(&request.model)
            // ВАЖНО: передаётся исходная история, а не дополненная messages.
            .messages(request.messages)
            .temperature(0.3f32)
            .with_structured_output(tools)
            .build()
            .map_err(|e| LlmError::from(e.to_string()))?;

        let mut response = self
            .chat(request.clone())
            .await
            .map_err(|e| LlmError::from(e.to_string()))?;

        // Parse the structured output
        // Проверяем форму JSON в первом choice, но не динамическую схему.
        let structured_response: AssistantResponse = match &response.choices[0].message {
            ChatMessage::Assistant {
                content: Some(ChatMessageContent::Text(text)),
                ..
            } => serde_json::from_str(text).map_err(|e| {
                LlmError::from(format!("Failed to parse structured response: {}", e))
            })?,
            _ => return Err("Expected Assistant message with text content".into()),
        };

        // Нормализуем модельный JSON в общий Assistant.
        response.choices[0].message = structured_response.into_chatmessage();
        Ok(response)
    }
}

pub trait IntoChatMessage {
    /// Convert a structured AssistantResponse back to a ChatMessage with tool calls
    fn into_chatmessage(self) -> ChatMessage;
}

impl IntoChatMessage for AssistantResponse {
    fn into_chatmessage(self) -> ChatMessage {
        // Convert tools to OpenAI tool calls format
        let tool_calls = self.tools.map(|tools| {
            tools
                .into_iter()
                .map(|tool| {
                    // Generate random 9-letter ID
                    // Случайный идентификатор связи, не криптографический секрет.
                    let random_id: String = (0..9)
                        .map(|_| {
                            let chars = b"abcdefghijklmnopqrstuvwxyzABCDEFGHIJKLMNOPQRSTUVWXYZ";
                            chars[fastrand::usize(..chars.len())] as char
                        })
                        .collect();

                    LlmToolCall {
                        id: format!("call_{}", random_id),
                        r#type: "function".to_string(),
                        function: Function {
                            name: tool.tool_name,
                            arguments: match tool.tool_parameter {
                                // Строка принимается как готовые аргументы без JSON-проверки.
                                serde_json::Value::String(s) => s,
                                other => other.to_string(),
                            },
                        },
                    }
                })
                .collect()
        });

        ChatMessage::Assistant {
            content: Some(ChatMessageContent::Text(self.content)),
            reasoning: None,
            reasoning_content: self.reasoning_content,
            tool_calls,
            refusal: None,
            name: None,
            audio: None,
        }
    }
}
