//! # Урок 134. ToolDescription: интерфейс метаданных инструмента
//!
//! ToolCallMethod — enum вариантов протокола. Auto означает
//! выбор стратегии самим клиентом, FunctionCall — нативный
//! tool_choice=auto, FunctionCallRequired — обязательный вызов
//! с дополнительным no_op, StructuredOutput — ответ по JSON Schema,
//! Parsing — заявленный, но неподдерживаемый в call.rs способ.
//! Auto и FunctionCall поэтому не являются синонимами:
//! первый управляет fallback, второй выбирает конкретный механизм.
//!
//! Debug позволяет выводить enum, Clone копирует значение,
//! Copy допускает неявное копирование при присваивании.
//! Здесь варианты не содержат владеющих данных.
//! Serialize/Deserialize позволяют хранить выбранный вариант
//! в конфигурации. Без rename_all имена вариантов не обязаны
//! совпадать со строками внешнего API.
//!
//! ToolDescription: Send + Sync — trait метаданных.
//! name и description возвращают владеющий String,
//! parameters_schema возвращает динамический JSON Value.
//! JSON Schema задаёт допустимую форму аргументов: тип объекта,
//! имена полей, типы значений и обязательные свойства.
//! Это декларативное описание, а не тело исполняемой функции.
//! group имеет реализацию по умолчанию None.
//! Option<&str> заимствует имя группы у self без копирования.
//! Send и Sync позволяют использовать реализацию в многопоточном
//! контексте согласно правилам Rust, но не гарантируют отсутствие
//! логических гонок или побочных эффектов методов.
//!
//! ToolBox — псевдоним Vec<Arc<dyn ToolDescription>>.
//! Vec хранит последовательность, Arc разделяет владение,
//! dyn позволяет хранить разные конкретные типы за одним интерфейсом.
//! Псевдоним type не создаёт самостоятельный новый тип Rust.
//! Клонирование ToolBox копирует Vec и увеличивает счётчики Arc,
//! не обязательно клонируя сами объекты инструментов.
//!
//! ContainsTool — extension trait для поиска по имени.
//! iter().any(...) прекращает обход при первом совпадении;
//! в худшем случае проверяет N элементов, O(N) вызовов name.
//! Регистр важен, дубликаты имён здесь не запрещаются.
//! Проверка наличия имени не проверяет схему, разрешение,
//! исполнимость или принадлежность к доверенной группе.
//! Реальные инструменты и исполнение находятся в shai-core.

use serde::{Deserialize, Serialize};
use std::sync::Arc;

#[derive(Debug, Clone, Copy, Serialize, Deserialize)]
// Выбор механизма представления решения модели, а не исполнения инструмента.
pub enum ToolCallMethod {
    /// let the system decide what technique to use
    Auto,
    /// use function call api with tool choice set to auto
    FunctionCall,
    /// use function call api with tool choice set to required (gave special tool for "no tool")
    FunctionCallRequired,
    /// use response_format to force structured output, add tool documentation in system prompt
    StructuredOutput,
    /// instruct llm to use special tag and parse the response from content, add tool documentation in system prompt
    Parsing,
}

/// A tool must be able to describe its parameter as a json schema
// Контракт метаданных: имя, описание и JSON Schema.
pub trait ToolDescription: Send + Sync {
    fn name(&self) -> String;

    fn description(&self) -> String;

    fn parameters_schema(&self) -> serde_json::Value;

    /// Return the group name for this tool (e.g., "builtin", "mcp_ovh")
    fn group(&self) -> Option<&str> {
        None
    }
}

/// A toolbox is a set of tool
// Разнородные описания с разделяемым владением.
pub type ToolBox = Vec<Arc<dyn ToolDescription>>;

pub trait ContainsTool {
    fn contains_tool(&self, name: &str) -> bool;
}

impl ContainsTool for ToolBox {
    fn contains_tool(&self, name: &str) -> bool {
        // Линейный поиск с ранним выходом при первом совпадении.
        self.iter().any(|tool| tool.name() == name)
    }
}
