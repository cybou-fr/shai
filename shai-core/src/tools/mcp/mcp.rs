//! # Урок 62. McpClient и адаптер внешних инструментов
//!
//! McpToolDescription описывает удалённый инструмент: String имени,
//! описание и динамическое JSON Schema параметров. Схема информирует
//! модель о форме аргументов, но не доказывает безопасность операции.
//! McpClient — trait, то есть общий контракт для разных транспортов.
//! Send + Sync ограничивают реализации с учётом потоков.
//! #[async_trait] преобразует async-методы для применения через dyn.
//! Box<dyn Error + Send + Sync> скрывает конкретный тип ошибки и
//! позволяет вернуть ошибки разных библиотек через один интерфейс.
//! connect/disconnect требуют &mut self, поскольку меняют соединение.
//! list_tools/execute_tool получают &self: реализация может использовать
//! внутреннее состояние сервиса.
//!
//! WrappedMcpTool — паттерн Adapter: превращает инструмент MCP
//! в уже знакомый SHAI интерфейс AnyTool. ToolDescription возвращает
//! копии имени, описания и схемы; group возвращает заимствованное имя
//! сервера. Option<&str> не создаёт новую строку. Capability Network
//! назначается всем внешним инструментам независимо от транспорта
//! и фактического действия; это грубая классификация приложения.
//!
//! Arc<Mutex<Box<dyn McpClient>>> состоит из трёх уровней:
//! Box владеет объектом через динамический интерфейс, Mutex координирует
//! эксклюзивный доступ, Arc даёт нескольким адаптерам общее владение.
//! Клонирование Arc не создаёт новое сетевое соединение. Tokio Mutex
//! допускает ожидание блокировки через await и удержание guard
//! во время асинхронного вызова. Здесь вызовы одного клиента
//! сериализуются, даже если агент запустил несколько задач параллельно.
//! Медленный вызов задерживает другие вызовы через тот же Mutex.
//!
//! execute_json потребляет параметры и создаёт ToolCall с UUID v4.
//! Новый локальный идентификатор не обязан совпадать с JSON-RPC id:
//! протокольные идентификаторы обрабатываются библиотекой транспорта.
//! Ошибки клиента превращаются в ToolResult::Error.
//! Параметр _cancel_token намеренно не используется: прекращение
//! ожидания на стороне агента не доказывает отмену удалённой операции.
//! Preview возвращает None; это не подтверждение безопасности действия.
//!
//! get_mcp_tools получает владение Box клиента, подключается,
//! получает описания, затем переносит клиента в общий Arc<Mutex<_>>.
//! into_iter потребляет список описаний, map создаёт адаптеры,
//! collect собирает Vec<Box<dyn AnyTool>>. Замыкание клонирует
//! общий Arc для каждого инструмента. ? возвращает ошибку, если
//! подключение или получение списка не удалось.
//!
//! Обнаружение инструмента не означает выдачу разрешения на действие.
//! Имена возвращаются без добавления пространства имён сервера,
//! поэтому при объединении нескольких серверов необходимо отдельно
//! проверять коллизии. Описания и вывод удалённого сервера следует
//! считать недоверенными: они могут влиять на решения LLM.
//! Смотрите agent/actions/tools.rs для фактической политики исполнения.

use async_trait::async_trait;
use shai_llm::ToolDescription;
use std::sync::Arc;
use tokio::sync::Mutex;

use crate::tools::{AnyTool, ToolCall, ToolCapability, ToolResult};

#[derive(Debug, Clone)]
// Описание внешней операции; данные получены от сервера.
pub struct McpToolDescription {
    pub name: String,
    pub description: String,
    pub parameters_schema: serde_json::Value,
}

#[async_trait]
// Общий транспортно-независимый контракт.
pub trait McpClient: Send + Sync {
    async fn connect(&mut self) -> Result<(), Box<dyn std::error::Error + Send + Sync>>;
    async fn disconnect(&mut self) -> Result<(), Box<dyn std::error::Error + Send + Sync>>;
    async fn list_tools(
        &self,
    ) -> Result<Vec<McpToolDescription>, Box<dyn std::error::Error + Send + Sync>>;
    async fn execute_tool(
        &self,
        tool_call: ToolCall,
    ) -> Result<ToolResult, Box<dyn std::error::Error + Send + Sync>>;
}

// Адаптер хранит описание и общий клиент сервера.
pub struct WrappedMcpTool {
    pub desc: McpToolDescription,
    pub client: Arc<Mutex<Box<dyn McpClient>>>,
    pub mcp_name: String,
}

impl ToolDescription for WrappedMcpTool {
    fn name(&self) -> String {
        self.desc.name.clone()
    }

    fn description(&self) -> String {
        self.desc.description.clone()
    }

    fn parameters_schema(&self) -> serde_json::Value {
        self.desc.parameters_schema.clone()
    }

    fn group(&self) -> Option<&str> {
        Some(&self.mcp_name)
    }
}

#[async_trait]
impl AnyTool for WrappedMcpTool {
    fn capabilities(&self) -> &[ToolCapability] {
        // Метка политики SHAI, а не ограничение возможностей сервера.
        &[ToolCapability::Network]
    }

    async fn execute_json(
        &self,
        params: serde_json::Value,
        _cancel_token: Option<tokio_util::sync::CancellationToken>,
    ) -> ToolResult {
        let tool_call = ToolCall {
            tool_call_id: format!("mcp-{}", uuid::Uuid::new_v4()),
            tool_name: self.desc.name.clone(),
            parameters: params,
        };

        // Lock the client for execution
        // right now we only do one call at a time per mcp server to avoid race condition
        // Guard удерживается до завершения удалённого вызова.
        let client = self.client.lock().await;

        // Транспортная ошибка преобразуется в ошибку интерфейса AnyTool.
        match client.execute_tool(tool_call).await {
            Ok(result) => result,
            Err(e) => ToolResult::error(format!("MCP tool execution failed: {}", e)),
        }
    }

    async fn execute_preview_json(&self, _params: serde_json::Value) -> Option<ToolResult> {
        None // MCP tools don't support preview mode
    }
}

/// Create AnyTool instances from an MCP client
pub async fn get_mcp_tools(
    mut client: Box<dyn McpClient>,
    mcp_name: &str,
) -> Result<Vec<Box<dyn AnyTool>>, Box<dyn std::error::Error + Send + Sync>> {
    // Auto-connect if not already connected
    // Сначала инициализируем соединение; ошибка прерывает обнаружение.
    client.connect().await?;

    let tool_descriptions = client.list_tools().await?;
    // Все адаптеры данного списка разделяют один экземпляр клиента.
    let client_ref = Arc::new(Mutex::new(client));

    let wrapped_tools: Vec<Box<dyn AnyTool>> = tool_descriptions
        // Потребляем описания, передавая владение каждому адаптеру.
        .into_iter()
        .map(|desc| {
            Box::new(WrappedMcpTool {
                desc,
                client: client_ref.clone(),
                mcp_name: mcp_name.to_string(),
            }) as Box<dyn AnyTool>
        })
        .collect();

    Ok(wrapped_tools)
}
