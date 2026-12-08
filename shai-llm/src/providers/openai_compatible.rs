//! # Урок 121. OpenAI-compatible: смена адреса без смены интерфейса
//!
//! OpenAICompatibleProvider позволяет подключить сервис,
//! который принимает запросы в совместимом формате Chat API.
//! Вместо фиксированного адреса new получает base_url вместе
//! с api_key. Оба значения — владеющие String.
//! set_base_url получает заимствованный &str и настраивает SDK.
//! Совместимость формата не гарантирует одинаковое поведение,
//! производительность, правила хранения данных или поддержку tools.
//!
//! from_env сопоставляет кортеж из двух Result через match.
//! Ветка (Ok(api_key), Ok(base_url)) создаёт провайдер только
//! при успешном чтении обеих переменных:
//! OPENAI_COMPATIBLE_API_KEY и OPENAI_COMPATIBLE_BASE_URL.
//! _ охватывает все остальные сочетания.
//! Код не проверяет непустоту строк и не осуществляет сетевой
//! пробный запрос при создании.
//!
//! models использует общий tolerant parser каталога. Собственного
//! default_model нет, поэтому применяется реализация trait:
//! первый id либо ошибка при пустом списке.
//! chat делегирует SDK, оборачивая ошибку в LlmError.
//! mut response здесь не изменяется после получения — это
//! пример избыточной изменяемости, которую можно удалить
//! в отдельном рефакторинге.
//!
//! В потоковой ветке request.stream получает Some(true).
//! map адаптирует тип каждого элемента без предварительного
//! вычитывания всего потока; Box::pin и Box приводят результат
//! к общему LlmStream. Ошибка отдельного chunk не является
//! автоматическим повтором всего запроса.
//!
//! Обе функции supports_* игнорируют model и возвращают true.
//! Даже сервер, принимающий обычный chat, может не поддерживать
//! function calling, строгую JSON Schema или конкретные поля.
//! Реальные возможности нужно подтверждать независимо от этого флага.
//!
//! Особенно важна граница доверия: на настроенный base_url
//! отправляются ключ и история сообщений. Пользовательская
//! конфигурация адреса не является автоматически безопасной.
//! Проверка URL, TLS, политика доступных адресов и защита ключа
//! не реализованы в этом адаптере отдельными правилами.
//! info описывает требуемые настройки, а не валидирует их.
//! Исходный код и адреса сохранены.

// llm/providers/openai_compatible.rs
use crate::provider::{EnvVar, LlmError, LlmProvider, LlmStream, ProviderInfo};
use async_trait::async_trait;
use futures::StreamExt;
use openai_dive::v1::{
    api::Client,
    resources::{
        chat::{ChatCompletionChunkResponse, ChatCompletionParameters, ChatCompletionResponse},
        model::ListModelResponse,
        shared::Usage,
    },
};
use serde_json::Value;

pub struct OpenAICompatibleProvider {
    client: Client,
}

impl OpenAICompatibleProvider {
    pub fn new(api_key: String, base_url: String) -> Self {
        let mut client = Client::new(api_key);
        // Адрес из конфигурации определяет получателя ключа и контекста.
        client.set_base_url(&base_url);
        Self { client }
    }

    /// Create OpenAI Compatible provider from environment variables
    /// Returns None if required environment variables are not set
    pub fn from_env() -> Option<Self> {
        // Успех чтения обеих переменных, не проверка их содержимого.
        match (
            std::env::var("OPENAI_COMPATIBLE_API_KEY"),
            std::env::var("OPENAI_COMPATIBLE_BASE_URL"),
        ) {
            (Ok(api_key), Ok(base_url)) => Some(Self::new(api_key, base_url)),
            _ => None,
        }
    }
}

#[async_trait]
impl LlmProvider for OpenAICompatibleProvider {
    async fn models(&self) -> Result<ListModelResponse, LlmError> {
        super::models::list_models_compat(&self.client).await
    }

    async fn chat(
        &self,
        request: ChatCompletionParameters,
    ) -> Result<ChatCompletionResponse, LlmError> {
        let mut response = self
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
        // Включаем потоковое завершение в параметрах SDK.
        request.stream = Some(true);

        let stream = self
            .client
            .chat()
            .create_stream(request)
            .await
            .map_err(|e| Box::new(e) as LlmError)?;

        // Преобразование ошибок происходит при чтении очередного элемента.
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
        "openai_compatible"
    }

    fn info() -> ProviderInfo {
        ProviderInfo {
            name: "openai_compatible",
            display_name: "OpenAI Compatible API",
            env_vars: vec![
                EnvVar::required(
                    "OPENAI_COMPATIBLE_API_KEY",
                    "API key for OpenAI-compatible service",
                ),
                EnvVar::required(
                    "OPENAI_COMPATIBLE_BASE_URL",
                    "Base URL for OpenAI-compatible service",
                ),
            ],
        }
    }
}
