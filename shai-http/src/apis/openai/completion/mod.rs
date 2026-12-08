//! # Урок 172. Chat Completions: обработчик и форматтер
//!
//! handler.rs преобразует HTTP-запрос в trace, запускает сессию
//! и выбирает полный ответ или SSE. formatter.rs переводит
//! AgentEvent в ChatCompletionChunkResponse.
//! pub use handler::* повторно экспортирует публичные элементы
//! модуля handler, но не делает приватные функции публичными.
//! Общая граница: handler отвечает за оркестрацию, formatter —
//! за представление событий. Ни один из них не является
//! реализацией самой языковой модели.

pub mod formatter;
pub mod handler;

pub use handler::*;
