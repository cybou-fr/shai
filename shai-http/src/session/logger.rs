//! # Урок 170. Логирование серверных сессий и ANSI-цвета
//!
//! color_for_session использует DefaultHasher, Hash и Hasher.
//! session_id.hash(&mut hasher) передаёт данные алгоритму,
//! finish возвращает u64. Остаток % 216 ограничивает значение
//! 0..215, прибавление 16 выбирает ANSI-цвет 16..231
//! из 256-цветовой палитры. Это визуальная группировка,
//! не криптографическое хеширование и не уникальность:
//! разные ID могут получить одинаковый цвет, а стабильность
//! DefaultHasher между версиями Rust не гарантирована.
//! colored_session_id форматирует ESC[38;5;Nm, текст sid
//! и ESC[0m для сброса цвета.
//!
//! log_event заимствует AgentEvent, заменяет локальное имя
//! session_id форматированной строкой (shadowing) и match
//! выбирает нужную диагностику. ToolCallStarted выводит имя,
//! ToolCallCompleted различает Success/Error/Denied.
//! Время duration.num_milliseconds() берётся из события,
//! а не измеряется в formatter. При ошибке lines().next()
//! оставляет только первую строку, unwrap_or использует
//! исходный текст при пустом итераторе.
//! BrainResult выводится без полного thought, что уменьшает
//! объём и раскрытие данных по сравнению с Debug всей структуры.
//! StatusChanged печатает новый и старый статус,
//! Completed включает success и message.
//! Остальные события, включая TokenUsage и TodoUpdated,
//! игнорируются этим logger.
//!
//! debug!, info!, error! создают tracing events, фактическая
//! видимость зависит от subscriber и фильтра.
//! Нет отдельного redaction сообщения об ошибке, session_id
//! или completion message. ANSI записан в строку явно,
//! поэтому отключение ANSI у formatter не обязательно
//! уберёт уже вставленные управляющие последовательности.
//! Лог не является надёжным аудитом авторизации и не
//! сохраняет полную историю сессии. Код сохранён.

use shai_core::agent::AgentEvent;
use std::collections::hash_map::DefaultHasher;
use std::hash::{Hash, Hasher};
use tracing::{debug, error, info};

fn color_for_session(session_id: &str) -> u8 {
    let mut hasher = DefaultHasher::new();
    session_id.hash(&mut hasher);
    let hash = hasher.finish();
    // pick one of 216 “cube” colors from 16–231
    // Цветовая метка допускает коллизии и не является идентификатором.
    16 + (hash % 216) as u8
}

pub fn colored_session_id(session_id: &str) -> String {
    let color = color_for_session(session_id);
    format!("\x1b[38;5;{}msid={}\x1b[0m", color, session_id)
}

pub fn log_event(event: &AgentEvent, session_id: &str) {
    // Shadowing: теперь переменная содержит оформленную String.
    let session_id = colored_session_id(session_id);
    match event {
        AgentEvent::ToolCallStarted { call, .. } => {
            debug!("{} - ToolCall: {}", session_id, call.tool_name);
        }
        AgentEvent::ToolCallCompleted {
            call,
            result,
            duration,
            ..
        } => {
            use shai_core::tools::ToolResult;
            match result {
                ToolResult::Success { .. } => {
                    debug!(
                        "{} - ToolResult: {} ✓ ({}ms)",
                        session_id,
                        call.tool_name,
                        duration.num_milliseconds()
                    );
                }
                ToolResult::Error { error, .. } => {
                    let error_oneline = error.lines().next().unwrap_or(error);
                    debug!(
                        "{} - ToolResult: {} ✗ {}",
                        session_id, call.tool_name, error_oneline
                    );
                }
                ToolResult::Denied => {
                    debug!("{} - ToolResult: {} ⊘ denied", session_id, call.tool_name);
                }
            }
        }
        AgentEvent::BrainResult { .. } => {
            debug!("{} - BrainResult", session_id);
        }
        AgentEvent::StatusChanged {
            old_status,
            new_status,
        } => {
            debug!(
                "{} - Status: {:?} ← {:?}",
                session_id, new_status, old_status
            );
        }
        AgentEvent::Error { error } => {
            error!("{} - Error: {}", session_id, error);
        }
        AgentEvent::Completed { success, message } => {
            info!(
                "{} - Completed: success={} msg={}",
                session_id, success, message
            );
        }
        _ => {}
    }
}
