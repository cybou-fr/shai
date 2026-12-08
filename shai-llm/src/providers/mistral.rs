//! # Урок 124. Mistral: JSON hooks и преобразование возможностей моделей
//!
//! MistralProvider отличается от прямых SDK-адаптеров:
//! он использует собственный ChatClient и MistralHooks.
//! Это позволяет адаптировать wire-format — JSON, реально
//! передаваемый между клиентом и сервером.
//!
//! ## Модели внешнего API
//!
//! MistralModelCapabilities описывает шесть булевых возможностей,
//! включая chat, FIM (fill-in-the-middle), function calling и vision.
//! MistralModel содержит идентификатор, время, описание,
//! ограничение контекста, aliases и необязательные поля.
//! #[serde(rename = "type")] сопоставляет внешний ключ type
//! с Rust-полем model_type. Option допускает отсутствие поля;
//! обычные обязательные поля должны присутствовать и иметь
//! подходящий тип. Слишком строгий DTO может не принять
//! ответ, в котором сервер пропустил второстепенный атрибут.
//!
//! impl From<MistralModel> for Model переводит внешний тип
//! в общий формат. Вход передаётся по значению, строки
//! перемещаются в результат. try_into проверяет диапазон
//! created при переходе из i64 в целевой u32; при ошибке
//! используется 0 внутри Some, а не None.
//! При преобразовании теряются capabilities, aliases,
//! context length и другие специфичные метаданные.
//!
//! new создаёт ChatClient с ключом и базовым URL из исходника,
//! а также MistralHooks — unit-like тип без полей.
//! Clone и Copy позволяют дешёво передавать его по значению.
//! from_env использует MISTRAL_API_KEY.
//!
//! ## Преобразование JSON
//!
//! JsonHooks имеет три точки адаптации.
//! before_send получает mut Value, ищет tool_choice через get_mut
//! и заменяет "required" на "any". Это буквальная трансформация
//! значения, остальные поля сохраняются.
//! Она отражает предположение данной реализации о совместимости,
//! а не проверку семантики каждого API или версии модели.
//!
//! after_receive обходит choices -> message -> tool_calls.
//! Цепочки get_mut и as_array_mut возвращают Option,
//! поэтому отсутствующие контейнеры обычно пропускаются.
//! Если поле type отсутствует, добавляется "function".
//! Вызов as_object_mut().unwrap() предполагает, что каждый
//! элемент tool_calls — JSON-объект. Некорректный элемент,
//! например null или строка, может вызвать panic.
//! Существующее поле type, даже null, не исправляется.
//! after_receive_stream выполняет похожее преобразование
//! для choices -> delta -> tool_calls. Delta — частичный
//! фрагмент, а не полное сообщение; его поля могут отсутствовать.
//! Эти hooks не исполняют функцию, только адаптируют формат.
//! Дублирование обхода создаёт риск расхождений при доработке.
//!
//! ## Каталог
//!
//! models делает GET /models через HTTP-клиент ChatClient,
//! передаёт Authorization: Bearer и десериализует DTO.
//! В отличие от chat, нет явной проверки HTTP-статуса перед
//! response.json().await и специального извлечения Retry-After.
//! Затем into_iter потребляет список, filter сохраняет модели
//! с function_calling=true, map преобразует их в общий Model.
//! Этот каталог скрывает модели без заявленной поддержки tools,
//! даже если они подходят для обычного chat.
//! default_model возвращает фиксированное имя из исходника,
//! не проверяя его присутствие в полученном списке.
//!
//! ## Полный и потоковый chat
//!
//! В обеих ветках max_completion_tokens при Some переносится
//! в max_tokens, исходное поле очищается. Если оба значения
//! заданы, первое перезаписывает второе.
//! chat_completion применяет before_send и after_receive;
//! chat_completion_stream получает hooks по значению и
//! нормализует отдельные SSE chunks. Поток включается явно,
//! ошибки элементов переводятся в LlmError через map.
//! ChatClient сохраняет Retry-After для некоторых HTTP-ошибок
//! при полном запросе и открытии SSE, см. chat.rs.
//! Функции supports_* всё равно возвращают true для любого model,
//! хотя каталог фильтрует по заявленной capability.
//! Нормализация формата не заменяет проверку возможностей,
//! ограничения контекста или качества ответа.
//! Исходные преобразования сохранены, тесты не запускались.

// Mistral provider using flexible chat client with JSON hooks
use crate::chat::{ChatClient, JsonHooks};
use crate::provider::{EnvVar, LlmError, LlmProvider, LlmStream, ProviderInfo};
use async_trait::async_trait;
use futures::StreamExt;
use openai_dive::v1::error::APIError;
use openai_dive::v1::resources::{
    chat::{ChatCompletionChunkResponse, ChatCompletionParameters, ChatCompletionResponse},
    model::{ListModelResponse, Model},
};
use serde::{Deserialize, Serialize};
use serde_json::Value;

#[derive(Debug, Deserialize, Serialize)]
// Заявленные сервером возможности, не результаты локальных тестов.
struct MistralModelCapabilities {
    completion_chat: bool,
    completion_fim: bool,
    function_calling: bool,
    fine_tuning: bool,
    vision: bool,
    classification: bool,
}

#[derive(Debug, Deserialize, Serialize)]
struct MistralModel {
    id: String,
    object: String,
    created: i64,
    owned_by: String,
    capabilities: MistralModelCapabilities,
    name: String,
    description: String,
    max_context_length: i32,
    aliases: Vec<String>,
    deprecation: Option<String>,
    deprecation_replacement_model: Option<String>,
    default_model_temperature: Option<f32>,
    #[serde(rename = "type")]
    model_type: String,
}

#[derive(Debug, Deserialize, Serialize)]
struct MistralListModelResponse {
    object: String,
    data: Vec<MistralModel>,
}

// Потребляем DTO и оставляем только общие поля каталога.
impl From<MistralModel> for Model {
    fn from(mistral_model: MistralModel) -> Self {
        Model {
            id: mistral_model.id,
            object: mistral_model.object,
            // Проверяем диапазон; при ошибке сохраняется Some(0).
            created: Some(mistral_model.created.try_into().unwrap_or(0)),
            owned_by: mistral_model.owned_by,
        }
    }
}

pub struct MistralProvider {
    client: ChatClient,
    hooks: MistralHooks,
}

impl MistralProvider {
    pub fn new(api_key: String) -> Self {
        let client = ChatClient::new(api_key, "https://api.mistral.ai/v1".to_string());
        Self {
            client,
            hooks: MistralHooks,
        }
    }

    /// Create Mistral provider from environment variables
    /// Returns None if required environment variables are not set
    pub fn from_env() -> Option<Self> {
        std::env::var("MISTRAL_API_KEY").ok().map(Self::new)
    }
}

/// Mistral-specific hooks to fix JSON compatibility
#[derive(Clone, Copy)]
pub struct MistralHooks;

#[async_trait]
impl JsonHooks for MistralHooks {
    async fn before_send(&self, mut json: Value) -> Result<Value, APIError> {
        // Fix tool_choice for Mistral compatibility
        // Mistral uses "any" instead of "required" to force tool usage
        // Изменяем только указанное поле динамического JSON.
        if let Some(tool_choice) = json.get_mut("tool_choice") {
            if tool_choice == "required" {
                *tool_choice = Value::String("any".to_string());
            }
        }

        Ok(json)
    }

    async fn after_receive(&self, mut json: Value) -> Result<Value, APIError> {
        // Fix missing "type" field in tool_calls for Mistral responses (non-streaming)
        if let Some(choices) = json.get_mut("choices").and_then(|c| c.as_array_mut()) {
            for choice in choices {
                if let Some(message) = choice.get_mut("message") {
                    if let Some(tool_calls) = message
                        .get_mut("tool_calls")
                        .and_then(|tc| tc.as_array_mut())
                    {
                        for tool_call in tool_calls {
                            if tool_call.get("type").is_none() {
                                // Предполагаем объект; некорректный тип может вызвать panic.
                                tool_call.as_object_mut().unwrap().insert(
                                    "type".to_string(),
                                    Value::String("function".to_string()),
                                );
                            }
                        }
                    }
                }
            }
        }
        Ok(json)
    }

    // Потоковый формат использует delta вместо message.
    async fn after_receive_stream(&self, mut json: Value) -> Result<Value, APIError> {
        // Fix missing "type" field in tool_calls for Mistral responses (streaming)
        // Streaming responses have a slightly different structure with delta
        if let Some(choices) = json.get_mut("choices").and_then(|c| c.as_array_mut()) {
            for choice in choices {
                if let Some(delta) = choice.get_mut("delta") {
                    if let Some(tool_calls) =
                        delta.get_mut("tool_calls").and_then(|tc| tc.as_array_mut())
                    {
                        for tool_call in tool_calls {
                            if tool_call.get("type").is_none() {
                                tool_call.as_object_mut().unwrap().insert(
                                    "type".to_string(),
                                    Value::String("function".to_string()),
                                );
                            }
                        }
                    }
                }
            }
        }
        Ok(json)
    }
}

#[async_trait]
impl LlmProvider for MistralProvider {
    async fn models(&self) -> Result<ListModelResponse, LlmError> {
        // Fetch models from Mistral API using the existing HTTP client
        let url = format!("{}/models", self.client.base_url);

        let response = self
            .client
            .http_client
            .get(&url)
            .header("Authorization", format!("Bearer {}", self.client.api_key))
            .send()
            .await
            .map_err(|e| Box::new(e) as LlmError)?;

        // Строгий DTO, без отдельной проверки HTTP-статуса в этом пути.
        let mistral_response: MistralListModelResponse =
            response.json().await.map_err(|e| Box::new(e) as LlmError)?;

        // Filter models that support function calling and convert to OpenAI format
        let filtered_models: Vec<Model> = mistral_response
            .data
            .into_iter()
            // Каталог ограничен заявленной поддержкой вызовов функций.
            .filter(|model| model.capabilities.function_calling)
            .map(|model| model.into())
            .collect();

        Ok(ListModelResponse {
            object: "list".to_string(),
            data: filtered_models,
        })
    }

    async fn default_model(&self) -> Result<String, LlmError> {
        Ok("mistral-small-latest".to_string())
    }

    async fn chat(
        &self,
        mut request: ChatCompletionParameters,
    ) -> Result<ChatCompletionResponse, LlmError> {
        // Mistral uses max_tokens instead of max_completion_tokens
        // Адаптируем имя поля лимита перед отправкой.
        if request.max_completion_tokens.is_some() {
            request.max_tokens = request.max_completion_tokens;
            request.max_completion_tokens = None;
        }

        let response = self
            .client
            .chat_completion(&request, &self.hooks)
            .await
            .map_err(|e| Box::new(e) as LlmError)?;
        Ok(response)
    }

    async fn chat_stream(
        &self,
        mut request: ChatCompletionParameters,
    ) -> Result<LlmStream, LlmError> {
        // Ensure streaming is enabled
        request.stream = Some(true);

        // Mistral uses max_tokens instead of max_completion_tokens
        if request.max_completion_tokens.is_some() {
            request.max_tokens = request.max_completion_tokens;
            request.max_completion_tokens = None;
        }

        let stream = self
            .client
            .chat_completion_stream(&request, self.hooks)
            .await
            .map_err(|e| Box::new(e) as LlmError)?;

        let converted_stream = stream.map(|result| result.map_err(|e| Box::new(e) as LlmError));

        Ok(Box::new(Box::pin(converted_stream)))
    }

    fn supports_functions(&self, model: String) -> bool {
        true
    }

    fn supports_structured_output(&self, model: String) -> bool {
        true
    }

    fn name(&self) -> &'static str {
        "mistral"
    }

    fn info() -> ProviderInfo {
        ProviderInfo {
            name: "mistral",
            display_name: "Mistral AI (Mixtral, Pixtral)",
            env_vars: vec![EnvVar::required("MISTRAL_API_KEY", "Mistral AI API key")],
        }
    }
}
