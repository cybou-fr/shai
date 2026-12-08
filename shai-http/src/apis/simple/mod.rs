//! # Урок 175. Simple API: собственный протокол SHAI
//!
//! types.rs задаёт JSON-контракты запросов, истории и ответов.
//! handler.rs связывает запрос с сессией, formatter.rs переводит
//! события в MultiModalStreamingResponse. pub use предоставляет
//! краткие импорты для Router и других компонентов.
//! Слово multimodal в названии не гарантирует фактическую
//! обработку изображений, вложений или речи. В текущем handler
//! реализована главным образом текстовая проекция.
//! Сначала изучите DTO, затем преобразование trace и событий.

pub mod formatter;
pub mod handler;
pub mod types;

pub use formatter::SimpleFormatter;
pub use handler::{handle_multimodal_query_stream, handle_multimodal_query_stream_with_session};
pub use types::{Message, MultiModalQuery};
