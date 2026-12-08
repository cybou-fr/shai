//! # Урок 123. Ollama: локальный или удалённый совместимый сервер
//!
//! OllamaProvider использует OpenAI-совместимый HTTP-интерфейс
//! Ollama, а не непосредственно загружает веса модели в Rust.
//! По умолчанию адрес в исходнике — http://127.0.0.1:11434/v1.
//! 127.0.0.1 — loopback: обращение к сетевому стеку текущего
//! хоста, а не к произвольной машине локальной сети.
//! Сервер должен быть запущен отдельно; наличие объекта Client
//! не подтверждает наличие модели или работающего процесса.
//!
//! new(base_url) делегирует with_api_key(base_url, None).
//! Option<String> ключа различает отсутствие значения и
//! переданный текст; unwrap_or_default даёт пустой String.
//! Адрес при None получает значение OLLAMA_BASE_URL.
//! Для удалённого сервера можно задать ключ для Bearer auth.
//! Локальный HTTP по умолчанию не означает, что любой
//! переопределённый адрес локален или защищён шифрованием.
//!
//! ## Обнаружение конфигурации
//!
//! from_env читает OLLAMA_BASE_URL и OLLAMA_API_KEY,
//! превращая Result в Option через ok().
//! from_vars возвращает None, если обе переменные отсутствуют.
//! Если хотя бы одна Some, создаётся провайдер; отсутствие
//! адреса тогда заменяется default. Это важное отличие от
//! явного new(None), который всегда создаёт объект.
//! Старые комментарии в LlmClient и тестовых helpers о том,
//! что from_env_ollama всегда Some, не соответствуют этой логике.
//! Some("") также выбирает провайдер, поскольку проверяется
//! наличие значения, а не непустота.
//!
//! ## Общий интерфейс
//!
//! models вызывает list_models_compat, который отправляет
//! Bearer-заголовок только при непустом ключе. Не следует
//! переносить эту гарантию на все другие пути SDK без проверки.
//! default_model ищет первый id с подстрокой "smol",
//! иначе берёт первую запись. Он не измеряет размер модели,
//! доступную RAM/VRAM, скорость или пригодность для задач.
//! chat делегирует полное завершение SDK. chat_stream
//! устанавливает stream=Some(true), адаптирует ошибки chunks
//! через map и возвращает закреплённый динамический поток.
//! Поддержка функций и структурированного вывода заявляется
//! безусловно, хотя зависит от конкретной модели и сервера.
//!
//! ## Тесты
//!
//! Локальные unit-тесты проверяют пустой ключ, default URL,
//! метаданные optional и все основные сочетания Option.
//! from_vars позволяет делать это без изменения глобального
//! окружения процесса. Два async-теста используют mockito:
//! локальный HTTP-сервер ожидает GET /v1/models с Bearer
//! test-key или с отсутствующим Authorization.
//! mock.assert_async() проверяет, что ожидаемый вызов произошёл.
//! Эти тесты не запускают Ollama, не загружают модели и не
//! проверяют заголовки всех chat/stream запросов.
//! Тесты в текущем проходе не запускались.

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
    },
};

const OLLAMA_BASE_URL: &str = "http://127.0.0.1:11434/v1";

pub struct OllamaProvider {
    client: Client,
}

impl OllamaProvider {
    pub fn new(base_url: Option<String>) -> Self {
        // Обычный конструктор делегирует варианту с необязательным ключом.
        Self::with_api_key(base_url, None)
    }

    /// Create an Ollama provider that authenticates with `api_key`, sent as
    /// `Authorization: Bearer <api_key>` (e.g. ollama.com or a server behind an
    /// authenticating proxy). `None` behaves exactly like [`OllamaProvider::new`].
    pub fn with_api_key(base_url: Option<String>, api_key: Option<String>) -> Self {
        let mut client = Client::new(api_key.unwrap_or_default());
        let url = base_url.unwrap_or_else(|| OLLAMA_BASE_URL.to_string());
        client.set_base_url(&url);
        Self { client }
    }

    /// Create Ollama provider from environment variables
    /// Returns None unless OLLAMA_BASE_URL or OLLAMA_API_KEY is set
    pub fn from_env() -> Option<Self> {
        Self::from_vars(
            std::env::var("OLLAMA_BASE_URL").ok(),
            std::env::var("OLLAMA_API_KEY").ok(),
        )
    }

    /// Either variable selects Ollama; a missing base URL falls back to the default.
    fn from_vars(base_url: Option<String>, api_key: Option<String>) -> Option<Self> {
        // Автообнаружение не выбирает Ollama без обеих отсутствующих настроек.
        if base_url.is_none() && api_key.is_none() {
            return None;
        }
        Some(Self::with_api_key(base_url, api_key))
    }
}

#[async_trait]
impl LlmProvider for OllamaProvider {
    async fn models(&self) -> Result<ListModelResponse, LlmError> {
        super::models::list_models_compat(&self.client).await
    }

    async fn default_model(&self) -> Result<String, LlmError> {
        let models = self.models().await?; // Get the models

        models
            .data
            .iter()
            // Выбираем по подстроке id, не по размеру модели.
            .find(|m| m.id.to_lowercase().contains("smol"))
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
        // Запрашиваем streaming у совместимого endpoint.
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
        "ollama"
    }

    fn info() -> ProviderInfo {
        ProviderInfo {
            name: "ollama",
            display_name: "Ollama",
            env_vars: vec![
                EnvVar::optional("OLLAMA_BASE_URL", "ollama base open ai compat url"),
                EnvVar::optional(
                    "OLLAMA_API_KEY",
                    "API key sent as a Bearer token (only needed if the server requires auth)",
                ),
            ],
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn api_key_is_optional_and_defaults_to_empty() {
        let provider = OllamaProvider::new(None);
        assert_eq!(provider.client.api_key, "");
        assert_eq!(provider.client.base_url, OLLAMA_BASE_URL);

        let provider = OllamaProvider::with_api_key(None, None);
        assert_eq!(provider.client.api_key, "");
    }

    #[test]
    fn info_lists_optional_api_key() {
        let info = OllamaProvider::info();
        let key = info
            .env_vars
            .iter()
            .find(|v| v.name == "OLLAMA_API_KEY")
            .expect("OLLAMA_API_KEY should be listed");
        assert!(!key.required);
    }

    #[test]
    fn from_vars_selects_ollama_when_either_variable_is_set() {
        assert!(OllamaProvider::from_vars(None, None).is_none());

        let key_only = OllamaProvider::from_vars(None, Some("k".to_string())).unwrap();
        assert_eq!(key_only.client.base_url, OLLAMA_BASE_URL);
        assert_eq!(key_only.client.api_key, "k");

        let url_only =
            OllamaProvider::from_vars(Some("http://gpu-box:11434/v1".to_string()), None).unwrap();
        assert_eq!(url_only.client.base_url, "http://gpu-box:11434/v1");
        assert_eq!(url_only.client.api_key, "");
    }

    #[tokio::test]
    // Mock проверяет заголовок именно запроса каталога моделей.
    async fn api_key_is_sent_as_bearer_token() {
        let mut server = mockito::Server::new_async().await;
        let mock = server
            .mock("GET", "/v1/models")
            .match_header("authorization", "Bearer test-key")
            .with_status(200)
            .with_body(r#"{"object":"list","data":[{"id":"llama3"}]}"#)
            .create_async()
            .await;

        let provider = OllamaProvider::with_api_key(
            Some(format!("{}/v1", server.url())),
            Some("test-key".to_string()),
        );
        let models = provider.models().await.expect("models");
        assert_eq!(models.data[0].id, "llama3");
        mock.assert_async().await;
    }

    #[tokio::test]
    // Проверяем отсутствие заголовка в GET /models без ключа.
    async fn no_authorization_header_without_api_key() {
        let mut server = mockito::Server::new_async().await;
        let mock = server
            .mock("GET", "/v1/models")
            .match_header("authorization", mockito::Matcher::Missing)
            .with_status(200)
            .with_body(r#"{"object":"list","data":[{"id":"llama3"}]}"#)
            .create_async()
            .await;

        let provider = OllamaProvider::new(Some(format!("{}/v1", server.url())));
        provider.models().await.expect("models");
        mock.assert_async().await;
    }
}
