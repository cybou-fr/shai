//! # Урок 143. Streaming: чтение частичных ответов и вывод в терминал
//!
//! При обычном chat клиент ожидает полный ответ. Streaming позволяет
//! получать части результата раньше, пока модель ещё генерирует текст.
//! Это уменьшает время до первого отображённого фрагмента,
//! но не обязательно общее время генерации.
//! Один chunk не обязан соответствовать одному токену или слову.
//!
//! use futures::StreamExt подключает extension trait с методом next.
//! DeltaChatMessage представляет частичное изменение сообщения,
//! в отличие от полного ChatMessage. #[tokio::main] создаёт runtime,
//! а main возвращает Result<(), LlmError>.
//! Клиент и модель выбираются аналогично basic_query.
//! stream: Some(true) явно запрашивает потоковую форму;
//! конкретный адаптер также может устанавливать этот флаг.
//!
//! client.chat_stream(request).await? возвращает объект LlmStream.
//! Это результат открытия потока: он ещё не содержит весь ответ.
//! mut stream нужен, поскольку чтение продвигает состояние Stream.
//! full_response — String для накопления уже полученного текста.
//!
//! ## Цикл получения фрагментов
//!
//! while let Some(chunk_result) = stream.next().await
//! повторяется, пока Stream выдаёт очередной элемент.
//! None означает конец потока, а каждый Some содержит Result.
//! Внешний ? уже обработал ошибку открытия; внутренний match
//! обрабатывает ошибки отдельных фрагментов отдельно.
//! Ветка Ok проверяет first() в массиве choices.
//! DeltaChatMessage::Assistant и Untagged — альтернативные
//! формы частичного сообщения. Символ | объединяет шаблоны
//! с одинаковой привязкой text; if !text.is_empty() — match guard.
//! Другие виды delta не обрабатываются.
//!
//! print! выводит текст без автоматического перевода строки,
//! push_str накапливает его в full_response.
//! use std::io::{self, Write} импортирует модуль io и trait Write.
//! stdout().flush() принудительно отправляет накопленный вывод,
//! чтобы он не задерживался в буфере терминала.
//! unwrap вызывает panic, если flush завершится ошибкой.
//! Поскольку std::io синхронный, очень медленный вывод может
//! задерживать асинхронное чтение. В простом CLI это допустимый
//! учебный компромисс, не универсальная архитектура сервера.
//!
//! ## Завершение и ограничения
//!
//! При Err(e) eprintln! пишет диагностику в stderr, break
//! прерывает цикл. Но main затем возвращает Ok(()):
//! частичный или оборванный ответ не сигнализируется как Err.
//! Код не проверяет finish_reason и usage и не отличает
//! корректный конец генерации от некоторых преждевременных EOF.
//! Обрабатывается только первая альтернатива ответа.
//! Потоковые tool calls и reasoning не собираются.
//! Накопление full_response не имеет собственного лимита памяти.
//!
//! println! в конце называет len() числом characters, хотя
//! String::len() возвращает количество байтов UTF-8.
//! Для числа Unicode scalar values нужен chars().count();
//! число видимых графем и токенов вычисляется другими способами.
//! Например "é" — два байта и один char.
//! Этот пример демонстрирует потребление Stream, не полный
//! production-протокол отмены, восстановления или учёта токенов.
//! В данном проходе он не запускался.

// Streaming query example showing real-time response chunks
use futures::StreamExt;
use openai_dive::v1::resources::chat::DeltaChatMessage;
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

    // Create a streaming chat request
    let request = ChatCompletionParameters {
        model,
        messages: vec![ChatMessage::User {
            content: ChatMessageContent::Text(
                "Write a short story about a robot learning to paint.".to_string(),
            ),
            name: None,
        }],
        temperature: Some(0.8),
        max_tokens: Some(300),
        stream: Some(true),
        ..Default::default()
    };

    // Send the streaming request
    // Открываем поток; ошибки его элементов обрабатываются отдельно.
    let mut stream = client.chat_stream(request).await?;

    println!("Streaming response:");
    println!("==================");

    let mut full_response = String::new();

    // Process each chunk as it arrives
    // None завершает чтение, Some содержит очередной Result.
    while let Some(chunk_result) = stream.next().await {
        match chunk_result {
            Ok(chunk) => {
                // Extract content from the first choice if available
                if let Some(choice) = chunk.choices.first() {
                    match &choice.delta {
                        DeltaChatMessage::Assistant {
                            content: Some(ChatMessageContent::Text(text)),
                            ..
                        }
                        // Два варианта delta с одинаковой привязкой текста.
                        | DeltaChatMessage::Untagged {
                            content: Some(ChatMessageContent::Text(text)),
                            ..
                        } if !text.is_empty() => {
                            print!("{}", text);
                            // Дописываем фрагмент без искусственного разделителя.
                            full_response.push_str(text);
                            // Flush stdout to show text immediately
                            use std::io::{self, Write};
                            // Выводим буфер немедленно; ошибка flush вызывает panic.
                            io::stdout().flush().unwrap();
                        }
                        _ => {
                            // Handle other delta types or empty content
                        }
                    }
                }
            }
            Err(e) => {
                // Частичный ответ не превращается в Err из main.
                eprintln!("\nError processing stream chunk: {:?}", e);
                break;
            }
        }
    }

    println!("\n\n==================");
    // Несмотря на надпись characters, len() считает байты UTF-8.
    println!("Full response length: {} characters", full_response.len());

    Ok(())
}
