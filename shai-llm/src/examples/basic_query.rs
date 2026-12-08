//! # Урок 141. Первый запрос к LLM: async main, параметры и ответ
//!
//! Этот пример показывает минимальный полный цикл: создать клиент,
//! выбрать модель, сформировать сообщение, отправить запрос
//! и вывести полученный текст. Для запуска используется Mistral,
//! а не локальная модель, если не изменить сам пример.
//!
//! use импортирует типы из openai_dive и shai_llm.
//! Пакет называется shai-llm, а имя Rust crate — shai_llm.
//! #[tokio::main] — процедурный атрибут, создающий асинхронный
//! runtime и выполняющий Future, возвращаемый async main.
//! async не означает автоматически отдельный поток:
//! .await позволяет приостановить Future до готовности результата.
//!
//! Result<(), LlmError> означает успех без полезного возвращаемого
//! значения (unit type ()) либо ошибку. LlmError — boxed trait object
//! ошибки с Send + Sync. main может вернуть Err вызывающей среде
//! через стандартный механизм завершения программы.
//! expect при None вызывает panic с указанным сообщением.
//! Здесь отсутствие MISTRAL_API_KEY приводит к panic, а не Err.
//! Создание объекта клиента ещё не подтверждает, что ключ верен.
//!
//! client.provider() заимствует dyn LlmProvider.
//! default_model().await? вызывает метод конкретного провайдера.
//! Этот путь не использует LlmClient::default_model, поэтому
//! override SHAI_MODEL на уровне фасада обходится.
//! У Mistral имя модели в текущей реализации задано в коде.
//! println! форматирует значение через Display, не меняя его.
//!
//! ## Формирование запроса
//!
//! ChatCompletionParameters создаётся структурным литералом.
//! model без двоеточия — сокращение model: model.
//! String перемещается в запрос, поэтому после перемещения
//! его нельзя использовать без предварительного clone.
//! messages — Vec из одного ChatMessage::User.
//! Enum ChatMessage определяет роль и связанные с ней поля.
//! ChatMessageContent::Text содержит владеющий String;
//! .to_string() копирует строковый литерал в этот тип.
//! name: None означает отсутствие дополнительного имени.
//! Some(0.7) устанавливает температуру, Some(100) — max_tokens.
//! Температура влияет на вариативность, а лимит относится к
//! генерации токенов, не к числу символов текста.
//! ..Default::default() заполняет остальные поля их defaults.
//! Это struct update syntax, а не вызов конструктора по сети.
//!
//! client.chat(request).await? передаёт параметры по значению,
//! использует retry и нормализацию ответа LlmClient.
//! Оператор ? возвращает ошибку из main при Err, иначе
//! извлекает ChatCompletionResponse.
//!
//! ## Разбор ответа
//!
//! choices.first() возвращает Option<&Choice>, безопаснее [0]
//! при пустом списке. match &choice.message заимствует enum.
//! Вложенный шаблон Assistant { content: Some(Text(text)), .. }
//! извлекает текст по ссылке, .. игнорирует другие поля.
//! Другие варианты выводят диагностическое сообщение.
//! Если choices пуст, внешняя ветка if let вообще не выполняется.
//! Пример всё равно возвращает Ok(()), поэтому успех программы
//! не доказывает наличие содержательного ответа.
//! Он не проверяет finish_reason, usage, refusal и истинность текста.
//! API-запрос может быть платным; ключ не нужно помещать в исходник.
//! В текущем учебном проходе запрос не отправлялся.

// Basic query example showing simple chat completion with Mistral
use openai_dive::v1::resources::chat::{ChatCompletionParameters, ChatMessage, ChatMessageContent};
use shai_llm::{client::LlmClient, provider::LlmError};

// Атрибут создаёт runtime для async main.
#[tokio::main]
async fn main() -> Result<(), LlmError> {
    // Initialize Mistral client from environment variable (MISTRAL_API_KEY)
    let client =
        LlmClient::from_env_mistral().expect("MISTRAL_API_KEY environment variable not set");

    // Get the default model
    // Прямой вызов провайдера, без override SHAI_MODEL фасада.
    let model = client.provider().default_model().await?;
    println!("Using model: {}", model);

    // Create a simple chat request
    // Собираем владеющие параметры запроса структурным литералом.
    let request = ChatCompletionParameters {
        model,
        messages: vec![ChatMessage::User {
            content: ChatMessageContent::Text("What is the capital of France?".to_string()),
            name: None,
        }],
        temperature: Some(0.7),
        max_tokens: Some(100),
        // Остальные поля заполняются значениями по умолчанию.
        ..Default::default()
    };

    // Send the request and get response
    // Перемещаем request, ожидаем ответ и распространяем Err через ?.
    let response = client.chat(request).await?;

    // Print the response
    // Безопасно заимствуем первый элемент; пустой список допустим.
    if let Some(choice) = response.choices.first() {
        match &choice.message {
            ChatMessage::Assistant {
                content: Some(ChatMessageContent::Text(text)),
                ..
            } => {
                println!("Response: {}", text);
            }
            _ => println!("No text response received"),
        }
    }

    Ok(())
}
