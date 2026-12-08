//! # Урок 201. AgentMeta: владение строками и заимствованные getters
//!
//! Структура хранит model, provider и Option<String> имени профиля.
//! Поля приватны; методы задают небольшой интерфейс доступа.
//! String владеет UTF-8 буфером; &str — заимствованный срез.
//! model() и provider() возвращают &str без копирования памяти.
//! Lifetime возвращаемой ссылки выводится из &self.
//! set_model и set_provider принимают String по значению:
//! владение переносится в поле, прежнее значение уничтожается.
//! &mut self даёт эксклюзивный доступ на время изменения.
//!
//! name() использует Option::as_deref, превращая Option<String>
//! под ссылкой в Option<&str>. None означает отсутствие имени,
//! а не пустую строку. Some("") остаётся отдельным состоянием.
//! Default делегирует new и не загружает конфигурацию.
//! Метаданные — локальные строки интерфейса, не проверенный
//! ответ провайдера, не API-ключ и не идентификатор сессии.
//! Нет валидации имени или соответствия модели провайдеру.
//! Тесты проверяют начальные значения и setters, не сетевые данные.

pub struct AgentMeta {
    model: String,
    provider: String,
    name: Option<String>,
}

impl AgentMeta {
    pub fn new() -> Self {
        Self {
            model: String::new(),
            provider: String::new(),
            name: None,
        }
    }

    pub fn model(&self) -> &str {
        &self.model
    }

    pub fn set_model(&mut self, model: String) {
        self.model = model;
    }

    pub fn provider(&self) -> &str {
        &self.provider
    }

    pub fn set_provider(&mut self, provider: String) {
        self.provider = provider;
    }

    pub fn name(&self) -> Option<&str> {
        self.name.as_deref()
    }

    pub fn set_name(&mut self, name: Option<String>) {
        self.name = name;
    }
}

impl Default for AgentMeta {
    fn default() -> Self {
        Self::new()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_new_starts_empty() {
        let meta = AgentMeta::new();
        assert_eq!(meta.model(), "");
        assert_eq!(meta.provider(), "");
        assert_eq!(meta.name(), None);
    }

    #[test]
    fn test_setters() {
        let mut meta = AgentMeta::new();
        meta.set_model("gpt-4".to_string());
        meta.set_provider("openai".to_string());
        meta.set_name(Some("custom-agent".to_string()));
        assert_eq!(meta.model(), "gpt-4");
        assert_eq!(meta.provider(), "openai");
        assert_eq!(meta.name(), Some("custom-agent"));
    }
}
