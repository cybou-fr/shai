//! # Урок 207. SessionManager: идентификатор и последний ответ
//!
//! Это локальный менеджер TUI, не HTTP SessionManager.
//! new создаёт UUID v4 как String и пустой последний ответ.
//! UUID служит корреляционной меткой, а не правом доступа.
//! Методы возвращают &str, заимствуя данные без копирования.
//! set_session_id и set_last_assistant_response принимают &str
//! и создают собственный String. Поэтому вызывающий может
//! уничтожить исходный текст сразу после вызова.
//! set_session_id не валидирует формат и не читает диск:
//! проверка пути выполняется отдельно в SessionPersist.
//! Последний ответ — одна строковая копия, не полный trace,
//! не обязательно итог успешной задачи. Setter заменяет значение.
//! При смене ID прежний ответ сам по себе не очищается.
//! Default делегирует new, поэтому каждый вызов создаёт новый ID.
//! Тест с именем generates_uuid проверяет лишь непустую строку,
//! не парсинг UUID или уникальность. Остальные проверяют setters.
//! Исходный код сохранён.

pub struct SessionManager {
    session_id: String,
    last_assistant_response: String,
}

impl SessionManager {
    pub fn new() -> Self {
        Self {
            session_id: uuid::Uuid::new_v4().to_string(),
            last_assistant_response: String::new(),
        }
    }

    pub fn session_id(&self) -> &str {
        &self.session_id
    }

    pub fn set_session_id(&mut self, id: &str) {
        self.session_id = id.to_string();
    }

    pub fn last_assistant_response(&self) -> &str {
        &self.last_assistant_response
    }

    pub fn set_last_assistant_response(&mut self, response: &str) {
        self.last_assistant_response = response.to_string();
    }
}

impl Default for SessionManager {
    fn default() -> Self {
        Self::new()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_new_generates_uuid() {
        let sm = SessionManager::new();
        assert!(!sm.session_id().is_empty());
        assert_eq!(sm.last_assistant_response(), "");
    }

    #[test]
    fn test_set_session_id() {
        let mut sm = SessionManager::new();
        sm.set_session_id("abc-123");
        assert_eq!(sm.session_id(), "abc-123");
    }

    #[test]
    fn test_set_last_assistant_response() {
        let mut sm = SessionManager::new();
        sm.set_last_assistant_response("Hello world");
        assert_eq!(sm.last_assistant_response(), "Hello world");
    }
}
