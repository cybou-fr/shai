//! # Урок 89. Runners: разные стратегии использования языковой модели
//!
//! Runner в этом проекте объединяет логику конкретного сценария работы
//! с LLM. Coder выбирает следующий шаг агента программирования,
//! Searcher отвечает за отдельный сценарий поиска, Compacter сокращает
//! контекст, Gerund формирует краткое представление действия,
//! Clifixer связан с исправлением команд. Не каждый runner является
//! самостоятельным агентом: детали интерфейса находятся в его модуле.
//! pub mod объявляет дочерние модули, а cfg(test) исключает
//! вспомогательные тестовые функции из обычной сборки.
//!
//! ## Общая инфраструктура тестирования
//!
//! std::env::set_current_dir изменяет рабочий каталог всего процесса,
//! а не только текущей async-задачи. DIR_TEST_MUTEX — статический
//! Tokio Mutex<()> для согласования тестов, которые меняют CWD.
//! Unit type () не содержит полезных данных: нужен сам guard
//! блокировки. Mutex::const_new позволяет создать значение статически.
//! Это соглашение работает только для участников, которые берут
//! тот же Mutex; оно не изолирует процесс и не восстанавливает CWD.
//!
//! std::sync::Once выполняет замыкание инициализации один раз.
//! call_once предотвращает повторный запуск инициализации логов.
//! let _ отбрасывает Result, поэтому ошибка настройки логирования
//! не становится ошибкой теста. Это осознанное отличие от unwrap.
//!
//! get_llm получает клиента и модель из общей конфигурации,
//! затем помещает клиента в Arc для разделяемого владения.
//! get_test_llm_client последовательно пробует настройки провайдеров:
//! if let Some возвращает первое найденное значение. В конце
//! используется Ollama как fallback. Создание объекта клиента
//! не подтверждает, что сервер доступен и модель установлена.
//! get_test_model_for_provider пытается получить default_model,
//! а при Err выбирает строковый идентификатор через match.
//! Эти резервные имена — часть текущего кода, не гарантия
//! доступности моделей или их актуальности у провайдера.
//!
//! Тестовые helpers могут обращаться к реальной конфигурации и сети.
//! Для воспроизводимого тестирования важно разделять локальные
//! фикстуры, mock API и сценарии с реальной моделью.
//! В данном учебном проходе обращения к провайдерам не выполнялись.

pub mod clifixer;
pub mod coder;
pub mod compacter;
pub mod gerund;
pub mod searcher;

#[cfg(test)]
pub(crate) mod test_helpers {
    use std::sync::Once;

    use shai_llm::client::LlmClient;

    /// Mutex to serialize tests that call `std::env::set_current_dir`.
    /// Since the working directory is process-wide, parallel tests would
    /// otherwise interfere with each other.
    // Unit value защищает соглашение о доступе к глобальному CWD.
    pub static DIR_TEST_MUTEX: tokio::sync::Mutex<()> = tokio::sync::Mutex::const_new(());

    // Инициализируем логирование не более одного раза.
    static INIT_LOGGING: Once = Once::new();

    /// Initialize logging for tests. Safe to call multiple times.
    pub fn init_test_logging() {
        // Замыкание выполняется только при первой успешной инициализации.
        INIT_LOGGING.call_once(|| {
            let _ = crate::logging::LoggingConfig::from_env().init();
        });
    }

    /// Helper to get an LLM client + model from ShaiConfig.
    /// Falls back to environment variables if no config file exists.
    pub async fn get_llm() -> Result<(std::sync::Arc<LlmClient>, String), Box<dyn std::error::Error>>
    {
        // Общая конфигурация выбирает клиент и идентификатор модели.
        let (client, model) = crate::config::config::ShaiConfig::get_llm().await?;
        Ok((std::sync::Arc::new(client), model))
    }

    /// Try to get an LLM client from available environment variables, fallback to Ollama
    pub fn get_test_llm_client() -> LlmClient {
        if let Some(client) = LlmClient::from_env_ovhcloud() {
            return client;
        }
        if let Some(client) = LlmClient::from_env_openai() {
            return client;
        }
        if let Some(client) = LlmClient::from_env_anthropic() {
            return client;
        }
        if let Some(client) = LlmClient::from_env_openrouter() {
            return client;
        }
        if let Some(client) = LlmClient::from_env_openai_compatible() {
            return client;
        }
        if let Some(client) = LlmClient::from_env_mistral() {
            return client;
        }

        // Fallback to Ollama (always returns Some)
        // Резервный объект клиента не доказывает доступность локального сервера.
        LlmClient::from_env_ollama().expect("Ollama should always be available as fallback")
    }

    /// Get the default model for a provider, with fallbacks
    pub async fn get_test_model_for_provider(client: &LlmClient) -> String {
        client
            .default_model()
            .await
            .unwrap_or_else(|_| match client.provider_name() {
                "openai" => "gpt-3.5-turbo".to_string(),
                "anthropic" => "claude-3-haiku-20240307".to_string(),
                "openrouter" => "openai/gpt-3.5-turbo".to_string(),
                "ovhcloud" => "gpt-3.5-turbo".to_string(),
                "mistral" => "mistral-tiny".to_string(),
                "ollama" => "llama2".to_string(),
                _ => "gpt-3.5-turbo".to_string(),
            })
    }
}
