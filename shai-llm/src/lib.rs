//! # Урок 03. Библиотека доступа к LLM
//!
//! LLM — большая языковая модель; эта библиотека отделяет работу с API
//! провайдеров от жизненного цикла агента. Приложение может использовать
//! её отдельно от shai-core. Этот файл определяет поверхность библиотеки.
//!
//! chat — сообщения и диалог; client — клиент; error — обработка ошибок;
//! logging — журналирование; provider — интерфейс провайдера;
//! providers — реализации; tool — протокол вызова инструментов.
//!
//! pub mod объявляет модуль, а pub use повторно экспортирует уже объявленное
//! имя. Например, LlmClient можно импортировать через shai_llm::LlmClient
//! вместо shai_llm::client::LlmClient. Это не копирование типа и не создание
//! второго экземпляра клиента. Фигурные скобки в use группируют импорты
//! из одного пути. Атрибут #![allow(...)] действует на всю библиотеку.
//!
//! Вторая группа экспортов посвящена ошибкам, включая переполнение контекста
//! и ограничения частоты запросов. Третья — описаниям инструментов,
//! ответам ассистента, преобразованию сообщений и построителям запросов.
//! Builder — объект, который позволяет поэтапно задавать параметры операции.
//!
//! Далее читать provider.rs, chat.rs, client.rs и tool/mod.rs.

#![allow(clippy::module_inception)]
// async_trait-generated futures trip double_must_use on methods returning Result
#![allow(clippy::double_must_use)]
pub mod chat;
pub mod client;
pub mod error;
pub mod logging;
pub mod provider;
pub mod providers;
pub mod tool;

// Re-export our client
pub use client::LlmClient;

pub use error::{
    describe_context_overflow, describe_llm_error, parse_retry_after, retry_after_from_headers,
    RateLimitedError,
};

pub use tool::{
    AssistantResponse, ContainsTool, FunctionCallingAutoBuilder, FunctionCallingRequiredBuilder,
    IntoChatMessage, StructuredOutputBuilder, ToolBox, ToolCallMethod, ToolDescription,
};
