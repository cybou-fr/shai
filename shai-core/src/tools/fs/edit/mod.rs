//! # Урок 42. Организация точечного редактора
//!
//! Модуль edit объединяет типы входных параметров, реализацию и тесты.
//! pub mod объявляет дочерние модули. pub use повторно экспортирует
//! существующие типы: импорт FileEdit через этот модуль сохраняет
//! идентичность типа, а не создаёт новый struct.
//! #[cfg(test)] включает соседний tests.rs при тестовой компиляции.
//!
//! Edit отличается от Write тем, что получает операции над существующим
//! содержимым. Начните со structs.rs, затем прочитайте perform_edit_on_content
//! и execute_internal в edit.rs. Для понимания хешей и read-before-edit
//! вернитесь к ../hash.rs и ../operation_log.rs. Сам mod.rs не изменяет файлы.

pub mod edit;
pub mod structs;

pub use edit::EditTool;
pub use structs::{EditOperation, EditToolParams, FileEdit};

#[cfg(test)]
mod tests;
