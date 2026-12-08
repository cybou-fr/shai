//! # Урок 90. Модуль Coder и его зависимости
//!
//! coder.rs реализует CoderBrain, env.rs собирает сведения об окружении,
//! prompt.rs формирует текст системного промпта, tests.rs проверяет
//! отдельный шаг и реальные агентные сценарии.
//! pub use coder::CoderBrain экспортирует уже определённый тип.
//! #[cfg(test)] включает тестовый модуль только при тестовой сборке.
//!
//! CoderBrain реализует trait Brain: он получает снимок истории,
//! доступные инструменты и бюджет, формирует запрос к модели и
//! возвращает решение продолжить цикл либо передать управление.
//! Само исполнение выбранных инструментов находится в AgentCore
//! и agent/actions/tools.rs, а не в mod.rs.
//! Для понимания начните с agent/brain.rs, затем coder.rs,
//! env.rs и prompt.rs. После этого изучите runners/compacter/.

pub mod coder;
pub mod env;
pub mod prompt;

pub use coder::CoderBrain;

#[cfg(test)]
mod tests;
