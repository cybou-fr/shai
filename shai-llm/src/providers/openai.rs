//! # Урок 120. OpenAIProvider: адаптер стандартного Chat API
//!
//! Этот тип реализует LlmProvider с помощью SDK openai_dive.
//! SDK — библиотека, скрывающая детали HTTP-запросов и
//! сериализации. Адаптер переводит её интерфейс в общий контракт
//! SHAI, чтобы вызывающий код не зависел от конкретного клиента.
//!
//! OpenAIProvider содержит приватное поле client типа Client.
//! new принимает владеющий String с ключом, передаёт его
//! конструктору SDK и задаёт базовый URL API. Это настройка объекта,
//! а не проверка сети, ключа или доступности модели.
//! from_env читает OPENAI_API_KEY: Result::ok превращает успех
//! в Some, ошибку в None; map вызывает Self::new только при Some.
//! Пустая переменная тоже может образовать Some. Ключ является
//! секретом; его не следует включать в диагностику и промпты.
//!
//! ## Каталог и выбор модели
//!
//! models делегирует list_models_compat, описанному в models.rs.
//! default_model ожидает каталог и ищет первый id, содержащий
//! буквальную подстроку "gpt4" без учёта регистра.
//! Важно: строка "gpt-4" не содержит "gpt4". Это эвристика,
//! не ранжирование по качеству или актуальности.
//! or_else лениво использует первый элемент каталога,
//! map клонирует id, ok_or_else превращает None в LlmError.
//! При пустом списке получается ошибка, а не случайная модель.
//!
//! ## Полный ответ и поток
//!
//! chat вызывает client.chat().create(request).await.
//! &self означает заимствование адаптера; сам запрос передаётся
//! SDK по значению. map_err упаковывает ошибку в Box<dyn Error
//! + Send + Sync>, оператор ? возвращает её вызывающему.
//! Функция не выполняет инструменты, указанные в ответе.
//!
//! chat_stream принимает mut request и устанавливает stream=Some(true).
//! StreamExt::map преобразует каждый будущий Result потока,
//! не собирая все фрагменты в Vec. Внутренний map_err меняет
//! только ошибку. Box::pin закрепляет поток, а внешний Box
//! приводится к общему LlmStream. Это комбинация владения,
//! Pin и динамического полиморфизма, не два отдельных потока.
//! Ошибки при создании потока отличаются от ошибок его элементов.
//! Сбор текста и аргументов tool calls остаётся задачей потребителя.
//!
//! supports_functions и supports_structured_output всегда true;
//! параметр model не используется. Это декларация адаптера,
//! а не подтверждение возможностей каждого model id.
//! info возвращает статические метаданные и требуемое имя
//! переменной окружения, не её секретное значение.
//! Путь через SDK не сохраняет Retry-After тем же способом,
//! что собственный ChatClient (см. error.rs и client.rs).
//! Все исходные настройки и логика сохранены.

// llm/providers/openai.rs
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

pub struct OpenAIProvider {
    client: Client,
}

impl OpenAIProvider {
    pub fn new(api_key: String) -> Self {
        // Настраиваем SDK; это не проверка соединения.
        let mut client = Client::new(api_key);
        client.set_base_url("https://api.openai.com/v1");
        Self { client }
    }

    /// Create OpenAI provider from environment variables
    /// Returns None if required environment variables are not set
    pub fn from_env() -> Option<Self> {
        std::env::var("OPENAI_API_KEY").ok().map(Self::new)
    }
}

#[async_trait]
impl LlmProvider for OpenAIProvider {
    async fn models(&self) -> Result<ListModelResponse, LlmError> {
        super::models::list_models_compat(&self.client).await
    }

    async fn default_model(&self) -> Result<String, LlmError> {
        let models = self.models().await?; // Get the models

        models
            .data
            .iter()
            // Буквальная эвристика: gpt-4 и gpt4 — разные подстроки.
            .find(|m| m.id.to_lowercase().contains("gpt4"))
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
        // Явно запрашиваем потоковую форму ответа.
        request.stream = Some(true);

        let stream = self
            .client
            .chat()
            .create_stream(request)
            .await
            .map_err(|e| Box::new(e) as LlmError)?;

        // Адаптируем каждый Result лениво, не собирая весь поток.
        let converted_stream = stream.map(|result| result.map_err(|e| Box::new(e) as LlmError));

        Ok(Box::new(Box::pin(converted_stream)))
    }

    // Возможности конкретного model id здесь не проверяются.
    fn supports_functions(&self, model: String) -> bool {
        true
    }

    fn supports_structured_output(&self, model: String) -> bool {
        true
    }

    fn name(&self) -> &'static str {
        "openai"
    }

    fn info() -> ProviderInfo {
        ProviderInfo {
            name: "openai",
            display_name: "OpenAI (GPT-4, GPT-3.5)",
            env_vars: vec![EnvVar::required("OPENAI_API_KEY", "OpenAI API key")],
        }
    }
}
