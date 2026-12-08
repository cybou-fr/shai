//! # Урок 34. Организация инструмента Read
//!
//! read.rs содержит реализацию, structs.rs — типизированный контракт
//! параметров, tests.rs — проверки публичного поведения.
//! pub use повторно экспортирует ReadTool, ReadFileSpec и ReadToolParams.
//! Идентичность типов сохраняется: импорт через короткий путь не создаёт
//! нового типа. Модуль tests компилируется при тестовой сборке.
//!
//! Читайте сначала structs.rs, затем read.rs и tests.rs. Для понимания
//! идентификаторов строк смотрите ../hash.rs; для истории чтения —
//! ../operation_log.rs.

pub mod read;
pub mod structs;

pub use read::ReadTool;
pub use structs::{ReadFileSpec, ReadToolParams};

#[cfg(test)]
mod tests;
