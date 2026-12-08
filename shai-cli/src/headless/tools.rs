//! # Урок 188. ToolConfig: enum, парсинг списка и фабрика инструментов
//!
//! ToolName — enum из двенадцати поддерживаемых встроенных
//! имён. derive PartialEq позволяет сравнивать варианты.
//! name возвращает &'static str из match, from_str выполняет
//! обратное точное сопоставление и даёт Option.
//! Это inherent method с именем from_str, а не реализация
//! стандартного trait std::str::FromStr.
//! Сравнение регистрозависимо. Display делегирует name,
//! поэтому format!("{}", tool) даёт внешнее имя.
//!
//! all проходит tools::TOOL_NAMES и вызывает expect:
//! если ядро добавит новое имя без обновления этого enum,
//! произойдёт panic. Это дублированный контракт, который
//! следует проверять тестом синхронизации.
//! ToolConfig хранит Vec<ToolName>. Default заполняет его
//! полным набором. new делегирует Default.
//! remove_tools принимает mut self и retain сохраняет
//! только элементы, не найденные в списке исключений.
//! contains линейно проверяет Vec, поэтому для N инструментов
//! и M исключений худший случай O(N*M).
//! add_tools также использует contains перед push, избегая
//! повторных добавлений. Он не очищает старый набор.
//! Следовательно, ToolConfig::new().add_tools(selected)
//! не создаёт allowlist: исходный полный набор остаётся.
//!
//! ## Создание toolbox
//!
//! build_toolbox создаёт общий Arc<TodoStorage> и Arc<FsOperationLog>.
//! Для каждого имени tools::create_tool получает клоны Arc:
//! связанные файловые и todo-инструменты разделяют состояние
//! в рамках одного созданного toolbox.
//! Box<dyn AnyTool> позволяет хранить разнородные реализации
//! за одним интерфейсом. Some(tool) добавляется в Vec,
//! None молча пропускается. Передаются пустые исключения поиска
//! и BashToolConfig::default, а не индивидуальные параметры
//! профиля агента. MCP-описания здесь отдельно не добавляются.
//! Создание списка не выполняет инструменты.
//!
//! ## Парсинг
//!
//! parse_tools_list разбивает строку по запятой, trim удаляет
//! пробелы вокруг имени, filter пропускает пустые элементы.
//! map преобразует Option в Result с сообщением о неизвестном
//! имени. collect выводит тип Result<Vec<ToolName>,String>
//! из возвращаемого типа функции: первая ошибка прекращает
//! сбор результата, успех даёт вектор, возможно пустой.
//! Дубли на этапе parsing не удаляются, но add_tools
//! не добавляет уже существующее имя.
//! list_all_tools печатает список в stderr, не stdout.
//! Проверка имени инструмента не заменяет проверку разрешений,
//! аргументов или изоляцию выполнения. Исходная логика
//! сохранена, тесты не запускались.

use shai_core::tools::{self, AnyTool};
use std::sync::Arc;

/// Available tools for the coder agent
#[derive(Debug, Clone, PartialEq)]
pub enum ToolName {
    Bash,
    Edit,
    Fetch,
    Find,
    Ls,
    Read,
    TodoRead,
    TodoWrite,
    Write,
    Skills,
    MemoryRemove,
    MemoryWrite,
}

impl ToolName {
    pub fn all() -> Vec<ToolName> {
        let mut all = Vec::new();
        for name in tools::TOOL_NAMES {
            // Перечень имён ядра обязан совпадать с локальным enum.
            all.push(ToolName::from_str(name).expect("unknown tool name in TOOL_NAMES"));
        }
        all
    }

    pub fn name(&self) -> &'static str {
        match self {
            ToolName::Bash => "bash",
            ToolName::Edit => "edit",
            ToolName::Fetch => "fetch",
            ToolName::Find => "find",
            ToolName::Ls => "ls",
            ToolName::Read => "read",
            ToolName::TodoRead => "todo_read",
            ToolName::TodoWrite => "todo_write",
            ToolName::Write => "write",
            ToolName::Skills => "skills",
            ToolName::MemoryRemove => "memory_remove",
            ToolName::MemoryWrite => "memory_write",
        }
    }

    pub fn from_str(s: &str) -> Option<ToolName> {
        match s {
            "bash" => Some(ToolName::Bash),
            "edit" => Some(ToolName::Edit),
            "fetch" => Some(ToolName::Fetch),
            "find" => Some(ToolName::Find),
            "ls" => Some(ToolName::Ls),
            "read" => Some(ToolName::Read),
            "todo_read" => Some(ToolName::TodoRead),
            "todo_write" => Some(ToolName::TodoWrite),
            "write" => Some(ToolName::Write),
            "skills" => Some(ToolName::Skills),
            "memory_remove" => Some(ToolName::MemoryRemove),
            "memory_write" => Some(ToolName::MemoryWrite),
            _ => None,
        }
    }
}

impl std::fmt::Display for ToolName {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "{}", self.name())
    }
}

/// Tool configuration and manipulation
pub struct ToolConfig {
    pub tools: Vec<ToolName>,
}

impl Default for ToolConfig {
    fn default() -> Self {
        Self {
            tools: ToolName::all(),
        }
    }
}

impl ToolConfig {
    pub fn new() -> Self {
        Self::default()
    }

    pub fn remove_tools(mut self, tools_to_remove: Vec<ToolName>) -> Self {
        // retain удаляет совпадения, сохраняя порядок остальных элементов.
        self.tools.retain(|tool| !tools_to_remove.contains(tool));
        self
    }

    pub fn add_tools(mut self, tools_to_add: Vec<ToolName>) -> Self {
        for tool in tools_to_add {
            if !self.tools.contains(&tool) {
                self.tools.push(tool);
            }
        }
        self
    }

    pub fn build_toolbox(&self) -> Vec<Box<dyn AnyTool>> {
        // Общие ресурсы внутри одного toolbox.
        let todo_storage = Arc::new(tools::TodoStorage::new());
        let fs_log = Arc::new(tools::FsOperationLog::new());
        let mut toolbox: Vec<Box<dyn AnyTool>> = Vec::new();
        for tool_name in &self.tools {
            if let Some(tool) = tools::create_tool(
                tool_name.name(),
                fs_log.clone(),
                todo_storage.clone(),
                &[],
                &tools::BashToolConfig::default(),
            ) {
                toolbox.push(tool);
            }
        }
        toolbox
    }
}

pub fn list_all_tools() {
    eprintln!("Available tools:");
    for name in tools::TOOL_NAMES {
        eprintln!("  {}", name);
    }
}

pub fn parse_tools_list(tools_str: &str) -> Result<Vec<ToolName>, String> {
    tools_str
        .split(',')
        .map(|s| s.trim())
        .filter(|s| !s.is_empty())
        .map(|s| ToolName::from_str(s).ok_or_else(|| format!("Unknown tool: {}", s)))
        // Result<Vec<_>, String> собирается до первой ошибки parsing.
        .collect()
}
