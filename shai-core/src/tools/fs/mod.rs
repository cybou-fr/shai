//! # Урок 31. Файловая подсистема: границы ответственности
//!
//! Модуль fs объединяет инструменты чтения, записи, редактирования,
//! поиска и просмотра каталогов, а также вспомогательные компоненты.
//! ReadTool возвращает содержимое; EditTool изменяет части файла;
//! WriteTool создаёт файл или заменяет его целиком. FindTool ищет,
//! LsTool перечисляет содержимое каталогов. symbol строит структурное
//! представление кода, hash вычисляет идентификатор строки,
//! operation_log фиксирует операции, verification проверяет изменения.
//!
//! pub mod объявляет дочерние модули, pub use предоставляет короткие
//! пути к типам, #[cfg(test)] включает интеграционные проверки подсистемы
//! при тестовой сборке. Сам mod.rs не читает и не изменяет файлы.
//!
//! Важно различать Path (заимствованное представление пути), PathBuf
//! (владеющий путь) и String (текст UTF-8). Путь не является полномочием
//! на доступ к файлу. Проверка разрешений агента, журнал прочитанных
//! файлов и права процесса ОС решают разные задачи.
//!
//! Порядок чтения: hash.rs → operation_log.rs → read/ → write/ →
//! edit/ → find/ и ls/ → symbol/ → verification.rs → tests.rs.

pub mod edit;
pub mod find;
pub mod hash;
pub mod ls;
pub mod operation_log;
pub mod read;
pub mod symbol;
pub mod verification;
pub mod write;

#[cfg(test)]
mod tests;

pub use edit::EditTool;
pub use find::FindTool;
pub use ls::LsTool;
pub use operation_log::{FsOperation, FsOperationLog, FsOperationSummary, FsOperationType};
pub use read::ReadTool;
pub use write::WriteTool;
