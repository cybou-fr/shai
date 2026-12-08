//! # Урок 206. McpManager: локальный снимок статусов MCP
//!
//! McpManager владеет Vec<McpServerStatus>. new создаёт пустой
//! список, set_servers заменяет его целиком, перемещая Vec
//! из вызывающего кода. Это не менеджер сетевых соединений:
//! данный тип не подключает серверы и не выполняет MCP RPC.
//! connected и tool_count отражают сохранённый snapshot builder.
//!
//! Display реализует fmt(&self, &mut Formatter<'_>) -> fmt::Result.
//! write! записывает текст, writeln! добавляет перевод строки.
//! ? немедленно распространяет ошибку форматирования.
//! Если список пуст, выводится отдельное сообщение.
//! Для connected формируется метка и число инструментов;
//! иначе при Some(ref err) ошибка заимствуется без перемещения.
//! Формат содержит имя сервера и необработанный текст ошибки.
//! Ошибки могут содержать адреса, данные конфигурации и секреты.
//! Статус не обновляется автоматически и не является health check.
//! Порядок соответствует входному Vec, сортировки здесь нет.
//! Код сохранён.

use shai_core::tools::McpServerStatus;

pub struct McpManager {
    servers: Vec<McpServerStatus>,
}

impl McpManager {
    pub fn new() -> Self {
        Self {
            servers: Vec::new(),
        }
    }

    pub fn set_servers(&mut self, servers: Vec<McpServerStatus>) {
        self.servers = servers;
    }

    pub fn is_empty(&self) -> bool {
        self.servers.is_empty()
    }
}

impl std::fmt::Display for McpManager {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        if self.servers.is_empty() {
            return write!(f, "No MCP servers configured.");
        }

        writeln!(f, "MCP Servers:")?;
        for server in &self.servers {
            let status = if server.connected {
                format!("\u{2713} connected ({} tools)", server.tool_count)
            } else {
                format!("\u{2717} failed{}", {
                    if let Some(ref err) = server.error {
                        format!(": {}", err)
                    } else {
                        String::new()
                    }
                })
            };
            writeln!(f, "  {} {}", server.name, status)?;
        }
        Ok(())
    }
}
