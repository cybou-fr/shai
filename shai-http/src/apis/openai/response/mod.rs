//! # Урок 179. Responses API: объект ответа и поток событий
//!
//! types.rs определяет локальные DTO SSE и преобразование input,
//! handler.rs управляет созданием, наблюдением и отменой сессии,
//! formatter.rs строит ResponseObject и события output items.
//! pub use экспортирует три handler для Router.
//! В отличие от Chat Completions, здесь есть отдельные
//! идентификаторы элементов результата и sequence_number.
//! Это частичная реализация внешнего протокола, а не
//! полный Responses API. В частности, непотоковый POST
//! не реализован. Изучайте контракт вместе с фактическим
//! использованием EventFormatter в streaming.rs.

pub mod formatter;
pub mod handler;
pub mod types;

pub use handler::{handle_cancel_response, handle_get_response, handle_response};
