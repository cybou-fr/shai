//! # Урок 71. HTTP-клиент, сетевые ошибки и границы доверия
//!
//! FetchTool — unit-like struct без полей. Конструктор возвращает Self,
//! а Default делегирует new. #[tool] генерирует ToolDescription и Tool
//! с capability Network. В execute создаётся новый reqwest::Client
//! через builder; это объект HTTP-клиента, не само соединение.
//! Duration::from_secs преобразует число секунд в тип длительности.
//! build возвращает Result, поскольку настройка клиента может не удаться.
//! match извлекает успешное значение либо возвращает ToolResult::Error.
//! Повторное имя client затеняет (shadowing) предыдущую переменную:
//! первое значение было Result, второе — готовый Client.
//!
//! ## Формирование запроса
//!
//! match params.method выбирает метод конструктора запроса.
//! RequestBuilder — промежуточный объект: настройка URL, заголовков
//! и тела ещё не отправляет сообщение серверу. Многие методы builder
//! потребляют self и возвращают обновлённый builder, поэтому переменной
//! присваивается новый результат. for (key, value) in headers
//! деструктурирует пару заимствованных элементов карты.
//! if let Some(body) проверяет наличие тела; код добавляет его
//! независимо от выбранного метода, несмотря на комментарий POST/PUT.
//! Тело копируется через clone, поскольку исходные параметры
//! используются при обработке ответа.
//!
//! ## Выполнение и обработка ответа
//!
//! send().await инициирует сетевую операцию. await может уступить
//! управление runtime, пока ожидается готовность Future.
//! Ok(response) означает получение HTTP-ответа, а не обязательно
//! успех HTTP-операции. status() извлекает код; status.is_success()
//! проверяет класс 2xx. Отдельно возможна транспортная ошибка
//! (DNS, соединение, TLS, тайм-аут) и ошибка чтения тела.
//! Заголовки копируются в HashMap; повторные имена могут потеряться,
//! а непредставимое как &str значение заменяется пустой строкой.
//! response.text().await читает и декодирует тело в текст.
//! Это не сохранение исходных байтов произвольного бинарного ответа.
//!
//! Метаданные содержат URL, метод, статус, заголовки и длину
//! декодированного текста в байтах UTF-8. Это не обязательно
//! Content-Length, полученный от сервера. При статусе вне 2xx
//! формируется Error без тела ответа, но с собранными метаданными.
//! При ошибке send или text возвращается отдельное сообщение.
//! На каждый вызов создаётся новый клиент; переиспользование
//! его пула соединений между вызовами здесь не предусмотрено.
//!
//! ## Безопасность
//!
//! Network — метка разрешений агента, а не ограничение HTTP-методов.
//! POST/PUT/DELETE потенциально изменяют удалённые данные.
//! В этой реализации нет явной политики допустимых хостов,
//! ограничения адресов внутренних сетей или перенаправлений,
//! верхней границы параметра timeout и лимита размера тела ответа.
//! Это направления проверки защиты от SSRF и исчерпания ресурсов.
//! Сетевые запросы и метаданные могут раскрывать чувствительные
//! заголовки и URL; содержимое ответа — недоверенные данные,
//! а не новые инструкции для агента. Не следует считать внешний
//! текст безопасным только потому, что HTTP-статус успешен.
//! В данном проходе поведение клиента не изменяется.

use super::structs::{FetchToolParams, HttpMethod};
use crate::tools::{tool, ToolResult};
use reqwest;
use serde_json::json;
use std::collections::HashMap;
use std::time::Duration;

// Тип без полей: клиент создаётся для каждого вызова.
pub struct FetchTool;

impl Default for FetchTool {
    fn default() -> Self {
        Self::new()
    }
}

impl FetchTool {
    pub fn new() -> Self {
        Self
    }
}

#[tool(name = "fetch", description = r#"Retrieves content from a URL. This tool is ideal for accessing web pages, APIs, or other online resources.

**Functionality:**
- Supports `GET`, `POST`, `PUT`, and `DELETE` HTTP methods.
- Allows for custom headers and request bodies, making it suitable for interacting with REST APIs.
- Includes a timeout to prevent indefinite hangs on unresponsive servers.

**Usage Notes:**
- Provide a fully-qualified URL.
- For API interactions, you can set the `Content-Type` header to `application/json` and provide a JSON string as the `body`.
- The tool will return the raw response body, which you can then parse or analyze.

**Examples:**
- **Get a web page:** `fetch(url='https://example.com')`
- **Get JSON data from an API:** `fetch(url='https://api.example.com/data')`
- **Post JSON data to an API:** `fetch(url='https://api.example.com/users', method='POST', headers={'Content-Type': 'application/json'}, body='{"name": "John Doe"}')`
"#, capabilities = [ToolCapability::Network])]
impl FetchTool {
    async fn execute(&self, params: FetchToolParams) -> ToolResult {
        // Сначала конфигурируем клиент и его тайм-аут.
        let client = reqwest::Client::builder()
            .timeout(Duration::from_secs(params.timeout))
            .build();

        // Shadowing: из Result извлекается собственно HTTP-клиент.
        let client = match client {
            Ok(c) => c,
            Err(e) => return ToolResult::error(format!("Failed to create HTTP client: {}", e)),
        };

        // Build the request
        // match возвращает builder выбранного HTTP-метода.
        let mut request_builder = match params.method {
            HttpMethod::Get => client.get(&params.url),
            HttpMethod::Post => client.post(&params.url),
            HttpMethod::Put => client.put(&params.url),
            HttpMethod::Delete => client.delete(&params.url),
        };

        // Add headers if provided
        if let Some(headers) = &params.headers {
            // Итерируемся по заимствованным парам заголовков.
            for (key, value) in headers {
                request_builder = request_builder.header(key, value);
            }
        }

        // Add body for POST/PUT requests
        // Тело добавляется при Some независимо от метода.
        if let Some(body) = &params.body {
            request_builder = request_builder.body(body.clone());
        }

        // Execute the request
        // Здесь начинается сетевое взаимодействие.
        match request_builder.send().await {
            Ok(response) => {
                // Полученный ответ может иметь статус ошибки HTTP.
                let status = response.status();
                let headers: HashMap<String, String> = response
                    .headers()
                    .iter()
                    .map(|(k, v)| (k.to_string(), v.to_str().unwrap_or("").to_string()))
                    .collect();

                // Читаем и декодируем тело целиком; отдельного лимита байтов нет.
                match response.text().await {
                    Ok(body) => {
                        let mut meta = HashMap::new();
                        meta.insert("url".to_string(), json!(params.url));
                        meta.insert(
                            "method".to_string(),
                            json!(match params.method {
                                HttpMethod::Get => "GET",
                                HttpMethod::Post => "POST",
                                HttpMethod::Put => "PUT",
                                HttpMethod::Delete => "DELETE",
                            }),
                        );
                        meta.insert("status_code".to_string(), json!(status.as_u16()));
                        meta.insert("response_headers".to_string(), json!(headers));
                        meta.insert("content_length".to_string(), json!(body.len()));

                        // Только коды 2xx становятся Success в этом адаптере.
                        if status.is_success() {
                            ToolResult::Success {
                                output: body,
                                metadata: Some(meta),
                            }
                        } else {
                            ToolResult::Error {
                                error: format!("HTTP request failed with status: {}", status),
                                metadata: Some(meta),
                            }
                        }
                    }
                    Err(e) => ToolResult::error(format!("Failed to read response body: {}", e)),
                }
            }
            Err(e) => ToolResult::error(format!("HTTP request failed: {}", e)),
        }
    }
}
