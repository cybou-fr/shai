//! # Урок 199. TUI: карта терминального интерфейса
//!
//! TUI (terminal user interface) отличается от простого CLI:
//! приложение хранит состояние, реагирует на события и многократно
//! перерисовывает экран, а не только печатает последовательность строк.
//! Crossterm отвечает за терминальный ввод и управляющие команды;
//! Ratatui представляет экран через области, виджеты и буфер ячеек.
//! App координирует эти библиотеки и асинхронный AgentCore.
//!
//! Модули agent_state, agent_meta, ui_state представляют данные UI.
//! renderer и history хранят отображаемую историю, input и key_handler
//! обрабатывают клавиатуру, command — внутренние команды интерфейса.
//! auth, pickers, perm, viewer и modal реализуют дополнительные экраны.
//! Отдельные менеджеры поддерживают очередь разрешений, метрики,
//! состояние MCP, идентификатор сессии и выполняемые инструменты.
//! pub mod объявляет модуль, pub use app::App реэкспортирует тип.
//! Эти объявления сами не запускают event loop.
//!
//! test_utils включается только через cfg(test).
//! make_tool_call принимает заимствованные &str, создаёт String
//! и JSON Value с синтетическим путём. Это fixture для тестов UI:
//! она не открывает файл и не исполняет инструмент.
//! Читайте сначала app.rs, затем локальные состояния и рендеринг;
//! изучение ввода и модальных окон опирается на эти компоненты.

pub mod agent_meta;
pub mod agent_picker;
pub mod agent_state;
pub mod app;
pub mod auth;
pub mod command;
pub mod handler;
pub mod helper;
pub mod history;
pub mod input;
pub mod key_handler;
pub mod mcp_manager;
pub mod modal;
pub mod perm;
pub mod perm_alt_screen;
pub mod perm_manager;
pub mod prompt_picker;
pub mod renderer;
pub mod session_manager;
pub mod session_picker;
pub mod shortcuts;
pub mod statusbar;
pub mod suggestion;
pub mod theme;
pub mod token_counter;
pub mod tool_tracker;
pub mod ui_state;
pub mod viewer;

pub use app::App;

#[cfg(test)]
pub mod test_utils {
    use shai_core::tools::ToolCall;

    pub fn make_tool_call(id: &str, name: &str) -> ToolCall {
        ToolCall {
            tool_call_id: id.to_string(),
            tool_name: name.to_string(),
            parameters: serde_json::json!({"path": "/tmp/test.txt"}),
        }
    }
}
