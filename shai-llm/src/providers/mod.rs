//! # Урок 116. Адаптеры провайдеров LLM
//!
//! Этот модуль объявляет Anthropic, Mistral, Ollama, OpenAI,
//! OpenAI-compatible, OpenRouter и OVHcloud, а также общий
//! helper моделей. Каждый провайдер реализует LlmProvider
//! или использует вспомогательный HTTP-клиент.
//! Название "OpenAI-compatible" означает предполагаемую
//! совместимость формы API, а не идентичность всех возможностей.
//! Важны различия streaming, tool calling, reasoning и ошибок.
//!
//! pub mod делает модули публичными; cfg(test) подключает
//! тесты только при тестовой компиляции. Закомментированный
//! mistral_native не подключается и не является доступной
//! реализацией. Само объявление модулей не выполняет запросы.
//! Сначала изучите provider.rs, client.rs, chat.rs и models.rs,
//! затем конкретные адаптеры и их тесты.

pub mod anthropic;
pub mod mistral;
pub mod models;
pub mod ollama;
pub mod openai;
pub mod openai_compatible;
pub mod openrouter;
pub mod ovhcloud;
// pub mod mistral_native; // TODO: Complete implementation

#[cfg(test)]
mod tests;
