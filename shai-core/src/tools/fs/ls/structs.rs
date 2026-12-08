//! # Урок 51. Параметры обхода и файловые метаданные
//!
//! LsToolParams задаёт каталог, рекурсию, скрытые записи, подробный
//! вывод, глубину и число возвращаемых элементов. serde(default)
//! для bool означает false; для Option — None. default_directory()
//! возвращает "." — относительный текущий каталог. default_max_files()
//! возвращает Some(200). Отсутствие поля и явное null различаются
//! при десериализации поля с именованной функцией default.
//! Однако реализация list_directory дополнительно применяет
//! unwrap_or(200), поэтому None фактически не снимает предел.
//!
//! FileInfo — внутреннее представление записи: name, path, is_dir,
//! size в байтах, необязательный SystemTime изменения и строка прав.
//! u64 позволяет хранить размеры файлов больше 4 ГиБ.
//! SystemTime — системные часы, отличные от монотонного Instant.
//! Option позволяет представить отсутствие времени без фиктивной даты.
//! permissions — отображаемая строка, не объект авторизации.
//! Debug и Clone обеспечивают диагностику и явное копирование.
//! FileInfo не выводит Deserialize/JsonSchema: это не входные
//! параметры модели в этом модуле.

use schemars::JsonSchema;
use serde::Deserialize;

#[derive(Debug, Clone, Deserialize, JsonSchema)]
// Контракт одного запроса перечисления каталога.
pub struct LsToolParams {
    /// Directory to list (defaults to current directory)
    #[serde(default = "default_directory")]
    pub directory: String,
    /// Whether to list files recursively (defaults to false)
    #[serde(default)]
    pub recursive: bool,
    /// Show hidden files (files starting with .)
    #[serde(default)]
    pub show_hidden: bool,
    /// Show detailed information (size, permissions, etc.)
    #[serde(default)]
    pub long_format: bool,
    /// Maximum depth for recursive listing (None = unlimited)
    #[serde(default)]
    pub max_depth: Option<u32>,
    /// Maximum number of files to return (defaults to 200, set to None for unlimited)
    #[serde(default = "default_max_files")]
    pub max_files: Option<u32>,
}

fn default_directory() -> String {
    ".".to_string()
}

// Функция для отсутствующего JSON-поля; Some содержит предел.
fn default_max_files() -> Option<u32> {
    Some(200) // Reasonable limit for LLM context
}

#[derive(Debug, Clone)]
// Снимок метаданных записи, не открытый файловый дескриптор.
pub struct FileInfo {
    pub name: String,
    pub path: String,
    pub is_dir: bool,
    pub size: u64,
    pub modified: Option<std::time::SystemTime>,
    pub permissions: String,
}
