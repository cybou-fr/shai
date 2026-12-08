//! # Урок 38. Организация инструмента Write
//!
//! structs.rs описывает JSON-параметры, write.rs выполняет операции,
//! tests.rs содержит проверки. pub mod объявляет модули, pub use
//! повторно экспортирует типы для пользователей библиотеки.
//! #[cfg(test)] включает тесты при соответствующей сборке.
//!
//! Write отличается от Edit: передаётся полное новое содержимое, а не
//! набор точечных изменений. Для проверки требования read-before-write
//! смотрите ../operation_log.rs. Для определения разрешения на запуск —
//! actions/tools.rs. Объявление модуля не меняет ни одного файла.

pub mod structs;
pub mod write;

pub use structs::{WriteFileSpec, WriteToolParams};
pub use write::WriteTool;

#[cfg(test)]
mod tests;
