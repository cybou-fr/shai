//! # Урок 60. Интеграционные тесты файловой подсистемы
//!
//! Интеграционный сценарий проверяет взаимодействие нескольких
//! инструментов, в отличие от unit-теста отдельного алгоритма.
//! Файл включён только в тестовой конфигурации. #[tokio::test]
//! создаёт runtime для async-функций. tempdir() создаёт временный
//! каталог и возвращает владеющий guard, который очищает его при Drop.
//! unwrap здесь превращает ошибку подготовки в провал теста.
//!
//! Один Arc<FsOperationLog> передаётся WriteTool, ReadTool и EditTool.
//! clone() увеличивает число владельцев общего журнала, а не создаёт
//! независимую историю. Поэтому успешное чтение может удовлетворить
//! локальному требованию read-before-edit в другом инструменте.
//! Ls и Find не получают журнал в конструкторе в этих сценариях.
//!
//! Первый тест проверяет цепочку ls → write → ls → read → edit → read.
//! Два EditOperation применяются последовательно к одному файлу.
//! Второе чтение проверяет, что изменения наблюдаемы после записи.
//! if let извлекает output из Success; предшествующий is_success
//! подтверждает ожидаемый вариант. Проверки contains ищут подстроки,
//! но не доказывают побайтовое равенство файла.
//!
//! Второй тест фиксирует требование предыдущего чтения: сначала
//! создаёт файлы, затем пытается редактировать первый без чтения,
//! проверяет отказ, читает и повторяет правку. let _ отбрасывает
//! результаты некоторых подготовительных операций; более строгий
//! тест отдельно проверял бы их успешность и причину отказа.
//!
//! Третий тест строит несколько файлов из кортежей (имя, содержимое).
//! Сырые строки r#"..."# удобны для JSON с кавычками. for по &files
//! заимствует элементы; .to_string() создаёт владеющие значения
//! для параметров инструментов. Поиск ограничен расширением json,
//! затем выполняются чтение и правка JSON и Python-текста.
//! Проверяется статус поиска, но не точное множество найденных записей.
//! Последнее чтение проверяет обновлённый текст, а журнал — наличие
//! операций и прочитанных путей. Текстовая замена JSON не равна
//! структурному редактированию через парсер JSON.
//!
//! Важная граница тестирования: прямые вызовы Tool::execute проверяют
//! реализации инструментов и общий журнал, но не проходят весь
//! AgentCore, интерактивную авторизацию и вызов LLM.
//! Для полного end-to-end сценария потребовались бы отдельные тесты.
//! Windows-регрессия использует путь с буквой диска, пробелом и Unicode,
//! вызывает WriteTool и ReadTool с общим журналом и проверяет текст.
//! Это проверка конкретного пути, не всех UNC/long-path/reparse случаев.
//! По docs/windows.md тест прошёл в отдельной Windows-ветке;
//! итоговая интеграция learn требует повторного запуска.

#[cfg(test)]
// Сценарии взаимодействия нескольких файловых инструментов.
mod integration_tests {
    use crate::tools::fs::{
        edit::structs::{EditOperation, EditToolParams, FileEdit},
        find::structs::FindToolParams,
        ls::structs::LsToolParams,
        read::structs::{ReadFileSpec, ReadToolParams},
        write::structs::{WriteFileSpec, WriteToolParams},
    };
    use crate::tools::{EditTool, FindTool, FsOperationLog, LsTool, ReadTool, Tool, WriteTool};
    use std::sync::Arc;
    use tempfile::tempdir;

    #[cfg(windows)]
    #[tokio::test]
    async fn test_windows_paths_with_drive_space_and_unicode() {
        use crate::tools::fs::{
            read::structs::{ReadFileSpec, ReadToolParams},
            write::structs::{WriteFileSpec, WriteToolParams},
        };
        use crate::tools::{ReadTool, WriteTool};

        let temp_dir = tempdir().unwrap();
        let directory = temp_dir.path().join("SHAI native Ω space");
        std::fs::create_dir_all(&directory).unwrap();
        let path = directory.join("résumé 文件.txt");
        let path_text = path.to_str().expect("Windows path should be Unicode");
        assert!(path_text.as_bytes().get(1) == Some(&b':'), "{path_text}");

        let log = Arc::new(FsOperationLog::new());
        let write = WriteTool::new(log.clone());
        let read = ReadTool::new(log);
        let written = write
            .execute(
                WriteToolParams {
                    files: vec![WriteFileSpec {
                        path: path_text.to_string(),
                        content: "Windows native path ✓".to_string(),
                    }],
                },
                None,
            )
            .await;
        assert!(written.is_success(), "{written:?}");

        let read_result = read
            .execute(
                ReadToolParams {
                    files: vec![ReadFileSpec {
                        path: path_text.to_string(),
                        offset: None,
                        limit: None,
                        outline: false,
                    }],
                },
                None,
            )
            .await;
        assert!(read_result.is_success(), "{read_result:?}");
        if let crate::tools::types::ToolResult::Success { output, .. } = read_result {
            assert!(output.contains("Windows native path ✓"));
        }
    }

    /// Test 1: Basic file operations workflow
    /// Tests: write -> ls -> read -> edit in sequence
    #[tokio::test]
    async fn test_basic_file_operations_workflow() {
        let temp_dir = tempdir().unwrap();
        let temp_path = temp_dir.path();

        // Один журнал используется всеми инструментами данного теста.
        let fs_log = Arc::new(FsOperationLog::new());

        let ls_tool = LsTool::new();
        let write_tool = WriteTool::new(fs_log.clone());
        let read_tool = ReadTool::new(fs_log.clone());
        let edit_tool = EditTool::new(fs_log.clone());

        // 1. List empty directory
        let ls_result = ls_tool
            .execute(
                LsToolParams {
                    directory: temp_path.to_string_lossy().to_string(),
                    recursive: false,
                    show_hidden: false,
                    long_format: false,
                    max_depth: None,
                    max_files: None,
                },
                None,
            )
            .await;
        assert!(ls_result.is_success());

        // 2. Write a file
        let file_path = temp_path.join("test.txt");
        let write_result = write_tool
            .execute(
                WriteToolParams {
                    files: vec![WriteFileSpec {
                        path: file_path.to_string_lossy().to_string(),
                        content: "Hello, World!\nThis is a test file.".to_string(),
                    }],
                },
                None,
            )
            .await;
        assert!(write_result.is_success());

        // 3. List directory again - should show the new file
        let ls_result = ls_tool
            .execute(
                LsToolParams {
                    directory: temp_path.to_string_lossy().to_string(),
                    recursive: false,
                    show_hidden: false,
                    long_format: false,
                    max_depth: None,
                    max_files: None,
                },
                None,
            )
            .await;
        assert!(ls_result.is_success());
        if let crate::tools::types::ToolResult::Success { output, .. } = ls_result {
            assert!(output.contains("test.txt"));
        }

        // 4. Read the file
        let read_result = read_tool
            .execute(
                ReadToolParams {
                    files: vec![ReadFileSpec {
                        path: file_path.to_string_lossy().to_string(),
                        offset: None,
                        limit: None,
                        outline: false,
                    }],
                },
                None,
            )
            .await;
        assert!(read_result.is_success());
        if let crate::tools::types::ToolResult::Success { output, .. } = read_result {
            assert!(output.contains("Hello, World!"));
            assert!(output.contains("This is a test file."));
        }

        // Предыдущее чтение заполнило журнал, поэтому проверка правки проходит.
        // 5. Edit the file (should work since we read it)
        let edit_result = edit_tool
            .execute(
                EditToolParams {
                    files: vec![FileEdit {
                        path: file_path.to_string_lossy().to_string(),
                        edits: vec![
                            EditOperation {
                                old_string: "Hello, World!".to_string(),
                                new_string: "Hello, Universe!".to_string(),
                                replace_all: false,
                                line_hash: None,
                                insert_after_hash: None,
                            },
                            EditOperation {
                                old_string: "test file".to_string(),
                                new_string: "example document".to_string(),
                                replace_all: false,
                                line_hash: None,
                                insert_after_hash: None,
                            },
                        ],
                    }],
                },
                None,
            )
            .await;
        assert!(edit_result.is_success());

        // 6. Read final result to verify all edits
        let final_read = read_tool
            .execute(
                ReadToolParams {
                    files: vec![ReadFileSpec {
                        path: file_path.to_string_lossy().to_string(),
                        offset: None,
                        limit: None,
                        outline: false,
                    }],
                },
                None,
            )
            .await;
        assert!(final_read.is_success());
        if let crate::tools::types::ToolResult::Success { output, .. } = final_read {
            assert!(output.contains("Hello, Universe!"));
            assert!(output.contains("example document"));
        }
    }

    /// Test 2: Edit validation - files must be read before editing
    #[tokio::test]
    // Отдельно проверяем отказ до чтения и успех после чтения.
    async fn test_edit_requires_read_first() {
        let temp_dir = tempdir().unwrap();
        let temp_path = temp_dir.path();

        let fs_log = Arc::new(FsOperationLog::new());
        let write_tool = WriteTool::new(fs_log.clone());
        let read_tool = ReadTool::new(fs_log.clone());
        let edit_tool = EditTool::new(fs_log.clone());

        let file1_path = temp_path.join("file1.txt");
        let file2_path = temp_path.join("file2.txt");

        // Write both files
        let _ = write_tool
            .execute(
                WriteToolParams {
                    files: vec![WriteFileSpec {
                        path: file1_path.to_string_lossy().to_string(),
                        content: "Content of file 1".to_string(),
                    }],
                },
                None,
            )
            .await;

        let _ = write_tool
            .execute(
                WriteToolParams {
                    files: vec![WriteFileSpec {
                        path: file2_path.to_string_lossy().to_string(),
                        content: "Content of file 2".to_string(),
                    }],
                },
                None,
            )
            .await;

        // Try to edit file1 without reading it first - should fail
        let edit_result = edit_tool
            .execute(
                EditToolParams {
                    files: vec![FileEdit {
                        path: file1_path.to_string_lossy().to_string(),
                        edits: vec![EditOperation {
                            old_string: "Content".to_string(),
                            new_string: "Modified content".to_string(),
                            replace_all: false,
                            line_hash: None,
                            insert_after_hash: None,
                        }],
                    }],
                },
                None,
            )
            .await;
        assert!(edit_result.is_error());

        // Now read file1 and try editing again - should succeed
        let _ = read_tool
            .execute(
                ReadToolParams {
                    files: vec![ReadFileSpec {
                        path: file1_path.to_string_lossy().to_string(),
                        offset: None,
                        limit: None,
                        outline: false,
                    }],
                },
                None,
            )
            .await;

        let edit_result = edit_tool
            .execute(
                EditToolParams {
                    files: vec![FileEdit {
                        path: file1_path.to_string_lossy().to_string(),
                        edits: vec![EditOperation {
                            old_string: "Content".to_string(),
                            new_string: "Modified content".to_string(),
                            replace_all: false,
                            line_hash: None,
                            insert_after_hash: None,
                        }],
                    }],
                },
                None,
            )
            .await;
        assert!(edit_result.is_success());
    }

    /// Test 3: Complex multi-file operations with find tool
    #[tokio::test]
    // Сценарий с несколькими форматами данных и совместной историей.
    async fn test_complex_multi_file_operations() {
        let temp_dir = tempdir().unwrap();
        let temp_path = temp_dir.path();

        let fs_log = Arc::new(FsOperationLog::new());
        let find_tool = FindTool::new();
        let write_tool = WriteTool::new(fs_log.clone());
        let read_tool = ReadTool::new(fs_log.clone());
        let edit_tool = EditTool::new(fs_log.clone());

        // Кортежи задают имена и содержимое тестовых файлов.
        let files = vec![
            ("config.json", r#"{"name": "test", "version": "1.0"}"#),
            ("readme.txt", "This is a readme file\nWith multiple lines"),
            ("script.py", "print('Hello, Python!')\nprint('Second line')"),
            ("data.json", r#"{"items": [1, 2, 3], "active": true}"#),
        ];

        // Write all files
        for (filename, content) in &files {
            let file_path = temp_path.join(filename);
            let write_result = write_tool
                .execute(
                    WriteToolParams {
                        files: vec![WriteFileSpec {
                            path: file_path.to_string_lossy().to_string(),
                            content: content.to_string(),
                        }],
                    },
                    None,
                )
                .await;
            assert!(write_result.is_success());
        }

        // Use find to search for content in files
        let find_result = find_tool
            .execute(
                FindToolParams {
                    pattern: "name".to_string(),
                    path: Some(temp_path.to_string_lossy().to_string()),
                    include_extensions: Some("json".to_string()),
                    exclude_patterns: None,
                    max_results: 100,
                    case_sensitive: false,
                    find_type: crate::tools::fs::find::structs::FindType::Content,
                    show_line_numbers: false,
                    context_lines: None,
                    whole_word: false,
                },
                None,
            )
            .await;
        assert!(find_result.is_success());

        // Read and edit the config.json file
        let config_path = temp_path.join("config.json");
        let read_result = read_tool
            .execute(
                ReadToolParams {
                    files: vec![ReadFileSpec {
                        path: config_path.to_string_lossy().to_string(),
                        offset: None,
                        limit: None,
                        outline: false,
                    }],
                },
                None,
            )
            .await;
        assert!(read_result.is_success());

        // Edit the version in config.json
        let edit_result = edit_tool
            .execute(
                EditToolParams {
                    files: vec![FileEdit {
                        path: config_path.to_string_lossy().to_string(),
                        edits: vec![EditOperation {
                            old_string: r#""version": "1.0""#.to_string(),
                            new_string: r#""version": "2.0""#.to_string(),
                            replace_all: false,
                            line_hash: None,
                            insert_after_hash: None,
                        }],
                    }],
                },
                None,
            )
            .await;
        assert!(edit_result.is_success());

        // Read and modify the Python script
        let script_path = temp_path.join("script.py");
        let read_result = read_tool
            .execute(
                ReadToolParams {
                    files: vec![ReadFileSpec {
                        path: script_path.to_string_lossy().to_string(),
                        offset: None,
                        limit: None,
                        outline: false,
                    }],
                },
                None,
            )
            .await;
        assert!(read_result.is_success());

        let edit_result = edit_tool
            .execute(
                EditToolParams {
                    files: vec![FileEdit {
                        path: script_path.to_string_lossy().to_string(),
                        edits: vec![EditOperation {
                            old_string: "Hello, Python!".to_string(),
                            new_string: "Hello, World from Python!".to_string(),
                            replace_all: false,
                            line_hash: None,
                            insert_after_hash: None,
                        }],
                    }],
                },
                None,
            )
            .await;
        assert!(edit_result.is_success());

        // Verify final state by reading modified files
        let final_config_read = read_tool
            .execute(
                ReadToolParams {
                    files: vec![ReadFileSpec {
                        path: config_path.to_string_lossy().to_string(),
                        offset: None,
                        limit: None,
                        outline: false,
                    }],
                },
                None,
            )
            .await;
        assert!(final_config_read.is_success());
        if let crate::tools::types::ToolResult::Success { output, .. } = final_config_read {
            assert!(output.contains(r#""version": "2.0""#));
        }

        let final_script_read = read_tool
            .execute(
                ReadToolParams {
                    files: vec![ReadFileSpec {
                        path: script_path.to_string_lossy().to_string(),
                        offset: None,
                        limit: None,
                        outline: false,
                    }],
                },
                None,
            )
            .await;
        assert!(final_script_read.is_success());
        if let crate::tools::types::ToolResult::Success { output, .. } = final_script_read {
            assert!(output.contains("Hello, World from Python!"));
        }

        // Проверяем взаимодействие через общий журнал, а не только вывод.
        // Verify operation log tracked everything
        let operations = fs_log.get_all_operations().await;
        assert!(operations.len() >= 8);

        let read_files = fs_log.get_read_files().await;
        assert!(read_files.contains(&config_path.to_string_lossy().to_string()));
        assert!(read_files.contains(&script_path.to_string_lossy().to_string()));
    }
}
