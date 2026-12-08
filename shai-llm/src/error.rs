//! # Урок 114. Ошибки API, Retry-After и переполнение контекста
//!
//! RateLimitedError хранит HTTP status (u16), необязательную Duration
//! и тело/сообщение ошибки. Это типизированная информация, которую
//! клиент может извлечь через downcast_ref, в отличие от анализа
//! только текста. Display задаёт человекочитаемый формат;
//! impl Error позволяет использовать тип в общем LlmError.
//! Clone копирует сообщение, Debug может показать его содержимое.
//! Не все провайдеры сохраняют заголовки ответа: см. chat.rs.
//!
//! ## Retry-After
//!
//! HTTP-сервер может сообщить, когда повторить запрос.
//! parse_retry_after обрезает пробелы, затем пытается прочитать u64
//! секунд. parse::<u64>() явно задаёт целевой тип.
//! При успехе Duration::from_secs создаёт длительность.
//! Иначе Chrono пробует разобрать дату в формате RFC 2822.
//! Для HTTP-date это распространённое представление, но код
//! не реализует отдельный парсер всех исторических HTTP-date форм.
//! with_timezone переводит дату в UTC; signed_duration_since
//! вычисляет знаковую разность с текущим временем.
//! to_std преобразует положительный интервал в std::time::Duration;
//! прошлое время даёт Duration::ZERO через unwrap_or.
//! Системные часы могут изменяться, поэтому абсолютная дата
//! не равна монотонному таймеру.
//! Некорректная строка даёт None, отличное от Some(Duration::ZERO).
//! retry_after_from_headers извлекает заголовок через ? над Option,
//! преобразует HeaderValue в &str и передаёт парсеру.
//!
//! ## Контекстное окно
//!
//! describe_context_overflow ищет известные формулировки в lowercase
//! строке провайдера. В некоторых API ошибка отрицательного max_tokens
//! связана с исчерпанием окна контекста. Regex извлекает число
//! из сообщения "got -N". Это оценка из текста сервера,
//! не самостоятельное измерение токенов.
//! Переменная overflow_by фактически получается из Option<Option<u64>>:
//! внешний Some означает распознанную категорию ошибки,
//! внутренний Some — наличие числовой оценки превышения.
//! ? снимает внешний Option, возвращая None при неизвестной категории.
//! match формирует дополнительный текст только при известном числе.
//!
//! describe_llm_error использует распознанное сообщение или оригинал.
//! Распознавание по подстрокам может ошибаться: фраза "context window"
//! не всегда означает превышение. Функция не сокращает историю,
//! не повторяет запрос и не проверяет конфигурацию модели.
//! Она лишь предлагает возможные действия.
//! Исходная ошибка сохраняется в результате, что полезно для
//! диагностики, но может раскрывать чувствительные данные.
//! Тесты проверяют секунды, даты, неправильный ввод, заголовок,
//! формат Display, распознавание переполнения и обычные ошибки.
//! Тест даты зависит от текущего времени и допускает небольшой
//! интервал отклонения. В данном проходе тесты не запускались.

use std::fmt;
use std::time::Duration;

/// An HTTP error response from a provider that may carry a `Retry-After` hint.
///
/// Produced by providers where shai-llm owns the HTTP layer (Anthropic, and the
/// `ChatClient`-based providers such as Mistral). Providers going through
/// `openai_dive` directly cannot surface the header and keep the generic error.
#[derive(Debug, Clone)]
// Типизированная ошибка сохраняет HTTP-код и подсказку задержки.
pub struct RateLimitedError {
    /// HTTP status code (typically 429, 503 or 529).
    pub status: u16,
    /// Delay announced by the server via the `Retry-After` header, if any.
    pub retry_after: Option<Duration>,
    /// Response body / error message from the provider.
    pub message: String,
}

impl fmt::Display for RateLimitedError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "HTTP {}: {}", self.status, self.message)
    }
}

impl std::error::Error for RateLimitedError {}

impl RateLimitedError {
    pub fn new(status: u16, retry_after: Option<Duration>, message: String) -> Self {
        Self {
            status,
            retry_after,
            message,
        }
    }
}

/// Parse a `Retry-After` header value.
///
/// Supports both formats from RFC 9110:
/// - delta-seconds (e.g. `120`)
/// - HTTP-date (e.g. `Fri, 31 Dec 2026 23:59:59 GMT`)
///
/// Returns `None` for invalid values. A date in the past yields `Duration::ZERO`.
pub fn parse_retry_after(raw: &str) -> Option<Duration> {
    let raw = raw.trim();

    // Сначала пробуем относительную длительность в секундах.
    if let Ok(secs) = raw.parse::<u64>() {
        return Some(Duration::from_secs(secs));
    }

    // Иначе трактуем заголовок как абсолютную дату.
    if let Ok(date) = chrono::DateTime::parse_from_rfc2822(raw) {
        let delta = date
            .with_timezone(&chrono::Utc)
            .signed_duration_since(chrono::Utc::now());
        return Some(delta.to_std().unwrap_or(Duration::ZERO));
    }

    None
}

/// Extract and parse the `Retry-After` header from a response header map.
pub fn retry_after_from_headers(headers: &reqwest::header::HeaderMap) -> Option<Duration> {
    headers
        .get(reqwest::header::RETRY_AFTER)?
        .to_str()
        .ok()
        .and_then(parse_retry_after)
}

/// Detect provider errors meaning the prompt no longer fits in the model's
/// context window, and turn them into an actionable message.
///
/// OpenAI-compatible servers built on vLLM (e.g. OVHcloud AI Endpoints) compute
/// `max_tokens = context_window - prompt_tokens` when the request does not set
/// it, so an over-long conversation surfaces as the cryptic
/// `max_tokens must be at least 1, got -17032`. Other providers report the
/// same condition with different wording.
///
/// Returns `None` when `raw` is not a context-overflow error.
pub fn describe_context_overflow(raw: &str) -> Option<String> {
    let lower = raw.to_lowercase();

    // Внешний Option — распознана ли ошибка, внутренний — числовая оценка.
    let overflow_by = if lower.contains("max_tokens must be at least 1") {
        // vLLM: "max_tokens must be at least 1, got -17032."
        Some(
            regex::Regex::new(r"got\s+-(\d+)")
                .ok()
                .and_then(|re| re.captures(&lower))
                .and_then(|c| c.get(1))
                .and_then(|m| m.as_str().parse::<u64>().ok()),
        )
    } else if lower.contains("maximum context length")
        || lower.contains("context_length_exceeded")
        || lower.contains("context window")
        || lower.contains("prompt is too long")
    {
        Some(None)
    } else {
        None
    }?;

    // Не выдумываем число токенов, если его не удалось извлечь.
    let size = match overflow_by {
        Some(n) => format!(" (about {} tokens over the model's limit)", n),
        None => String::new(),
    };

    Some(format!(
        "Context window exceeded: the conversation no longer fits in the model's context window{}. \
         Start a new session, or lower `compaction.max_trace_chars` in your agent config so older \
         tool output is compacted sooner. Provider error: {}",
        size,
        raw.trim()
    ))
}

/// Format an LLM error for display, rewriting known cryptic provider errors
/// (see [`describe_context_overflow`]) and passing everything else through.
pub fn describe_llm_error(raw: &str) -> String {
    describe_context_overflow(raw).unwrap_or_else(|| raw.to_string())
}

#[cfg(test)]
mod tests {
    use super::*;
    use reqwest::header::{HeaderMap, HeaderValue, RETRY_AFTER};

    #[test]
    fn test_parse_retry_after_seconds() {
        assert_eq!(parse_retry_after("120"), Some(Duration::from_secs(120)));
        assert_eq!(parse_retry_after(" 2 "), Some(Duration::from_secs(2)));
        assert_eq!(parse_retry_after("0"), Some(Duration::ZERO));
    }

    #[test]
    fn test_parse_retry_after_http_date() {
        let future = chrono::Utc::now() + chrono::Duration::seconds(30);
        let header = future.format("%a, %d %b %Y %H:%M:%S GMT").to_string();
        let parsed = parse_retry_after(&header).expect("valid HTTP-date should parse");
        assert!(parsed <= Duration::from_secs(31) && parsed >= Duration::from_secs(28));

        let past = "Fri, 01 Jan 2021 00:00:00 GMT";
        assert_eq!(parse_retry_after(past), Some(Duration::ZERO));
    }

    #[test]
    fn test_parse_retry_after_invalid() {
        assert_eq!(parse_retry_after("garbage"), None);
        assert_eq!(parse_retry_after("-5"), None);
        assert_eq!(parse_retry_after(""), None);
    }

    #[test]
    fn test_retry_after_from_headers() {
        let mut headers = HeaderMap::new();
        headers.insert(RETRY_AFTER, HeaderValue::from_static("7"));
        assert_eq!(
            retry_after_from_headers(&headers),
            Some(Duration::from_secs(7))
        );

        let empty = HeaderMap::new();
        assert_eq!(retry_after_from_headers(&empty), None);
    }

    #[test]
    fn test_rate_limited_error_display() {
        let err = RateLimitedError::new(429, Some(Duration::from_secs(2)), "slow down".into());
        assert_eq!(err.to_string(), "HTTP 429: slow down");
    }

    #[test]
    fn test_context_overflow_vllm_negative_max_tokens() {
        // Error body reported in #97 (OVHcloud gpt-oss-120b)
        let raw = r#"{"message":"{\"error\":{\"message\":\"max_tokens must be at least 1, got -17032.\",\"type\":\"BadRequestError\",\"param\":null,\"code\":400}}"}"#;
        let msg = describe_context_overflow(raw).expect("should be detected");
        assert!(msg.starts_with("Context window exceeded"));
        assert!(msg.contains("about 17032 tokens over"));
        assert!(msg.contains("compaction.max_trace_chars"));
        // original provider error is kept for debugging
        assert!(msg.contains("got -17032"));
    }

    #[test]
    fn test_context_overflow_other_providers() {
        for raw in [
            "This model's maximum context length is 131072 tokens. However, you requested 140000 tokens",
            r#"{"error":{"code":"context_length_exceeded"}}"#,
            "prompt is too long: 210000 tokens > 200000 maximum",
        ] {
            let msg = describe_context_overflow(raw).expect(raw);
            assert!(msg.starts_with("Context window exceeded"), "{}", raw);
            assert!(!msg.contains("tokens over"), "{}", raw);
        }
    }

    #[test]
    fn test_unrelated_errors_pass_through() {
        for raw in [
            "HTTP 429: rate limited",
            "max_tokens must be a positive integer",
            "invalid api key",
        ] {
            assert_eq!(describe_context_overflow(raw), None, "{}", raw);
            assert_eq!(describe_llm_error(raw), raw);
        }
    }
}
