//! # Урок 75. Список задач: RwLock, снимки и представление
//!
//! TodoStorage содержит RwLock<Vec<TodoItem>>. Tokio RwLock допускает
//! параллельное чтение и эксклюзивную запись. Внутренняя изменяемость
//! позволяет методам с &self менять защищённое значение.
//! new создаёт пустой Vec; Default делегирует new.
//!
//! get_all().await получает read guard и клонирует Vec: вызывающий
//! получает независимый снимок, а не ссылку, требующую удерживать
//! блокировку. replace_all принимает Vec по значению и перемещает
//! его в хранилище через разыменование write guard.
//! Предыдущий список заменяется целиком. Это атомарное обновление
//! коллекции относительно других обращений через тот же RwLock,
//! но не транзакция чтение–изменение–запись между разными вызовами.
//! При конкурентных заменах сохраняется результат последней записи.
//!
//! TodoItem содержит id, content, status и два строковых timestamp.
//! String не валидирует формат даты, уникальность id или смысл задачи.
//! TodoStatus — enum Pending, InProgress, Completed.
//! serde(rename_all = "snake_case") создаёт JSON-имена pending,
//! in_progress, completed. #[schemars(inline)] влияет на форму схемы.
//! Статус — декларативное состояние; он не проверяет реальный прогресс.
//!
//! format_for_display выбирает кортеж символа флажка и ANSI-кода.
//! U+2610 и U+2611 — Unicode-символы, не интерактивные элементы.
//! ESC-последовательности меняют оформление терминала; reset
//! сбрасывает его после строки. Содержимое задачи не экранируется.
//! format_all принимает &[TodoItem], заимствованный срез, а не читает
//! store самостоятельно. map форматирует элементы, collect собирает
//! строки, join объединяет их. Пустой срез имеет отдельное сообщение.
//! Ограничение числа задач, постоянное хранение и переходы состояний
//! в данном типе не реализованы.

use schemars::JsonSchema;
use serde::{Deserialize, Serialize};
use tokio::sync::RwLock;

// Список в оперативной памяти под асинхронной блокировкой.
pub struct TodoStorage {
    store: RwLock<Vec<TodoItem>>,
}

impl Default for TodoStorage {
    fn default() -> Self {
        Self::new()
    }
}

impl TodoStorage {
    pub fn new() -> Self {
        Self {
            store: RwLock::new(Vec::new()),
        }
    }

    pub async fn get_all(&self) -> Vec<TodoItem> {
        // Возвращаем снимок, не удерживая блокировку у вызывающего.
        self.store.read().await.clone()
    }

    pub async fn replace_all(&self, items: Vec<TodoItem>) {
        // Перемещаем новый Vec в защищённое поле целиком.
        *self.store.write().await = items;
    }
}

#[derive(Debug, Clone, Serialize, Deserialize, JsonSchema)]
pub struct TodoItem {
    pub id: String,
    pub content: String,
    pub status: TodoStatus,
    pub created_at: String,
    pub updated_at: String,
}

#[derive(Debug, Clone, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "snake_case")]
#[schemars(inline)]
// Декларативный статус, а не проверка фактического результата.
pub enum TodoStatus {
    Pending,
    InProgress,
    Completed,
}

impl TodoItem {
    pub fn format_for_display(&self) -> String {
        // Деструктурируем кортеж представления выбранного статуса.
        let (checkbox, color_code) = match self.status {
            TodoStatus::Pending => ("☐", ""),
            TodoStatus::InProgress => ("☐", "\x1b[1;34m"),
            TodoStatus::Completed => ("☑", "\x1b[32m"),
        };

        format!("{}{} {}\x1b[0m", color_code, checkbox, self.content)
    }
}

impl TodoStorage {
    pub fn format_all(&self, todos: &[TodoItem]) -> String {
        if todos.is_empty() {
            "No todos found. The todo list is empty.".to_string()
        } else {
            todos
                .iter()
                .map(|todo| todo.format_for_display())
                .collect::<Vec<_>>()
                .join("\n")
        }
    }
}
