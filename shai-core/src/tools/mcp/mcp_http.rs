//! # Урок 64. MCP через Streamable HTTP
//!
//! HTTP переносит протокольные сообщения по сети. Streamable HTTP
//! позволяет обмениваться запросами/ответами и потоковыми сообщениями.
//! Это не обычный REST CRUD-интерфейс: поверх транспорта используется
//! семантика MCP/JSON-RPC, реализованная библиотекой rmcp.
//!
//! HttpClient хранит URL, необязательный bearer_token и Option
//! RunningService<RoleClient, InitializeRequestParam>. RoleClient —
//! параметр типа, обозначающий роль сервиса; второй параметр относится
//! к его реализации. None означает, что сервис ещё не сохранён.
//! new делегирует new_with_auth с None. Self { ... } создаёт структуру.
//!
//! connect проверяет наличие service и сразу возвращает Ok при Some.
//! Это проверка локального состояния, а не проверка доступности сети.
//! При токене создаётся HeaderMap; HeaderValue::from_str проверяет
//! представление заголовка Authorization. Bearer — способ передачи
//! токена доступа. Конфиденциальность зависит от защищённого транспорта,
//! доверенного адресата и обработки секретов. Клиент с default_headers
//! передаётся StreamableHttpClientTransport::with_client.
//! ..Default::default() заполняет остальные поля конфигурации.
//! Без токена используется from_uri.
//!
//! ClientInfo содержит версию протокола, возможности и описание клиента.
//! serve(transport).await передаёт управление библиотеке rmcp,
//! которая выполняет инициализацию MCP. sleep(100 ms) — фиксированное
//! ожидание, не отдельное подтверждение готовности сервером.
//! После успеха сохраняется service. disconnect использует Option::take,
//! перемещая сервис из поля и оставляя None, затем ждёт cancel.
//!
//! list_tools сначала заимствует сервис через as_ref().ok_or(...)?
//! и запрашивает список. into_iter потребляет описания; отсутствующий
//! description становится пустой строкой, схема копируется как JSON Object.
//! В этом файле нет явного цикла по страницам результатов:
//! полноту списка необходимо сверять с поведением rmcp и сервера.
//!
//! execute_tool строит CallToolRequestParam. Cow::Owned владеет
//! именем, в отличие от Cow::Borrowed. as_object().cloned() копирует
//! JSON-объект аргументов, а для другого JSON-типа даёт None.
//! Полученные RawContent разбираются по вариантам: текст сохраняется,
//! изображение/аудио заменяются краткими строками, ресурс — маркером.
//! len() измеряет длину поля data, а не обязательно число декодированных
//! байтов медиа. join("\n") объединяет элементы.
//!
//! Важное различие: успешный RPC-вызов и успешное действие инструмента
//! не тождественны. Здесь результат превращается в Success без явной
//! проверки флага ошибки самого инструмента. Также теряются структурные
//! данные и медиа. Тайм-аут, повторные соединения и лимит результата
//! явно не настроены в этом адаптере; часть гарантий может предоставлять
//! библиотека. Сравните с mcp_sse.rs и mcp_stdio.rs.

use async_trait::async_trait;
use rmcp::{
    model::{
        CallToolRequestParam, ClientCapabilities, ClientInfo, Implementation,
        InitializeRequestParam,
    },
    service::{RunningService, ServiceExt},
    transport::StreamableHttpClientTransport,
    RoleClient,
};
use std::borrow::Cow;

use super::mcp::{McpClient, McpToolDescription};
use crate::tools::{ToolCall, ToolResult};

// None обозначает отсутствие сохранённого RunningService.
pub struct HttpClient {
    url: String,
    bearer_token: Option<String>,
    service: Option<RunningService<RoleClient, InitializeRequestParam>>,
}

impl HttpClient {
    pub fn new(url: String) -> Self {
        Self::new_with_auth(url, None)
    }

    pub fn new_with_auth(url: String, bearer_token: Option<String>) -> Self {
        Self {
            url,
            bearer_token,
            service: None,
        }
    }
}

#[async_trait]
impl McpClient for HttpClient {
    async fn connect(&mut self) -> Result<(), Box<dyn std::error::Error + Send + Sync>> {
        // Only connect if not already connected
        // Локальный признак подключения; здоровье сервера не проверяется.
        if self.service.is_some() {
            return Ok(());
        }

        // Выбираем транспорт с заголовком авторизации либо без него.
        let transport = if let Some(token) = &self.bearer_token {
            // Create a custom reqwest client with default bearer token
            // Строим HTTP-заголовки через типизированный API.
            let mut default_headers = reqwest::header::HeaderMap::new();
            default_headers.insert(
                reqwest::header::AUTHORIZATION,
                reqwest::header::HeaderValue::from_str(&format!("Bearer {}", token))?,
            );
            let client = reqwest::Client::builder()
                .default_headers(default_headers)
                .build()?;

            StreamableHttpClientTransport::with_client(
                client,
                rmcp::transport::streamable_http_client::StreamableHttpClientTransportConfig {
                    uri: self.url.clone().into(),
                    ..Default::default()
                },
            )
        } else {
            StreamableHttpClientTransport::from_uri(self.url.as_str())
        };

        // Данные для протокольной инициализации MCP.
        let client_info = ClientInfo {
            protocol_version: Default::default(),
            capabilities: ClientCapabilities::default(),
            client_info: Implementation {
                name: "shai-mcp-http-client".to_string(),
                version: "0.1.0".to_string(),
            },
        };
        // Библиотека связывает клиент и транспорт, обрабатывая инициализацию.
        let service = client_info.serve(transport).await?;

        // Give the server a moment to process the initialization
        tokio::time::sleep(std::time::Duration::from_millis(100)).await;

        self.service = Some(service);
        Ok(())
    }

    async fn disconnect(&mut self) -> Result<(), Box<dyn std::error::Error + Send + Sync>> {
        // Перемещаем сервис из Option, оставляя None.
        if let Some(service) = self.service.take() {
            service.cancel().await?;
        }
        Ok(())
    }

    async fn list_tools(
        &self,
    ) -> Result<Vec<McpToolDescription>, Box<dyn std::error::Error + Send + Sync>> {
        let service = self.service.as_ref().ok_or("Not connected")?;
        // Запрашиваем описания, не исполняя найденные инструменты.
        let tools_result = service.list_tools(None).await?;

        let tool_descriptions = tools_result
            .tools
            .into_iter()
            .map(|tool| McpToolDescription {
                name: tool.name.to_string(),
                description: tool.description.unwrap_or_default().to_string(),
                parameters_schema: serde_json::Value::Object((*tool.input_schema).clone()),
            })
            .collect();

        Ok(tool_descriptions)
    }

    async fn execute_tool(
        &self,
        tool_call: ToolCall,
    ) -> Result<ToolResult, Box<dyn std::error::Error + Send + Sync>> {
        let service = self.service.as_ref().ok_or("Not connected")?;

        let result = service
            .call_tool(CallToolRequestParam {
                name: Cow::Owned(tool_call.tool_name.clone()),
                // Только JSON Object преобразуется в аргументы данного API.
                arguments: tool_call.parameters.as_object().cloned(),
            })
            .await?;

        // Сводим различные виды содержимого к текстовому представлению.
        let content = result
            .content
            .into_iter()
            .map(|c| match c.raw {
                rmcp::model::RawContent::Text(text_content) => text_content.text,
                rmcp::model::RawContent::Image(image_data) => {
                    format!("[Image: {} bytes]", image_data.data.len())
                }
                rmcp::model::RawContent::Resource(_) => "[Resource]".to_string(),
                rmcp::model::RawContent::Audio(audio_data) => {
                    format!("[Audio: {} bytes]", audio_data.data.len())
                }
            })
            .collect::<Vec<_>>()
            .join("\n");

        // Статус ошибки самого удалённого инструмента явно не проверяется.
        Ok(ToolResult::success(content))
    }
}
