//! # Урок 72. Контракт Fetch и границы тестового покрытия
//!
//! Тесты проверяют имя, непустое описание и ровно одну capability
//! Network. #[test] создаёт обычный тест, #[tokio::test] —
//! асинхронный тест с runtime. assert! проверяет логическое
//! условие, assert_eq! — равенство с диагностикой.
//! Trait Tool предоставляет capabilities, ToolDescription —
//! name и description. Импорт trait позволяет использовать
//! его методы для конкретного типа.
//!
//! Тесты не отправляют HTTP-запросы, поэтому ничего не доказывают
//! о статусах, заголовках, TLS, тайм-аутах, размере тела или ошибках
//! декодирования. Для воспроизводимых сетевых тестов нужен управляемый
//! локальный mock HTTP-сервер с заранее заданными ответами,
//! а не обязательный доступ в интернет. Сравните проверку контракта
//! инструмента и проверку его реального поведения. В этом проходе
//! тесты не запускались.

use super::fetch::FetchTool;
use crate::tools::{Tool, ToolCapability};
use shai_llm::ToolDescription;

#[test]
fn test_fetch_tool_permissions() {
    let tool = FetchTool::new();
    let perms = tool.capabilities();
    assert!(perms.contains(&ToolCapability::Network));
    assert_eq!(perms.len(), 1);
}

#[tokio::test]
async fn test_fetch_tool_creation() {
    let tool = FetchTool::new();
    assert_eq!(&tool.name(), "fetch");
    assert!(!tool.description().is_empty());
}

// Note: Actual network tests would require internet connectivity
// In a real environment, you'd test with mock servers or local endpoints
