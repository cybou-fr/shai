//! # Урок 35. Контракт чтения: параметры и пагинация
//!
//! ReadFileSpec описывает один файл. path: String владеет текстом пути.
//! offset и limit имеют тип Option<u32>: None означает отсутствие аргумента,
//! Some(n) — явно переданное значение. Сам тип допускает ноль; обработка
//! значений выполняется в read.rs. offset в интерфейсе нумеруется с 1,
//! в отличие от индексов массивов Rust, которые начинаются с 0.
//! limit — число отображаемых строк, не число байтов и не число токенов.
//!
//! #[serde(default)] использует Default для отсутствующего поля:
//! для Option это None, для bool — false. Это не установка чисел 1 и 2000;
//! эти значения выбираются реализацией чтения. outline запрашивает
//! структурное представление символов вместо полного текста, если язык
//! поддерживается. JsonSchema генерирует описание параметров для модели;
//! он не проверяет существование файла и не ограничивает доступ к нему.
//!
//! ReadToolParams содержит Vec<ReadFileSpec> для нескольких файлов.
//! Vec допускает пустой список: execute проверяет его отдельно.
//! Debug нужен для диагностики, Clone — явного копирования, Deserialize
//! для преобразования входного JSON в Rust. Serialize здесь не выведен.

use schemars::JsonSchema;
use serde::Deserialize;

#[derive(Debug, Clone, Deserialize, JsonSchema)]
pub struct ReadFileSpec {
    /// Path to the file to read
    pub path: String,
    /// Line number to start reading from (1-indexed). Defaults to 1.
    #[serde(default)]
    pub offset: Option<u32>,
    /// Maximum number of lines to read. Defaults to 2000.
    #[serde(default)]
    pub limit: Option<u32>,
    /// When true, return a compact symbol outline instead of full file content.
    /// Falls back to full read if the language is unsupported.
    #[serde(default)]
    pub outline: bool,
}

#[derive(Debug, Clone, Deserialize, JsonSchema)]
pub struct ReadToolParams {
    /// One or more files to read
    pub files: Vec<ReadFileSpec>,
}
