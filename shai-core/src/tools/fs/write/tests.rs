//! # Урок 41. Тесты создания и записи файлов
//!
//! Тесты используют tempdir() из tempfile, чтобы работать в отдельном
//! временном каталоге. Владелец dir живёт до конца функции; при Drop
//! каталог очищается. join возвращает PathBuf; to_string_lossy
//! создаёт текстовое представление пути. Arc::new создаёт общий
//! журнал, WriteTool::new принимает его во владение.
//!
//! test_write_tool_permissions проверяет наличие ровно одной capability
//! Write. Это тест декларации политики, не прав процесса ОС.
//! test_write_tool_creation проверяет имя и наличие описания.
//! #[tokio::test] позволяет ожидать async-метод через .await.
//!
//! В тесте нового файла инструмент получает WriteToolParams,
//! затем результат проверяется через is_success. Независимое
//! fs::read_to_string читает созданный файл, а assert_eq!
//! сравнивает реальное содержимое, а не только текст ответа инструмента.
//! Тест нескольких файлов аналогично проверяет оба результата.
//! Пустой Vec должен давать Error. unwrap используется для ожидаемого
//! успеха подготовки и чтения: при ошибке тест завершится panic.
//!
//! В этом файле нет отдельного теста отказа перезаписи непрочитанного
//! файла, атомарности, частичного отказа пакета, отмены или конкуренции.
//! Нужно также читать общие fs/tests.rs. Существующие проверки не
//! следует трактовать как доказательство покрытия всех сценариев.

use super::structs::{WriteFileSpec, WriteToolParams};
use super::write::WriteTool;
use crate::tools::{FsOperationLog, Tool, ToolCapability};
use shai_llm::ToolDescription;
use std::fs;
use std::sync::Arc;
use tempfile::tempdir;

#[test]
// Проверяем метки интерфейса, не системную изоляцию.
fn test_write_tool_permissions() {
    let log = Arc::new(FsOperationLog::new());
    let tool = WriteTool::new(log);
    let perms = tool.capabilities();
    assert!(perms.contains(&ToolCapability::Write));
    assert_eq!(perms.len(), 1);
}

#[tokio::test]
async fn test_write_tool_creation() {
    let log = Arc::new(FsOperationLog::new());
    let tool = WriteTool::new(log);
    assert_eq!(&tool.name(), "write");
    assert!(!tool.description().is_empty());
}

#[tokio::test]
async fn test_write_new_file() {
    let dir = tempdir().unwrap();
    let file_path = dir.path().join("new_file.txt");

    let log = Arc::new(FsOperationLog::new());
    let tool = WriteTool::new(log.clone());
    let params = WriteToolParams {
        files: vec![WriteFileSpec {
            path: file_path.to_string_lossy().to_string(),
            content: "Hello, World!".to_string(),
        }],
    };

    let result = tool.execute(params, None).await;
    assert!(result.is_success());

    // Независимая проверка содержимого на диске.
    let content = fs::read_to_string(&file_path).unwrap();
    assert_eq!(content, "Hello, World!");
    assert_eq!(
        log.drain_edited_files().await,
        vec![file_path.to_string_lossy().into_owned()]
    );
}

#[tokio::test]
// Пакетное создание двух файлов и проверка обоих результатов.
async fn test_write_multi_file() {
    let dir = tempdir().unwrap();
    let file_a = dir.path().join("a.txt");
    let file_b = dir.path().join("b.txt");

    let log = Arc::new(FsOperationLog::new());
    let tool = WriteTool::new(log);
    let params = WriteToolParams {
        files: vec![
            WriteFileSpec {
                path: file_a.to_string_lossy().to_string(),
                content: "content A".to_string(),
            },
            WriteFileSpec {
                path: file_b.to_string_lossy().to_string(),
                content: "content B".to_string(),
            },
        ],
    };

    let result = tool.execute(params, None).await;
    assert!(result.is_success());
    assert_eq!(fs::read_to_string(&file_a).unwrap(), "content A");
    assert_eq!(fs::read_to_string(&file_b).unwrap(), "content B");
}

#[tokio::test]
// Пустой список — ошибка уровня инструмента.
async fn test_write_empty_params() {
    let log = Arc::new(FsOperationLog::new());
    let tool = WriteTool::new(log);
    let params = WriteToolParams { files: vec![] };
    let result = tool.execute(params, None).await;
    assert!(result.is_error());
}

#[tokio::test]
async fn failed_write_is_not_queued_for_verification() {
    let dir = tempdir().unwrap();
    let file_path = dir.path().join("parent");
    fs::write(&file_path, "not a directory").unwrap();

    let log = Arc::new(FsOperationLog::new());
    let tool = WriteTool::new(log.clone());
    let result = tool
        .execute(
            WriteToolParams {
                files: vec![WriteFileSpec {
                    path: file_path.join("child.rs").to_string_lossy().into_owned(),
                    content: "fn main() {}".to_string(),
                }],
            },
            None,
        )
        .await;

    assert!(result.is_error());
    assert!(log.drain_edited_files().await.is_empty());
}

#[tokio::test]
async fn overwritten_file_is_queued_again() {
    let dir = tempdir().unwrap();
    let file_path = dir.path().join("source.rs");
    let path = file_path.to_string_lossy().into_owned();
    fs::write(&file_path, "original").unwrap();

    let log = Arc::new(FsOperationLog::new());
    log.log_operation(crate::tools::FsOperationType::Read, path.clone())
        .await;
    let tool = WriteTool::new(log.clone());
    let result = tool
        .execute(
            WriteToolParams {
                files: vec![WriteFileSpec {
                    path: path.clone(),
                    content: "updated".to_string(),
                }],
            },
            None,
        )
        .await;

    assert!(result.is_success());
    assert_eq!(fs::read_to_string(file_path).unwrap(), "updated");
    assert_eq!(log.drain_edited_files().await, vec![path]);
}

#[tokio::test]
async fn preview_does_not_write_or_queue_files() {
    let dir = tempdir().unwrap();
    let path = dir.path().join("preview.rs");
    let log = Arc::new(FsOperationLog::new());
    let tool = WriteTool::new(log.clone());
    let result = tool
        .execute_preview(WriteToolParams {
            files: vec![WriteFileSpec {
                path: path.to_string_lossy().into_owned(),
                content: "preview only".to_string(),
            }],
        })
        .await;

    assert!(result.is_some());
    assert!(!path.exists());
    assert!(log.drain_edited_files().await.is_empty());
}

#[tokio::test]
async fn duplicate_write_paths_leave_last_content_and_single_verification_entry() {
    let dir = tempdir().unwrap();
    let path = dir.path().join("same.rs");
    let path = path.to_string_lossy().into_owned();
    let log = Arc::new(FsOperationLog::new());
    let tool = WriteTool::new(log.clone());
    let result = tool
        .execute(
            WriteToolParams {
                files: vec![
                    WriteFileSpec {
                        path: path.clone(),
                        content: "first".to_string(),
                    },
                    WriteFileSpec {
                        path: path.clone(),
                        content: "last".to_string(),
                    },
                ],
            },
            None,
        )
        .await;

    assert!(result.is_success());
    assert_eq!(fs::read_to_string(&path).unwrap(), "last");
    assert_eq!(log.drain_edited_files().await, vec![path]);
}

#[cfg(unix)]
#[tokio::test]
async fn written_source_reaches_verification() {
    use crate::config::agent::VerificationConfig;
    use crate::tools::fs::verification::run_verification;

    let dir = tempdir().unwrap();
    let path = dir.path().join("source.rs");
    let log = Arc::new(FsOperationLog::new());
    let tool = WriteTool::new(log.clone());
    let result = tool
        .execute(
            WriteToolParams {
                files: vec![WriteFileSpec {
                    path: path.to_string_lossy().into_owned(),
                    content: "verification-marker".to_string(),
                }],
            },
            None,
        )
        .await;
    assert!(result.is_success());

    let config = VerificationConfig {
        enabled: true,
        timeout_secs: 5,
        commands: std::collections::HashMap::from([(
            "rust".to_string(),
            vec!["cat".to_string(), "{files}".to_string()],
        )]),
    };
    let diagnostics = run_verification(&log.drain_edited_files().await, &None, &config)
        .await
        .expect("written source must reach the verifier");
    assert!(diagnostics.contains("verification-marker"));
}
