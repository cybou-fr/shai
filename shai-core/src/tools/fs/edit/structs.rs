//! # Урок 43. Модель точечных изменений и JSON Schema
//!
//! EditOperation хранит параметры одной операции. String владеет текстом
//! UTF-8; bool задаёт два возможных состояния; Option<String> отличает
//! отсутствие якоря от наличия строки. #[serde(default)] использует
//! Default::default при отсутствии поля: пустая String, false или None.
//! Это не проверка непустоты и не проверка корректности хеша.
//! #[schemars(inline)] просит встраивать схему типа, а не представлять
//! его отдельной ссылкой на определение.
//!
//! Три режима: строковая замена, замена целой строки по line_hash,
//! вставка после строки по insert_after_hash. Сам struct допускает
//! одновременное задание обоих якорей и пустой old_string.
//! Приоритет и поведение определены в реализации: вставка, затем
//! замена по хешу, затем обычная замена. Тип не гарантирует, что
//! пользователь задал ровно один режим. replace_all управляет числом
//! совпадений, но не делает одинаковые строки уникальными.
//!
//! FileEdit группирует путь и Vec<EditOperation>; порядок Vec важен,
//! поскольку операции над одним текстом выполняются последовательно.
//! EditToolParams группирует несколько файлов. Пустые списки и
//! повторяющиеся пути возможны на уровне модели данных.
//! Валидация всех операций в памяти не равна транзакционной записи
//! файлов: различайте контракт, алгоритм и системные гарантии.

use schemars::JsonSchema;
use serde::Deserialize;

#[derive(Debug, Clone, Deserialize, JsonSchema)]
#[schemars(inline)]
// Один элемент описывает изменение текста, не выполняя его.
pub struct EditOperation {
    /// The text pattern to find and replace. Required unless `line_hash` or `insert_after_hash` is provided.
    #[serde(default)]
    pub old_string: String,
    /// The replacement text
    pub new_string: String,
    /// Whether to replace all occurrences (default: false, replaces only first)
    #[serde(default)]
    pub replace_all: bool,
    /// Optional hash anchor — when provided, replaces the line(s) matching this hash
    /// with `new_string` instead of using `old_string` matching.
    #[serde(default)]
    pub line_hash: Option<String>,
    /// Optional hash anchor — when provided, inserts `new_string` after the line(s) matching this hash.
    #[serde(default)]
    pub insert_after_hash: Option<String>,
}

#[derive(Debug, Clone, Deserialize, JsonSchema)]
// Порядок edits важен: каждая операция видит результат предыдущей.
pub struct FileEdit {
    /// Path to the file to edit
    pub path: String,
    /// Array of edit operations to perform sequentially on this file
    pub edits: Vec<EditOperation>,
}

#[derive(Debug, Clone, Deserialize, JsonSchema)]
// Пакет данных; атомарность зависит от исполнения, а не от Vec.
pub struct EditToolParams {
    /// Array of files, each with their own edit operations.
    /// All edits are validated in memory first — if any edit fails, no files are modified.
    pub files: Vec<FileEdit>,
}
