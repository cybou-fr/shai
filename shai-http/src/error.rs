//! # Урок 163. HTTP-ошибки и собственный JSON extractor
//!
//! ErrorResponse — внешняя оболочка error, ErrorDetail —
//! message, type и необязательный code.
//! r#type — raw identifier: Rust позволяет использовать
//! зарезервированное слово как имя поля через r#.
//! Serialize/Deserialize задают JSON-представление,
//! skip_serializing_if="Option::is_none" убирает поле code
//! при None, а не записывает JSON null.
//! Конструкторы централизуют формы not_found, invalid_request,
//! internal_error. not_found всегда назначает model_not_found,
//! даже если вызывающий сообщает об отсутствующей сессии.
//!
//! IntoResponse — trait Axum, который позволяет возвращать
//! пользовательский тип прямо из handler. self передаётся
//! по значению; match по строке type выбирает HTTP status.
//! not_found соответствует 404, invalid_request — 400,
//! всё остальное — 500. HTTP status относится к протоколу,
//! а code в JSON — прикладная классификация.
//! Пара (status, Json(self)) сама реализует IntoResponse,
//! поэтому преобразование делегируется стандартным типам Axum.
//! Неизвестный type не вызывает отдельную ошибку, а даёт 500.
//!
//! ApiJson<T>(pub T) — generic tuple struct. derive FromRequest
//! генерирует extractor, делегирующий axum::Json и меняющий
//! тип rejection на ErrorResponse.
//! From<JsonRejection> извлекает body_text(), пишет tracing error
//! и преобразует любое отклонение в invalid_request.
//! Таким образом, различные исходные статусы Axum (например,
//! неподходящий Content-Type или слишком большое тело)
//! нормализуются в 400. Это потеря детализации HTTP-контракта.
//! Десериализация проверяет форму Rust-типа, но не права,
//! существование модели или бизнес-ограничения.
//! Текст ошибки может раскрывать детали внутренней схемы;
//! здесь нет отдельного redaction и структурированных кодов
//! для каждой категории. Исходная логика сохранена.

use axum::{
    extract::{rejection::JsonRejection, FromRequest},
    http::StatusCode,
    response::{IntoResponse, Json, Response},
};
use serde::{Deserialize, Serialize};
use tracing::error;

/// Error response structure for API errors
#[derive(Debug, Serialize, Deserialize)]
pub struct ErrorResponse {
    pub error: ErrorDetail,
}

#[derive(Debug, Serialize, Deserialize)]
pub struct ErrorDetail {
    pub message: String,
    pub r#type: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub code: Option<String>,
}

impl ErrorResponse {
    pub fn new(message: String, error_type: String, code: Option<String>) -> Self {
        Self {
            error: ErrorDetail {
                message,
                r#type: error_type,
                code,
            },
        }
    }

    pub fn not_found(message: String) -> Self {
        Self::new(
            message,
            "not_found".to_string(),
            Some("model_not_found".to_string()),
        )
    }

    pub fn invalid_request(message: String) -> Self {
        Self::new(message, "invalid_request".to_string(), None)
    }

    pub fn internal_error(message: String) -> Self {
        Self::new(message, "internal_error".to_string(), None)
    }
}

impl IntoResponse for ErrorResponse {
    fn into_response(self) -> Response {
        // Прикладная категория преобразуется в HTTP status.
        let status = match self.error.r#type.as_str() {
            "not_found" => StatusCode::NOT_FOUND,
            "invalid_request" => StatusCode::BAD_REQUEST,
            _ => StatusCode::INTERNAL_SERVER_ERROR,
        };
        (status, Json(self)).into_response()
    }
}

/// Custom JSON extractor that returns our ErrorResponse on deserialization failures
#[derive(FromRequest)]
#[from_request(via(axum::Json), rejection(ErrorResponse))]
// Generic extractor делегирует разбор JSON стандартному Axum.
pub struct ApiJson<T>(pub T);

impl From<JsonRejection> for ErrorResponse {
    fn from(rejection: JsonRejection) -> Self {
        let message = rejection.body_text();
        error!("JSON deserialization error: {}", message);
        // Все виды JsonRejection нормализуются в один ответ 400.
        ErrorResponse::invalid_request(message)
    }
}
