//! # Урок 106. Prompt engineering для интерфейсной микрокопии
//!
//! GERUND_PROMPT — статическая сырая строка, которая описывает
//! желаемый ответ: одно англоязычное слово с окончанием -ing,
//! первой заглавной буквой и позитивной ассоциацией с задачей.
//! Здесь gerund используется как название интерфейсной надписи,
//! не как точное грамматическое определение всех форм на -ing.
//!
//! Инструкция совмещает функциональный формат (одно слово,
//! без пунктуации), тематическую связь с запросом, стиль и
//! категории нежелательных выражений. Это пример ограничения
//! пространства ответа естественным языком вместо большого
//! машиночитаемого JSON-контракта.
//!
//! static &str ссылается на текст, живущий всё время программы.
//! gerund_prompt возвращает владеющий String через to_string(),
//! поэтому его можно перенести в ChatMessageContent::Text.
//! Функция не подставляет переменные, не собирает окружение
//! и не обращается к модели самостоятельно.
//!
//! Важно отделять требования промпта от постусловий кода.
//! Промпт просит одно слово, но в gerund.rs нет локального
//! валидатора длины, окончания или нежелательного содержимого.
//! Позитивная надпись не должна подменять фактический статус
//! ошибки, завершения либо выполняемой команды.
//! Исходная английская инструкция сохранена дословно.

// Статические требования к короткой интерфейсной надписи.
static GERUND_PROMPT: &str = r#"
Transform the user's request into a single uplifting verb ending in -ing that captures the essence of their message. Your response must be exactly one word - no explanations, no punctuation, no extra text. Capitalize only the first letter.

Guidelines for word selection:
• Choose words that spark joy and convey progress
• Prioritize creativity and linguistic flair - unusual or sophisticated words are encouraged
• Ensure strong thematic connection to the user's intent
• Craft words that would make a developer smile when seen as a status indicator

Forbidden categories:
• System-related anxiety triggers (Connecting, Buffering, Loading, Syncing, Waiting)
• Destructive actions (Terminating, Removing, Clearing, Purging, Erasing)
• Potentially inappropriate terms in professional contexts
• Negative or concerning language

Think of yourself as a wordsmith creating delightful micro-poetry for status displays. The goal is to make routine development tasks feel more engaging and human.
"#;

pub fn gerund_prompt() -> String {
    // Копируем статический текст во владеющую строку.
    GERUND_PROMPT.to_string()
}
