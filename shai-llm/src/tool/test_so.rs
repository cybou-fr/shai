//! # Урок 139. Тестирование Structured Output и границы контракта
//!
//! Файл содержит условный модуль cfg(test). ReadParams и
//! WriteParams — простые тестовые DTO, которые derive JsonSchema
//! превращает в описание допустимых аргументов.
//! ReadTool и WriteTool реализуют только ToolDescription.
//! Они не открывают и не изменяют файлы.
//! create_test_tools возвращает Vec<Arc<dyn ToolDescription>>,
//! создавая две разнородные реализации за общим trait object.
//!
//! parameters_schema вызывает schema_for! для DTO, затем
//! serde_json::to_value. unwrap_or_default при ошибке
//! возвращает default Value (Null), а не типизированную ошибку.
//! Тестовый код таким образом может скрыть сбой генерации схемы.
//!
//! create_llm_client сначала проверяет заданную env_var,
//! затем выбирает конкретную фабрику через match.
//! Если переменной нет или имя не поддержано, получается None.
//! В частности, макрос ниже регистрирует OVHcloud, но match
//! не содержит ovhcloud, а env_var для него указан MISTRAL_API_KEY.
//! Поэтому эти два сценария фактически не создают OVH-клиент.
//! Ollama проверяется через OLLAMA_BASE_URL, хотя адаптер
//! может выбираться и одним OLLAMA_API_KEY.
//!
//! ## Два сценария
//!
//! test_no_tool_call просит текст без инструментов.
//! Запрос создаётся непосредственно builder.with_structured_output,
//! затем вызывается LlmClient::chat, а не chat_with_tools_so.
//! Поэтому тесты проверяют получение и разбор JSON,
//! но не production-преобразование в ChatMessage, генерацию ID,
//! передачу документации или fallback.
//! Проверяется непустой content и отсутствие tools либо пустой список.
//!
//! test_must_use_read_tool требует read_file.
//! После разбора AssistantResponse утверждается непустой content,
//! наличие списка инструментов и хотя бы одного имени read_file.
//! Путь example.txt и типы параметров не проверяются.
//! Файл не читается. Даже корректное имя не доказывает
//! соответствие аргументов схеме или успех исполнения.
//!
//! В обеих функциях assertions находятся внутри двух if let:
//! первый choice должен существовать, а сообщение — быть
//! Assistant с текстом. Если форма не совпадает, функция
//! может завершиться без проверки. unwrap запроса, ответа
//! и разбора JSON вызывает panic при ошибке, но пустой choices
//! не обрабатывается как явный провал.
//! Отсутствие конфигурации печатает Skipping и выполняет return;
//! test harness не отличает это от успешно выполненного теста.
//!
//! ## Макрос
//!
//! generate_structured_output_tests принимает список троек:
//! идентификатор провайдера, выражение модели и env_var.
//! macro_rules! повторяет шаблон для каждой записи,
//! paste::paste! формирует имена функций, stringify! —
//! текстовое имя провайдера. Два сценария для пяти записей
//! дают десять тестовых функций.
//! Идентификаторы моделей зафиксированы в исходнике, поэтому
//! доступность этих моделей не гарантирована.
//! Anthropic-адаптер не переносит response_format, хотя его
//! сценарии включены в этот набор. Это отдельное ограничение
//! совместимости, а не гарантированная ошибка каждого ответа.
//!
//! Полезно отдельно проверять JSON Schema локально, ошибки
//! пустого ответа, неизвестные инструменты, параметры неверного
//! типа и конвертацию tool calls. Реальные тесты провайдеров
//! требуют настройки и могут расходовать токены.
//! В текущем проходе тесты и API-запросы не выполнялись.

#[cfg(test)]
mod structured_output_integration_tests {
    use crate::tool::{AssistantResponse, StructuredOutputBuilder};
    use crate::{client::LlmClient, ToolDescription};
    use openai_dive::v1::resources::chat::ChatCompletionParametersBuilder;
    use openai_dive::v1::resources::chat::{ChatMessage, ChatMessageContent};
    use paste;
    use schemars::JsonSchema;
    use serde::{Deserialize, Serialize};
    use std::sync::Arc;
    use tokio;

    // Simple read tool parameters
    #[derive(Debug, Clone, Serialize, Deserialize, JsonSchema)]
    pub struct ReadParams {
        pub path: String,
    }

    // Simple write tool parameters
    #[derive(Debug, Clone, Serialize, Deserialize, JsonSchema)]
    pub struct WriteParams {
        pub path: String,
        pub content: String,
    }

    // Simple read tool
    pub struct ReadTool;

    impl ToolDescription for ReadTool {
        fn name(&self) -> String {
            "read_file".to_string()
        }

        fn description(&self) -> String {
            "Read a file from the filesystem".to_string()
        }

        fn parameters_schema(&self) -> serde_json::Value {
            use schemars::schema_for;
            let schema = schema_for!(ReadParams);
            serde_json::to_value(schema).unwrap_or_default()
        }
    }

    // Simple write tool
    pub struct WriteTool;

    impl ToolDescription for WriteTool {
        fn name(&self) -> String {
            "write_file".to_string()
        }

        fn description(&self) -> String {
            "Write content to a file".to_string()
        }

        fn parameters_schema(&self) -> serde_json::Value {
            use schemars::schema_for;
            let schema = schema_for!(WriteParams);
            serde_json::to_value(schema).unwrap_or_default()
        }
    }

    // Описания не содержат реализации чтения или записи.
    fn create_test_tools() -> Vec<Arc<dyn ToolDescription>> {
        vec![Arc::new(ReadTool), Arc::new(WriteTool)]
    }

    // Фабрика не содержит ветки ovhcloud, несмотря на регистрацию тестов.
    fn create_llm_client(provider: &str, env_var: &str) -> Option<LlmClient> {
        if std::env::var(env_var).is_err() {
            return None;
        }

        match provider {
            "openai" => LlmClient::from_env_openai(),
            "anthropic" => LlmClient::from_env_anthropic(),
            "mistral" => LlmClient::from_env_mistral(),
            "ollama" => LlmClient::from_env_ollama(),
            _ => None,
        }
    }

    async fn test_no_tool_call(provider: &str, model: &str, env_var: &str) {
        let client = match create_llm_client(provider, env_var) {
            Some(client) => client,
            None => {
                println!("⏭️  Skipping {}: {} not set", provider, env_var);
                return;
            }
        };

        let tools = create_test_tools();

        let request = ChatCompletionParametersBuilder::default()
            .model(model)
            .messages(vec![ChatMessage::User {
                content: ChatMessageContent::Text(
                    "Just say hello, don't use any tools.".to_string(),
                ),
                name: None,
            }])
            .with_structured_output(&tools)
            .temperature(0.1f32)
            .max_completion_tokens(200u32)
            .build()
            .unwrap();

        // Проверяем прямой chat, не production-конвертацию Structured Output.
        let response = client.chat(request).await.unwrap();

        // При пустом choices проверки ниже не выполняются.
        if let Some(choice) = response.choices.first() {
            if let ChatMessage::Assistant {
                content: Some(ChatMessageContent::Text(text)),
                ..
            } = &choice.message
            {
                let structured_response: AssistantResponse = serde_json::from_str(text).unwrap();

                assert!(!structured_response.content.is_empty());
                assert!(
                    structured_response.tools.is_none()
                        || structured_response.tools.as_ref().unwrap().is_empty()
                );

                println!("✅ {} no-tool test passed", provider);
            }
        }
    }

    async fn test_must_use_read_tool(provider: &str, model: &str, env_var: &str) {
        let client = match create_llm_client(provider, env_var) {
            Some(client) => client,
            None => {
                println!("⏭️  Skipping {}: {} not set", provider, env_var);
                return;
            }
        };

        let tools = create_test_tools();

        let request = ChatCompletionParametersBuilder::default()
            .model(model)
            .messages(vec![
                ChatMessage::User {
                    content: ChatMessageContent::Text(
                        "You MUST read the file 'example.txt' using the read_file tool. This is required.".to_string()
                    ),
                    name: None,
                }
            ])
            .with_structured_output(&tools)
            .temperature(0.1f32)
            .max_completion_tokens(500u32)
            .build()
            .unwrap();

        let response = client.chat(request).await.unwrap();

        if let Some(choice) = response.choices.first() {
            if let ChatMessage::Assistant {
                content: Some(ChatMessageContent::Text(text)),
                ..
            } = &choice.message
            {
                let structured_response: AssistantResponse = serde_json::from_str(text).unwrap();

                assert!(!structured_response.content.is_empty());
                assert!(
                    structured_response.tools.is_some(),
                    "Tools should be present"
                );

                let tools = structured_response.tools.unwrap();
                assert!(!tools.is_empty(), "At least one tool should be called");

                // Find the read_file tool call
                let read_tool_called = tools.iter().any(|tool| tool.tool_name == "read_file");
                assert!(read_tool_called, "read_file tool must be called");

                println!("✅ {} read-tool test passed", provider);
            }
        }
    }

    // Два сценария на каждую запись списка провайдеров.
    macro_rules! generate_structured_output_tests {
        ($($provider:ident: $model:expr, $env_var:expr);*) => {
            paste::paste! {
                $(
                    #[tokio::test]
                    async fn [<test_ $provider _no_tool_call>]() {
                        test_no_tool_call(stringify!($provider), $model, $env_var).await;
                    }

                    #[tokio::test]
                    async fn [<test_ $provider _must_use_read_tool>]() {
                        test_must_use_read_tool(stringify!($provider), $model, $env_var).await;
                    }
                )*
            }
        };
    }

    // Имена моделей — фиксированные тестовые данные текущего репозитория.
    generate_structured_output_tests! {
        openai: "gpt-4o-mini", "OPENAI_API_KEY";
        anthropic: "claude-3-5-sonnet-20241022", "ANTHROPIC_API_KEY";
        mistral: "mistral-large-latest", "MISTRAL_API_KEY";
        ovhcloud: "Mistral-Nemo-Instruct-2407", "MISTRAL_API_KEY";
        ollama: "smollm2:latest", "OLLAMA_BASE_URL"
    }
}
