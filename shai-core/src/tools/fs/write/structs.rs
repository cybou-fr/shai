//! # Урок 39. Контракт записи: владеющие строки и пакет файлов
//!
//! WriteFileSpec содержит path и content типа String. Оба значения
//! владеют UTF-8 данными; передача структуры по значению передаёт
//! владение строками, а заимствование &WriteFileSpec оставляет их
//! у исходного владельца. content может быть пустым: тип String
//! не требует непустого текста. Это существенно, потому что пустой
//! текст при записи может означать обнуление содержимого файла.
//!
//! WriteToolParams содержит динамический массив Vec<WriteFileSpec>.
//! Vec может содержать ноль элементов либо несколько спецификаций
//! с одинаковым путём: эти свойства не запрещены самим типом.
//! Deserialize разбирает входные данные, JsonSchema описывает форму
//! объекта, Debug и Clone дают диагностическое форматирование и
//! явное копирование. Ни один derive не выдаёт право на запись.
//!
//! Реальные правила существования файла, создания каталогов и
//! перезаписи находятся в write.rs.

use schemars::JsonSchema;
use serde::Deserialize;

#[derive(Debug, Clone, Deserialize, JsonSchema)]
pub struct WriteFileSpec {
    /// Path to the file to write
    pub path: String,
    /// Content to write to the file
    pub content: String,
}

#[derive(Debug, Clone, Deserialize, JsonSchema)]
pub struct WriteToolParams {
    /// One or more files to write
    pub files: Vec<WriteFileSpec>,
}
