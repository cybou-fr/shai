//! # Урок 70. HTTP-запрос как типизированная структура
//!
//! FetchToolParams содержит URL, метод, заголовки, тело и тайм-аут.
//! URL — текстовый адрес ресурса; String не гарантирует, что адрес
//! валиден или безопасен. HTTP-метод сообщает серверу предполагаемую
//! семантику запроса. GET предназначен для получения представления,
//! POST часто создаёт ресурс или запускает действие, PUT обычно
//! заменяет представление ресурса, DELETE запрашивает удаление.
//! Реальные побочные эффекты определяет сервер.
//!
//! HttpMethod — enum с четырьмя допустимыми вариантами. serde(rename_all
//! = "UPPERCASE") задаёт внешнее написание GET, POST, PUT, DELETE.
//! Неизвестное значение не проходит десериализацию этого enum.
//! #[schemars(inline)] встраивает описание типа в JSON Schema.
//! default_method возвращает Get, default_timeout — 30 секунд.
//! Функции default применяются при отсутствии полей в JSON, а не при
//! произвольном создании struct в Rust.
//!
//! Option<HashMap<String, String>> различает отсутствие заголовков
//! и переданную карту. HashMap не сохраняет порядок и не представляет
//! несколько одноимённых полей как отдельные пары. Option<String>
//! для body допускает отсутствие тела. u64 хранит неотрицательное
//! целое число секунд; тип не задаёт разумной верхней границы.
//! Значения заголовков могут содержать учётные данные, а тело —
//! конфиденциальную информацию. Схема параметров не заменяет
//! проверку назначения, метода, адреса и разрешений пользователя.

use schemars::JsonSchema;
use serde::Deserialize;
use std::collections::HashMap;

#[derive(Debug, Clone, Deserialize, JsonSchema)]
// Входная модель HTTP-запроса, ещё не отправленный запрос.
pub struct FetchToolParams {
    /// URL to fetch data from
    pub url: String,
    /// HTTP method to use
    #[serde(default = "default_method")]
    pub method: HttpMethod,
    /// HTTP headers to send (optional)
    #[serde(default)]
    pub headers: Option<HashMap<String, String>>,
    /// Request body for POST/PUT (optional)
    #[serde(default)]
    pub body: Option<String>,
    /// Request timeout in seconds (optional, defaults to 30)
    #[serde(default = "default_timeout")]
    pub timeout: u64,
}

#[derive(Debug, Clone, Deserialize, JsonSchema)]
#[serde(rename_all = "UPPERCASE")]
#[schemars(inline)]
// Закрытый набор методов с внешним написанием в верхнем регистре.
pub enum HttpMethod {
    Get,
    Post,
    Put,
    Delete,
}

fn default_method() -> HttpMethod {
    HttpMethod::Get
}

fn default_timeout() -> u64 {
    30
}
