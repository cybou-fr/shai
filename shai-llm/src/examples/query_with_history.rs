//! # Урок 142. История диалога: как модель получает контекст
//!
//! Этот пример показывает два последовательных запроса.
//! Приложение хранит историю в Vec<ChatMessage> и повторно
//! передаёт её модели. Сам пример не создаёт постоянную сессию
//! на сервере или долгосрочную память. Смысл ссылки "that city"
//! возникает из переданных предыдущих сообщений.
//!
//! Как и в basic_query, Tokio выполняет async main,
//! from_env_mistral читает конфигурацию, expect паникует при
//! отсутствии ключа. client.provider().default_model() выбирает
//! модель напрямую у провайдера, минуя SHAI_MODEL фасада.
//!
//! conversation объявлен mut, потому что Vec будет дополняться.
//! Первое сообщение System задаёт желаемый стиль ответа.
//! Второе User содержит исходный вопрос. System — роль
//! сообщения протокола, не программная гарантия поведения модели.
//!
//! ## Первый ход
//!
//! model.clone() создаёт отдельную владеющую строку,
//! conversation.clone() копирует вектор и его элементы.
//! Это необходимо в текущей схеме, поскольку request
//! передаётся по значению, а оригинальная история нужна дальше.
//! Клонирование большого trace может занимать заметную память.
//! temperature и max_tokens устанавливаются явно,
//! остальные поля получают Default.
//!
//! client.chat().await возвращает полный ответ либо ошибку.
//! choices.first() безопасно заимствует первый вариант.
//! match &choice.message принимает только Assistant с Text.
//! conversation.push(choice.message.clone()) добавляет целое
//! сообщение, а не только видимый текст, поэтому копируются
//! и остальные поля исходного Assistant.
//! При пустом choices или нетекстовом ответе история не получает
//! Assistant, но следующий вопрос всё равно добавляется.
//! Это может сформировать два соседних User и неоднозначную ссылку.
//! Нормализация Mistral в LlmClient может вставить синтетическую
//! реплику, однако она не восстанавливает отсутствующий факт.
//!
//! ## Второй ход
//!
//! push добавляет новый User к накопленной истории.
//! Теперь model и conversation перемещаются в follow_up_request:
//! они больше не нужны в main, поэтому clone не требуется.
//! В отличие от первого хода, этот запрос владеет исходным Vec.
//! После await ответ разбирается тем же вложенным шаблоном.
//! Нет записи второго Assistant в историю, поскольку пример
//! завершается сразу после вывода.
//!
//! Стоимость и размер запросов зависят от всей повторно переданной
//! истории. При длительном диалоге необходимы управление контекстом,
//! сжатие старых сообщений и сохранение связей tool_call_id.
//! Здесь нет отдельного лимита входных токенов, проверки свежести
//! фактов или поиска актуальной статистики. Ответ модели на вопрос
//! о населении не подтверждается внешним источником.
//! Пример демонстрирует контекст, а не достоверность сведений.
//! Тестовый запуск и API-запросы не выполнялись.

// Query with conversation history example
use openai_dive::v1::resources::chat::{ChatCompletionParameters, ChatMessage, ChatMessageContent};
use shai_llm::{client::LlmClient, provider::LlmError};

#[tokio::main]
async fn main() -> Result<(), LlmError> {
    // Initialize Mistral client from environment variable (MISTRAL_API_KEY)
    let client =
        LlmClient::from_env_mistral().expect("MISTRAL_API_KEY environment variable not set");

    // Get the default model
    let model = client.provider().default_model().await?;
    println!("Using model: {}", model);

    // Start conversation with system message and initial user message
    // Локальная история, которую приложение будет передавать повторно.
    let mut conversation = vec![
        ChatMessage::System {
            content: ChatMessageContent::Text(
                "You are a helpful assistant that provides concise answers.".to_string(),
            ),
            name: None,
        },
        ChatMessage::User {
            content: ChatMessageContent::Text("What is the capital of France?".to_string()),
            name: None,
        },
    ];

    // First request
    let request = ChatCompletionParameters {
        // Сохраняем оригинал имени для второго запроса.
        model: model.clone(),
        // Копируем историю, поскольку первый запрос владеет сообщениями.
        messages: conversation.clone(),
        temperature: Some(0.7),
        max_tokens: Some(100),
        ..Default::default()
    };

    let response = client.chat(request).await?;

    // Add assistant's response to conversation history
    if let Some(choice) = response.choices.first() {
        println!("Q: What is the capital of France?");
        match &choice.message {
            ChatMessage::Assistant {
                content: Some(ChatMessageContent::Text(text)),
                ..
            } => {
                println!("A: {}", text);
                // Сохраняем полное сообщение Assistant, не только его текст.
                conversation.push(choice.message.clone());
            }
            _ => println!("No text response received"),
        }
    }

    // Follow-up question using conversation history
    // Новый вопрос интерпретируется вместе с предыдущим контекстом.
    conversation.push(ChatMessage::User {
        content: ChatMessageContent::Text("What is the population of that city?".to_string()),
        name: None,
    });

    let follow_up_request = ChatCompletionParameters {
        model,
        // Последнее использование Vec: перемещаем без clone.
        messages: conversation,
        temperature: Some(0.7),
        max_tokens: Some(100),
        ..Default::default()
    };

    let follow_up_response = client.chat(follow_up_request).await?;

    // Print follow-up response
    if let Some(choice) = follow_up_response.choices.first() {
        println!("\nQ: What is the population of that city?");
        match &choice.message {
            ChatMessage::Assistant {
                content: Some(ChatMessageContent::Text(text)),
                ..
            } => {
                println!("A: {}", text);
            }
            _ => println!("No text response received"),
        }
    }

    Ok(())
}
