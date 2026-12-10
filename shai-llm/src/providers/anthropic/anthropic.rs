//! # Урок 130. AnthropicProvider: преобразование Messages API и SSE
//!
//! Этот адаптер соединяет общий интерфейс LlmProvider с отличающимся
//! протоколом Messages API. Он использует reqwest напрямую, а не
//! ChatClient или openai_dive для HTTP-транспорта. Общие типы SDK
//! служат промежуточным представлением запросов и ответов.
//!
//! ## Создание и HTTP-ошибки
//!
//! new принимает владеющий String с API-ключом и создаёт Client.
//! Объект HTTP-клиента можно использовать повторно; конструктор
//! не проверяет ключ, сеть или доступность конкретной модели.
//! from_env преобразует чтение ANTHROPIC_API_KEY в Option.
//! Отсутствие значения и ошибка его Unicode-декодирования дают None.
//! Some с пустым ключом не отклоняется здесь.
//!
//! http_error преобразует статусы 429, 503 и 529 в RateLimitedError,
//! извлекая Retry-After из HeaderMap. Остальные статусы теперь
//! передаются в ChatClient::error_from_status, а не превращаются в строки.
//! Это позволяет LlmClient не повторять 400/401/403/404 при chat().
//! Специальная обработка 429/503/529 сохранена.
//! Тело ошибки сохраняется без ограничения и редактирования.
//!
//! ## Чтение сетевого потока
//!
//! parse_anthropic_stream потребляет Response через bytes_stream().
//! StreamExt::map преобразует каждый сетевой Bytes в Vec<Result>.
//! String::from_utf8_lossy возвращает Cow<str>: при корректном UTF-8
//! может заимствовать данные, при повреждённом — заменить
//! недопустимые последовательности символом замены.
//! flat_map(stream::iter) разворачивает вектор событий каждого
//! сетевого фрагмента в единый поток элементов. Box::pin и Box
//! адаптируют его к LlmStream.
//!
//! Ключевое ограничение: HTTP-фрагмент не равен SSE-событию.
//! Границы сетевых блоков могут проходить внутри UTF-8 символа,
//! строки, JSON или пустой строки-разделителя. Здесь состояние
//! парсера создаётся заново для каждого chunk, поэтому неполный
//! event может исчезнуть, а разрезанный Unicode — повредиться.
//! Надёжный потоковый parser должен сохранять буфер между чтениями
//! и декодировать только полные записи. Здесь это не реализовано.
//!
//! parse_sse_chunk хранит current_event_type и current_data.
//! lines() и trim обрабатывают строки; strip_prefix("event: ")
//! и strip_prefix("data: ") извлекают значения после маркеров.
//! Пустая строка с известным типом завершает событие.
//! Option::take переносит имя, оставляя None, clear сбрасывает
//! буфер данных. Несколько data-строк перезаписывают друг друга,
//! а не объединяются согласно полноценному SSE framing.
//! Событие без явного event или без завершающего разделителя
//! не обрабатывается этим циклом. Внешний тип используется
//! для диагностики; само событие выбирается по JSON-тегу type.
//! При ошибке десериализации только ping пропускается,
//! прочие ошибки становятся InvalidData.
//!
//! ## Нормализация потоковых событий
//!
//! convert_anthropic_event_to_stream_response сопоставляет enum.
//! TextDelta превращается в ChatMessageContent::Text.
//! ThinkingDelta игнорируется. InputJsonDelta также становится
//! обычным Text, а не структурированным delta.tool_calls.
//! Индекс блока не используется, ContentBlockStart игнорируется:
//! в результате имя, id и части аргументов потокового tool_use
//! не собираются в полноценный ToolCall. Это неполная поддержка
//! streaming function calling, несмотря на общую capability.
//!
//! Для каждого выходного chunk создаётся новый случайный UUID,
//! model задан строкой "claude", время получается локально.
//! Это не идентификатор и не точная модель исходного ответа.
//! duration_since(UNIX_EPOCH).unwrap() предполагает системные
//! часы после эпохи; as u32 не проверяет диапазон timestamp.
//! MessageDelta преобразует любой Some(stop_reason) в один
//! FinishReason::StopSequenceReached, теряя конкретную причину.
//! MessageStop создаёт ещё один финальный chunk.
//! Usage потоковых событий игнорируется; message_start, ping
//! и даже разобранный Error попадают в ветку Ok(None).
//! Поэтому не все ошибки и признаки завершения сохраняются.
//! Сбор статистики и аргументов требует дополнительного состояния.
//!
//! ## Преобразование исходящего запроса
//!
//! convert_to_anthropic_format использует json! для создания
//! объекта model, messages, max_tokens. Если request.max_tokens
//! отсутствует, выбирается 1000. max_completion_tokens не читается.
//! Поля temperature, tool_choice, response_format и другие
//! настройки общего запроса здесь не переносятся.
//! System-сообщения извлекаются отдельно и объединяются через
//! двойной LF в верхнеуровневое поле system.
//! Если request.tools имеет Some, список конвертируется.
//! Это не универсальная сериализация всего ChatCompletionParameters,
//! а выборочная проекция полей.
//!
//! convert_messages обходит исходный срез с enumerate().
//! User становится ролью user с текстом, Assistant — блоками
//! или текстом, Developer — тоже user, что меняет уровень роли.
//! System извлекается из последовательности в отдельный список.
//! Tool становится user с блоком tool_result и исходным
//! tool_use_id. Связь между запросом и результатом сохраняется
//! через идентификатор, но последовательные результаты
//! не группируются в одно сообщение.
//! Код не проверяет, что все tool_use имеют ответы в нужном
//! порядке и что идентификаторы уникальны.
//!
//! build_assistant_content при Some(tool_calls) создаёт массив
//! блоков text и tool_use. JSON-строка function.arguments
//! разбирается в Value; при ошибке заменяется пустым объектом.
//! Это скрывает неправильные аргументы вместо возврата ошибки.
//! Корректный JSON не обязательно объект нужной схемы.
//! Some пустого списка может породить пустой массив блоков.
//! При None возвращается текст; пустое промежуточное Assistant
//! пропускается, финальное сохраняется даже пустым.
//! is_final определяется исходным индексом сообщения.
//! Сведения reasoning и другие поля Assistant не переносятся.
//!
//! convert_tools преобразует function.name, description и
//! parameters в name, description, input_schema.
//! Если description нет, берётся имя функции.
//! Схема описывает аргументы, но здесь не выполняется и
//! не проверяет разрешения пользователя.
//! extract_content_text копирует Text, объединяет текстовые
//! части ContentPart через пробел и игнорирует изображения,
//! аудио и прочие модальности. None становится пустой строкой.
//! Преобразование мультимодального сообщения поэтому с потерями.
//!
//! ## Преобразование полного ответа
//!
//! convert_from_anthropic_format использует динамический Value.
//! Из массива content отбираются text и tool_use.
//! tool_use требует строковые id/name и объект input;
//! неполный блок пропускается. arguments сериализуется обратно
//! в JSON-строку для общего Function. r#type — raw identifier,
//! позволяющий использовать зарезервированное слово type как поле.
//! Другие блоки, включая thinking, не сохраняются.
//! join(" ") и trim объединяют текст, None означает его отсутствие.
//! Пустой список инструментов также превращается в None.
//!
//! Создаётся один ChatCompletionChoice с index=0.
//! created=0 и общая причина StopSequenceReached — синтетические
//! значения, не сохранённые из ответа провайдера.
//! usage.input_tokens/output_tokens извлекаются через as_u64,
//! затем приводятся к u32 без проверки диапазона.
//! Отсутствующее число становится 0, а сумма u32 может
//! переполниться при патологических значениях. Дополнительные
//! сведения о кэшировании не переносятся.
//! Отсутствие content или model не приводит автоматически
//! к Err: часть некорректных ответов становится пустым успехом.
//!
//! ## Реализация LlmProvider
//!
//! models возвращает пять жёстко заданных идентификаторов Claude
//! и фиктивное время создания. Это исторический список в репозитории,
//! а не текущий удалённый каталог; комментарий об отсутствии
//! endpoint не следует считать актуальной документацией сервиса.
//! default_model наследуется от trait и берёт первый id.
//! chat отправляет POST /messages с x-api-key, anthropic-version
//! и JSON. В отличие от Bearer auth других адаптеров здесь ключ
//! передаётся отдельным заголовком. Проверяется HTTP-статус;
//! headers клонируются до потребления Response через text().
//! При успехе полный JSON преобразуется в общий ответ.
//! chat_stream добавляет stream=true и использует тот же транспорт,
//! после успешного статуса передаёт Response потоковому parser.
//! Отдельной проверки content-type и полного SSE framing нет.
//!
//! supports_functions возвращает true, supports_structured_output
//! false для любого model. Это свойства реализации, а не
//! актуальный каталог возможностей каждой модели Claude.
//! В этом проходе исходные поля, адреса и логика сохранены.
//!
//! ## Тесты ошибок
//!
//! Локальные http_error_tests создают HeaderMap и проверяют
//! downcast_ref для 429/503/529, значение Retry-After и статус.
//! Новые проверки подтверждают типы ошибок 400/401/403/404 и 500.
//! Фактическое число HTTP-запросов к Anthropic этими тестами не проверяется.
//! Нужны дополнительные тесты на разрезанные SSE-события,
//! несколько data-строк, UTF-8 на границе chunk, tool_use,
//! ошибки событий, перенос всех параметров и статистику.
//! По VALIDATION.md три http_error_tests и семь retry_logic прошли в WSL2.
//! Эти фильтры не обращаются к Anthropic и не доказывают поведение живого API.

use super::api::*;
use crate::chat::ChatClient;
use crate::error::{retry_after_from_headers, RateLimitedError};
use crate::provider::{EnvVar, LlmError, LlmProvider, LlmStream, ProviderInfo};
use async_trait::async_trait;
use futures::{stream, StreamExt};
use openai_dive::v1::resources::{
    chat::{
        ChatCompletionChoice, ChatCompletionChunkChoice, ChatCompletionChunkResponse,
        ChatCompletionParameters, ChatCompletionResponse, ChatMessage, ChatMessageContent,
        DeltaChatMessage, Function, ToolCall,
    },
    model::ListModelResponse,
    shared::{FinishReason, Usage},
};
use reqwest::Client;
use serde_json::json;

// Нативный HTTP-адаптер хранит ключ и повторно используемый клиент.
pub struct AnthropicProvider {
    api_key: String,
    client: Client,
    base_url: String,
}

impl AnthropicProvider {
    pub fn new(api_key: String) -> Self {
        Self {
            api_key,
            client: Client::new(),
            base_url: ANTHROPIC_API_BASE.to_string(),
        }
    }

    #[cfg(test)]
    pub(crate) fn with_base_url(api_key: String, base_url: String) -> Self {
        Self {
            api_key,
            client: Client::new(),
            base_url,
        }
    }

    /// Create Anthropic provider from environment variables
    /// Returns None if required environment variables are not set
    pub fn from_env() -> Option<Self> {
        std::env::var("ANTHROPIC_API_KEY").ok().map(Self::new)
    }

    /// Build an error for a failed Anthropic HTTP response.
    ///
    /// Rate-limiting statuses (429, 503, 529) are surfaced as [`RateLimitedError`]
    /// so the retry logic can honor the `Retry-After` header.
    // Только выделенные статусы сохраняют типизированную подсказку retry.
    fn http_error(
        status: reqwest::StatusCode,
        headers: &reqwest::header::HeaderMap,
        body: String,
    ) -> LlmError {
        match status.as_u16() {
            429 | 503 | 529 => Box::new(RateLimitedError::new(
                status.as_u16(),
                retry_after_from_headers(headers),
                format!("Anthropic API error: {}", body),
            )),
            _ => Box::new(ChatClient::error_from_status(
                status,
                None,
                format!("Anthropic API error (HTTP {}): {}", status.as_u16(), body),
            )),
        }
    }

    async fn parse_anthropic_stream(response: reqwest::Response) -> Result<LlmStream, LlmError> {
        // Сетевые блоки не обязаны совпадать с полными SSE-событиями.
        let stream = response.bytes_stream();

        let parsed_stream = stream
            .map(|chunk_result| match chunk_result {
                Ok(chunk) => {
                    let chunk_str = String::from_utf8_lossy(&chunk);
                    Self::parse_sse_chunk(&chunk_str)
                }
                Err(e) => vec![Err(Box::new(e) as LlmError)],
            })
            .flat_map(stream::iter);

        Ok(Box::new(Box::pin(parsed_stream)))
    }

    fn parse_sse_chunk(chunk: &str) -> Vec<Result<ChatCompletionChunkResponse, LlmError>> {
        let mut results = Vec::new();
        // Состояние локально для chunk, не для всего HTTP-потока.
        let mut current_event_type: Option<String> = None;
        let mut current_data = String::new();

        for line in chunk.lines() {
            let line = line.trim();

            if let Some(event_type) = line.strip_prefix("event: ") {
                current_event_type = Some(event_type.to_string());
            } else if let Some(data) = line.strip_prefix("data: ") {
                // Перезапись вместо накопления многострочного SSE data.
                current_data = data.to_string();
            } else if line.is_empty() && current_event_type.is_some() {
                // End of SSE event
                if let Some(event_type) = current_event_type.take() {
                    match Self::process_anthropic_event(&event_type, &current_data) {
                        Ok(Some(response)) => results.push(Ok(response)),
                        Ok(None) => {} // Non-content events like ping
                        Err(e) => results.push(Err(e)),
                    }
                    current_data.clear();
                }
            }
        }

        results
    }

    fn process_anthropic_event(
        event_type: &str,
        data: &str,
    ) -> Result<Option<ChatCompletionChunkResponse>, LlmError> {
        match serde_json::from_str::<AnthropicStreamEvent>(data) {
            Ok(event) => Self::convert_anthropic_event_to_stream_response(event),
            Err(e) => {
                // Don't fail on unknown events, just skip them
                if event_type == "ping" {
                    Ok(None)
                } else {
                    Err(Box::new(std::io::Error::new(
                        std::io::ErrorKind::InvalidData,
                        format!(
                            "Failed to parse Anthropic event {}: {}. Error: {}",
                            event_type, data, e
                        ),
                    )) as LlmError)
                }
            }
        }
    }

    fn convert_anthropic_event_to_stream_response(
        event: AnthropicStreamEvent,
    ) -> Result<Option<ChatCompletionChunkResponse>, LlmError> {
        match event {
            AnthropicStreamEvent::ContentBlockDelta { delta, .. } => {
                let content = match delta {
                    AnthropicDelta::TextDelta { text } => Some(ChatMessageContent::Text(text)),
                    AnthropicDelta::ThinkingDelta { thinking: _ } => return Ok(None), // Skip thinking content
                    // Аргументы здесь превращаются в Text, а не в tool_calls.
                    AnthropicDelta::InputJsonDelta { partial_json } => {
                        Some(ChatMessageContent::Text(partial_json))
                    }
                };

                Ok(Some(ChatCompletionChunkResponse {
                    id: Some(format!("anthropic-{}", uuid::Uuid::new_v4())),
                    object: "chat.completion.chunk".to_string(),
                    created: std::time::SystemTime::now()
                        .duration_since(std::time::UNIX_EPOCH)
                        .unwrap()
                        .as_secs() as u32,
                    model: "claude".to_string(),
                    choices: vec![ChatCompletionChunkChoice {
                        index: Some(0),
                        delta: DeltaChatMessage::Assistant {
                            content,
                            reasoning: None,
                            reasoning_content: None,
                            refusal: None,
                            name: None,
                            tool_calls: None,
                        },
                        finish_reason: None,
                        logprobs: None,
                    }],
                    usage: None,
                    system_fingerprint: None,
                }))
            }
            AnthropicStreamEvent::MessageDelta { delta, .. } => {
                // Конкретная причина остановки теряется.
                let finish_reason = delta.stop_reason.map(|_| FinishReason::StopSequenceReached);

                Ok(Some(ChatCompletionChunkResponse {
                    id: Some(format!("anthropic-{}", uuid::Uuid::new_v4())),
                    object: "chat.completion.chunk".to_string(),
                    created: std::time::SystemTime::now()
                        .duration_since(std::time::UNIX_EPOCH)
                        .unwrap()
                        .as_secs() as u32,
                    model: "claude".to_string(),
                    choices: vec![ChatCompletionChunkChoice {
                        index: Some(0),
                        delta: DeltaChatMessage::Assistant {
                            content: None,
                            reasoning: None,
                            reasoning_content: None,
                            refusal: None,
                            name: None,
                            tool_calls: None,
                        },
                        finish_reason,
                        logprobs: None,
                    }],
                    usage: None,
                    system_fingerprint: None,
                }))
            }
            AnthropicStreamEvent::MessageStop => Ok(Some(ChatCompletionChunkResponse {
                id: Some(format!("anthropic-{}", uuid::Uuid::new_v4())),
                object: "chat.completion.chunk".to_string(),
                created: std::time::SystemTime::now()
                    .duration_since(std::time::UNIX_EPOCH)
                    .unwrap()
                    .as_secs() as u32,
                model: "claude".to_string(),
                choices: vec![ChatCompletionChunkChoice {
                    index: Some(0),
                    delta: DeltaChatMessage::Assistant {
                        content: None,
                        reasoning: None,
                        reasoning_content: None,
                        refusal: None,
                        name: None,
                        tool_calls: None,
                    },
                    finish_reason: Some(FinishReason::StopSequenceReached),
                    logprobs: None,
                }],
                usage: None,
                system_fingerprint: None,
            })),
            _ => Ok(None), // Skip other events like message_start, content_block_start, ping, etc.
        }
    }

    pub(crate) fn convert_to_anthropic_format(
        &self,
        request: &ChatCompletionParameters,
    ) -> serde_json::Value {
        // Разделяем системные инструкции и основную историю.
        let (system_messages, messages) = self.convert_messages(&request.messages);

        let mut anthropic_request = json!({
            "model": request.model,
            // Другой общий параметр max_completion_tokens здесь не учитывается.
            "max_tokens": request.max_tokens.unwrap_or(1000),
            "messages": messages
        });

        if !system_messages.is_empty() {
            anthropic_request["system"] = json!(system_messages.join("\n\n"));
        }

        if let Some(tools) = &request.tools {
            anthropic_request["tools"] = json!(self.convert_tools(tools));
        }

        anthropic_request
    }

    fn convert_messages(&self, messages: &[ChatMessage]) -> (Vec<String>, Vec<serde_json::Value>) {
        let mut system_messages = Vec::new();
        let mut converted_messages = Vec::new();

        for (i, msg) in messages.iter().enumerate() {
            match msg {
                ChatMessage::System { content, .. } => {
                    system_messages.push(self.extract_content_text(content));
                }
                ChatMessage::User { content, .. } => {
                    converted_messages.push(json!({
                        "role": "user",
                        "content": self.extract_content_text(content)
                    }));
                }
                ChatMessage::Assistant {
                    content,
                    tool_calls,
                    ..
                } => {
                    let is_final = i == messages.len() - 1;
                    if let Some(assistant_content) =
                        self.build_assistant_content(content, tool_calls, is_final)
                    {
                        converted_messages.push(json!({
                            "role": "assistant",
                            "content": assistant_content
                        }));
                    }
                }
                // Нормализация роли Developer в user меняет её семантику.
                ChatMessage::Developer { content, .. } => {
                    converted_messages.push(json!({
                        "role": "user",
                        "content": self.extract_content_text(content)
                    }));
                }
                // Сохраняем идентификатор связи результата с tool_use.
                ChatMessage::Tool {
                    content,
                    tool_call_id,
                    ..
                } => {
                    converted_messages.push(json!({
                        "role": "user",
                        "content": [{
                            "type": "tool_result",
                            "tool_use_id": tool_call_id,
                            "content": content.clone()
                        }]
                    }));
                }
            }
        }

        (system_messages, converted_messages)
    }

    fn build_assistant_content(
        &self,
        content: &Option<ChatMessageContent>,
        tool_calls: &Option<Vec<ToolCall>>,
        is_final: bool,
    ) -> Option<serde_json::Value> {
        match tool_calls {
            Some(calls) => {
                let mut blocks = Vec::new();

                // Add text content if present
                if let Some(text_content) = content {
                    let text = self.extract_content_text(text_content);
                    if !text.is_empty() {
                        blocks.push(json!({"type": "text", "text": text}));
                    }
                }

                // Add tool_use blocks
                for call in calls {
                    // Неправильный JSON заменяется пустым объектом вместо ошибки.
                    let input = serde_json::from_str(&call.function.arguments)
                        .unwrap_or_else(|_| json!({}));
                    blocks.push(json!({
                        "type": "tool_use",
                        "id": call.id,
                        "name": call.function.name,
                        "input": input
                    }));
                }

                Some(json!(blocks))
            }
            None => {
                let text = content
                    .as_ref()
                    .map(|c| self.extract_content_text(c))
                    .unwrap_or_default();

                // Only allow empty content if this is the final assistant message
                if text.is_empty() && !is_final {
                    None // Skip this empty assistant message
                } else {
                    Some(json!(text))
                }
            }
        }
    }

    fn convert_tools(
        &self,
        tools: &[openai_dive::v1::resources::chat::ChatCompletionTool],
    ) -> Vec<serde_json::Value> {
        tools.iter().map(|tool| {
            json!({
                "name": tool.function.name,
                "description": tool.function.description.as_ref().unwrap_or(&tool.function.name),
                "input_schema": tool.function.parameters
            })
        }).collect()
    }

    fn extract_content_text(&self, content: &ChatMessageContent) -> String {
        // Извлекаем только текстовые части, остальные модальности пропускаем.
        match content {
            ChatMessageContent::Text(text) => text.clone(),
            ChatMessageContent::ContentPart(parts) => {
                parts
                    .iter()
                    .filter_map(|part| {
                        match part {
                            openai_dive::v1::resources::chat::ChatMessageContentPart::Text(
                                text_part,
                            ) => Some(text_part.text.clone()),
                            _ => None, // Skip images, audio, etc.
                        }
                    })
                    .collect::<Vec<_>>()
                    .join(" ")
            }
            ChatMessageContent::None => String::new(),
        }
    }

    fn convert_from_anthropic_format(
        &self,
        response: serde_json::Value,
    ) -> Result<ChatCompletionResponse, LlmError> {
        let mut text_content = Vec::new();
        let mut tool_calls = Vec::new();

        // Parse content array
        if let Some(content_array) = response["content"].as_array() {
            for content_block in content_array {
                match content_block["type"].as_str() {
                    Some("text") => {
                        if let Some(text) = content_block["text"].as_str() {
                            text_content.push(text.to_string());
                        }
                    }
                    Some("tool_use") => {
                        if let (Some(id), Some(name), Some(input)) = (
                            content_block["id"].as_str(),
                            content_block["name"].as_str(),
                            content_block["input"].as_object(),
                        ) {
                            tool_calls.push(ToolCall {
                                id: id.to_string(),
                                r#type: "function".to_string(),
                                function: Function {
                                    name: name.to_string(),
                                    arguments: serde_json::to_string(input).unwrap_or_default(),
                                },
                            });
                        }
                    }
                    _ => {} // Skip other content types
                }
            }
        }

        // Combine text content
        // Объединение блоков нормализует пробелы и теряет границы.
        let combined_text = text_content.join(" ").trim().to_string();
        let content = if combined_text.is_empty() {
            None
        } else {
            Some(ChatMessageContent::Text(combined_text))
        };

        // Convert tool_calls to Option
        let tool_calls_option = if tool_calls.is_empty() {
            None
        } else {
            Some(tool_calls)
        };

        Ok(ChatCompletionResponse {
            id: Some(response["id"].as_str().unwrap_or("").to_string()),
            object: "chat.completion".to_string(),
            created: 0,
            model: response["model"].as_str().unwrap_or("").to_string(),
            choices: vec![ChatCompletionChoice {
                index: 0,
                message: ChatMessage::Assistant {
                    content,
                    reasoning: None,
                    reasoning_content: None,
                    refusal: None,
                    name: None,
                    audio: None,
                    tool_calls: tool_calls_option,
                },
                finish_reason: Some(FinishReason::StopSequenceReached),
                logprobs: None,
            }],
            usage: Some(Usage {
                prompt_tokens: Some(response["usage"]["input_tokens"].as_u64().unwrap_or(0) as u32),
                completion_tokens: Some(
                    response["usage"]["output_tokens"].as_u64().unwrap_or(0) as u32
                ),
                total_tokens: response["usage"]["input_tokens"].as_u64().unwrap_or(0) as u32
                    + response["usage"]["output_tokens"].as_u64().unwrap_or(0) as u32,
                prompt_tokens_details: None,
                completion_tokens_details: None,
            }),
            service_tier: None,
            system_fingerprint: None,
        })
    }
}

#[async_trait]
impl LlmProvider for AnthropicProvider {
    async fn models(&self) -> Result<ListModelResponse, LlmError> {
        // Anthropic doesn't have a models endpoint, so we return a hardcoded list
        use openai_dive::v1::resources::model::Model;

        // Исторический статический каталог; не сетевой запрос.
        let models = vec![
            Model {
                id: "claude-3-5-sonnet-20241022".to_string(),
                object: "model".to_string(),
                created: Some(1640995200), // Dummy timestamp
                owned_by: "anthropic".to_string(),
            },
            Model {
                id: "claude-3-5-haiku-20241022".to_string(),
                object: "model".to_string(),
                created: Some(1640995200),
                owned_by: "anthropic".to_string(),
            },
            Model {
                id: "claude-3-opus-20240229".to_string(),
                object: "model".to_string(),
                created: Some(1640995200),
                owned_by: "anthropic".to_string(),
            },
            Model {
                id: "claude-3-sonnet-20240229".to_string(),
                object: "model".to_string(),
                created: Some(1640995200),
                owned_by: "anthropic".to_string(),
            },
            Model {
                id: "claude-3-haiku-20240307".to_string(),
                object: "model".to_string(),
                created: Some(1640995200),
                owned_by: "anthropic".to_string(),
            },
        ];

        Ok(ListModelResponse {
            object: "list".to_string(),
            data: models,
        })
    }

    async fn chat(
        &self,
        request: ChatCompletionParameters,
    ) -> Result<ChatCompletionResponse, LlmError> {
        // Проецируем общий запрос в нативный Messages API.
        let anthropic_request = self.convert_to_anthropic_format(&request);

        let response = self
            .client
            .post(format!("{}/messages", self.base_url))
            .header("x-api-key", &self.api_key)
            .header("anthropic-version", "2023-06-01")
            .header("Content-Type", "application/json")
            .json(&anthropic_request)
            .send()
            .await?;

        if !response.status().is_success() {
            let status = response.status();
            // Сохраняем заголовки до потребления тела ответа.
            let headers = response.headers().clone();
            let error_text = response.text().await?;
            return Err(Self::http_error(status, &headers, error_text));
        }

        let anthropic_response: serde_json::Value = response.json().await?;
        self.convert_from_anthropic_format(anthropic_response)
    }

    async fn chat_stream(&self, request: ChatCompletionParameters) -> Result<LlmStream, LlmError> {
        let mut anthropic_request = self.convert_to_anthropic_format(&request);
        // Add streaming parameter
        // Включаем потоковое представление ответа.
        anthropic_request["stream"] = json!(true);

        let response = self
            .client
            .post(format!("{}/messages", self.base_url))
            .header("x-api-key", &self.api_key)
            .header("anthropic-version", "2023-06-01")
            .header("Content-Type", "application/json")
            .json(&anthropic_request)
            .send()
            .await?;

        if !response.status().is_success() {
            let status = response.status();
            let headers = response.headers().clone();
            let error_text = response.text().await?;
            return Err(Self::http_error(status, &headers, error_text));
        }

        // Ошибки последующих сетевых элементов уже относятся к Stream.
        Self::parse_anthropic_stream(response).await
    }

    fn supports_functions(&self, model: String) -> bool {
        true // Anthropic supports function calling via tool use
    }

    fn supports_structured_output(&self, model: String) -> bool {
        false
    }

    fn name(&self) -> &'static str {
        "anthropic"
    }

    fn info() -> ProviderInfo {
        ProviderInfo {
            name: "anthropic",
            display_name: "Anthropic (Claude 3.5 Sonnet, Claude 3 Opus)",
            env_vars: vec![EnvVar::required("ANTHROPIC_API_KEY", "Anthropic API key")],
        }
    }
}

#[cfg(test)]
mod http_error_tests {
    use super::AnthropicProvider;
    use crate::chat::ChatError;
    use crate::error::RateLimitedError;
    use openai_dive::v1::error::APIError;
    use reqwest::header::{HeaderMap, HeaderValue, RETRY_AFTER};
    use reqwest::StatusCode;
    use std::time::Duration;

    fn headers_with_retry_after(value: &'static str) -> HeaderMap {
        let mut headers = HeaderMap::new();
        headers.insert(RETRY_AFTER, HeaderValue::from_static(value));
        headers
    }

    #[test]
    fn rate_limited_statuses_carry_retry_after() {
        for status in [
            StatusCode::TOO_MANY_REQUESTS,
            StatusCode::SERVICE_UNAVAILABLE,
            StatusCode::from_u16(529).unwrap(),
        ] {
            let headers = headers_with_retry_after("3");
            let error = AnthropicProvider::http_error(status, &headers, "overloaded".into());
            let rate_limited = error
                .downcast_ref::<RateLimitedError>()
                .expect("expected RateLimitedError");
            assert_eq!(rate_limited.status, status.as_u16());
            assert_eq!(rate_limited.retry_after, Some(Duration::from_secs(3)));
            assert!(rate_limited.message.contains("overloaded"));
        }
    }

    #[test]
    fn permanent_http_errors_use_typed_api_errors() {
        let headers = headers_with_retry_after("3");
        for (status, expected) in [
            (
                StatusCode::BAD_REQUEST,
                APIError::InvalidRequestError(String::new()),
            ),
            (
                StatusCode::UNAUTHORIZED,
                APIError::AuthenticationError(String::new()),
            ),
            (
                StatusCode::FORBIDDEN,
                APIError::PermissionError(String::new()),
            ),
            (
                StatusCode::NOT_FOUND,
                APIError::NotFoundError(String::new()),
            ),
        ] {
            let error = AnthropicProvider::http_error(status, &headers, "provider error".into());
            let Some(ChatError::Api(actual)) = error.downcast_ref::<ChatError>() else {
                panic!("expected typed API error for {status}: {error}");
            };
            assert_eq!(
                std::mem::discriminant(actual),
                std::mem::discriminant(&expected)
            );
            assert!(error.to_string().contains(&status.as_u16().to_string()));
            assert!(error.to_string().contains("provider error"));
        }
    }

    #[test]
    fn other_server_errors_preserve_status_and_body() {
        let error = AnthropicProvider::http_error(
            StatusCode::INTERNAL_SERVER_ERROR,
            &HeaderMap::new(),
            "server error".into(),
        );
        assert!(matches!(
            error.downcast_ref::<ChatError>(),
            Some(ChatError::Api(APIError::UnknownError(500, _)))
        ));
        assert!(error.to_string().contains("500"));
        assert!(error.to_string().contains("server error"));
    }
}
