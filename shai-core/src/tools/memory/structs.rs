//! # Урок 79. Области памяти, enum и Display
//!
//! MemoryScope — enum с двумя вариантами Project и Global.
//! Project предназначен для знаний конкретного проекта,
//! Global — для общих пользовательских сведений. Фактический
//! путь определяется в memory.rs и может быть переопределён.
//! #[default] выбирает Project для выведенного Default.
//! Copy позволяет копировать значение без явного clone;
//! PartialEq/Eq дают сравнение. serde(rename_all = "lowercase")
//! задаёт внешние JSON-имена project и global.
//! Это классификация области, не отдельная системная песочница.
//!
//! impl fmt::Display определяет пользовательское представление.
//! fmt принимает &self и &mut Formatter<'_>; '_ позволяет
//! компилятору вывести lifetime заимствования форматтера.
//! write! записывает текст в предоставленный форматтер и
//! возвращает fmt::Result. Display применяется при format!("{}", scope)
//! и через ToString. Debug решает другую задачу — диагностику.
//!
//! MemoryWriteParams и MemoryRemoveParams содержат владеющий
//! String content и scope. serde(default) использует Project,
//! если scope отсутствует. Запись интерпретирует content как факт,
//! удаление — как поисковый запрос. Сам String не проверяет
//! однострочность, длину, уникальность или чувствительность данных.
//! JsonSchema описывает форму, а не гарантии безопасности.
//! Правила обработки реализованы отдельно.

use schemars::JsonSchema;
use serde::{Deserialize, Serialize};
use std::fmt;

/// Which memory index a tool operates on.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "lowercase")]
// Два логических пространства хранения, не системные права доступа.
pub enum MemoryScope {
    /// Project-local memory (`.shai/memory/` at the git root).
    #[default]
    Project,
    /// Global, user-wide memory (`~/.config/shai/memory/`).
    Global,
}

// Форматирование области для сообщений пользователю.
impl fmt::Display for MemoryScope {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            MemoryScope::Project => write!(f, "project"),
            MemoryScope::Global => write!(f, "global"),
        }
    }
}

/// Parameters for writing a memory fact to the index.
#[derive(Debug, Clone, Serialize, Deserialize, JsonSchema)]
pub struct MemoryWriteParams {
    /// The fact to remember, on a single line.
    pub content: String,
    /// Which index to write to. Defaults to "project".
    #[serde(default)]
    pub scope: MemoryScope,
}

/// Parameters for removing a memory fact from the index.
#[derive(Debug, Clone, Serialize, Deserialize, JsonSchema)]
pub struct MemoryRemoveParams {
    /// The fact (or a unique fragment of it) to remove.
    pub content: String,
    /// Which index to remove from. Defaults to "project".
    #[serde(default)]
    pub scope: MemoryScope,
}
