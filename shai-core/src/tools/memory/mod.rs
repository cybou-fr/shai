//! # Урок 78. Долговременная память SHAI
//!
//! Модуль экспортирует инструменты записи и удаления фактов,
//! загрузку индекса и формирование блока памяти для промпта.
//! pub mod объявляет дочерние файлы, pub use повторно экспортирует
//! их публичные элементы. cfg(test) подключает проверки.
//!
//! Здесь память — обычные Markdown-файлы MEMORY.md, а не база
//! эмбеддингов, векторный поиск или переобучение LLM.
//! Индекс хранит короткие текстовые факты; их содержимое читается
//! и включается в контекст модели. Project и Global определяют
//! разные области хранения. Это отличается от Todo в RAM и от
//! истории сообщений текущего сеанса.
//! Изучите structs.rs, затем memory.rs и tests.rs.

pub mod memory;
pub mod structs;

#[cfg(test)]
mod tests;

pub use memory::{
    load_index, render_memory_block, write_fact, MemoryRemoveTool, MemoryWriteTool, WriteOutcome,
};
pub use structs::{MemoryRemoveParams, MemoryScope, MemoryWriteParams};
