//! # Урок 65. SSE: события сервера и асинхронное соединение
//!
//! Server-Sent Events (SSE) — формат длительного HTTP-потока событий
//! от сервера к клиенту. В используемом здесь SSE-транспорте MCP
//! обратные запросы передаются отдельным HTTP-каналом, который
//! обслуживает rmcp. SSE не является двунаправленным WebSocket
//! и не заменяет семантику JSON-RPC. SHAI не разбирает SSE вручную.
//!
//! SseClient хранит String URL и Option<RunningService<...>>.
//! Конструктор создаёт неподключённый объект. #[async_trait]
//! позволяет реализовать общий McpClient через async-методы.
//! connect принимает &mut self, проверяет сохранённый сервис,
//! затем SseClientTransport::start(...).await? открывает транспорт.
//! ClientInfo описывает версию, возможности и реализацию клиента.
//! serve связывает информацию клиента с транспортом и выполняет
//! инициализацию через библиотеку. При Err оператор ? возвращает
//! ошибку раньше сохранения нового service.
//!
//! disconnect через take переносит RunningService в локальную
//! переменную и оставляет None. cancel().await запрашивает завершение.
//! list_tools заимствует сервис: as_ref переводит Option<T> в Option<&T>,
//! ok_or преобразует отсутствие в Err. map формирует описания;
//! collect выводит тип коллекции из ожидаемого результата.
//!
//! execute_tool передаёт имя через Cow::Owned и аргументы как
//! необязательный JSON Object. RawContent — enum типов результата;
//! match исчерпывает поддерживаемые варианты библиотеки.
//! Медиа здесь не передаются модели в исходном виде, а заменяются
//! текстовыми маркерами. RPC-успех становится ToolResult::Success
//! без явной проверки ошибки выполнения, сообщённой сервером.
//!
//! В этой реализации нет отдельного bearer-поля, явной настройки
//! дедлайна или цикла восстановления соединения. Наличие Some(service)
//! само по себе не подтверждает здоровье соединения.
//! Детали протокольного тайм-аута и восстановления нужно проверять
//! в используемой версии rmcp. Поддержка SSE в репозитории —
//! описание его кода, не утверждение о предпочтительности транспорта
//! для новых серверов. Сравните общую логику с HTTP и Stdio.

use async_trait::async_trait;
use rmcp::{
    model::{
        CallToolRequestParam, ClientCapabilities, ClientInfo, Implementation,
        InitializeRequestParam,
    },
    service::{RunningService, ServiceExt},
    transport::SseClientTransport,
    RoleClient,
};
use std::borrow::Cow;

use super::mcp::{McpClient, McpToolDescription};
use crate::tools::{ToolCall, ToolResult};

// URL транспорта и опциональный работающий сервис.
pub struct SseClient {
    url: String,
    service: Option<RunningService<RoleClient, InitializeRequestParam>>,
}

impl SseClient {
    pub fn new(url: String) -> Self {
        Self { url, service: None }
    }
}

#[async_trait]
impl McpClient for SseClient {
    async fn connect(&mut self) -> Result<(), Box<dyn std::error::Error + Send + Sync>> {
        // Only connect if not already connected
        if self.service.is_some() {
            return Ok(());
        }

        // Асинхронное создание SSE-транспорта через rmcp.
        let transport = SseClientTransport::start(self.url.as_str()).await?;
        // Метаданные клиента для согласования протокола.
        let client_info = ClientInfo {
            protocol_version: Default::default(),
            capabilities: ClientCapabilities::default(),
            client_info: Implementation {
                name: "shai-mcp-sse-client".to_string(),
                version: "0.1.0".to_string(),
            },
        };
        let service = client_info.serve(transport).await?;
        self.service = Some(service);
        Ok(())
    }

    async fn disconnect(&mut self) -> Result<(), Box<dyn std::error::Error + Send + Sync>> {
        // take передаёт владение сервисом и сбрасывает поле.
        if let Some(service) = self.service.take() {
            service.cancel().await?;
        }
        Ok(())
    }

    async fn list_tools(
        &self,
    ) -> Result<Vec<McpToolDescription>, Box<dyn std::error::Error + Send + Sync>> {
        // Заимствуем сервис; отсутствие превращается в ошибку.
        let service = self.service.as_ref().ok_or("Not connected")?;
        let tools_result = service.list_tools(Default::default()).await?;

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
                arguments: tool_call.parameters.as_object().cloned(),
            })
            .await?;

        // Преобразуем типизированное содержимое в строки.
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

        // Успех RPC здесь преобразуется в Success инструмента.
        Ok(ToolResult::success(content))
    }
}
