//! # Урок 166. Серверные сессии: границы владения
//!
//! Внутренние модули lifecycle, logger, manager и session
//! объявлены через mod без pub. pub use предоставляет
//! выбранные типы и функции через общий интерфейс session.
//! RequestLifecycle удерживает guard запроса; AgentSession
//! содержит работающего агента и контроллер; SessionManager
//! хранит реестр сессий; logger форматирует события.
//! SessionData и SessionPersist повторно экспортируются
//! из shai-core, чтобы не дублировать файловое хранилище.
//!
//! Различайте HTTP-запрос, живую серверную сессию и сохранённую
//! историю. Запрос может закончиться, пока persistent-агент
//! остаётся в памяти; сохранённый JSON может пережить
//! процесс, но не содержит всех активных ресурсов.
//! Ephemeral в текущей реализации также может сохранять trace.
//! Идентификатор сессии не заменяет проверку личности владельца.
//! В последующих уроках отдельно рассматриваются блокировки,
//! отмена, Drop и восстановление с диска.

mod lifecycle;
mod logger;
mod manager;
mod session;

pub use lifecycle::RequestLifecycle;
pub use logger::log_event;
pub use manager::{SessionManager, SessionManagerConfig};
pub use session::{AgentSession, RequestSession};
pub use shai_core::session::{SessionData, SessionPersist};
