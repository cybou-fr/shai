//! # Урок 132. Общая тестовая инфраструктура LLM-провайдеров
//!
//! Этот модуль повторно использует тестовые сценарии для семи
//! реализаций LlmProvider. Box<dyn LlmProvider> позволяет
//! передавать любой конкретный адаптер без generic-параметра.
//! В отличие от LlmClient, тесты вызывают provider.chat напрямую:
//! retry и нормализация reasoning верхнего фасада в таком пути
//! не проверяются. Некоторые сценарии требуют реальной сети,
//! ключей и доступных моделей; запуск может расходовать токены.
//!
//! ## Проверка function calling и типов JSON
//!
//! test_provider_function_calling_boolean_params выбирает
//! default_model, строит схему read_file с path: string,
//! необязательными integer и boolean show_line_numbers.
//! JSON true и строка "true" — разные типы данных.
//! serde не обязан автоматически приводить строку к bool.
//! required содержит только path, поэтому отсутствие
//! show_line_numbers разрешено самой схемой.
//! ToolChoice::Auto оставляет выбор модели; текст "MUST"
//! не является строгой гарантией вызова инструмента.
//!
//! После chat проверяется первый choice и Assistant с tool_calls.
//! Для вызова read_file arguments разбирается в serde_json::Value,
//! затем match различает Bool, String и прочие типы.
//! Локальный TestParams демонстрирует строгую десериализацию bool.
//! Неверный тип, отсутствующий параметр, ошибочный JSON и даже
//! ошибка API только печатаются, не вызывая assert или panic.
//! Это диагностический сценарий, а не строгий regression test.
//! Сам read_file не исполняется и файл не открывается.
//!
//! ## Базовые сценарии
//!
//! test_provider_basic_functionality проверяет непустое name.
//! models_endpoint утверждает object="list", но не требует
//! непустого каталога. У Anthropic это вообще локальный список,
//! не сетевой endpoint. chat_completion проверяет непустой
//! choices; если первый ответ Assistant Text, проверяет
//! непустой текст. Другие формы ответа только печатаются.
//! Точная фраза, запрошенная промптом, не проверяется.
//! Успешный HTTP/JSON-ответ не равен выполнению задачи.
//!
//! chat_stream получает Stream через provider.chat_stream,
//! while let Some(chunk_result) читает элементы до конца.
//! match выбирает Assistant или Untagged delta с Text.
//! Вертикальная черта | объединяет два шаблона.
//! push_str накапливает фрагменты в String, chunk_count
//! считает только непустые текстовые chunks.
//! Ограничение >50 применяется к этому счётчику, поэтому
//! не ограничивает поток пустых или иных событий и не задаёт
//! тайм-аут. Пустой успешный поток допустим тестом.
//! Ошибка элемента вызывает panic. Корректность итогового
//! текста, finish_reason, usage и streaming tool calls
//! не проверяется строго.
//!
//! ## Фабрика и генерация тестов
//!
//! create_provider_from_env сопоставляет имя провайдера
//! и вызывает его from_env. map преобразует конкретный тип
//! в Box<dyn LlmProvider> через явное приведение.
//! Это локальная фабрика тестов, не LlmClient::create_provider.
//!
//! macro_rules! register_providers_for_testing принимает
//! список ident. Повторение $(...)* генерирует пять функций
//! на каждого провайдера. paste::paste! склеивает части имени
//! в новый Rust-идентификатор вида test_openai_chat_stream.
//! stringify! превращает ident в строку на этапе компиляции.
//! #[tokio::test] создаёт асинхронный test harness.
//! Семь провайдеров дают 35 тестовых функций этим макросом.
//! Если from_env возвращает None, ветка else печатает Skipping,
//! но тест формально завершён без ошибки. Это не специальный
//! статус ignored и не доказательство успешного API-вызова.
//! Поэтому число passed в отчёте нельзя интерпретировать
//! как число реально протестированных провайдеров.
//!
//! ## Дополнительные интеграционные сценарии
//!
//! Anthropic hardcoded models проверяет непустой статический
//! каталог и наличие id с "claude"; реальная доступность
//! моделей из него не следует.
//! Anthropic tool call conversation и OpenAI multi-turn
//! создают заранее подготовленные сообщения Assistant/Tool.
//! tool_call_id связывает синтетические результаты с вызовами.
//! Схемы write_file/read_file объявлены модели, но нет
//! локального исполнительного слоя: сообщения о создании
//! и чтении файла — fixture, не реальные файловые операции.
//! После отправки проверяется отсутствие ошибки API;
//! содержимое и форма ответа в основном печатаются.
//! Нет строгой проверки того, что модель использовала
//! результаты предыдущих инструментов или сделала верный вывод.
//!
//! Для воспроизводимого тестирования полезны отдельные уровни:
//! unit-тесты преобразований, локальные mock HTTP/SSE,
//! contract tests схемы/типов, интеграция с реальным API
//! и независимые end-to-end тесты исполнения инструментов.
//! Логи тестов могут содержать запросы и ответы, поэтому
//! используйте синтетические данные и защищайте конфигурацию.
//! В текущем проходе тесты и обращения к LLM не выполнялись.

use crate::provider::{LlmError, LlmProvider};
use futures::StreamExt;
use openai_dive::v1::resources::{
    chat::{
        ChatCompletionFunction, ChatCompletionParametersBuilder, ChatCompletionResponseFormat,
        ChatCompletionTool, ChatCompletionToolChoice, ChatCompletionToolType, ChatMessage,
        ChatMessageContent, DeltaChatMessage, JsonSchemaBuilder,
    },
    model::ListModelResponse,
};
use serde_json::json;

/// Test function calling with boolean parameters to detect model-specific JSON issues
// Диагностический тест типов аргументов, без исполнения инструмента.
pub async fn test_provider_function_calling_boolean_params(provider: Box<dyn LlmProvider>) {
    let model_id = match provider.default_model().await {
        Ok(m) => m,
        Err(e) => {
            println!(
                "Skipping {} function calling test: cannot get default model: {:?}",
                provider.name(),
                e
            );
            return;
        }
    };

    println!("trying with model: {}", model_id.clone());
    let request = ChatCompletionParametersBuilder::default()
        .model(model_id.to_string())
        .messages(vec![
            ChatMessage::User {
                content: ChatMessageContent::Text("I need to read the file 'main.py' with line numbers shown. You MUST use the read_file function.".to_string()),
                name: None,
            }
        ])
        .tools(vec![ChatCompletionTool {
            r#type: ChatCompletionToolType::Function,
            function: ChatCompletionFunction {
                name: "read_file".to_string(),
                description: Some("Read a file from the filesystem".to_string()),
                parameters: json!({
                    "type": "object",
                    "properties": {
                        "path": {
                            "type": "string",
                            "description": "Path to the file to read"
                        },
                        "line_start": {
                            "type": "integer",
                            "description": "Starting line number (optional)"
                        },
                        "line_end": {
                            "type": "integer", 
                            "description": "Ending line number (optional)"
                        },
                        "show_line_numbers": {
                            "type": "boolean",
                            "description": "Whether to include line numbers in the output"
                        }
                    },
                    "required": ["path"]
                }),
            },
        }])
        .tool_choice(ChatCompletionToolChoice::Auto)
        .temperature(0.1f32)
        .max_completion_tokens(200u32)
        .build()
        .expect("Failed to build ChatCompletionParameters");

    // Прямой вызов провайдера обходит retry и нормализацию LlmClient.
    let result = provider.chat(request).await;

    match result {
        Ok(response) => {
            if let Some(choice) = response.choices.first() {
                if let ChatMessage::Assistant {
                    content,
                    tool_calls: Some(tool_calls),
                    ..
                } = &choice.message
                {
                    for tool_call in tool_calls {
                        if tool_call.function.name == "read_file" {
                            println!(
                                "🔍 {} function call arguments: {}",
                                provider.name(),
                                tool_call.function.arguments
                            );

                            // Try to parse the arguments to detect boolean type issues
                            match serde_json::from_str::<serde_json::Value>(
                                &tool_call.function.arguments,
                            ) {
                                Ok(args) => {
                                    if let Some(show_line_numbers) = args.get("show_line_numbers") {
                                        match show_line_numbers {
                                            serde_json::Value::Bool(b) => {
                                                println!(
                                                    "✓ {} correctly generated boolean: {}",
                                                    provider.name(),
                                                    b
                                                );
                                            }
                                            // JSON-строка не является булевым значением.
                                            serde_json::Value::String(s) => {
                                                println!("⚠️  {} generated string boolean: '{}' (this will cause deserialization errors!)", provider.name(), s);

                                                // Test if this would fail in ReadToolParams
                                                let test_params = json!({
                                                    "path": "main.py",
                                                    "show_line_numbers": s
                                                });

                                                // This simulates what happens in your Read tool
                                                #[derive(serde::Deserialize)]
                                                struct TestParams {
                                                    path: String,
                                                    show_line_numbers: bool,
                                                }

                                                match serde_json::from_value::<TestParams>(test_params) {
                                                    Ok(_) => println!("  → Surprisingly, deserialization worked anyway!"),
                                                    Err(e) => println!("  → Deserialization error: {}", e),
                                                }
                                            }
                                            _ => {
                                                println!("❓ {} generated unexpected type for boolean: {:?}", provider.name(), show_line_numbers);
                                            }
                                        }
                                    } else {
                                        println!(
                                            "ℹ️  {} didn't include show_line_numbers parameter",
                                            provider.name()
                                        );
                                    }
                                }
                                Err(e) => {
                                    println!(
                                        "❌ {} generated invalid JSON: {}",
                                        provider.name(),
                                        e
                                    );
                                }
                            }
                        }
                    }
                    println!("✓ {} function calling test completed", provider.name());
                } else {
                    println!("ℹ️ didn't make function calls (might not support it or gave direct response): {:?}", choice);
                }
            }
        }
        Err(e) => {
            println!("❌ {} function calling failed: {:?}", provider.name(), e);
        }
    }
}

/// Generic test functions that work with any LlmProvider
pub async fn test_provider_basic_functionality(provider: Box<dyn LlmProvider>) {
    // Test basic trait methods
    let name = provider.name();
    assert!(!name.is_empty(), "Provider name should not be empty");
    println!("✓ {} basic functionality test passed", name);
}

pub async fn test_provider_models_endpoint(provider: Box<dyn LlmProvider>) {
    let result = provider.models().await;

    match result {
        Ok(models_response) => {
            assert_eq!(models_response.object, "list");
            println!(
                "✓ {} models endpoint test passed with {} models",
                provider.name(),
                models_response.data.len()
            );
        }
        Err(e) => {
            panic!("{} models endpoint failed: {:?}", provider.name(), e);
        }
    }
}

pub async fn test_provider_chat_completion(provider: Box<dyn LlmProvider>) {
    let model_id = provider.default_model().await;
    let model_id = match model_id {
        Ok(m) => m,
        Err(e) => {
            panic!("Cannot test chat stream: models endpoint failed: {:?}", e);
        }
    };

    let request = ChatCompletionParametersBuilder::default()
        .model(model_id.to_string())
        .messages(vec![ChatMessage::User {
            content: ChatMessageContent::Text("Say 'test successful' exactly".to_string()),
            name: None,
        }])
        .temperature(0.1f32)
        .max_completion_tokens(10u32)
        .build()
        .expect("Failed to build ChatCompletionParameters");

    let result = provider.chat(request).await;

    match result {
        Ok(response) => {
            assert!(
                !response.choices.is_empty(),
                "Should have at least one choice"
            );
            match &response.choices[0].message {
                ChatMessage::Assistant {
                    content: Some(ChatMessageContent::Text(text)),
                    ..
                } => {
                    assert!(!text.is_empty(), "Should have content");
                    println!("✓ {} chat completion test passed", provider.name());
                }
                _ => {
                    println!(
                        "✓ {} chat completion test passed (non-text response)",
                        provider.name()
                    );
                }
            }
        }
        Err(e) => {
            panic!("{} chat completion failed: {:?}", provider.name(), e);
        }
    }
}

// Проверяем чтение потока через общий интерфейс.
pub async fn test_provider_chat_stream(provider: Box<dyn LlmProvider>) {
    let model_id = provider.default_model().await;
    let model_id = match model_id {
        Ok(m) => m,
        Err(e) => {
            panic!("Cannot test chat stream: models endpoint failed: {:?}", e);
        }
    };

    let request = ChatCompletionParametersBuilder::default()
        .model(model_id.to_string())
        .messages(vec![ChatMessage::User {
            content: ChatMessageContent::Text("Count from 1 to 3".to_string()),
            name: None,
        }])
        .temperature(0.1f32)
        .max_completion_tokens(20u32)
        .stream(true)
        .build()
        .expect("Failed to build ChatCompletionParameters");

    println!("request: {:?}", request);
    let stream_result = provider.chat_stream(request).await;

    match stream_result {
        Ok(mut stream) => {
            let mut chunk_count = 0;
            let mut total_content = String::new();

            // Каждый элемент потока может быть отдельным Result.
            while let Some(chunk_result) = stream.next().await {
                match chunk_result {
                    Ok(chunk) => {
                        if !chunk.choices.is_empty() {
                            match &chunk.choices[0].delta {
                                DeltaChatMessage::Assistant {
                                    content: Some(ChatMessageContent::Text(text)),
                                    ..
                                }
                                | DeltaChatMessage::Untagged {
                                    content: Some(ChatMessageContent::Text(text)),
                                    ..
                                } if !text.is_empty() => {
                                    total_content.push_str(text);
                                    chunk_count += 1;
                                }
                                _ => {
                                    // Other delta types or empty content
                                }
                            }
                        }

                        // Limit test to prevent infinite loops
                        // Ограничены текстовые chunks, а не все события и не время.
                        if chunk_count > 50 {
                            break;
                        }
                    }
                    Err(e) => {
                        panic!("{} chat stream chunk failed: {:?}", provider.name(), e);
                    }
                }
            }

            // Some providers might not send content chunks, so we'll be lenient
            println!(
                "✓ {} chat stream test passed ({} chunks, content: '{}')",
                provider.name(),
                chunk_count,
                total_content.trim()
            );
        }
        Err(e) => {
            panic!("{} chat stream failed: {:?}", provider.name(), e);
        }
    }
}

/// Provider creation function that uses provider from_env() methods directly
pub fn create_provider_from_env(provider_name: &str) -> Option<Box<dyn LlmProvider>> {
    match provider_name {
        "openai" => crate::providers::openai::OpenAIProvider::from_env()
            .map(|p| Box::new(p) as Box<dyn LlmProvider>),
        "anthropic" => crate::providers::anthropic::AnthropicProvider::from_env()
            .map(|p| Box::new(p) as Box<dyn LlmProvider>),
        "ollama" => crate::providers::ollama::OllamaProvider::from_env()
            .map(|p| Box::new(p) as Box<dyn LlmProvider>),
        "openrouter" => crate::providers::openrouter::OpenRouterProvider::from_env()
            .map(|p| Box::new(p) as Box<dyn LlmProvider>),
        "openai_compatible" => {
            crate::providers::openai_compatible::OpenAICompatibleProvider::from_env()
                .map(|p| Box::new(p) as Box<dyn LlmProvider>)
        }
        "ovhcloud" => crate::providers::ovhcloud::OvhCloudProvider::from_env()
            .map(|p| Box::new(p) as Box<dyn LlmProvider>),
        "mistral" => crate::providers::mistral::MistralProvider::from_env()
            .map(|p| Box::new(p) as Box<dyn LlmProvider>),
        _ => None,
    }
}

/// Macro to generate tests for all providers
// Генерируем однотипные функции тестов на этапе компиляции.
macro_rules! register_providers_for_testing {
    ($($provider_name:ident),*) => {
        paste::paste! {
            $(
                #[tokio::test]
                async fn [<test_ $provider_name _basic_functionality>]() {
                    if let Some(provider) = create_provider_from_env(stringify!($provider_name)) {
                        test_provider_basic_functionality(provider).await;
                    } else {
                        println!("Skipping {} basic functionality test: required environment variables not set", stringify!($provider_name));
                    }
                }

                #[tokio::test]
                async fn [<test_ $provider_name _models_endpoint>]() {
                    if let Some(provider) = create_provider_from_env(stringify!($provider_name)) {
                        test_provider_models_endpoint(provider).await;
                    } else {
                        println!("Skipping {} models endpoint test: required environment variables not set", stringify!($provider_name));
                    }
                }

                #[tokio::test]
                async fn [<test_ $provider_name _chat_completion>]() {
                    if let Some(provider) = create_provider_from_env(stringify!($provider_name)) {
                        test_provider_chat_completion(provider).await;
                    } else {
                        println!("Skipping {} chat completion test: required environment variables not set", stringify!($provider_name));
                    }
                }

                #[tokio::test]
                async fn [<test_ $provider_name _chat_stream>]() {
                    if let Some(provider) = create_provider_from_env(stringify!($provider_name)) {
                        test_provider_chat_stream(provider).await;
                    } else {
                        println!("Skipping {} chat stream test: required environment variables not set", stringify!($provider_name));
                    }
                }

                #[tokio::test]
                async fn [<test_ $provider_name _function_calling_boolean_params>]() {
                    if let Some(provider) = create_provider_from_env(stringify!($provider_name)) {
                        test_provider_function_calling_boolean_params(provider).await;
                    } else {
                        println!("Skipping {} function calling boolean test: required environment variables not set", stringify!($provider_name));
                    }
                }
            )*
        }
    };
}

// Register all providers for testing
// Семь адаптеров по пять сценариев: 35 функций.
register_providers_for_testing!(
    openai,
    anthropic,
    ollama,
    openrouter,
    openai_compatible,
    ovhcloud,
    mistral
);

/// Additional integration tests
#[cfg(test)]
mod integration_tests {
    use super::*;

    #[tokio::test]
    async fn test_anthropic_hardcoded_models() {
        // Anthropic should always work since it returns hardcoded models
        if let Some(provider) = create_provider_from_env("anthropic") {
            let result = provider.models().await;
            assert!(
                result.is_ok(),
                "Anthropic models should always work (hardcoded)"
            );

            let models = result.unwrap();
            assert!(
                !models.data.is_empty(),
                "Anthropic should have hardcoded models"
            );
            assert!(
                models.data.iter().any(|m| m.id.contains("claude")),
                "Should contain Claude models"
            );

            println!(
                "✓ Anthropic hardcoded models test passed with {} models",
                models.data.len()
            );
        } else {
            println!("Skipping Anthropic hardcoded models test: ANTHROPIC_API_KEY not set");
        }
    }

    #[tokio::test]
    // Проверяем приём синтетической истории tool_use/tool_result.
    async fn test_anthropic_tool_call_conversation() {
        if let Some(provider) = create_provider_from_env("anthropic") {
            let model_id = match provider.default_model().await {
                Ok(m) => m,
                Err(e) => {
                    println!("Skipping Anthropic tool call conversation test: cannot get default model: {:?}", e);
                    return;
                }
            };

            // Create a conversation with tool call and tool result
            let request = ChatCompletionParametersBuilder::default()
                .model(model_id.to_string())
                .messages(vec![
                    ChatMessage::User {
                        content: ChatMessageContent::Text("make me a hello world in main.py".to_string()),
                        name: None,
                    },
                    ChatMessage::Assistant {
                        content: None,
                        reasoning: None,
                        reasoning_content: None,
                        refusal: None,
                        name: None,
                        audio: None,
                        tool_calls: Some(vec![openai_dive::v1::resources::chat::ToolCall {
                            id: "toolu_018qHepKa8d4rbZ9qskd2vqw".to_string(),
                            r#type: "function".to_string(),
                            function: openai_dive::v1::resources::chat::Function {
                                name: "write_file".to_string(),
                                arguments: "{\"content\":\"print(\\\"Hello, World!\\\")\",\"path\":\"main.py\"}".to_string(),
                            }
                        }])
                    },
                    ChatMessage::Tool {
                        content: ChatMessageContent::Text("Successfully updated file 'main.py' with 22 bytes".to_string()),
                        tool_call_id: "toolu_018qHepKa8d4rbZ9qskd2vqw".to_string(),
                    },
                ])
                .tools(vec![openai_dive::v1::resources::chat::ChatCompletionTool {
                    r#type: openai_dive::v1::resources::chat::ChatCompletionToolType::Function,
                    function: openai_dive::v1::resources::chat::ChatCompletionFunction {
                        name: "write_file".to_string(),
                        description: Some("Write content to a file".to_string()),
                        parameters: json!({
                            "type": "object",
                            "properties": {
                                "path": {
                                    "type": "string",
                                    "description": "Path to the file to write"
                                },
                                "content": {
                                    "type": "string",
                                    "description": "Content to write to the file"
                                }
                            },
                            "required": ["path", "content"]
                        }),
                    },
                }])
                .temperature(0.1f32)
                .max_completion_tokens(100u32)
                .build()
                .expect("Failed to build ChatCompletionParameters");

            let result = provider.chat(request).await;

            match result {
                Ok(response) => {
                    println!("✓ Anthropic tool call conversation test passed");
                    if let Some(choice) = response.choices.first() {
                        match &choice.message {
                            ChatMessage::Assistant { content, .. } => {
                                println!("Response: {:?}", content);
                            }
                            _ => {
                                println!("Unexpected response type: {:?}", choice.message);
                            }
                        }
                    }
                }
                Err(e) => {
                    panic!("Anthropic tool call conversation failed: {:?}", e);
                }
            }
        } else {
            println!("Skipping Anthropic tool call conversation test: ANTHROPIC_API_KEY not set");
        }
    }

    #[tokio::test]
    // Файловые результаты в истории являются fixture, а не выполненными действиями.
    async fn test_openai_multi_turn_tool_conversation() {
        if let Some(provider) = create_provider_from_env("openai") {
            let model_id = match provider.default_model().await {
                Ok(m) => m,
                Err(e) => {
                    println!("Skipping OpenAI multi-turn tool conversation test: cannot get default model: {:?}", e);
                    return;
                }
            };

            // Create a multi-turn conversation with tool calls
            let request = ChatCompletionParametersBuilder::default()
                .model(model_id.to_string())
                .messages(vec![
                    ChatMessage::User {
                        content: ChatMessageContent::Text("Create a file called hello.py with a hello world function".to_string()),
                        name: None,
                    },
                    ChatMessage::Assistant {
                        content: Some(ChatMessageContent::Text("I'll create a hello.py file with a hello world function for you.".to_string())),
                        reasoning: None,
                        reasoning_content: None,
                        refusal: None,
                        name: None,
                        audio: None,
                        tool_calls: Some(vec![openai_dive::v1::resources::chat::ToolCall {
                            id: "call_1".to_string(),
                            r#type: "function".to_string(),
                            function: openai_dive::v1::resources::chat::Function {
                                name: "write_file".to_string(),
                                arguments: "{\"path\":\"hello.py\",\"content\":\"def hello_world():\\n    print(\\\"Hello, World!\\\")\\n\\nif __name__ == \\\"__main__\\\":\\n    hello_world()\"}".to_string(),
                            }
                        }])
                    },
                    ChatMessage::Tool {
                        content: ChatMessageContent::Text("File hello.py created successfully with 73 bytes".to_string()),
                        tool_call_id: "call_1".to_string(),
                    },
                    ChatMessage::User {
                        content: ChatMessageContent::Text("Now read the file to verify its contents".to_string()),
                        name: None,
                    },
                    ChatMessage::Assistant {
                        content: Some(ChatMessageContent::Text("I'll read the hello.py file to verify its contents.".to_string())),
                        reasoning: None,
                        reasoning_content: None,
                        refusal: None,
                        name: None,
                        audio: None,
                        tool_calls: Some(vec![openai_dive::v1::resources::chat::ToolCall {
                            id: "call_2".to_string(),
                            r#type: "function".to_string(),
                            function: openai_dive::v1::resources::chat::Function {
                                name: "read_file".to_string(),
                                arguments: "{\"path\":\"hello.py\"}".to_string(),
                            }
                        }])
                    },
                    ChatMessage::Tool {
                        content: ChatMessageContent::Text("def hello_world():\n    print(\"Hello, World!\")\n\nif __name__ == \"__main__\":\n    hello_world()".to_string()),
                        tool_call_id: "call_2".to_string(),
                    },
                ])
                .tools(vec![
                    openai_dive::v1::resources::chat::ChatCompletionTool {
                        r#type: openai_dive::v1::resources::chat::ChatCompletionToolType::Function,
                        function: openai_dive::v1::resources::chat::ChatCompletionFunction {
                            name: "write_file".to_string(),
                            description: Some("Write content to a file".to_string()),
                            parameters: json!({
                                "type": "object",
                                "properties": {
                                    "path": {
                                        "type": "string",
                                        "description": "Path to the file to write"
                                    },
                                    "content": {
                                        "type": "string",
                                        "description": "Content to write to the file"
                                    }
                                },
                                "required": ["path", "content"]
                            }),
                        },
                    },
                    openai_dive::v1::resources::chat::ChatCompletionTool {
                        r#type: openai_dive::v1::resources::chat::ChatCompletionToolType::Function,
                        function: openai_dive::v1::resources::chat::ChatCompletionFunction {
                            name: "read_file".to_string(),
                            description: Some("Read content from a file".to_string()),
                            parameters: json!({
                                "type": "object",
                                "properties": {
                                    "path": {
                                        "type": "string",
                                        "description": "Path to the file to read"
                                    }
                                },
                                "required": ["path"]
                            }),
                        },
                    }
                ])
                .temperature(0.1f32)
                .max_completion_tokens(200u32)
                .build()
                .expect("Failed to build ChatCompletionParameters");

            let result = provider.chat(request).await;

            match result {
                Ok(response) => {
                    println!("✓ OpenAI multi-turn tool conversation test passed");
                    if let Some(choice) = response.choices.first() {
                        match &choice.message {
                            ChatMessage::Assistant { content, .. } => {
                                println!("Final response: {:?}", content);
                            }
                            _ => {
                                println!("Unexpected response type: {:?}", choice.message);
                            }
                        }
                    }
                }
                Err(e) => {
                    panic!("OpenAI multi-turn tool conversation failed: {:?}", e);
                }
            }
        } else {
            println!("Skipping OpenAI multi-turn tool conversation test: OPENAI_API_KEY not set");
        }
    }
}
