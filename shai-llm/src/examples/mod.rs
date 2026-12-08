//! # Урок 140. Практикум shai-llm: от запроса до инструментов
//!
//! Этот каталог показывает использование библиотеки как внешнего
//! API, в отличие от предыдущих уроков о внутренней реализации.
//! Примеры следует изучать от простого к сложному:
//! basic_query — один запрос; query_with_history — история;
//! streaming_query — поток текста; function_calling — запрос
//! инструмента и ответ с результатом; function_calling_streaming —
//! диагностика фрагментов потокового вызова.
//!
//! Cargo.toml объявляет каждый исполняемый пример через [[example]].
//! Из корня workspace можно выбрать нужный пакет и target:
//! cargo run -p shai-llm --example basic_query
//! Аналогично выбираются остальные имена примеров.
//! Это запуск программы, а не только компиляция. Примеры требуют
//! настроенного API и могут передавать данные и расходовать токены.
//!
//! pub mod объявляет дочерние модули. В этом файле перечислены
//! четыре из пяти исполняемых примеров: streaming function calling
//! объявлен отдельно в Cargo.toml, а не здесь.
//! Отсутствие pub mod не мешает Cargo собрать самостоятельный target,
//! если его путь указан в манифесте.
//! Каждый пример имеет собственный main и импортирует shai_llm
//! (имя crate с подчёркиванием вместо дефиса имени пакета).
//!
//! Все примеры учебные: они не заменяют проверку аргументов,
//! управление бюджетом и разрешениями, обработку отмены и ошибок
//! в полноценном AgentCore. Данные погоды в function_calling
//! синтетические, а не полученные от настоящего метеосервиса.
//! В этом проходе исходные программы не запускались.

// Examples module for shai-llm
// 
// This module contains practical examples demonstrating various use cases:
//
// - basic_query.rs: Simple chat completion
// - query_with_history.rs: Multi-turn conversation with context
// - streaming_query.rs: Real-time streaming responses  
// - function_calling.rs: Tool/function calling capabilities
//
// To run examples:
// cargo run --example basic_query
// cargo run --example query_with_history
// cargo run --example streaming_query
// cargo run --example function_calling

pub mod basic_query;
pub mod query_with_history;
pub mod streaming_query;
pub mod function_calling;