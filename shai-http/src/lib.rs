//! # Урок 04. HTTP-интерфейс
//!
//! Этот crate предоставляет серверную обёртку над агентом. HTTP — протокол
//! запросов и ответов; SSE (Server-Sent Events) позволяет серверу отправлять
//! клиенту последовательность текстовых событий в одном HTTP-ответе.
//! Такой поток подходит для постепенной передачи результатов генерации.
//!
//! apis — обработчики API; error — представление ошибок;
//! http — запуск и состояние сервера; session — жизненный цикл сессий;
//! streaming — преобразование событий в поток.
//!
//! pub use формирует удобные короткие пути для пользователей библиотеки:
//! например, shai_http::start_server вместо shai_http::http::start_server.
//! Сервер не стартует от самого импорта — нужно вызвать соответствующую
//! функцию. Конфигурация, состояние сервера и менеджер сессий — разные
//! понятия: параметры запуска, данные работающего сервера и управление
//! отдельными взаимодействиями соответственно.
//!
//! Далее читать http.rs, session/mod.rs и streaming.rs.
//! Атрибуты Clippy в начале crate подавляют лишь указанные lint-проверки.

#![allow(clippy::module_inception)]
// async_trait-generated futures trip double_must_use on methods returning Result
#![allow(clippy::double_must_use)]
pub mod apis;
pub mod error;
pub mod http;
pub mod session;
pub mod streaming;

pub use error::{ApiJson, ErrorResponse};
pub use http::{start_server, ServerConfig, ServerState};
pub use session::{AgentSession, SessionManager, SessionManagerConfig};
pub use streaming::{event_to_sse_stream, session_to_sse_stream, EventFormatter};
