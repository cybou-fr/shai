//! # Урок 126. DTO каталога OpenRouter: типы, метаданные и потеря информации
//!
//! DTO (Data Transfer Object) — структура для передачи данных
//! между компонентами. OpenRouterModelsResponse хранит Vec
//! моделей, OpenRouterModel описывает идентификатор, имя,
//! время, описание, архитектуру, top_provider, цены и контекст.
//! Это форма данных, которую ожидает текущий исходник,
//! не гарантированная схема будущих ответов сервиса.
//!
//! Deserialize преобразует JSON в тип, Serialize — обратно,
//! Debug даёт диагностическое представление, Clone копирует
//! владеющие поля. Option<T> позволяет представить отсутствие
//! значения. #[serde(skip_serializing_if = "Option::is_none")]
//! при сериализации пропускает поля с None; это не отдельный
//! валидатор их содержимого. Обязательные поля DTO требуют
//! корректного типа и могут сделать весь каталог нечитаемым
//! при изменении внешней схемы.
//!
//! OpenRouterArchitecture содержит списки входных и выходных
//! модальностей (например текст или изображение) и имя токенизатора.
//! OpenRouterTopProvider хранит is_moderated. Этот флаг не
//! гарантирует безопасность или корректность любого ответа.
//! OpenRouterPricing хранит цены как String, а не f64.
//! Так сохраняется текстовое представление десятичных чисел,
//! но структура сама не вычисляет стоимость и не проверяет
//! единицы измерения. Для расчёта нужна отдельная интерпретация
//! по контракту API. Необязательные поля описывают разные
//! категории тарификации, включая кэш и дополнительные функции.
//! per_request_limits использует динамический serde_json::Value,
//! supported_parameters — Option<Vec<String>>.
//!
//! ## Преобразование в общий тип
//!
//! to_openai_model принимает &self, поэтому id приходится
//! клонировать. object задаётся "model", owned_by — "openrouter".
//! Это нормализованные метки, не точное имя владельца backend.
//! created: Some(self.created as u32) — непроверенное числовое
//! приведение. Отрицательные и слишком большие i64 могут
//! усекаться по модулю 2^32; безопасное try_from имело бы
//! иной контракт ошибки. Сравните с providers/models.rs.
//!
//! to_openai_models_response использует iter().map().collect():
//! заимствует исходные модели, создаёт новые Model и собирает Vec.
//! При этом исчезают context_length, pricing, modalities,
//! supported_parameters и прочие специфические данные.
//! Общий тип удобен для списка имён, но недостаточен для
//! информированного выбора по стоимости или возможностям.
//! Преобразование не изменяет исходный DTO, но восстановить
//! отброшенные поля из общего Model нельзя.
//! Исполняемый код сохранён.

use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Deserialize, Serialize)]
pub struct OpenRouterModelsResponse {
    pub data: Vec<OpenRouterModel>,
}

#[derive(Debug, Clone, Deserialize, Serialize)]
// Нативный DTO содержит больше данных, чем общий Model.
pub struct OpenRouterModel {
    pub id: String,
    pub name: String,
    pub created: i64,
    pub description: String,
    pub architecture: OpenRouterArchitecture,
    pub top_provider: OpenRouterTopProvider,
    pub pricing: OpenRouterPricing,
    pub context_length: i64,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub hugging_face_id: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub per_request_limits: Option<serde_json::Value>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub supported_parameters: Option<Vec<String>>,
}

#[derive(Debug, Clone, Deserialize, Serialize)]
pub struct OpenRouterArchitecture {
    pub input_modalities: Vec<String>,
    pub output_modalities: Vec<String>,
    pub tokenizer: String,
}

#[derive(Debug, Clone, Deserialize, Serialize)]
pub struct OpenRouterTopProvider {
    pub is_moderated: bool,
}

#[derive(Debug, Clone, Deserialize, Serialize)]
// Цены представлены строками; вычисление стоимости здесь не выполняется.
pub struct OpenRouterPricing {
    pub prompt: String,
    pub completion: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub image: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub request: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub input_cache_read: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub input_cache_write: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub web_search: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub internal_reasoning: Option<String>,
}

impl OpenRouterModel {
    /// Convert OpenRouter model to openai_dive Model format
    pub fn to_openai_model(&self) -> openai_dive::v1::resources::model::Model {
        openai_dive::v1::resources::model::Model {
            id: self.id.clone(),
            object: "model".to_string(),
            // Непроверенное приведение: i64 вне диапазона u32 усекается.
            created: Some(self.created as u32),
            owned_by: "openrouter".to_string(),
        }
    }
}

impl OpenRouterModelsResponse {
    /// Convert OpenRouter models response to openai_dive ListModelResponse format
    pub fn to_openai_models_response(
        &self,
    ) -> openai_dive::v1::resources::model::ListModelResponse {
        openai_dive::v1::resources::model::ListModelResponse {
            object: "list".to_string(),
            // Создаём новый каталог с потерей специфических метаданных.
            data: self.data.iter().map(|m| m.to_openai_model()).collect(),
        }
    }
}
