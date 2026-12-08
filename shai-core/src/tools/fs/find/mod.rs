//! # Урок 46. Организация поискового инструмента
//!
//! find.rs реализует поиск по содержимому и именам файлов; structs.rs
//! определяет параметры и записи результата. pub use формирует короткий
//! путь к FindTool, FindToolParams, FindType и SearchResult.
//! #[cfg(test)] подключает tests.rs только в тестовой конфигурации.
//! Find отличается от Read: он отвечает на вопрос, где встречается
//! шаблон, а Read показывает текст выбранного файла.
//! Сам mod.rs не открывает файлов и не компилирует regex.

pub mod find;
pub mod structs;

#[cfg(test)]
mod tests;

pub use find::FindTool;
pub use structs::{FindToolParams, FindType, SearchResult};
