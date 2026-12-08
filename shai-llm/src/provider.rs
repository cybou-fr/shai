//! # Урок 113. LlmProvider: интерфейс независимого от поставщика клиента
//!
//! Провайдер — реализация обмена с конкретным сервисом LLM.
//! LlmProvider объединяет их общим контрактом. Это позволяет CoderBrain
//! не зависеть от конкретных URL, форматов и способов авторизации.
//! Общие запросы и ответы представлены типами openai_dive;
//! провайдер с другим протоколом должен преобразовать данные.
//!
//! LlmError — псевдоним Box<dyn Error + Send + Sync>. Box владеет
//! ошибкой неизвестного на этапе компиляции конкретного типа.
//! dyn Error предоставляет динамическое диспетчеризование;
//! Send допускает передачу между потоками, Sync — совместное
//! заимствование. Это не гарантия корректной классификации ошибок.
//!
//! LlmStream — Box<dyn Stream<Item = Result<Chunk, LlmError>> + Send + Unpin>.
//! Future выдаёт один итог, Stream — последовательность элементов.
//! Каждый элемент может быть успешным фрагментом или ошибкой.
//! Ошибка получения самого потока и ошибка внутри потока различаются.
//! Unpin позволяет перемещать значение согласно контракту Pin;
//! внутри реализации могут использоваться закреплённые через Box::pin
//! Future/Stream. Для извлечения очередного элемента обычно
//! используется StreamExt::next().await.
//!
//! EnvVar описывает имя, назначение и обязательность переменной,
//! но не хранит её значение. ProviderInfo содержит статические
//! имена провайдера и Vec метаданных окружения.
//! &'static str ссылается на данные, доступные всю жизнь программы.
//! required/optional — конструкторы, не проверка наличия переменной.
//!
//! #[async_trait] преобразует async-методы для вызовов через
//! trait object. models возвращает каталог, default_model по
//! умолчанию выбирает первую запись или ошибку. Порядок каталога
//! не является доказательством качества или пригодности модели.
//! chat возвращает полный ответ, chat_stream — поток фрагментов.
//! supports_functions и supports_structured_output декларируют
//! возможности по имени модели; проверка реального ответа нужна отдельно.
//! info() требует Self: Sized: статический метод можно вызвать
//! на конкретном типе, но не через dyn LlmProvider.
//! Это позволяет остальному trait оставаться dyn-совместимым.
//!
//! Отдельный impl Debug for dyn LlmProvider выводит только имя
//! провайдера. Это полезно, чтобы LlmClient не печатал ключи
//! при Debug, но другие структуры и логи нужно проверять отдельно.
//! Сам интерфейс не вводит тайм-ауты, retry или rate limiting;
//! этим занимаются реализации и клиент.

use async_trait::async_trait;
use futures::Stream;
use openai_dive::v1::endpoints::chat::Chat;
use openai_dive::v1::resources::{
    chat::{ChatCompletionChunkResponse, ChatCompletionParameters, ChatCompletionResponse},
    model::ListModelResponse,
};
use std::error::Error;
use std::fmt::Debug;

// Стираем конкретный тип ошибки, сохраняя общий Error-контракт.
pub type LlmError = Box<dyn Error + Send + Sync>;
// Поток выдаёт Result для каждого фрагмента, а не один итог.
pub type LlmStream =
    Box<dyn Stream<Item = Result<ChatCompletionChunkResponse, LlmError>> + Send + Unpin>;

#[derive(Debug, Clone)]
pub struct EnvVar {
    pub name: String,
    pub description: String,
    pub required: bool,
}

#[derive(Debug, Clone)]
pub struct ProviderInfo {
    pub name: &'static str,
    pub display_name: &'static str,
    pub env_vars: Vec<EnvVar>,
}

impl EnvVar {
    pub fn required(name: &str, description: &str) -> Self {
        Self {
            name: name.to_string(),
            description: description.to_string(),
            required: true,
        }
    }

    pub fn optional(name: &str, description: &str) -> Self {
        Self {
            name: name.to_string(),
            description: description.to_string(),
            required: false,
        }
    }
}

#[async_trait]
// Единый dyn-совместимый интерфейс разных API.
pub trait LlmProvider: Send + Sync {
    async fn models(&self) -> Result<ListModelResponse, LlmError>;

    async fn default_model(&self) -> Result<String, LlmError> {
        // Default-реализация выбирает первый элемент каталога.
        let models = self.models().await?;
        models
            .data
            .first()
            .map(|m| m.id.clone())
            .ok_or_else(|| "no model available".into())
    }

    async fn chat(
        &self,
        request: ChatCompletionParameters,
    ) -> Result<ChatCompletionResponse, LlmError>;

    async fn chat_stream(&self, request: ChatCompletionParameters) -> Result<LlmStream, LlmError>;

    fn supports_functions(&self, model: String) -> bool;

    fn supports_structured_output(&self, model: String) -> bool;

    fn name(&self) -> &'static str;

    /// Returns provider information including environment variables
    // Статический метод относится к конкретному Sized-типу.
    fn info() -> ProviderInfo
    where
        Self: Sized;
}

// Debug trait object ограничен названием провайдера.
impl Debug for dyn LlmProvider {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        let debug = format!("LlmProvider({})", self.name());
        write!(f, "{}", debug)
    }
}
