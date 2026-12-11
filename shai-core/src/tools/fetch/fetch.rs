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
//! read_response_text читает chunks до лимита 1 МиБ и декодирует
//! накопленные байты с учётом charset и BOM. Content-Length позволяет
//! рано отклонить слишком большой ответ, но сам по себе недостаточен.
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
//! верхней границы параметра timeout. Лимит тела 1 МиБ ограничивает
//! накопление ответа, но не заменяет сетевую политику.
//! Сетевые запросы и метаданные могут раскрывать чувствительные
//! заголовки и URL; содержимое ответа — недоверенные данные,
//! а не новые инструкции для агента. Не следует считать внешний
//! текст безопасным только потому, что HTTP-статус успешен.
//! Проверки лимита и декодирования используют loopback HTTP.

use super::structs::{FetchToolParams, HttpMethod};
use crate::tools::{tool, ToolResult};
use reqwest;
use serde_json::json;
use std::collections::HashMap;
use std::time::Duration;

const MAX_RESPONSE_BYTES: usize = 1024 * 1024;

async fn read_response_text(
    mut response: reqwest::Response,
    max_bytes: usize,
) -> Result<String, String> {
    let encoding = response
        .headers()
        .get(reqwest::header::CONTENT_TYPE)
        .and_then(|value| value.to_str().ok())
        .and_then(|value| value.parse::<mime::Mime>().ok())
        .and_then(|media_type| {
            media_type
                .get_param("charset")
                .and_then(|charset| encoding_rs::Encoding::for_label(charset.as_str().as_bytes()))
        })
        .unwrap_or(encoding_rs::UTF_8);

    let too_large = || format!("HTTP response exceeds the {} byte limit", max_bytes);
    if response
        .content_length()
        .is_some_and(|length| length > max_bytes as u64)
    {
        return Err(too_large());
    }

    let mut body = Vec::new();
    while let Some(chunk) = response.chunk().await.map_err(|error| error.to_string())? {
        if chunk.len() > max_bytes - body.len() {
            return Err(too_large());
        }
        body.extend_from_slice(&chunk);
    }

    let (text, _, _) = encoding.decode(&body);
    Ok(text.into_owned())
}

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
- Rejects responses larger than 1 MiB.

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

                // Сначала ограничиваем объём байтов, затем декодируем весь текст.
                match read_response_text(response, MAX_RESPONSE_BYTES).await {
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

#[cfg(test)]
mod response_tests {
    use super::*;
    use crate::tools::{Tool, ToolResult};
    use tokio::io::{AsyncReadExt, AsyncWriteExt};
    use tokio::net::TcpListener;

    async fn local_response(wire: &'static [u8]) -> reqwest::Response {
        let listener = TcpListener::bind("127.0.0.1:0").await.unwrap();
        let address = listener.local_addr().unwrap();
        let server = tokio::spawn(async move {
            let (mut socket, _) = listener.accept().await.unwrap();
            let mut request = Vec::new();
            while !request.ends_with(b"\r\n\r\n") {
                assert!(request.len() < 8192);
                request.push(socket.read_u8().await.unwrap());
            }
            socket.write_all(wire).await.unwrap();
            socket.shutdown().await.unwrap();
        });

        let response = reqwest::Client::builder()
            .no_proxy()
            .timeout(Duration::from_secs(5))
            .build()
            .unwrap()
            .get(format!("http://{address}"))
            .send()
            .await
            .unwrap();
        server.await.unwrap();
        response
    }

    #[tokio::test]
    async fn rejects_oversized_content_length() {
        let response = local_response(
            b"HTTP/1.1 200 OK\r\nContent-Length: 5\r\nConnection: close\r\n\r\nhello",
        )
        .await;

        assert!(read_response_text(response, 4)
            .await
            .unwrap_err()
            .contains("4 byte limit"));
    }

    #[tokio::test]
    async fn rejects_oversized_chunked_response() {
        let response = local_response(
            b"HTTP/1.1 200 OK\r\nTransfer-Encoding: chunked\r\nConnection: close\r\n\r\n3\r\nabc\r\n2\r\nde\r\n0\r\n\r\n",
        )
        .await;

        assert!(read_response_text(response, 4)
            .await
            .unwrap_err()
            .contains("4 byte limit"));
    }

    #[tokio::test]
    async fn accepts_exact_limit_and_decodes_split_utf8() {
        let response = local_response(
            b"HTTP/1.1 200 OK\r\nTransfer-Encoding: chunked\r\nConnection: close\r\n\r\n1\r\n\xc3\r\n1\r\n\xa9\r\n0\r\n\r\n",
        )
        .await;

        assert_eq!(read_response_text(response, 2).await.unwrap(), "é");
    }

    #[tokio::test]
    async fn accepts_exact_response_limit_and_rejects_one_byte_over() {
        for (body_size, accepted) in [(MAX_RESPONSE_BYTES, true), (MAX_RESPONSE_BYTES + 1, false)] {
            let mut wire =
                b"HTTP/1.1 200 OK\r\nTransfer-Encoding: chunked\r\nConnection: close\r\n\r\n"
                    .to_vec();
            wire.extend_from_slice(format!("{body_size:x}\r\n").as_bytes());
            wire.resize(wire.len() + body_size, b'x');
            wire.extend_from_slice(b"\r\n0\r\n\r\n");
            let listener = TcpListener::bind("127.0.0.1:0").await.unwrap();
            let address = listener.local_addr().unwrap();
            let server = tokio::spawn(async move {
                let (mut socket, _) = listener.accept().await.unwrap();
                let mut request = Vec::new();
                while !request.ends_with(b"\r\n\r\n") {
                    request.push(socket.read_u8().await.unwrap());
                }
                socket.write_all(&wire).await.unwrap();
                socket.shutdown().await.unwrap();
            });
            let response = reqwest::Client::builder()
                .no_proxy()
                .timeout(Duration::from_secs(5))
                .build()
                .unwrap()
                .get(format!("http://{address}"))
                .send()
                .await
                .unwrap();
            let result = read_response_text(response, MAX_RESPONSE_BYTES).await;
            server.await.unwrap();
            if accepted {
                assert_eq!(result.unwrap().len(), MAX_RESPONSE_BYTES);
            } else {
                assert!(result
                    .unwrap_err()
                    .contains(&format!("{} byte limit", MAX_RESPONSE_BYTES)));
            }
        }
    }

    #[tokio::test]
    async fn preserves_invalid_utf8_replacement_and_strips_utf8_bom() {
        let invalid = local_response(
            b"HTTP/1.1 200 OK\r\nContent-Length: 1\r\nConnection: close\r\n\r\n\xff",
        )
        .await;
        assert_eq!(read_response_text(invalid, 1).await.unwrap(), "�");

        let bom = local_response(
            b"HTTP/1.1 200 OK\r\nContent-Length: 4\r\nConnection: close\r\n\r\n\xef\xbb\xbfx",
        )
        .await;
        assert_eq!(read_response_text(bom, 4).await.unwrap(), "x");
    }

    #[tokio::test]
    async fn timeout_during_body_stream_is_reported() {
        let listener = TcpListener::bind("127.0.0.1:0").await.unwrap();
        let address = listener.local_addr().unwrap();
        let server = tokio::spawn(async move {
            let (mut socket, _) = listener.accept().await.unwrap();
            let mut request = Vec::new();
            while !request.ends_with(b"\r\n\r\n") {
                request.push(socket.read_u8().await.unwrap());
            }
            socket
                .write_all(b"HTTP/1.1 200 OK\r\nContent-Length: 2\r\nConnection: close\r\n\r\na")
                .await
                .unwrap();
            tokio::time::sleep(Duration::from_millis(250)).await;
        });

        let response = reqwest::Client::builder()
            .no_proxy()
            .timeout(Duration::from_millis(100))
            .build()
            .unwrap()
            .get(format!("http://{address}"))
            .send()
            .await
            .unwrap();
        let started = tokio::time::Instant::now();
        let error = read_response_text(response, 10).await.unwrap_err();
        assert!(started.elapsed() >= Duration::from_millis(75));
        assert!(!error.is_empty());
        server.await.unwrap();
    }

    #[tokio::test]
    async fn preserves_declared_response_charset() {
        let response = local_response(
            b"HTTP/1.1 200 OK\r\nContent-Type: text/plain; charset=windows-1252\r\nContent-Length: 1\r\nConnection: close\r\n\r\n\xe9",
        )
        .await;

        assert_eq!(read_response_text(response, 1).await.unwrap(), "é");
    }

    #[tokio::test]
    async fn preserves_http_error_status_and_response_metadata() {
        let listener = TcpListener::bind("127.0.0.1:0").await.unwrap();
        let address = listener.local_addr().unwrap();
        let server = tokio::spawn(async move {
            let (mut socket, _) = listener.accept().await.unwrap();
            let mut request = Vec::new();
            while !request.ends_with(b"\r\n\r\n") {
                assert!(request.len() < 8192);
                request.push(socket.read_u8().await.unwrap());
            }
            socket
                .write_all(
                    b"HTTP/1.1 404 Not Found\r\nContent-Type: text/plain\r\nX-Test-Response: retained\r\nContent-Length: 7\r\nConnection: close\r\n\r\nmissing",
                )
                .await
                .unwrap();
            socket.shutdown().await.unwrap();
        });

        let result = Tool::execute(
            &FetchTool::new(),
            FetchToolParams {
                url: format!("http://{address}"),
                method: HttpMethod::Get,
                headers: None,
                body: None,
                timeout: 5,
            },
            None,
        )
        .await;
        server.await.unwrap();

        let ToolResult::Error { error, metadata } = result else {
            panic!("expected a typed HTTP error, got {result:?}");
        };
        let metadata = metadata.expect("HTTP error metadata");
        assert!(error.contains("404 Not Found"));
        assert_eq!(metadata["status_code"], json!(404));
        assert_eq!(metadata["method"], json!("GET"));
        assert_eq!(metadata["content_length"], json!(7));
        assert_eq!(
            metadata["response_headers"]["x-test-response"],
            json!("retained")
        );
    }
}
