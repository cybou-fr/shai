//! # Урок 105. Минимальный запрос к LLM: владение и роли сообщений
//!
//! gerund принимает LlmClient, String model и String message
//! по значению. В отличие от CliFixer и CoderBrain, в сигнатуре
//! нет Arc<LlmClient>: вызывающий передаёт объект во владение
//! функции. Result<ChatMessage, LlmError> описывает успешный
//! ответ или ошибку API, а не гарантированное одно слово.
//!
//! let message = if ... — выражение Rust, результат которого
//! становится новой переменной с тем же именем (shadowing).
//! is_empty проверяет нулевую длину, но не строку из пробелов.
//! Для пустого ввода используется поясняющий английский текст;
//! иначе исходный String перемещается без необходимости clone.
//!
//! vec! создаёт список из User-сообщения. ChatMessageContent::Text
//! содержит копию message; name: None означает отсутствие
//! дополнительного имени. push добавляет System-сообщение после User.
//! Как и у CliFixer, порядок отличается от CoderBrain; поддержка
//! такого расположения ролей зависит от провайдера.
//! Builder формирует запрос с моделью, сообщениями и temperature=0.1.
//! clone строки модели не обязателен, когда оригинал далее не нужен.
//! ? преобразует ошибки build и chat в LlmError через From/Into.
//!
//! llm.chat(request).await? ожидает результат провайдера.
//! choices[0] предполагает непустой список, иначе возможен panic.
//! Возвращается копия первого ChatMessage без проверки роли,
//! наличия Text, количества слов, окончания -ing или капитализации.
//! Ограничения из промпта сами по себе не валидируют ответ.
//! Для короткого статуса можно проверять формат локально
//! и использовать безопасный fallback при ошибке.
//!
//! Это дополнительный API-вызов: он имеет стоимость, задержку
//! и зависит от доступности модели. Исходный запрос пользователя
//! передаётся настроенному провайдеру; его содержимое может
//! быть чувствительным. Сама функция не изменяет файлы
//! и не выполняет инструменты. Код сохранён без изменений.

use openai_dive::v1::resources::chat::{
    ChatCompletionParametersBuilder, ChatMessage, ChatMessageContent,
};
use shai_llm::{client::LlmClient, provider::LlmError};

use super::prompt::gerund_prompt;

pub async fn gerund(
    llm: LlmClient,
    model: String,
    message: String,
) -> Result<ChatMessage, LlmError> {
    // Shadowing: формируем владеющий текст с fallback для пустого ввода.
    let message = if message.is_empty() {
        "the user has sent an empty message".to_string()
    } else {
        message
    };
    // Создаём историю из пользовательского запроса.
    let mut messages = vec![ChatMessage::User {
        content: ChatMessageContent::Text(message.clone()),
        name: None,
    }];
    // Добавляем правила формата после User-сообщения.
    messages.push(ChatMessage::System {
        content: ChatMessageContent::Text(gerund_prompt()),
        name: None,
    });

    // Builder собирает параметры простого запроса без инструментов.
    let request = ChatCompletionParametersBuilder::default()
        .model(model.clone())
        .messages(messages)
        .temperature(0.1f32)
        .build()?;

    // submit it to our big brain coder
    // Ожидаем ответ, сохраняя ошибку через ?.
    let response = llm.chat(request).await?;

    // Возвращаем сообщение без валидации формата и проверки пустого choices.
    Ok(response.choices[0].message.clone())
}
