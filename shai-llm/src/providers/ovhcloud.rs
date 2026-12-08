//! # Урок 122. OVHcloud: адаптация параметров запроса
//!
//! OvhCloudProvider использует openai_dive и адрес по умолчанию,
//! заданный константой OVH_API_BASE. Это значение в исходнике,
//! не утверждение о текущем перечне доступных AI Endpoints.
//! new принимает ключ и Option<String> адреса.
//! unwrap_or_else лениво создаёт резервный String при None;
//! Some с пустым адресом не заменяется автоматически.
//! from_env требует успешного чтения OVH_API_KEY и допускает
//! отсутствие OVH_BASE_URL. Это отличается от create_provider
//! в client.rs, где отсутствующий ключ заменяется пустой строкой.
//! Проверка подключения не выполняется конструктором.
//!
//! ## Нормализация параметров
//!
//! sanitize_request принимает запрос по значению и возвращает
//! изменённый объект. max_completion_tokens — одно из полей
//! лимита генерации, max_tokens — другое поле API-контракта.
//! Если первое Some, его значение присваивается max_tokens,
//! а исходное поле очищается через None. При наличии обоих
//! значений max_completion_tokens имеет приоритет.
//! Это адаптация формы запроса под предположения данного сервера,
//! не проверка семантической эквивалентности всех моделей.
//! Функция не проверяет доступный контекст или допустимый предел.
//!
//! default_model ищет первый id с "nemo" в lowercase имени,
//! затем использует первый элемент каталога. Это локальная
//! эвристика выбора, не оценка цены, качества или возможностей.
//! models использует общий совместимый GET /models.
//!
//! chat и chat_stream вызывают sanitize_request до SDK.
//! Потоковая ветка сначала включает stream, затем адаптирует
//! лимит. StreamExt::map преобразует ошибки элементов,
//! Box::pin и Box приводят поток к LlmStream.
//! mut response в полном ответе не используется для изменений.
//! Поддержка functions и structured output заявляется true
//! для любого имени модели, без проверки метаданных каталога.
//!
//! Секрет и контекст передаются на выбранный endpoint.
//! Свойство доверенности сервера и его поддержка форматов
//! требуют отдельной проверки. Локальная адаптация поля не
//! исправляет слишком длинный запрос; см. describe_context_overflow.
//! Метаданные info перечисляют ключ и необязательный URL.
//! В данном проходе реальные запросы не выполнялись.

// llm/providers/ovhcloud.rs
use crate::provider::{EnvVar, LlmError, LlmProvider, LlmStream, ProviderInfo};
use async_trait::async_trait;
use futures::StreamExt;
use openai_dive::v1::{
    api::Client,
    error::APIError,
    resources::{
        chat::{ChatCompletionChunkResponse, ChatCompletionParameters, ChatCompletionResponse},
        model::ListModelResponse,
        shared::Usage,
    },
};
use serde_json::Value;

const OVH_API_BASE: &str = "https://oai.endpoints.kepler.ai.cloud.ovh.net/v1";

pub struct OvhCloudProvider {
    client: Client,
}

impl OvhCloudProvider {
    pub fn new(api_key: String, base_url: Option<String>) -> Self {
        let mut client = Client::new(api_key);
        // None получает резервный URL; Some не валидируется.
        let url = base_url.unwrap_or_else(|| OVH_API_BASE.to_string());
        client.set_base_url(&url);
        Self { client }
    }

    /// Create OVH Cloud provider from environment variables
    /// Returns None if required environment variables are not set
    pub fn from_env() -> Option<Self> {
        std::env::var("OVH_API_KEY").ok().map(|api_key| {
            let base_url = std::env::var("OVH_BASE_URL").ok();
            Self::new(api_key, base_url)
        })
    }

    fn sanitize_request(&self, mut request: ChatCompletionParameters) -> ChatCompletionParameters {
        // OVH uses max_tokens instead of max_completion_tokens
        // Переносим лимит в другое поле, перезаписывая существующее max_tokens.
        if request.max_completion_tokens.is_some() {
            request.max_tokens = request.max_completion_tokens;
            request.max_completion_tokens = None;
        }

        request
    }
}

#[async_trait]
impl LlmProvider for OvhCloudProvider {
    async fn models(&self) -> Result<ListModelResponse, LlmError> {
        super::models::list_models_compat(&self.client).await
    }

    async fn default_model(&self) -> Result<String, LlmError> {
        let models = self.models().await?; // Get the models

        models
            .data
            .iter()
            // Предпочтение по имени, а не по измеренной пригодности модели.
            .find(|m| m.id.to_lowercase().contains("nemo"))
            .or_else(|| models.data.first())
            .map(|m| m.id.clone())
            .ok_or_else(|| "no model available".into())
    }

    async fn chat(
        &self,
        request: ChatCompletionParameters,
    ) -> Result<ChatCompletionResponse, LlmError> {
        // Нормализуем поля перед передачей SDK.
        let sanitized_request = self.sanitize_request(request);
        let mut response = self
            .client
            .chat()
            .create(sanitized_request)
            .await
            .map_err(|e| Box::new(e) as LlmError)?;

        Ok(response)
    }

    async fn chat_stream(
        &self,
        mut request: ChatCompletionParameters,
    ) -> Result<LlmStream, LlmError> {
        request.stream = Some(true);
        let sanitized_request = self.sanitize_request(request);

        let stream = self
            .client
            .chat()
            .create_stream(sanitized_request)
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
        "ovhcloud"
    }

    fn info() -> ProviderInfo {
        ProviderInfo {
            name: "ovhcloud",
            display_name: "OVHcloud AI Endpoints",
            env_vars: vec![
                EnvVar::required("OVH_API_KEY", "OVHcloud API key"),
                EnvVar::optional(
                    "OVH_BASE_URL",
                    "OVHcloud base URL (defaults to standard endpoint)",
                ),
            ],
        }
    }
}
