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
    while let Some(chunk) = response
        .chunk()
        .await
        .map_err(|error| error.to_string())?
    {
        if chunk.len() > max_bytes - body.len() {
            return Err(too_large());
        }
        body.extend_from_slice(&chunk);
    }

    let (text, _, _) = encoding.decode(&body);
    Ok(text.into_owned())
}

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
        let client = reqwest::Client::builder()
            .timeout(Duration::from_secs(params.timeout))
            .build();

        let client = match client {
            Ok(c) => c,
            Err(e) => return ToolResult::error(format!("Failed to create HTTP client: {}", e)),
        };

        // Build the request
        let mut request_builder = match params.method {
            HttpMethod::Get => client.get(&params.url),
            HttpMethod::Post => client.post(&params.url),
            HttpMethod::Put => client.put(&params.url),
            HttpMethod::Delete => client.delete(&params.url),
        };

        // Add headers if provided
        if let Some(headers) = &params.headers {
            for (key, value) in headers {
                request_builder = request_builder.header(key, value);
            }
        }

        // Add body for POST/PUT requests
        if let Some(body) = &params.body {
            request_builder = request_builder.body(body.clone());
        }

        // Execute the request
        match request_builder.send().await {
            Ok(response) => {
                let status = response.status();
                let headers: HashMap<String, String> = response
                    .headers()
                    .iter()
                    .map(|(k, v)| (k.to_string(), v.to_str().unwrap_or("").to_string()))
                    .collect();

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
    async fn preserves_declared_response_charset() {
        let response = local_response(
            b"HTTP/1.1 200 OK\r\nContent-Type: text/plain; charset=windows-1252\r\nContent-Length: 1\r\nConnection: close\r\n\r\n\xe9",
        )
        .await;

        assert_eq!(read_response_text(response, 1).await.unwrap(), "é");
    }
}
