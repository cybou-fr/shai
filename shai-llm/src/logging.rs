//! # Урок 115. Диагностические логи LLM и защита данных
//!
//! log_llm_error получает заимствованные параметры запроса, ошибку
//! и имя провайдера. Функция не изменяет запрос и возвращает ().
//! Она условно сохраняет диагностический текст на диск.
//!
//! Фактические переменные окружения в реализации —
//! SHAI_LLM_LOGGING_ENABLED и SHAI_LLM_LOGGING_FOLDER.
//! Комментарий над функцией называет другие имена и другой default,
//! поэтому при настройке нужно читать именно реализацию.
//! Вызов env::var возвращает Result; map приводит значение
//! к нижнему регистру и сравнивает с "true".
//! unwrap_or(false) отключает сохранение при ошибке чтения.
//! По умолчанию каталог .shai/logs/ относителен CWD процесса.
//! PathBuf владеет путём; create_dir_all создаёт родителей.
//! При ошибке создания каталога warn! сообщает проблему,
//! а return завершает логирование, не отменяя исходную ошибку.
//!
//! Utc::now используется для отметки и имени файла с точностью
//! до миллисекунд. join добавляет имя к пути.
//! Два вызова в одну миллисекунду могут получить одинаковый путь;
//! fs::write заменяет содержимое, не использует create_new
//! или уникальный случайный идентификатор.
//! push_str добавляет заголовки, дату, модель, провайдера,
//! полный сериализованный запрос и текст ошибки.
//! serde_json::to_string_pretty создаёт читаемый JSON;
//! если сериализация не удалась, записывается её ошибка.
//!
//! Ключ авторизации HTTP не является отдельным полем параметров chat,
//! но сам запрос может содержать секреты, историю пользователя,
//! исходники, пути и результаты инструментов. Ответ ошибки тоже
//! может включать отправленные данные. Здесь нет редактирования
//! чувствительных полей, шифрования, явных прав файла, ротации
//! или ограничения размера/срока хранения. Не включайте такой
//! режим для конфиденциальных данных без соответствующей политики.
//! Логирование не является безопасным экспортом телеметрии.
//! fs::write синхронен и не гарантирует атомарное обновление.
//! Ошибка записи лишь логируется; это best-effort диагностика.
//! В данном проходе не создавались реальные логи.

use crate::provider::LlmError;
use openai_dive::v1::resources::chat::ChatCompletionParameters;
use std::path::PathBuf;
use tracing::{debug, warn};

/// Log a failed LLM request to a file for debugging
///
/// Configuration via environment variables:
/// - `SHAI_LLM_ERR_LOGGING_ENABLED`: Set to "true" to enable error logging (default: false)
/// - `SHAI_LLM_ERR_FOLDER`: Directory for error logs (default: `.shai/llm/errors/`)
pub fn log_llm_error(request: &ChatCompletionParameters, error: &LlmError, provider_name: &str) {
    // Check if error logging is enabled
    // Фактическое имя настройки отличается от старого doc-комментария.
    let enabled = std::env::var("SHAI_LLM_LOGGING_ENABLED")
        .map(|v| v.to_lowercase() == "true")
        .unwrap_or(false);

    if !enabled {
        return;
    }

    // Get log directory from env or use default
    // Используем фактический путь из настройки либо относительный default.
    let log_dir = std::env::var("SHAI_LLM_LOGGING_FOLDER")
        .map(PathBuf::from)
        .unwrap_or_else(|_| PathBuf::from(".shai/logs/"));

    // Create directory if it doesn't exist
    if let Err(e) = std::fs::create_dir_all(&log_dir) {
        warn!(target: "shai_llm::logging", "Failed to create error log directory: {}", e);
        return;
    }

    // Generate filename with timestamp
    let timestamp = chrono::Utc::now();
    // Миллисекундная отметка не гарантирует уникальность имени.
    let filename = format!(
        "error_{}_{}.log",
        timestamp.format("%Y%m%d_%H%M%S"),
        timestamp.format("%3f") // milliseconds
    );
    let log_path = log_dir.join(filename);

    // Build log content
    let mut log_content = String::new();

    // Header
    log_content.push_str("=== LLM Request Error Log ===\n");
    log_content.push_str(&format!("Timestamp: {}\n", timestamp.to_rfc3339()));
    log_content.push_str(&format!("Provider: {}\n", provider_name));
    log_content.push_str(&format!("Model: {}\n", request.model));

    // Request section
    log_content.push_str("\n=== REQUEST ===\n");
    // Весь запрос сериализуется без редактирования чувствительных данных.
    match serde_json::to_string_pretty(request) {
        Ok(json) => log_content.push_str(&json),
        Err(e) => log_content.push_str(&format!("Failed to serialize request: {}", e)),
    }
    log_content.push('\n');

    // Error section
    log_content.push_str("\n=== ERROR ===\n");
    log_content.push_str(&format!("{}\n", error));

    // Write to file
    // Best-effort запись; при совпадении пути файл заменяется.
    if let Err(e) = std::fs::write(&log_path, log_content) {
        warn!(target: "shai_llm::logging", "Failed to write error log to {}: {}", log_path.display(), e);
    } else {
        debug!(target: "shai_llm::logging", "LLM error logged to: {}", log_path.display());
    }
}
