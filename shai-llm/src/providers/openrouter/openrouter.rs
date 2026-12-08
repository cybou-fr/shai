//! # Урок 127. OpenRouterProvider: два HTTP-клиента и выбор модели
//!
//! OpenRouterProvider содержит SDK Client для chat, отдельный
//! reqwest::Client для нативного каталога, api_key и base_url.
//! new клонирует ключ для SDK и хранит оригинал в структуре,
//! создавая две копии секрета. Базовый URL задаётся константой
//! OPENROUTER_API_BASE. Это адрес в текущем коде, не проверка
//! доступности сервера. from_env использует OPENROUTER_API_KEY:
//! ошибка чтения становится None, успех вызывает new.
//! Конструктор не проверяет валидность ключа.
//!
//! ## Нативный каталог
//!
//! openrouter_models возвращает OpenRouterModelsResponse.
//! Он формирует GET /models, передаёт Bearer-заголовок
//! и Content-Type application/json, ожидает HTTP-ответ.
//! Content-Type здесь описывает предполагаемый формат,
//! но не заменяет Accept и проверку фактического ответа.
//! При транспортной ошибке map_err упаковывает reqwest::Error.
//! HTTP-статус проверяется отдельно: при неуспехе body читается
//! как текст, ошибка чтения заменяется "Unknown error".
//! std::io::Error::other оборачивает сообщение и статус
//! в общий LlmError, но не сохраняет отдельный тип
//! RateLimitedError и Retry-After. Тело ошибки не ограничено
//! по длине и не проходит редактирование секретов.
//!
//! При успешном статусе response.json().await десериализует
//! полный нативный DTO. Требуемые поля должны соответствовать
//! схеме из api.rs. models затем преобразует DTO в общий
//! ListModelResponse с потерей дополнительных метаданных.
//! Публичный openrouter_models позволяет получить их напрямую.
//!
//! default_model ищет первый id, содержащий "free" без учёта
//! регистра, иначе берёт первую модель каталога.
//! keywords — массив из одного &str, any проверяет совпадение.
//! Подстрока "free" не доказывает нулевую стоимость запроса,
//! доступность, лимиты или поддержку нужных возможностей.
//! При fallback может быть выбрана платная модель.
//! Код не использует полученный OpenRouterPricing для выбора.
//!
//! ## Chat и streaming
//!
//! chat делегирует SDK, а chat_stream включает stream=Some(true),
//! преобразует ошибки элементов через StreamExt::map и возвращает
//! Box<Pin<Box<...>>> как LlmStream. Это один поток,
//! обёрнутый для совместимости типов. Сборка полного текста
//! и tool calls не происходит в этом адаптере.
//! Поддержка функций и структурированного вывода объявляется
//! безусловно, хотя нативный каталог содержит supported_parameters.
//! Два клиента могут иметь отдельные пулы соединений и настройки.
//! Секрет и содержимое запросов уходят выбранному API;
//! важно учитывать также маршрутизацию к backend агрегатора.
//! Тесты и обращения к реальным провайдерам не выполнялись.

use super::api::OpenRouterModelsResponse;
use crate::provider::{EnvVar, LlmError, LlmProvider, LlmStream, ProviderInfo};
use async_trait::async_trait;
use futures::StreamExt;
use openai_dive::v1::{
    api::Client,
    resources::{
        chat::{ChatCompletionChunkResponse, ChatCompletionParameters, ChatCompletionResponse},
        model::ListModelResponse,
    },
};
use reqwest;

const OPENROUTER_API_BASE: &str = "https://openrouter.ai/api/v1";

pub struct OpenRouterProvider {
    client: Client,
    api_key: String,
    base_url: String,
    http_client: reqwest::Client,
}

impl OpenRouterProvider {
    pub fn new(api_key: String) -> Self {
        // SDK и нативный HTTP-путь хранят отдельные копии ключа.
        let mut client = Client::new(api_key.clone());
        client.set_base_url(OPENROUTER_API_BASE);
        Self {
            client,
            api_key,
            base_url: OPENROUTER_API_BASE.to_string(),
            http_client: reqwest::Client::new(),
        }
    }

    /// Create OpenRouter provider from environment variables
    /// Returns None if required environment variables are not set
    pub fn from_env() -> Option<Self> {
        std::env::var("OPENROUTER_API_KEY").ok().map(Self::new)
    }

    /// Get OpenRouter models using their native API format
    pub async fn openrouter_models(&self) -> Result<OpenRouterModelsResponse, LlmError> {
        let url = format!("{}/models", self.base_url);

        let response = self
            .http_client
            .get(&url)
            .header("Authorization", format!("Bearer {}", self.api_key))
            .header("Content-Type", "application/json")
            .send()
            .await
            .map_err(|e| Box::new(e) as LlmError)?;

        // Различаем успешный HTTP-статус и ответ с ошибкой.
        if !response.status().is_success() {
            let status = response.status();
            let text = response
                .text()
                .await
                .unwrap_or_else(|_| "Unknown error".to_string());
            return Err(Box::new(std::io::Error::other(format!(
                "OpenRouter API error {}: {}",
                status, text
            ))) as LlmError);
        }

        // Нативный JSON разбирается в полный типизированный DTO.
        let openrouter_response: OpenRouterModelsResponse =
            response.json().await.map_err(|e| Box::new(e) as LlmError)?;

        Ok(openrouter_response)
    }
}

#[async_trait]
impl LlmProvider for OpenRouterProvider {
    async fn models(&self) -> Result<ListModelResponse, LlmError> {
        let openrouter_response = self.openrouter_models().await?;
        // Общий интерфейс отбрасывает сведения, отсутствующие в Model.
        Ok(openrouter_response.to_openai_models_response())
    }

    async fn default_model(&self) -> Result<String, LlmError> {
        let models = self.models().await?;

        // Эвристика имени не является расчётом цены.
        let keywords = ["free"];
        models
            .data
            .iter()
            .find(|m| keywords.iter().any(|kw| m.id.to_lowercase().contains(kw)))
            .or_else(|| models.data.first())
            .map(|m| m.id.clone())
            .ok_or_else(|| "no model available".into())
    }

    async fn chat(
        &self,
        request: ChatCompletionParameters,
    ) -> Result<ChatCompletionResponse, LlmError> {
        let response = self
            .client
            .chat()
            .create(request)
            .await
            .map_err(|e| Box::new(e) as LlmError)?;
        Ok(response)
    }

    async fn chat_stream(
        &self,
        mut request: ChatCompletionParameters,
    ) -> Result<LlmStream, LlmError> {
        // Ensure streaming is enabled
        // Потоковое завершение включаем до вызова SDK.
        request.stream = Some(true);

        let stream = self
            .client
            .chat()
            .create_stream(request)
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
        "openrouter"
    }

    fn info() -> ProviderInfo {
        ProviderInfo {
            name: "openrouter",
            display_name: "OpenRouter (Multiple AI Providers)",
            env_vars: vec![EnvVar::required("OPENROUTER_API_KEY", "OpenRouter API key")],
        }
    }
}
