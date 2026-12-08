//! # Урок 171. OpenAI-совместимый сервер: два протокола
//!
//! completion реализует Chat Completions, response — Responses.
//! pub mod объявляет модуль, pub use предоставляет короткий путь
//! к обработчикам Router. Здесь нет вызова внешнего API OpenAI:
//! это входной HTTP-интерфейс самого SHAI. Ядро может использовать
//! другой LLM-провайдер и выполнять инструменты на сервере.
//!
//! Chat Completions принимает messages и создаёт ephemeral-агента.
//! Responses использует input и previous_response_id, а также
//! более детализированные события с output items. Реализация
//! поддерживает только часть соответствующих форматов.
//! Не смешивайте совместимый JSON с полной совместимостью
//! поведения, управления сессиями или безопасности.

pub mod completion;
pub mod response;

pub use completion::handle_chat_completion;
pub use response::{handle_cancel_response, handle_get_response, handle_response};
