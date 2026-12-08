//! # Урок 94. Тестирование CoderBrain и полного агентного цикла
//!
//! В отличие от tools/tests_llm.rs, часть этих тестов реально
//! запускает AgentCore с инструментами и проверяет изменения файлов.
//! Они зависят от настроенной модели, сети и поведения провайдера.
//! Запуск может расходовать токены и выполнять команды,
//! поэтому нужен контролируемый тестовый контур.
//!
//! create_coder_agent_with_goal получает клиента и модель,
//! создаёт Arc<TodoStorage> и Arc<FsOperationLog>, затем вручную
//! собирает Vec<Box<dyn AnyTool>>. Arc разделяет ресурсы между
//! инструментами, Box хранит разные конкретные типы за общим
//! trait object. Возвращаемый impl Agent — непрозрачный конкретный
//! тип, реализующий trait Agent, в отличие от dyn Agent.
//! Builder получает цель, инструменты и sudo. В контексте SHAI
//! sudo отключает обычные запросы разрешения агента, а не даёт
//! системные root-права. TempDir не является песочницей.
//!
//! test_coder_brain_creation проверяет имя модели, но требует
//! реального получения конфигурации/модели. Простой next_step
//! создаёт ThinkerContext с User-сообщением и пустым toolbox,
//! нулевой температурой, пределом истории и общей картой метаданных.
//! ToolBudgetRef задаёт нулевой счётчик без пределов.
//! После Result::unwrap вызывается собственный unwrap решения,
//! возвращающий сообщение. match проверяет Assistant с содержимым.
//! Это не проверка точного текста ответа или всех ветвей Brain.
//!
//! ## Реальные задачи
//!
//! Тест создания файла использует TempDir, меняет CWD всего
//! процесса и запускает агента с обработчиком StdoutEventManager.
//! assert проверяет успешность результата, наличие файла и
//! несколько подстрок. Сгенерированный Python-файл не запускается
//! в самом проверяющем коде, поэтому проверка текста не доказывает
//! его функциональную корректность.
//!
//! Многоходовый тест получает controller до перемещения agent
//! в tokio::spawn(async move ...). Это разделяет управление
//! и выполнение: controller.wait_turn ждёт завершения хода,
//! send_user_input передаёт следующую реплику.
//! JoinHandle сохраняется, но не ожидается, результаты нескольких
//! вызовов controller игнорируются. После второго хода нет
//! явной проверки зелёного вывода и завершения фонового агента.
//! Отбрасывание JoinHandle не гарантирует остановку задачи.
//!
//! Тест исправления ошибки создаёт Python-файл с делением на ноль
//! как учебную fixture, запускает агента и затем проверяет
//! изменение подстрок. Отсутствие "/ 0" и наличие len(numbers)
//! или count не являются полноценным числовым тестом результата.
//! Исполняемый тест мог бы проверить среднее на нескольких
//! входах и отдельно определить контракт пустого массива.
//!
//! ## Изоляция
//!
//! DIR_TEST_MUTEX сериализует сценарии, которые берут этот guard,
//! но CWD остаётся глобальным состоянием процесса.
//! В этих тестах исходный CWD не восстанавливается перед Drop
//! временного каталога. Это может влиять на следующие тесты.
//! Сгенерированный агентом код и команды не ограничены
//! TempDir технически только из-за установки CWD.
//! Сценарии с реальной моделью полезны как дополнительная
//! интеграционная проверка, но не заменяют детерминированные
//! mock-тесты и проверку разрешений.
//! Ни эти тесты, ни LLM-запросы в текущем проходе не запускались.

use super::coder::CoderBrain;
use crate::agent::brain::ToolBudgetRef;
use crate::agent::{Agent, Brain, StdoutEventManager, ThinkerContext};
use crate::tools::AnyTool;
use openai_dive::v1::resources::chat::{ChatMessage, ChatMessageContent};
use shai_llm::client::LlmClient;
use shai_llm::ToolCallMethod;
use std::sync::Arc;
use tempfile::TempDir;
use tokio::sync::RwLock;

use crate::runners::test_helpers::{get_llm, init_test_logging, DIR_TEST_MUTEX};

// Helper function to create a coder agent with full toolbox
// Фабрика тестового агента с реальными инструментами.
async fn create_coder_agent_with_goal(goal: &str) -> impl Agent {
    let (llm_client, model) = get_llm().await.expect("No LLM provider available");
    println!("using model: {:?}", model);

    // Create shared storage for todo tools
    let todo_storage = Arc::new(crate::tools::TodoStorage::new());

    // Create shared operation log for file system tools
    let fs_log = Arc::new(crate::tools::FsOperationLog::new());

    let bash = Box::new(crate::tools::BashTool::new());
    let edit = Box::new(crate::tools::EditTool::new(fs_log.clone()));
    let fetch = Box::new(crate::tools::FetchTool::new());
    let find = Box::new(crate::tools::FindTool::new());
    let ls = Box::new(crate::tools::LsTool::new());
    let read = Box::new(crate::tools::ReadTool::new(fs_log.clone()));
    let todoread = Box::new(crate::tools::TodoReadTool::new(todo_storage.clone()));
    let todowrite = Box::new(crate::tools::TodoWriteTool::new(todo_storage.clone()));
    let write = Box::new(crate::tools::WriteTool::new(fs_log.clone()));
    // Гетерогенный список через общий динамический интерфейс.
    let toolbox: Vec<Box<dyn AnyTool>> = vec![
        bash, edit, fetch, find, ls, read, todoread, todowrite, write,
    ];

    crate::agent::AgentBuilder::with_brain(Box::new(CoderBrain::new(llm_client, model)))
        .goal(goal)
        .tools(toolbox)
        // Разрешения агента ослаблены для сценария; системные права не меняются.
        .sudo()
        .build()
}

#[tokio::test]
async fn test_coder_brain_creation() {
    let (_llm_client, _model) = get_llm().await.expect("No LLM provider available");
    let llm_client = Arc::new(LlmClient::first_from_env().expect("No LLM provider available"));
    let model = llm_client.default_model().await.expect("default model");

    let brain = CoderBrain::new(llm_client, model.clone());

    assert_eq!(brain.model, model);
}

#[tokio::test]
async fn test_coder_brain_think_simple() {
    let (llm_client, model) = get_llm().await.expect("No LLM provider available");
    let mut brain = CoderBrain::new(llm_client, model);

    // Create test context with a simple message
    // Контролируемый вход одного шага Brain, без доступных инструментов.
    let context = ThinkerContext {
        trace: vec![ChatMessage::User {
            content: ChatMessageContent::Text("Say hello".to_string()),
            name: None,
        }],
        available_tools: vec![],
        method: ToolCallMethod::FunctionCall,
        max_trace_chars: 50000,
        temperature: 0.0,
        is_plan_mode: false,
        active_prompts: vec![],
        tool_call_metadata: Arc::new(RwLock::new(std::collections::HashMap::new())),
    };

    let result = brain
        .next_step(
            context,
            crate::agent::brain::ToolBudgetRef {
                count: 0,
                max_calls: None,
                soft_limit: None,
            },
        )
        .await;
    assert!(
        result.is_ok(),
        "Brain should successfully process simple message {:?}",
        result
    );
    // Первый unwrap для Result, второй — метод ThinkerDecision.
    let response = result.unwrap().unwrap();
    match response {
        ChatMessage::Assistant { content, .. } => {
            assert!(content.is_some(), "Assistant should provide content");
        }
        _ => panic!("Expected Assistant message"),
    }
}

// Integration tests with real coding tasks and temporary files

#[tokio::test]
async fn test_coder_integration_simple_file_creation() {
    init_test_logging();
    // Согласуем изменение общего CWD с другими участниками Mutex.
    let _guard = DIR_TEST_MUTEX.lock().await;
    // Create a temporary directory for this test
    let temp_dir = TempDir::new().expect("Failed to create temp directory");
    let temp_path = temp_dir.path();

    // Change to the temporary directory
    std::env::set_current_dir(temp_path).expect("Failed to change directory");

    // Create a coder agent with full toolbox and goal
    let agent = create_coder_agent_with_goal(
        "Create a Python file called 'hello.py' that prints 'Hello, World!' when executed. The file should contain a proper function and a main guard."
    ).await;

    println!(
        "🧪 Test: Creating hello.py in temp directory: {:?}",
        temp_path
    );

    // Run the agent with stdout event streaming
    let result = agent
        .with_event_handler(StdoutEventManager::new())
        .run()
        .await;

    // Verify the agent completed successfully
    assert!(result.is_ok(), "Coder agent should complete successfully");
    let agent_result = result.unwrap();
    assert!(agent_result.success, "Agent should report success");

    println!(
        "📝 Agent completed with {} messages",
        agent_result.trace.len()
    );

    // Verify the file was created
    let hello_py_path = temp_path.join("hello.py");
    assert!(
        hello_py_path.exists(),
        "hello.py should be created in temp directory"
    );

    // Read and verify the file content
    let content = std::fs::read_to_string(&hello_py_path).expect("Should be able to read hello.py");

    println!("📄 Created file content:\n{}", content);

    // Basic checks for expected content
    assert!(
        content.contains("Hello, World!"),
        "File should contain 'Hello, World!'"
    );
    assert!(
        content.contains("def ") || content.contains("print"),
        "File should contain function or print statement"
    );

    // Cleanup is automatic when TempDir is dropped
}

#[tokio::test]
async fn test_multi_turn_conversation() {
    init_test_logging();
    let _guard = DIR_TEST_MUTEX.lock().await;
    // Create a temporary directory for this test
    let temp_dir = TempDir::new().expect("Failed to create temp directory");
    let temp_path = temp_dir.path();
    std::env::set_current_dir(temp_path).expect("Failed to change directory");

    // Create a coder agent with full toolbox and goal
    let goal = "Create a Python file called 'hello.py' that prints 'Hello, World!' when executed.";
    let mut agent = create_coder_agent_with_goal(goal).await;

    // get a controller
    // Получаем канал управления до перемещения агента в задачу.
    let controller = agent.controller();

    ////////////// TURN 1
    // Run the agent with stdout event streaming
    println!("> {}", goal);
    // Задача владеет agent; JoinHandle далее не ожидается.
    let _result = tokio::spawn(async move {
        agent
            .with_event_handler(StdoutEventManager::new())
            .run()
            .await
    });
    // Результат ожидания игнорируется в текущем тесте.
    let _ = controller.wait_turn(None).await;

    // Verify the file was created
    let hello_py_path = temp_path.join("hello.py");
    assert!(
        hello_py_path.exists(),
        "hello.py should be created in temp directory"
    );

    // Read and verify the file content
    let content = std::fs::read_to_string(&hello_py_path).expect("Should be able to read hello.py");

    // Basic checks for expected content
    assert!(
        content.contains("Hello, World!"),
        "File should contain 'Hello, World!'"
    );
    assert!(
        content.contains("def ") || content.contains("print"),
        "File should contain function or print statement"
    );

    ////////////// TURN 2
    println!("> modify the file so that the text output in green");
    let _ = controller
        .send_user_input("I want the text to be output in green".to_string())
        .await;
    let _ = controller.wait_turn(None).await;
}

#[tokio::test]
async fn test_coder_integration_bug_fix_task() {
    init_test_logging();
    let _guard = DIR_TEST_MUTEX.lock().await;
    // Create a temporary directory for this test
    let temp_dir = TempDir::new().expect("Failed to create temp directory");
    let temp_path = temp_dir.path();

    // Change to the temporary directory
    std::env::set_current_dir(temp_path).expect("Failed to change directory");

    // Create a buggy Python file
    // Сырая строка содержит учебный Python-код; сама она его не исполняет.
    let buggy_code = r#"def calculate_average(numbers):
    total = 0
    for num in numbers:
        total += num
    return total / 0  # Bug: division by zero instead of len(numbers)

def main():
    data = [1, 2, 3, 4, 5]
    avg = calculate_average(data)
    print(f"Average: {avg}")

if __name__ == "__main__":
    main()
"#;

    let buggy_file_path = temp_path.join("calculator.py");
    std::fs::write(&buggy_file_path, buggy_code).expect("Failed to write buggy file");

    println!("🐛 Created buggy file: {:?}", buggy_file_path);

    // Create a coder agent with full toolbox and goal
    let agent = create_coder_agent_with_goal(
        "There's a bug in calculator.py. Please read the file, identify the bug, and fix it so the code calculates the average correctly."
    ).await;

    println!("🧪 Test: Fixing bug in calculator.py");

    // Run the agent with stdout event streaming
    let result = agent
        .with_event_handler(StdoutEventManager::new())
        .run()
        .await;

    // Verify the agent completed successfully
    assert!(result.is_ok(), "Coder agent should complete successfully");
    let agent_result = result.unwrap();
    assert!(agent_result.success, "Agent should report success");

    println!(
        "🔧 Agent completed bug fix with {} messages",
        agent_result.trace.len()
    );
    println!("{:#?}", agent_result.trace);

    // Verify the file still exists
    assert!(buggy_file_path.exists(), "calculator.py should still exist");

    // Read the fixed content
    // Проверяем текст файла, а не результат запуска программы.
    let fixed_content = std::fs::read_to_string(&buggy_file_path)
        .expect("Should be able to read fixed calculator.py");

    // Verify the bug was fixed
    assert!(
        !fixed_content.contains("/ 0"),
        "Division by zero should be fixed"
    );
    assert!(
        fixed_content.contains("len(numbers)") || fixed_content.contains("count"),
        "Should use proper length calculation"
    );
    assert!(
        fixed_content.contains("calculate_average"),
        "Function should still exist"
    );
    assert!(
        fixed_content.contains("def main"),
        "Main function should still exist"
    );

    // Cleanup is automatic when TempDir is dropped
}
