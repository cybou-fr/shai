//! # Урок 189. FC: локальная история терминальной сессии
//!
//! client обращается к серверу через Unix domain socket.
//! protocol задаёт формат запросов и ответов MessagePack.
//! history хранит команды и ограниченные буферы их вывода.
//! server принимает запросы и связывает shell hooks с историей.
//! tests содержит интеграционные сценарии без настоящего shell.
//! Модуль fc условно компилируется на Unix в main.rs.
//! Это IPC (inter-process communication), а не HTTP API
//! и не история ChatMessage агента.
//! Данные терминала могут быть конфиденциальными, поэтому
//! локальное соединение само по себе не означает доверенное.

pub mod client;
pub mod history;
pub mod protocol;
pub mod server;
mod tests;
