//! # Урок 177. Simple API: создание сессии и восстановление trace
//!
//! Два публичных handler принимают State и ApiJson;
//! второй также Path(session_id), полученный из URI.
//! Оба делегируют общей функции, передавая None либо Some(id).
//! is_ephemeral определяется наличием path parameter,
//! не полем stream. Без ID генерируется UUID.
//! С ID выполняется поиск в памяти/на диске, а при любой
//! ошибке get_session — попытка create_new_session.
//! Это fallback без различения отсутствия, повреждённой
//! истории, отказа конфигурации и других ошибок.
//! Профиль агента передаётся через payload.model.
//! Существующая сессия может иметь иной профиль, чем новый
//! запрос; ответ formatter всё равно использует метку запроса.
//! Здесь нет отдельной проверки владельца ID.
//!
//! handle_request получает преобразованный trace.
//! Важно проверить semantics AgentController::send_trace
//! и LoadTrace в ядре: передача истории не равна гарантированному
//! добавлению только нового сообщения к старой сессии.
//! SimpleFormatter передаётся session_to_sse_stream с true,
//! что завершает SSE при Paused или Completed.
//! payload.stream не используется для выбора формы ответа:
//! даже false возвращает SSE. payload.tools тоже не применяется,
//! поэтому объявленные capability или внешние URL не
//! конфигурируют исполнителя в этой функции.
//!
//! ## Преобразование истории
//!
//! build_message_trace заимствует MultiModalQuery и создаёт Vec.
//! None messages даёт пустой trace. User и Assistant превращаются
//! в обычные текстовые ChatMessage. attached_files игнорируется:
//! вложения не декодируются и не загружаются здесь.
//! PreviousCall преобразуется в пару Assistant/Tool.
//! serde_json::to_value сериализует карту строк в объект;
//! при ошибке используется пустой объект.
//! Новый call_<UUID> связывает ToolCall.id и Tool.tool_call_id.
//! Аргументы сериализуются в JSON-строку, как ожидает SDK.
//! Исходные значения args остаются строками: bool/числа
//! не восстанавливаются автоматически из их текста.
//! unwrap_or_default при ошибке сериализации может дать
//! пустую строку вместо корректного JSON.
//!
//! Результат выбирается через text.or(error).unwrap_or_else:
//! Some даже пустого текста имеет приоритет над error.
//! image, speech, text_stream, extra и call.output не используются.
//! Ошибка превращается в текст обычного Tool-сообщения.
//! Это реконструкция заявленной клиентом истории, не исполнение
//! записанного в ней инструмента и не подтверждение его результата.
//! Внешние сообщения не должны предоставлять новые полномочия.
//! Сервер и API в этом проходе не запускались.

use axum::{
    extract::{Path, State},
    response::{IntoResponse, Response, Sse},
};
use openai_dive::v1::resources::chat::{
    ChatMessage, ChatMessageContent, Function, ToolCall as LlmToolCall,
};
use tracing::info;
use uuid::Uuid;

use super::formatter::SimpleFormatter;
use super::types::{Message, MultiModalQuery};
use crate::{session_to_sse_stream, ApiJson, ErrorResponse, ServerState};

/// Handle multimodal query without explicit session id (ephemeral session)
pub async fn handle_multimodal_query_stream(
    State(state): State<ServerState>,
    ApiJson(payload): ApiJson<MultiModalQuery>,
) -> Result<Response, ErrorResponse> {
    handle_multimodal_query_stream_internal(state, None, payload).await
}

/// Handle multimodal query with provided session id (persistent session)
pub async fn handle_multimodal_query_stream_with_session(
    State(state): State<ServerState>,
    Path(session_id): Path<String>,
    ApiJson(payload): ApiJson<MultiModalQuery>,
) -> Result<Response, ErrorResponse> {
    handle_multimodal_query_stream_internal(state, Some(session_id), payload).await
}

/// Shared implementation for multimodal query handlers
async fn handle_multimodal_query_stream_internal(
    state: ServerState,
    session_id_param: Option<String>,
    payload: MultiModalQuery,
) -> Result<Response, ErrorResponse> {
    let request_id = Uuid::new_v4();

    // Determine session_id: use provided, or generate ephemeral
    // Режим зависит от наличия ID в URI, а не от stream.
    let is_ephemeral = session_id_param.is_none();
    let session_id = session_id_param.unwrap_or_else(|| Uuid::new_v4().to_string());

    info!(
        "[{}] POST /v1/multimodal/{} model={} ephemeral={}",
        request_id, session_id, payload.model, is_ephemeral
    );

    // Build trace from query
    let trace = build_message_trace(&payload);

    // Get or create session agent
    let agent_session = if is_ephemeral {
        // Ephemeral -> create new session
        state
            .session_manager
            .create_new_session(
                &request_id.to_string(),
                &session_id,
                Some(payload.model.clone()),
                is_ephemeral,
            )
            .await
            .map_err(|e| {
                ErrorResponse::internal_error(format!("Failed to create session: {}", e))
            })?
    } else {
        // Persistent -> get existing (from memory or disk) or create new
        match state
            .session_manager
            .get_session(&request_id.to_string(), &session_id, payload.model.clone())
            .await
        {
            Ok(session) => session,
            // Все ошибки поиска приводят к попытке создания.
            Err(_) => {
                // Doesn't exist in memory or disk, create it
                state
                    .session_manager
                    .create_new_session(
                        &request_id.to_string(),
                        &session_id,
                        Some(payload.model.clone()),
                        is_ephemeral,
                    )
                    .await
                    .map_err(|e| {
                        ErrorResponse::internal_error(format!("Failed to create session: {}", e))
                    })?
            }
        }
    };

    // Create request session
    let request_session = agent_session
        .handle_request(&request_id.to_string(), trace)
        .await
        .map_err(|e| ErrorResponse::internal_error(format!("Failed to handle request: {}", e)))?;

    // Create the formatter for Simple Multimodal API
    let formatter = SimpleFormatter::new(payload.model.clone());

    // Create SSE stream
    // Этот API всегда SSE, независимо от payload.stream.
    let stream = session_to_sse_stream(request_session, formatter, session_id, true);

    Ok(Sse::new(stream).into_response())
}

/// Build message trace from query
fn build_message_trace(query: &MultiModalQuery) -> Vec<ChatMessage> {
    let mut trace = Vec::new();

    if let Some(messages) = &query.messages {
        for msg in messages.iter() {
            match msg {
                Message::User(user_msg) => {
                    trace.push(ChatMessage::User {
                        content: ChatMessageContent::Text(user_msg.message.clone()),
                        name: None,
                    });
                }
                Message::Assistant(assistant_msg) => {
                    trace.push(ChatMessage::Assistant {
                        content: Some(ChatMessageContent::Text(assistant_msg.assistant.clone())),
                        tool_calls: None,
                        name: None,
                        audio: None,
                        reasoning: None,
                        reasoning_content: None,
                        refusal: None,
                    });
                }
                Message::PreviousCall(prev_call) => {
                    // Convert args HashMap back to JSON for parameters
                    let parameters = serde_json::to_value(&prev_call.call.args)
                        .unwrap_or(serde_json::Value::Object(Default::default()));
                    // Синтетический ID связывает восстановленные Assistant и Tool.
                    let tool_call_id = format!("call_{}", Uuid::new_v4());

                    // Create the assistant message with tool call
                    trace.push(ChatMessage::Assistant {
                        content: None,
                        tool_calls: Some(vec![LlmToolCall {
                            id: tool_call_id.clone(),
                            r#type: "function".to_string(),
                            function: Function {
                                name: prev_call.call.tool.clone(),
                                arguments: serde_json::to_string(&parameters).unwrap_or_default(),
                            },
                        }]),
                        name: None,
                        audio: None,
                        reasoning: None,
                        reasoning_content: None,
                        refusal: None,
                    });

                    // Create the tool response message
                    let tool_result_text = prev_call
                        .result
                        .text
                        .clone()
                        .or(prev_call.result.error.clone())
                        .unwrap_or_else(|| "No result".to_string());

                    trace.push(ChatMessage::Tool {
                        content: ChatMessageContent::Text(tool_result_text),
                        tool_call_id,
                    });
                }
            }
        }
    }

    trace
}
