//! # Урок 156. StdoutEventManager: адаптер вывода событий
//!
//! StdoutEventManager владеет PrettyFormatter. new загружает
//! TuiConfig и получает markdown_skin(), затем создаёт formatter
//! с выбранной темой. Это снимок конфигурации при создании:
//! в этом типе нет отдельного обновления темы в runtime.
//! Default делегирует new и тем самым тоже читает конфигурацию,
//! включая возможную миграцию legacy-настроек.
//!
//! #[async_trait] реализует AgentEventHandler.
//! handle_event получает AgentEvent по значению, заимствует
//! его для format_event и выводит только Some(formatted).
//! None — решение formatter не отображать данное событие.
//! Обработчик не изменяет состояние агента и не выполняет tools.
//!
//! Несмотря на название StdoutEventManager, eprintln! пишет
//! в stderr, а io::stdout().flush() сбрасывает другой поток.
//! Это может быть полезно для разделения диагностики и
//! машиночитаемого stdout, но здесь соответствие имени,
//! комментария и реализации неоднозначно.
//! Результат flush игнорируется через let _.
//! std::io синхронен и может задерживать async-обработчик.
//! У eprintln! также нет возвращаемого Result для обработки
//! ошибки записи в этом коде.
//! Все сообщения форматируются для терминала; использование
//! ANSI в перенаправленном выводе требует отдельной проверки.
//! Исходная логика сохранена.

use super::pretty::PrettyFormatter;
use crate::agent::{AgentEvent, AgentEventHandler};
use async_trait::async_trait;
use std::io::{self, Write};

/// Stdout event manager that formats and prints agent activity in a user-friendly way
pub struct StdoutEventManager {
    formatter: PrettyFormatter,
}

impl StdoutEventManager {
    pub fn new() -> Self {
        // Снимок темы при создании formatter.
        let skin = crate::config::tui::TuiConfig::load().markdown_skin();
        Self {
            formatter: PrettyFormatter::with_theme(skin),
        }
    }
}

#[async_trait]
impl AgentEventHandler for StdoutEventManager {
    async fn handle_event(&self, event: AgentEvent) {
        if let Some(formatted) = self.formatter.format_event(&event) {
            // Фактический поток вывода — stderr, несмотря на имя типа.
            eprintln!("{}", formatted);
            // Сбрасывается stdout, а не использованный выше stderr.
            let _ = io::stdout().flush();
        }
    }
}

impl Default for StdoutEventManager {
    fn default() -> Self {
        Self::new()
    }
}
