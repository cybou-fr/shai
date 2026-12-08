//! # Урок 107. Проверка генеративного ответа и тестовых свойств
//!
//! Тесты Gerund совмещают простую проверку текста промпта
//! и обращения к доступному LLM-провайдеру. get_test_llm_client
//! выбирает клиента, get_test_model_for_provider — идентификатор
//! модели. Это helpers из runners/mod.rs; их успешная работа
//! не гарантирует, что реальный API доступен.
//! #[tokio::test] предоставляет runtime для ожидания Future.
//!
//! В тестах простого и технического сообщения проверяется
//! Result::is_ok, затем unwrap извлекает ChatMessage.
//! match требует вариант Assistant. content.is_some()
//! проверяет наличие некоторого содержимого, а вложенный if let
//! проверяет формат только если содержимое — Text.
//! Непустое нетекстовое Some может миновать строковые assertions.
//!
//! Проверки !text.is_empty(), !text.contains(' ') и
//! text.chars().next().unwrap().is_uppercase() проверяют
//! часть ожидаемых свойств, не весь контракт промпта.
//! contains(' ') не замечает табуляцию и перевод строки.
//! is_uppercase работает с Unicode-символами, а не только ASCII.
//! Окончание -ing, отсутствие пунктуации и регистр остальных
//! букв в этих тестах не проверяются.
//! unwrap первого char следует после проверки непустоты.
//!
//! Тест различных активностей использует цикл по Vec<&str>.
//! Для каждой задачи снова выбирается клиент/модель и отправляется
//! запрос. Это несколько независимых обращений к провайдеру,
//! а не пакетный запрос. Возможны стоимость и нестабильность.
//! Тест пустого ввода проверяет ответ, но не его однословность;
//! длинный ввод проверяет непустой текст и отсутствие пробела.
//! Отдельный тест промпта проверяет наличие ключевых слов
//! uplifting и joy без обращения к LLM. Тесты выбора клиента
//! и модели проверяют известное имя провайдера и непустой
//! идентификатор, не успешность генерации у каждого провайдера.
//!
//! println! в отдельных сценариях выводит сообщение, результат
//! и Debug-представление клиента. Не следует считать Debug
//! автоматически безопасным для секретов без проверки его реализации.
//! Для строгих тестов полезны mock-ответы с пустым choices,
//! неверной ролью, пробельными строками и нарушениями формата.
//! Реальные LLM-тесты стоит отделять от локальных unit-тестов.
//! В этом учебном проходе они не запускались.

use super::gerund::gerund;
use super::prompt::gerund_prompt;
use openai_dive::v1::resources::chat::{ChatMessage, ChatMessageContent};

use crate::runners::test_helpers::{get_test_llm_client, get_test_model_for_provider};

#[tokio::test]
// Интеграционный запрос к выбранному провайдеру.
async fn test_gerund_with_simple_message() {
    let llm_client = get_test_llm_client();
    let model = get_test_model_for_provider(&llm_client).await;

    let message = "I am working on a new feature".to_string();
    let result = gerund(llm_client, model, message.clone()).await;

    assert!(
        result.is_ok(),
        "Gerund should successfully process simple message"
    );

    let response = result.unwrap();
    match response {
        ChatMessage::Assistant { content, .. } => {
            assert!(content.is_some(), "Assistant should provide content");
            // Проверки формата выполняются только для Text.
            if let Some(ChatMessageContent::Text(text)) = content {
                println!("🔤 Gerund for '{}': '{}'", message, text);
                assert!(!text.is_empty(), "Gerund response should not be empty");
                // Gerund should be a single word with first letter capitalized
                // Проверяем обычный пробел, не все Unicode whitespace.
                assert!(!text.contains(' '), "Gerund should be a single word");
                assert!(
                    text.chars().next().unwrap().is_uppercase(),
                    "Gerund should start with capital letter"
                );
            }
        }
        _ => panic!("Expected Assistant message"),
    }
}

#[tokio::test]
async fn test_gerund_with_coding_message() {
    let llm_client = get_test_llm_client();
    let model = get_test_model_for_provider(&llm_client).await;
    println!("{:?} {:?}", llm_client, model);

    let message = "Debugging the authentication system".to_string();
    let result = gerund(llm_client, model, message.clone()).await;
    println!("{:?}", result);

    assert!(
        result.is_ok(),
        "Gerund should successfully process coding message"
    );

    let response = result.unwrap();

    match response {
        ChatMessage::Assistant { content, .. } => {
            assert!(content.is_some(), "Assistant should provide content");
            if let Some(ChatMessageContent::Text(text)) = content {
                println!("🔤 Gerund for '{}': '{}'", message, text);
                assert!(!text.is_empty(), "Gerund response should not be empty");
                assert!(!text.contains(' '), "Gerund should be a single word");
                assert!(
                    text.chars().next().unwrap().is_uppercase(),
                    "Gerund should start with capital letter"
                );
            }
        }
        _ => panic!("Expected Assistant message"),
    }
}

#[tokio::test]
// Набор входов вызывает модель отдельно для каждой активности.
async fn test_gerund_with_different_activities() {
    let test_messages = vec![
        "Writing unit tests",
        "Refactoring legacy code",
        "Implementing new API endpoints",
        "Reviewing pull requests",
        "Optimizing database queries",
    ];

    for message in test_messages {
        let llm_client = get_test_llm_client();
        let model = get_test_model_for_provider(&llm_client).await;
        let result = gerund(llm_client, model, message.to_string()).await;

        assert!(result.is_ok(), "Gerund should process message: {}", message);

        let response = result.unwrap();
        match response {
            ChatMessage::Assistant { content, .. } => {
                assert!(
                    content.is_some(),
                    "Assistant should provide content for: {}",
                    message
                );
                if let Some(ChatMessageContent::Text(text)) = content {
                    println!("🔤 Gerund for '{}': '{}'", message, text);
                    assert!(
                        !text.is_empty(),
                        "Gerund response should not be empty for: {}",
                        message
                    );
                    assert!(
                        !text.contains(' '),
                        "Gerund should be a single word for: {}",
                        message
                    );
                    assert!(
                        text.chars().next().unwrap().is_uppercase(),
                        "Gerund should start with capital letter for: {}",
                        message
                    );
                }
            }
            _ => panic!("Expected Assistant message for: {}", message),
        }
    }
}

#[tokio::test]
// Проверка локального текста промпта без обращения к модели.
async fn test_gerund_prompt_generation() {
    // Test that the prompt generation works
    let prompt = gerund_prompt();

    assert!(!prompt.is_empty(), "Gerund prompt should not be empty");
    assert!(
        prompt.contains("uplifting"),
        "Prompt should emphasize uplifting words"
    );
    assert!(
        prompt.contains("joy"),
        "Prompt should emphasize joyful words"
    );
}

#[tokio::test]
// Проверяем обработку нулевой длины входа.
async fn test_gerund_with_empty_message() {
    let llm_client = get_test_llm_client();
    let model = get_test_model_for_provider(&llm_client).await;

    let message = "".to_string();
    let result = gerund(llm_client, model, message.clone()).await;

    // Even with empty message, should still return a valid response
    assert!(
        result.is_ok(),
        "Gerund should handle empty message gracefully"
    );

    let response = result.unwrap();
    match response {
        ChatMessage::Assistant { content, .. } => {
            assert!(
                content.is_some(),
                "Assistant should provide content even for empty message"
            );
            if let Some(ChatMessageContent::Text(text)) = content {
                println!("🔤 Gerund for empty message: '{}'", text);
            }
        }
        _ => panic!("Expected Assistant message"),
    }
}

#[tokio::test]
async fn test_gerund_with_long_message() {
    let llm_client = get_test_llm_client();
    let model = get_test_model_for_provider(&llm_client).await;

    let message = "I am working on a very complex feature that involves multiple microservices, database migrations, API changes, frontend updates, and comprehensive testing across all components to ensure backwards compatibility and performance optimization".to_string();
    let result = gerund(llm_client, model, message.clone()).await;

    assert!(result.is_ok(), "Gerund should handle long message");

    let response = result.unwrap();
    match response {
        ChatMessage::Assistant { content, .. } => {
            assert!(
                content.is_some(),
                "Assistant should provide content for long message"
            );
            if let Some(ChatMessageContent::Text(text)) = content {
                println!("🔤 Gerund for long message: '{}'", text);
                assert!(
                    !text.is_empty(),
                    "Gerund response should not be empty for long message"
                );
                assert!(
                    !text.contains(' '),
                    "Gerund should be a single word even for long input"
                );
            }
        }
        _ => panic!("Expected Assistant message"),
    }
}

#[test]
// Проверяем имя выбранного провайдера, не работоспособность API.
fn test_llm_client_selection() {
    // Test that our client selection method works
    let client = get_test_llm_client();
    let provider_name = client.provider_name();

    // Should be one of our supported providers
    assert!(
        [
            "openai",
            "anthropic",
            "openrouter",
            "openai_compatible",
            "ovhcloud",
            "mistral",
            "ollama"
        ]
        .contains(&provider_name),
        "Should select a valid provider, got: {}",
        provider_name
    );
}

#[tokio::test]
async fn test_model_selection_for_providers() {
    let client = get_test_llm_client();
    let model = get_test_model_for_provider(&client).await;

    // Should return a non-empty model name
    assert!(!model.is_empty(), "Should return a non-empty model name");
}
