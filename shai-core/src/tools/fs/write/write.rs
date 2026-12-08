//! # Урок 40. Запись файлов: владение, ошибки и атомарность
//!
//! WriteTool использует Arc<FsOperationLog> для общего журнала.
//! new принимает Arc по значению и помещает его в структуру:
//! Self { operation_log } — сокращение одноимённого поля.
//! perform_write принимает &WriteFileSpec и не копирует содержимое
//! для передачи в fs::write. Path::new заимствует путь.
//!
//! path.exists() проверяет существование на момент вызова. parent()
//! возвращает Option родительского пути. create_dir_all создаёт
//! недостающие каталоги, включая промежуточные. fs::write создаёт
//! файл или полностью заменяет его содержимое; это синхронный
//! ввод-вывод. map_err(|e| e.to_string()) превращает io::Error в String,
//! теряя структурированную категорию ошибки; ? возвращает Err.
//! len() у строки считает байты UTF-8, что соответствует указанной
//! в сообщении единице bytes. Значение file_existed используется
//! для выбора сообщения created/updated, но не атомарно связано
//! с операцией записи.
//!
//! ## Preview и выполнение
//!
//! #[tool] генерирует интерфейс инструмента с capability Write.
//! execute_preview строит текст предлагаемого содержимого и
//! метаданные; не создаёт файлы и не проверяет фактическое разрешение.
//! Поскольку preview отображает полный текст, возможны большие
//! ответы или попадание чувствительных данных в интерфейс.
//!
//! execute сначала проверяет непустой пакет и требование предыдущего
//! чтения для всех существующих файлов. Только затем выполняется
//! цикл записи. Это предотвращает некоторые частичные изменения
//! при отказе предварительной проверки, но не создаёт транзакцию:
//! при ошибке в середине пакета предыдущие записи уже выполнены,
//! а созданные каталоги не откатываются. Проверка существования
//! и журнал чтения не гарантируют отсутствие конкурентной подмены
//! файла между проверкой и записью. Атомарная замена через временный
//! файл здесь не реализована, проверка границы каталога тоже отсутствует.
//!
//! После успешной записи добавляется событие Write в журнал
//! и JSON-метаданные с длиной и числом строк. json! строит Value,
//! outputs.join("\n") объединяет сообщения. При ошибке возвращается
//! ToolResult::Error сразу, без списка уже завершённых записей.
//! Обратите внимание: журнал в operation_log.rs не включает Write
//! в очередь edited_files для последующей проверки; это отдельный
//! вопрос для защитного аудита.
//!
//! Синхронные std::fs операции выполняются внутри async execute,
//! поэтому при медленном вводе-выводе могут блокировать поток runtime.
//! Обработка отмены не реализована непосредственно в этом методе.
//! Эти наблюдения не являются изменениями программного поведения.

use super::super::{FsOperationLog, FsOperationType};
use super::structs::{WriteFileSpec, WriteToolParams};
use crate::tools::{tool, ToolResult};
use serde_json::json;
use std::collections::HashMap;
use std::fs;
use std::path::Path;
use std::sync::Arc;

#[derive(Clone)]
// Общий журнал связывает Read и Write на уровне приложения.
pub struct WriteTool {
    operation_log: Arc<FsOperationLog>,
}

impl WriteTool {
    pub fn new(operation_log: Arc<FsOperationLog>) -> Self {
        Self { operation_log }
    }

    fn perform_write(&self, params: &WriteFileSpec) -> Result<String, String> {
        let path = Path::new(&params.path);

        // Снимок существования, который может устареть до записи.
        let file_existed = path.exists();

        // При наличии родительского пути проверяем необходимость создания каталога.
        if let Some(parent) = path.parent() {
            if !parent.exists() {
                fs::create_dir_all(parent).map_err(|e| e.to_string())?;
            }
        }

        // Полная замена содержимого, не append и не точечное редактирование.
        fs::write(path, &params.content).map_err(|e| e.to_string())?;

        let action = if file_existed { "updated" } else { "created" };

        Ok(format!(
            "Successfully {} file '{}' with {} bytes",
            action,
            params.path,
            params.content.len()
        ))
    }
}

#[tool(name = "write", description = r#"Creates new files or completely overwrites existing files with specified content.

**Guidelines:**
- To overwrite an existing file, you must first have read it with the `read` tool. This is a safety measure to ensure you are aware of the content being replaced.
- This tool is primarily for creating new files when explicitly instructed. For modifying existing files, use the `edit` tool.
- Do not create files proactively, especially documentation. Only create files when the user's request cannot be fulfilled by modifying existing ones.

**Examples:**
Create a new file:
```json
{"files": [{"path": "src/new_module.rs", "content": "pub fn hello() {\n    println!(\"hello\");\n"}]}
```
Write multiple files:
```json
{"files": [{"path": "src/mod.rs", "content": "pub mod foo;"}, {"path": "src/foo.rs", "content": "// TODO"}]}
```
"#, capabilities = [Write])]
impl WriteTool {
    // Формируем представление предлагаемого изменения без записи.
    async fn execute_preview(&self, params: WriteToolParams) -> Option<ToolResult> {
        let mut outputs = Vec::new();
        let mut meta = HashMap::new();
        meta.insert("file_count".to_string(), json!(params.files.len()));

        for file_spec in &params.files {
            outputs.push(format!("=== {} ===\n{}", file_spec.path, file_spec.content));
        }

        Some(ToolResult::Success {
            output: outputs.join("\n\n"),
            metadata: Some(meta),
        })
    }

    async fn execute(&self, params: WriteToolParams) -> ToolResult {
        if params.files.is_empty() {
            return ToolResult::error("At least one file is required".to_string());
        }

        // Предварительная проверка всего пакета до первого изменения.
        // Validate that existing files have been read first
        for file_spec in &params.files {
            if Path::new(&file_spec.path).exists() {
                if let Err(err) = self
                    .operation_log
                    .validate_edit_permission(&file_spec.path)
                    .await
                {
                    return ToolResult::error(err);
                }
            }
        }

        let mut outputs = Vec::new();
        let mut meta = HashMap::new();
        let mut file_details: Vec<serde_json::Value> = Vec::new();

        for file_spec in &params.files {
            // Последовательная запись; при ошибке предыдущие изменения не откатываются.
            match self.perform_write(file_spec) {
                Ok(message) => {
                    self.operation_log
                        .log_operation(FsOperationType::Write, file_spec.path.clone())
                        .await;

                    // Метаданные описывают успешно записанный текст.
                    let detail = json!({
                        "path": file_spec.path,
                        "content_length": file_spec.content.len(),
                        "line_count": file_spec.content.lines().count(),
                    });
                    file_details.push(detail);
                    outputs.push(format!("{}: {}", file_spec.path, message));
                }
                Err(e) => {
                    // Прерываем пакет; это не автоматический rollback.
                    return ToolResult::error(format!(
                        "Write failed for '{}': {}",
                        file_spec.path, e
                    ));
                }
            }
        }

        meta.insert("file_count".to_string(), json!(params.files.len()));
        meta.insert("files".to_string(), json!(file_details));

        ToolResult::Success {
            output: outputs.join("\n"),
            metadata: Some(meta),
        }
    }
}
