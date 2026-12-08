//! # Урок 133. Function Calling: протокол выбора инструментов
//!
//! Этот модуль объединяет способы, которыми языковая модель
//! может описать желаемое действие. Модель не исполняет Rust-функцию:
//! она возвращает имя инструмента и параметры, а приложение
//! отдельно проверяет разрешения и запускает реализацию.
//! В этом состоит различие между tool calling и tool execution.
//!
//! call.rs выбирает стратегию, tool.rs определяет общий контракт
//! описания инструментов. call_fc_auto.rs и call_fc_required.rs
//! используют нативный механизм API. call_structured_output.rs
//! запрашивает JSON определённой структуры и переводит его в ToolCall.
//! Parsing объявлен в enum, но не реализован в диспетчере.
//! test_so.rs содержит интеграционные тесты структурированного вывода.
//!
//! pub mod объявляет доступные модули, pub use повторно экспортирует
//! типы и extension traits. Подключение trait через use позволяет
//! вызывать его методы у уже существующих типов. cfg(test)
//! включает тестовый модуль только при тестовой компиляции.
//!
//! Читайте последовательно tool.rs, call.rs, обе стратегии Function
//! Calling и Structured Output. Затем сопоставьте полученный ответ
//! с исполнительным слоем shai-core/src/agent/actions/tools.rs.
//! JSON Schema описывает форму аргументов, но не полномочия агента.

pub mod call;
pub mod call_fc_auto;
pub mod call_fc_required;
pub mod call_structured_output;
pub mod tool;

#[cfg(test)]
mod test_so;

pub use call::{LlmToolCall, ToolCallAuto};
pub use call_fc_auto::FunctionCallingAutoBuilder;
pub use call_fc_required::FunctionCallingRequiredBuilder;
pub use call_structured_output::{AssistantResponse, IntoChatMessage, StructuredOutputBuilder};
pub use tool::{ContainsTool, ToolBox, ToolCallMethod, ToolDescription};
