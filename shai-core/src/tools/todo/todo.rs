//! # Урок 76. Инструменты Todo: From, UUID и полная замена
//!
//! TodoItemInput содержит только content и status: модель не управляет
//! идентификатором и временными отметками напрямую.
//! impl From<TodoItemInput> for TodoItem определяет преобразование
//! в полноценную запись. From принимает input по значению; его поля
//! перемещаются в результат. Благодаря стандартному blanket impl
//! можно вызывать input.into(), когда ожидаемый тип известен.
//! Utc::now().to_rfc3339() формирует строку времени UTC.
//! Uuid::new_v4() создаёт случайный идентификатор. now.clone()
//! копирует строку для created_at, оригинал перемещается в updated_at.
//!
//! TodoReadTool хранит Arc<TodoStorage>; Clone делит один store
//! между владельцами. ToolEmptyParams означает отсутствие значимых
//! аргументов. execute получает снимок, форматирует его и возвращает
//! ToolResult::Success с JSON-метаданными todo_count.
//! Блок внутри Some({...}) — выражение: последняя строка meta
//! без точки с запятой становится его результатом.
//!
//! TodoWriteParams содержит Vec<TodoItemInput>. execute потребляет
//! параметры, into_iter переносит каждый вход, map вызывает Into,
//! collect собирает Vec<TodoItem>. Клон списка передаётся в replace_all;
//! оригинал используется для отображения результата.
//! Пустой список допустим и очищает хранилище. Это не добавление
//! отдельной задачи и не патч по id: при каждой записи все элементы
//! получают новые UUID, created_at и updated_at, даже если изменился
//! только статус. Поэтому поля не ведут стабильную историю задачи.
//!
//! Оба #[tool] не задают capabilities. По текущему правилу
//! процедурного макроса это пустой список, который слой исполнения
//! автоматически разрешает. Для Todo это изменение локального
//! плана, а не файловая запись; важно различать виды состояния.
//! Отдельное событие обновления интерфейса отправляет исполнитель
//! инструментов. Возвращаемый снимок соответствует данному вызову,
//! но конкурентная замена могла обновить хранилище сразу после него.
//!
//! Встроенные тесты печатают JSON Schema через serde_json,
//! однако не утверждают ожидаемые поля или типы схемы.
//! Соседний tests.rs проверяет реальное чтение и замену списка.

use super::{TodoItem, TodoStatus, TodoStorage};
use crate::tools::ToolEmptyParams;
use crate::tools::{tool, ToolResult};
use chrono::Utc;
use schemars::JsonSchema;
use serde::{Deserialize, Serialize};
use serde_json::json;
use std::collections::HashMap;
use std::sync::Arc;
use uuid::Uuid;

// Input struct for creating todos
#[derive(Debug, Clone, Serialize, Deserialize, JsonSchema)]
#[schemars(inline)]
pub struct TodoItemInput {
    pub content: String,
    pub status: TodoStatus,
}

// Стандартное преобразование владеющего входного значения.
impl From<TodoItemInput> for TodoItem {
    fn from(input: TodoItemInput) -> Self {
        // Одна временная отметка для новой записи.
        let now = Utc::now().to_rfc3339();
        Self {
            id: Uuid::new_v4().to_string(),
            content: input.content,
            status: input.status,
            created_at: now.clone(),
            updated_at: now,
        }
    }
}

// Read Tool
#[derive(Clone)]
pub struct TodoReadTool {
    storage: Arc<TodoStorage>,
}

#[tool(
    name = "todo_read",
    description = "Fetches the current to-do list for the session. Use this proactively to stay informed about the status of ongoing tasks."
)]
impl TodoReadTool {
    pub fn new(storage: Arc<TodoStorage>) -> Self {
        Self { storage }
    }

    async fn execute(&self, _params: ToolEmptyParams) -> ToolResult {
        // Снимок общего списка для формирования ответа.
        let todos = self.storage.get_all().await;

        let output = self.storage.format_all(&todos);

        ToolResult::Success {
            output,
            metadata: Some({
                let mut meta = HashMap::new();
                meta.insert("todo_count".to_string(), json!(todos.len()));
                meta
            }),
        }
    }
}

// Write Tool Parameters
#[derive(Debug, Clone, Serialize, Deserialize, JsonSchema)]
pub struct TodoWriteParams {
    /// List of todos to write (replaces entire list)
    pub todos: Vec<TodoItemInput>,
}

// Write Tool
#[derive(Clone)]
pub struct TodoWriteTool {
    storage: Arc<TodoStorage>,
}

#[tool(
    name = "todo_write",
    description = r#"Creates and manages a structured task list for the coding session. This is vital for organizing complex work, tracking progress, and showing a clear plan.

**Examples:**
Create tasks:
```json
{"todos": [{"content": "Implement the feature", "status": "in_progress"}, {"content": "Write tests", "status": "pending"}]}
```
Mark a task as completed:
```json
{"todos": [{"content": "Implement the feature", "status": "completed"}, {"content": "Write tests", "status": "in_progress"}]}
```
"#
)]
impl TodoWriteTool {
    pub fn new(storage: Arc<TodoStorage>) -> Self {
        Self { storage }
    }

    async fn execute(&self, params: TodoWriteParams) -> ToolResult {
        // Convert input todos to full TodoItems
        let todo_items: Vec<TodoItem> =
            // Каждый вход превращается в новую запись с новым id.
            params.todos.into_iter().map(|input| input.into()).collect();

        // Replace entire list
        // Полная замена, а не добавление или изменение по id.
        self.storage.replace_all(todo_items.clone()).await;

        let output = self.storage.format_all(&todo_items);
        let summary = format!("Updated {} todo items\n{}", todo_items.len(), output);

        ToolResult::Success {
            output: summary,
            metadata: Some({
                let mut meta = HashMap::new();
                meta.insert("todo_count".to_string(), json!(todo_items.len()));
                meta
            }),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use shai_llm::ToolDescription;

    #[test]
    fn test_todo_read_json_schema() {
        let store = TodoStorage::new();
        let tool = TodoReadTool::new(Arc::new(store));
        let schema = tool.parameters_schema();
        println!("{}", serde_json::to_string_pretty(&schema).unwrap());
    }

    #[test]
    fn test_todo_write_json_schema() {
        let store = TodoStorage::new();
        let tool = TodoWriteTool::new(Arc::new(store));
        let schema = tool.parameters_schema();
        println!("{}", serde_json::to_string_pretty(&schema).unwrap());
    }
}
