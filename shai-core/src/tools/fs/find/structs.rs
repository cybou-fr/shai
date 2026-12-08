//! # Урок 47. Типизированный запрос поиска и его результат
//!
//! FindToolParams описывает pattern, каталог, фильтры, максимальное
//! число результатов, чувствительность к регистру, режим, номера
//! строк и контекст. String владеет данными UTF-8. Option<String>
//! позволяет не задавать фильтр. Списки расширений и исключений здесь
//! представлены строками с разделителем-запятой, а не Vec<String>.
//! Их разбор выполняется в find.rs.
//!
//! serde(default) для bool даёт false, а для Option — None.
//! Именованные функции default_max_results, default_find_type и
//! default_show_line_numbers задают 100, Content и true соответственно.
//! Они применяются при десериализации отсутствующего поля.
//! FindType — enum Content/Filename/Both; serde(rename_all = "lowercase")
//! задаёт внешние JSON-имена content, filename, both. Это не три
//! произвольные строки, поэтому неизвестный режим не проходит
//! обычную десериализацию этого enum.
//!
//! SearchResult содержит путь, необязательный номер и текст строки,
//! векторы контекста и строковый match_type. Для совпадения по имени
//! номер и содержимое могут отсутствовать. Vec хранит порядок строк.
//! Serialize/Deserialize преобразуют записи в JSON и обратно;
//! JsonSchema на параметрах описывает контракт модели, но не гарантирует
//! существование каталога, корректность regex или разумный объём запроса.

use schemars::JsonSchema;
use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Serialize, Deserialize, JsonSchema)]
// Тип входного JSON; исполнение проверяет смысл значений отдельно.
pub struct FindToolParams {
    /// The pattern to search for (supports regex)
    pub pattern: String,
    /// Directory to search in (defaults to current directory)
    #[serde(default)]
    pub path: Option<String>,
    /// File extensions to include (e.g., "rs,js,py")
    #[serde(default)]
    pub include_extensions: Option<String>,
    /// File patterns to exclude (e.g., "target,node_modules,.git")
    #[serde(default)]
    pub exclude_patterns: Option<String>,
    /// Maximum number of results to return
    #[serde(default = "default_max_results")]
    pub max_results: u32,
    /// Whether to use case-sensitive search
    #[serde(default)]
    pub case_sensitive: bool,
    /// Find type: content (search file contents) or filename (search file names)
    #[serde(default = "default_find_type")]
    pub find_type: FindType,
    /// Show line numbers in results
    #[serde(default = "default_show_line_numbers")]
    pub show_line_numbers: bool,
    /// Maximum lines of context around matches
    #[serde(default)]
    pub context_lines: Option<u32>,
    /// Use whole word matching
    #[serde(default)]
    pub whole_word: bool,
}

#[derive(Debug, Clone, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "lowercase")]
#[schemars(inline)]
// Закрытый набор режимов; serde задаёт внешнее написание.
pub enum FindType {
    Content,
    Filename,
    Both,
}

fn default_max_results() -> u32 {
    100
}
fn default_find_type() -> FindType {
    FindType::Content
}
fn default_show_line_numbers() -> bool {
    true
}

#[derive(Debug, Clone, Serialize, Deserialize)]
// Отсутствие номера строки допустимо для совпадения по имени.
pub struct SearchResult {
    pub file_path: String,
    pub line_number: Option<u32>,
    pub line_content: Option<String>,
    pub context_before: Vec<String>,
    pub context_after: Vec<String>,
    pub match_type: String, // "content" or "filename"
}
