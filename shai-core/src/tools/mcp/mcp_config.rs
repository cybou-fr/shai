//! # Урок 63. Конфигурация MCP, enum и токены доступа
//!
//! OAuthToken хранит access_token и необязательное expires_at.
//! Bearer-токен является секретом: предъявитель может получить
//! делегированный доступ в пределах выданных полномочий.
//! OAuth — механизм авторизации, не пароль пользователя и не
//! автоматическое доказательство его личности.
//! String владеет текстом; Option<i64> допускает неизвестный срок.
//! i64 — знаковое 64-битное целое; здесь это Unix timestamp в секундах.
//!
//! Serialize/Deserialize преобразуют значения в конфигурационные данные.
//! Debug и Clone удобны для диагностики и копирования, но для структуры
//! с токеном требуют внимания: стандартное Debug не скрывает секрет,
//! а Clone создаёт дополнительную копию String. Этот файл не реализует
//! шифрование токена или специальное удаление его байтов из памяти.
//!
//! McpConfig — enum с именованными полями вариантов. #[serde(tag = "type")]
//! создаёт внутренний тег JSON: например type=stdio выбирает command/args,
//! type=http — url/auth. rename задаёт точное внешнее имя варианта.
//! flatten помещает поля OAuthToken на уровень HTTP-конфигурации,
//! а не в отдельный вложенный объект auth. Тип данных не проверяет
//! доверенность URL или исполняемой команды.
//!
//! is_expired вычисляет текущие секунды относительно UNIX_EPOCH.
//! SystemTime — системные часы, они могут изменяться; Instant
//! лучше подходит для измерения длительности, но не абсолютного срока.
//! duration_since возвращает Result, unwrap предполагает, что время
//! не раньше эпохи. Условие <= now + 60 вводит запас одной минуты,
//! чтобы не начинать работу с почти истёкшим токеном.
//! При None метод возвращает false: срок неизвестен, а не доказанно
//! бесконечен. Отзыв токена сервером этим методом не обнаруживается.
//!
//! create_mcp_client — фабрика: match потребляет конфигурацию,
//! перемещает строки в выбранный клиент и возвращает Box<dyn McpClient>.
//! auth.map извлекает access_token из Some, оставляя None без изменения.
//! Создание клиента не равно подключению. Выбор OAuth-процедуры
//! и сохранение конфигурации находятся в AgentBuilder и mcp_oauth.rs.

use crate::tools::McpClient;
use serde::{Deserialize, Serialize};

use super::{HttpClient, SseClient, StdioClient};

#[derive(Debug, Clone, Serialize, Deserialize)]
// Владеющая структура с чувствительным токеном и сроком.
pub struct OAuthToken {
    pub access_token: String,
    /// Unix timestamp (seconds since epoch) when the token expires
    pub expires_at: Option<i64>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(tag = "type")]
// Три альтернативных формата конфигурации транспорта.
pub enum McpConfig {
    #[serde(rename = "stdio")]
    Stdio { command: String, args: Vec<String> },
    #[serde(rename = "http")]
    Http {
        url: String,
        #[serde(flatten)]
        auth: Option<OAuthToken>,
    },
    #[serde(rename = "sse")]
    Sse { url: String },
}

impl OAuthToken {
    /// Check if the token is expired or will expire within the next 60 seconds
    // Проверка локально известного срока, не запрос к серверу.
    pub fn is_expired(&self) -> bool {
        if let Some(expires_at) = self.expires_at {
            let now = std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .unwrap()
                .as_secs() as i64;

            // Consider expired if it expires within the next 60 seconds (safety margin)
            // Запас в 60 секунд до фактического истечения.
            expires_at <= now + 60
        } else {
            // If no expiration time, assume it's still valid
            false
        }
    }
}

/// Factory function to create an MCP client from configuration
pub fn create_mcp_client(config: McpConfig) -> Box<dyn McpClient> {
    // Сопоставление потребляет конфигурацию и перемещает её поля.
    match config {
        McpConfig::Stdio { command, args } => Box::new(StdioClient::new(command, args)),
        McpConfig::Http { url, auth } => {
            // Извлекаем токен из Some, None сохраняется.
            let bearer_token = auth.map(|t| t.access_token);
            Box::new(HttpClient::new_with_auth(url, bearer_token))
        }
        McpConfig::Sse { url } => Box::new(SseClient::new(url)),
    }
}
