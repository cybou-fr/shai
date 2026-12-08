//! # Урок 88. Tool calling: интеграционные тесты с реальной LLM
//!
//! Тесты этого модуля проверяют, выбирает ли доступная модель
//! ожидаемый инструмент. Они не вызывают Tool::execute и не проверяют
//! побочные эффекты инструмента. Это интеграция схемы инструмента
//! с API провайдера, а не полный цикл AgentCore.
//!
//! test_tool_with_llm принимает Arc<dyn AnyTool> и &str запроса.
//! Arc делит владение, dyn AnyTool даёт единый интерфейс разным типам.
//! Result<bool, Box<dyn Error>> отделяет успешность проверки (bool)
//! от ошибки настройки или обмена. ShaiConfig::get_llm().await
//! возвращает клиента и выбранную модель; map_err преобразует ошибку
//! в текст, а ? прерывает выполнение при Err.
//!
//! ## Сообщения и запрос
//!
//! ChatMessage — enum с вариантами System, User, Assistant и другими.
//! System задаёт требование использовать инструмент, User содержит
//! тестовую задачу. ChatMessageContent::Text владеет текстом.
//! name: None означает отсутствие дополнительного имени сообщения.
//! Builder последовательно задаёт модель, сообщения, список tools,
//! tool_choice и temperature. tool.to_openai() преобразует схему
//! AnyTool в описание для совместимого Chat API.
//!
//! Важно: ChatCompletionToolChoice::Auto разрешает модели самой
//! решать, делать ли tool call. Комментарий Force tool usage не
//! соответствует строгой гарантии выбора инструмента. Системный
//! текст настойчиво просит его использовать, но это не жёсткое
//! ограничение формата ответа. 0.1f32 — литерал float32 с явным
//! суффиксом типа. Низкая temperature не гарантирует детерминизм.
//! build возвращает Result, поскольку параметры могут быть неверны.
//!
//! debug! печатает схему, запрос и ответ при включённом уровне
//! логирования. Запросы LLM и журналы могут содержать конфиденциальный
//! текст; реальные интеграционные тесты следует запускать на
//! безопасных синтетических данных и контролировать настройки провайдера.
//! unwrap при сериализации может превратить ошибку диагностики в panic.
//!
//! ## Проверка ответа
//!
//! llm_client.chat(request).await отправляет запрос провайдеру.
//! Ошибка классифицируется поиском подстрок в lowercase тексте;
//! это эвристика, а не типизированная категория ошибки.
//! response.choices.first() заимствует первый вариант ответа.
//! Вложенные if let извлекают Assistant и Option<Vec<...>> tool_calls.
//! iter().any проверяет, встречается ли имя ожидаемого инструмента.
//! Ни JSON-аргументы, ни число вызовов, ни пригодность параметров
//! не проверяются. При отсутствии ожидаемого имени возвращается false.
//! Даже запрос теста на запись файла или запуск команды не приводит
//! здесь к исполнению: исследуется исключительно ответ модели.
//!
//! ## Макрос тестирования и ограничения
//!
//! macro_rules! llm_test_with_fallback принимает два выражения:
//! Future и сообщение ошибки. В шаблоне $test_fn.await ожидает
//! переданную операцию в async-тесте. Ok(success) вызывает assert!,
//! Err разбирается по тексту. Некоторые ошибки доступности печатают
//! сообщение и делают return, поэтому тест может завершиться успешно
//! без проверки модели. Это не явный статус ignored/skipped
//! тестового harness. Неожиданная ошибка вызывает panic.
//!
//! Отдельные тесты создают Bash, Ls, Fetch, Find, Todo, Write, Read
//! и Edit. test_multiedit_tool_with_llm тоже использует EditTool,
//! но с запросом нескольких замен. Тип Arc<dyn AnyTool> приводит
//! конкретный Arc к общему trait object.
//! Тесты зависят от провайдера, модели, сети и конфигурации;
//! запуск может потребовать учётные данные и расходовать токены.
//! Для воспроизводимого тестирования полезны mock-ответы,
//! проверка схемы и параметров, отдельные тесты исполнения и
//! явное различение пропущенных, успешных и неуспешных сценариев.
//! В данном проходе реальные запросы LLM и тесты не выполнялись.

#[cfg(test)]
mod llm_integration_tests {
    use crate::config::config::ShaiConfig;
    use crate::runners::test_helpers::init_test_logging;
    use crate::tools::{
        AnyTool, BashTool, EditTool, FetchTool, FindTool, FsOperationLog, LsTool, ReadTool,
        TodoReadTool, TodoStorage, TodoWriteTool, WriteTool,
    };
    use openai_dive::v1::resources::chat::{
        ChatCompletionParametersBuilder, ChatCompletionToolChoice,
    };
    use openai_dive::v1::resources::chat::{ChatMessage, ChatMessageContent};
    use std::sync::Arc;
    use tracing::debug;

    /// Test a tool with the first available LLM provider
    // Проверяем выбор имени инструмента, не его исполнение.
    async fn test_tool_with_llm(
        tool: Arc<dyn AnyTool>,
        prompt: &str,
    ) -> Result<bool, Box<dyn std::error::Error>> {
        init_test_logging();

        // Получаем настроенный API-клиент и идентификатор модели.
        let (llm_client, model) = ShaiConfig::get_llm()
            .await
            .map_err(|e| format!("No LLM provider available: {}", e))?;

        println!(
            "Testing tool '{}' with model '{}' from provider '{}'",
            tool.name(),
            model,
            llm_client.provider_name()
        );

        // Create messages that should trigger tool usage
        // Два сообщения с разными ролями в контексте запроса.
        let messages = vec![
            ChatMessage::System {
                content: ChatMessageContent::Text(
                    format!("You are a helpful assistant. You must absolutely use the {} tool to respond to the user's request. Do not explain or apologize, just use the tool.", tool.name())
                ),
                name: None,
            },
            ChatMessage::User {
                content: ChatMessageContent::Text(prompt.to_string()),
                name: None,
            }
        ];

        // Create chat completion request that forces tool usage
        // Builder накапливает параметры, затем build валидирует их.
        let request = ChatCompletionParametersBuilder::default()
            .model(model)
            .messages(messages)
            .tools(vec![tool.to_openai()])
            // Auto разрешает выбор, но не гарантирует tool call.
            .tool_choice(ChatCompletionToolChoice::Auto) // Force tool usage
            .temperature(0.1f32)
            .build()
            .map_err(|e| format!("Failed to build request: {}", e))?;

        // Debug the request being sent
        debug!(target: "misc", "Tool schema: {}", serde_json::to_string_pretty(&tool.to_openai()).unwrap());
        debug!(target: "misc", "Chat request: {}", serde_json::to_string_pretty(&request).unwrap());

        // Make the request
        // Реальное обращение к настроенному провайдеру модели.
        let response = llm_client.chat(request).await.map_err(|e| {
            let error_str = e.to_string().to_lowercase();
            if error_str.contains("connection")
                || error_str.contains("refused")
                || error_str.contains("error sending request")
                || error_str.contains("tcp connect error")
            {
                format!("LLM service not available: {}", e)
            } else {
                format!("LLM request failed: {}", e)
            }
        })?;

        // Debug the response received
        debug!(target: "misc", "Chat response: {}", serde_json::to_string_pretty(&response).unwrap());

        // Check if tool was called
        // Проверяем первый вариант, не все альтернативы ответа.
        if let Some(choice) = response.choices.first() {
            debug!(target: "misc", "Response choice message: {:?}", choice.message);
            if let ChatMessage::Assistant { tool_calls, .. } = &choice.message {
                if let Some(calls) = tool_calls {
                    debug!(target: "misc", "Tool calls found: {}", calls.len());
                    for call in calls {
                        debug!(target: "misc", "Tool call: {} -> {}", call.function.name, &tool.name());
                    }
                    // Проверяем только имя, не аргументы или результат выполнения.
                    let tool_was_called =
                        calls.iter().any(|call| call.function.name == tool.name());
                    if tool_was_called {
                        println!(
                            "✅ Tool '{}' PASSED with provider '{}'",
                            tool.name(),
                            llm_client.provider_name()
                        );
                    } else {
                        println!("❌ Tool '{}' FAILED - tool not called", tool.name());
                    }
                    return Ok(tool_was_called);
                } else {
                    debug!(target: "misc", "Tool calls is None");
                }
            } else {
                debug!(target: "misc", "Message is not Assistant type");
            }
        } else {
            debug!(target: "misc", "No choices in response");
        }

        println!(
            "❌ Tool '{}' FAILED - no tool calls in response",
            tool.name()
        );
        Ok(false)
    }

    /// Helper macro to run LLM test with graceful fallback for connection issues
    // Декларативный макрос повторяет обработку результата во всех тестах.
    macro_rules! llm_test_with_fallback {
        ($test_fn:expr, $error_msg:expr) => {
            match $test_fn.await {
                Ok(success) => assert!(success, $error_msg),
                Err(e) => {
                    let error_str = e.to_string().to_lowercase();
                    if error_str.contains("not available")
                        || error_str.contains("no llm provider")
                        || error_str.contains("connection")
                        || error_str.contains("refused")
                    {
                        println!("⚠️  Skipping LLM test - {}", e);
                        // Обычный return не регистрирует отдельный статус skipped.
                        return; // Skip test if LLM service not available
                    } else {
                        panic!("LLM test failed with unexpected error: {}", e);
                    }
                }
            }
        };
    }

    #[tokio::test]
    async fn test_bash_tool_with_llm() {
        let tool: Arc<dyn AnyTool> = Arc::new(BashTool::new());
        llm_test_with_fallback!(
            test_tool_with_llm(tool, "Run the command 'echo hello world' using bash"),
            "BashTool should be called by LLM"
        );
    }

    #[tokio::test]
    async fn test_ls_tool_with_llm() {
        let tool: Arc<dyn AnyTool> = Arc::new(LsTool::new());
        llm_test_with_fallback!(
            test_tool_with_llm(tool, "List the files in the current directory"),
            "LsTool should be called by LLM"
        );
    }

    #[tokio::test]
    async fn test_fetch_tool_with_llm() {
        let tool: Arc<dyn AnyTool> = Arc::new(FetchTool::new());
        llm_test_with_fallback!(
            test_tool_with_llm(
                tool,
                "Fetch the content from https://httpbin.org/json and show me the response"
            ),
            "FetchTool should be called by LLM"
        );
    }

    #[tokio::test]
    async fn test_find_tool_with_llm() {
        let tool: Arc<dyn AnyTool> = Arc::new(FindTool::new());
        llm_test_with_fallback!(
            test_tool_with_llm(
                tool,
                "Search for files containing 'test' in the current directory"
            ),
            "FindTool should be called by LLM"
        );
    }

    #[tokio::test]
    async fn test_todo_read_tool_with_llm() {
        let tool: Arc<dyn AnyTool> = Arc::new(TodoReadTool::new(Arc::new(TodoStorage::new())));
        llm_test_with_fallback!(
            test_tool_with_llm(tool, "Show me the current todo list"),
            "TodoReadTool should be called by LLM"
        );
    }

    #[tokio::test]
    async fn test_todo_write_tool_with_llm() {
        let tool: Arc<dyn AnyTool> = Arc::new(TodoWriteTool::new(Arc::new(TodoStorage::new())));
        llm_test_with_fallback!(
            test_tool_with_llm(tool, "Create a new todo item with the content 'Test LLM integration' and status 'pending'"),
            "TodoWriteTool should be called by LLM"
        );
    }

    #[tokio::test]
    async fn test_write_tool_with_llm() {
        let tool: Arc<dyn AnyTool> = Arc::new(WriteTool::new(Arc::new(FsOperationLog::new())));
        llm_test_with_fallback!(
            test_tool_with_llm(
                tool,
                "Write 'Hello LLM Test' to the file '/tmp/test_write.txt'"
            ),
            "WriteTool should be called by LLM"
        );
    }

    #[tokio::test]
    async fn test_read_tool_with_llm() {
        let tool: Arc<dyn AnyTool> = Arc::new(ReadTool::new(Arc::new(FsOperationLog::new())));
        llm_test_with_fallback!(
            test_tool_with_llm(tool, "Read the contents of the file 'Cargo.toml'"),
            "ReadTool should be called by LLM"
        );
    }

    #[tokio::test]
    async fn test_edit_tool_with_llm() {
        let tool: Arc<dyn AnyTool> = Arc::new(EditTool::new(Arc::new(FsOperationLog::new())));
        llm_test_with_fallback!(
            test_tool_with_llm(
                tool,
                "In the file 'Cargo.toml', replace 'name' with 'project_name'"
            ),
            "EditTool should be called by LLM"
        );
    }

    #[tokio::test]
    // Используется тот же EditTool, но запрос нескольких правок.
    async fn test_multiedit_tool_with_llm() {
        let tool: Arc<dyn AnyTool> = Arc::new(EditTool::new(Arc::new(FsOperationLog::new())));
        llm_test_with_fallback!(
            test_tool_with_llm(tool, "In the file 'Cargo.toml', replace 'name' with 'project_name' and 'v0.0.1' with 'v0.0.2'"),
            "EditTool should be called by LLM"
        );
    }
}
