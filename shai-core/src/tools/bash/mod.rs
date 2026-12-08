//! # Урок 27. Модуль запуска команд
//!
//! bash.rs реализует запуск и обработку дочернего процесса, structs.rs —
//! параметры и политику тайм-аутов, tests.rs — регрессионные проверки.
//! pub mod объявляет модуль, pub use повторно экспортирует его типы
//! и функции. #[cfg(test)] делает tests доступным при тестовой компиляции.
//! Импорт BashTool не запускает shell. Для запуска требуется вызов
//! инструмента через его интерфейс. Начните со structs.rs, затем bash.rs
//! и завершите tests.rs.

pub mod bash;
pub mod structs;

#[cfg(test)]
mod tests;

pub use bash::BashTool;
pub use structs::{resolve_timeout_secs, BashToolConfig, BashToolParams};
