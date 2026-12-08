//! # Урок 74. Todo — рабочий список задач агента
//!
//! Модуль объединяет модель TodoItem, статус, общее хранилище
//! и инструменты чтения/полной замены списка. pub use повторно
//! экспортирует типы, а #[cfg(test)] включает тесты.
//! Todo отличается от долговременной памяти: в данном хранилище
//! список находится в RAM и не записывается на диск.
//! Его состояние помогает планировать текущую работу, но не является
//! автоматическим доказательством выполнения задач.
//! Читайте structs.rs, todo.rs и tests.rs; событие TodoUpdated
//! публикуется исполнительным слоем agent/actions/tools.rs.

pub mod structs;
pub mod todo;

#[cfg(test)]
mod tests;

pub use structs::{TodoItem, TodoStatus, TodoStorage};
pub use todo::{TodoItemInput, TodoReadTool, TodoWriteParams, TodoWriteTool};
