//! # Урок 66. Stdio: внешний MCP-сервер как дочерний процесс
//!
//! Stdio-транспорт использует стандартные потоки процесса: клиент
//! передаёт протокольные сообщения во вход сервера, сервер возвращает
//! ответы через stdout. Диагностический stderr должен отличаться от
//! протокольного потока. Низкоуровневое оформление сообщений, создание
//! и обслуживание pipe выполняет TokioChildProcess из rmcp.
//!
//! StdioClient хранит имя программы, Vec<String> аргументов и
//! Option<RunningService<RoleClient, ()>>. () — unit type Rust,
//! тип с одним значением, удобный, когда отдельное состояние не нужно.
//! Он не означает отсутствие протокольной инициализации.
//! new переносит параметры во владение структуры и устанавливает None.
//!
//! Command::new строит описание запуска программы. for arg in &self.args
//! заимствует элементы Vec и передаёт каждый через cmd.arg.
//! Это не склейка строки и не автоматический запуск shell:
//! аргументы передаются отдельно. Если настроенная программа сама
//! интерпретирует их как команды, её правила остаются существенными.
//! TokioChildProcess::new(cmd)? создаёт транспорт дочернего процесса.
//! ().serve(transport).await? запускает обслуживание через rmcp.
//! Наличие сохранённого service используется как локальный признак
//! подключения, без дополнительной проверки живости.
//!
//! disconnect извлекает сервис через take и вызывает cancel.
//! Фактические гарантии остановки процесса и потомков зависят
//! от библиотеки транспорта и ОС; здесь нет собственной очистки
//! группы процессов, как в BashTool. Запуск внешней программы
//! является границей доверия: она получает права текущего окружения,
//! если не изолирована отдельно. Конфигурация не должна приниматься
//! как безусловно доверенная только из-за локального транспорта.
//!
//! list_tools и execute_tool используют тот же интерфейс rmcp,
//! что HTTP/SSE. Схема параметров копируется из серверного описания.
//! as_object().cloned() возвращает объект или None, Cow::Owned
//! сохраняет собственное имя. match преобразует типы содержимого
//! в текст, а join объединяет сообщения. Ошибка RPC возвращается
//! через ?, но явной проверки ошибки результата инструмента нет.
//! Адаптер не сохраняет медиа и структурированный вывод полностью.
//!
//! Изучите сходство трёх реализаций: различается создание транспорта,
//! а обнаружение инструментов и преобразование результатов повторяются.
//! Это пример общего контракта и возможного выделения общей функции
//! без изменения поведения. В данном проходе рефакторинг не выполняется.

use async_trait::async_trait;
use rmcp::{
    model::CallToolRequestParam,
    service::{RunningService, ServiceExt},
    transport::TokioChildProcess,
    RoleClient,
};
use std::borrow::Cow;
use tokio::process::Command;

use super::mcp::{McpClient, McpToolDescription};
use crate::tools::{ToolCall, ToolResult};

// Конфигурация дочернего процесса и опциональный сервис.
pub struct StdioClient {
    command: String,
    args: Vec<String>,
    service: Option<RunningService<RoleClient, ()>>,
}

impl StdioClient {
    pub fn new(command: String, args: Vec<String>) -> Self {
        Self {
            command,
            args,
            service: None,
        }
    }
}

#[async_trait]
impl McpClient for StdioClient {
    async fn connect(&mut self) -> Result<(), Box<dyn std::error::Error + Send + Sync>> {
        // Only connect if not already connected
        if self.service.is_some() {
            return Ok(());
        }

        // Формируем команду; сам транспорт создаётся ниже.
        let mut cmd = Command::new(&self.command);
        // Аргументы передаются отдельно, без автоматической shell-склейки.
        for arg in &self.args {
            cmd.arg(arg);
        }
        // Создаём транспорт на основе процесса и его потоков.
        let transport = TokioChildProcess::new(cmd)?;
        // Unit value () используется как реализация клиента для rmcp.
        let service = ().serve(transport).await?;
        self.service = Some(service);
        Ok(())
    }

    async fn disconnect(&mut self) -> Result<(), Box<dyn std::error::Error + Send + Sync>> {
        // Извлекаем объект и запрашиваем его завершение.
        if let Some(service) = self.service.take() {
            service.cancel().await?;
        }
        Ok(())
    }

    async fn list_tools(
        &self,
    ) -> Result<Vec<McpToolDescription>, Box<dyn std::error::Error + Send + Sync>> {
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

        // Общая для трёх транспортов адаптация содержимого.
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

        // Не различаем здесь протокольный успех и ошибку операции.
        Ok(ToolResult::success(content))
    }
}
