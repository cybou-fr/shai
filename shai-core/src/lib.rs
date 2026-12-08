//! # Урок 02. Корень библиотеки агента
//!
//! Этот файл — корень crate shai-core. Crate — единица компиляции Rust,
//! а модуль — способ организовать имена внутри crate. Cargo по умолчанию
//! использует src/lib.rs для библиотеки, src/main.rs — для исполняемого файла.
//!
//! `pub mod agent;` объявляет публичный модуль: его содержимое ищется
//! в agent.rs или agent/mod.rs. Само слово pub не делает все вложенные
//! элементы публичными: у каждого из них собственная видимость.
//! Из другого пакета к модулю обращаются как shai_core::agent:
//! дефис в имени пакета заменяется подчёркиванием в Rust-пути.
//!
//! Модули: agent — цикл и состояния; config — настройки; logging — журналы;
//! runners — специализации работы агента; session — сохранение сессий;
//! tools — инструменты и их инфраструктура. Здесь нет запуска агента:
//! файл объявляет структуру библиотеки.
//!
//! Атрибуты #![allow(...)] действуют на crate целиком. Они отключают
//! конкретные предупреждения Clippy, а не ошибки компиляции. module_inception
//! относится к одноимённым вложенным модулям, double_must_use — к избыточному
//! must_use. Исходный комментарий объясняет связь последнего с async_trait.
//!
//! Далее читать agent/mod.rs, agent/states/states.rs и agent/builder.rs.

#![allow(clippy::module_inception)]
// async_trait-generated futures trip double_must_use on methods returning Result
#![allow(clippy::double_must_use)]
pub mod agent;
pub mod config;
pub mod logging;
pub mod runners;
pub mod session;
pub mod tools;
