//! # Урок 102. Structured output: JSON Schema и исправление команды
//!
//! CliFixResponse — типизированный контракт результата.
//! short_rational: Option<String> допускает отсутствие объяснения,
//! fixed_cli: String содержит предложенную команду.
//! Serialize/Deserialize задают преобразование между Rust и JSON.
//! Debug облегчает диагностику, но при работе с командами может
//! раскрыть их содержимое. Clone копирует владеющие поля.
//! Имя short_rational сохранено из текущего контракта приложения.
//!
//! clifix принимает Arc<LlmClient>, имя модели и Vec<ChatMessage>
//! по значению. Arc позволяет разделять API-клиент, а Vec уже
//! передан во владение функции. let mut messages = messages.clone()
//! создаёт изменяемую копию, хотя входной Vec можно было бы
//! переместить без клонирования. Это пример shadowing.
//! System-сообщение добавляется в конец существующей истории,
//! не в её начало, как в CoderBrain. Совместимость такого
//! порядка зависит от конкретного API и модели.
//!
//! ## Формирование запроса
//!
//! ChatCompletionParametersBuilder — паттерн Builder:
//! отдельные вызовы заполняют поля, build возвращает Result.
//! temperature(0.1f32) задаёт низкую вариативность выборки.
//! Это не гарантирует детерминированность или правильность команды.
//!
//! response_format использует вариант JsonSchema.
//! JsonSchemaBuilder задаёт имя и описание схемы, затем объект JSON
//! через json!. "type": "object" требует объект; properties описывает
//! два строковых поля; required требует fixed_cli, но не short_rational.
//! additionalProperties=false запрещает дополнительные поля в схеме.
//! strict(true) запрашивает строгий формат у провайдера.
//! Поддержка strict и необязательных полей зависит от API:
//! нельзя считать все совместимые провайдеры одинаковыми.
//! map_err с явно указанным -> LlmError преобразует ошибку
//! библиотеки в общий тип, а ? возвращает её вызывающему.
//! Два уровня build относятся к вложенной схеме и всему запросу.
//!
//! Закомментированный блок сохранения запроса в JSON не исполняется.
//! При включении такой диагностики пришлось бы учитывать секреты
//! и чувствительные данные в истории команд.
//!
//! ## Декодирование ответа
//!
//! llm.chat(request).await? отправляет запрос и получает ответ.
//! response.choices[0] — индекс первого варианта: если список пуст,
//! возможен panic. clone копирует сообщение, затем if let
//! сопоставляет конкретный вариант Assistant с Some(Text(content)).
//! .. игнорирует остальные поля. Другой вариант возвращает LlmError.
//!
//! serde_json::from_str разбирает текст в CliFixResponse.
//! Ожидаемый тип выводится из аннотации переменной parsed.
//! Необязательное поле может отсутствовать, обязательное должно
//! быть строкой. Обычная десериализация serde без deny_unknown_fields
//! не запрещает лишние ключи так же, как JSON Schema.
//! Успешный разбор подтверждает форму ответа, не его смысл.
//! Пустая fixed_cli тоже является допустимой String.
//!
//! Функция не запускает предложенную команду, не проверяет её
//! наличие в PATH, разрешения, побочные эффекты или намерение
//! пользователя. Структурированный ответ не является валидатором
//! безопасности shell. История и сведения об окружении передаются
//! настроенному провайдеру; следует учитывать конфиденциальность.
//! Все строки промпта и исполняемая логика сохранены.

use std::sync::Arc;

use openai_dive::v1::resources::chat::{
    ChatCompletionParametersBuilder, ChatCompletionResponseFormat, ChatMessage, ChatMessageContent,
    JsonSchemaBuilder,
};
use serde::{Deserialize, Serialize};
use shai_llm::{client::LlmClient, provider::LlmError};

use super::prompt::clifix_prompt;

#[derive(Debug, Clone, Serialize, Deserialize)]
// Контракт структурированного ответа, а не исполняемая команда.
pub struct CliFixResponse {
    pub short_rational: Option<String>,
    pub fixed_cli: String,
}

pub async fn clifix(
    llm: Arc<LlmClient>,
    model: String,
    messages: Vec<ChatMessage>,
) -> Result<CliFixResponse, LlmError> {
    // Вход уже владеющий; здесь создаётся дополнительная копия.
    let mut messages = messages.clone();
    // Добавляем инструкцию после переданной истории.
    messages.push(ChatMessage::System {
        content: ChatMessageContent::Text(clifix_prompt()),
        name: None,
    });

    let request = ChatCompletionParametersBuilder::default()
        .model(model.clone())
        .messages(messages)
        .temperature(0.1f32)
        // Запрашиваем машиночитаемый ответ по JSON Schema.
        .response_format(ChatCompletionResponseFormat::JsonSchema {
            json_schema: JsonSchemaBuilder::default()
                .name("cli_fix_response")
                .description("Response format for CLI fix with rationale and fixed command")
                .schema(serde_json::json!({
                    "type": "object",
                    "properties": {
                        "short_rational": { "type": "string" },
                        "fixed_cli": { "type": "string" }
                    },
                    "required": ["fixed_cli"],
                    "additionalProperties": false
                }))
                // Поддержка строгого формата зависит от провайдера.
                .strict(true)
                .build()
                .map_err(|e| -> LlmError { e.into() })?,
        })
        .build()
        .map_err(|e| -> LlmError { e.into() })?;

    /*
    if let Ok(json) = serde_json::to_string_pretty(&request) {
        let timestamp = chrono::Utc::now().format("%Y%m%d_%H%M%S");
        let filename = format!("request_{}.json", timestamp);
        let _ = std::fs::write(&filename, json);
    }
    */

    // Сетевой или локальный запрос к настроенной модели.
    let response = llm.chat(request).await?;

    // Извлекаем текст первого варианта; индекс требует непустого choices.
    if let ChatMessage::Assistant {
        content: Some(ChatMessageContent::Text(content)),
        ..
    } = response.choices[0].message.clone()
    {
        // Десериализуем структуру, но не проверяем безопасность shell.
        let parsed: CliFixResponse = serde_json::from_str(&content).map_err(|e| -> LlmError {
            format!("Failed to parse CLI fix response: {}", e).into()
        })?;
        Ok(parsed)
    } else {
        Err("No content in response".into())
    }
}
