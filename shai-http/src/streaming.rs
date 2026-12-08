//! # Урок 164. SSE: из broadcast событий в поток HTTP
//!
//! EventFormatter — интерфейс адаптации внутренних AgentEvent
//! к конкретному формату API. associated type Output обязан
//! реализовать Serialize + Send. &mut self позволяет хранить
//! состояние форматтера между событиями. Option<Output>
//! отличает вывод от сознательной фильтрации события.
//! event_name имеет default "message", но sse_stream_internal
//! не вызывает этот метод: Event::default().data(json)
//! создаёт SSE-событие без явного поля event.
//! Поэтому наличие метода не означает, что именованные
//! SSE-события реально передаются этим helper.
//!
//! ## Поток как машина состояний
//!
//! BroadcastStream оборачивает tokio broadcast Receiver.
//! У каждого подписчика свой курсор, канал имеет ограниченную
//! ёмкость; отставший получатель может получить Lagged.
//! futures::stream::unfold создаёт ленивый Stream из состояния:
//! (rx, formatter, done, lifecycle).
//! Замыкание получает прежнее состояние по значению и
//! возвращает Some((item, next_state)) либо None (конец).
//! move захватывает session_id, а clone позволяет каждой
//! async Future владеть своим экземпляром строки.
//! impl Stream скрывает конкретный тип комбинатора без Box.
//! F и L должны быть 'static для независимой жизни HTTP body;
//! это ограничение заимствований, не бесконечное время жизни.
//! L хранит lifecycle и не обязан предоставлять методы.
//!
//! Внутри loop rx.next().await ждёт следующее событие.
//! Сначала вычисляется terminal, затем форматтер преобразует
//! событие. Если получен Some, serde_json::to_string создаёт
//! JSON, Event::data формирует поле data протокола SSE.
//! Состояние done сохраняется для следующего poll.
//! При None от форматтера цикл продолжает чтение, кроме
//! терминального события, которое завершает поток.
//! При ошибке сериализации выполняется continue, при этом
//! new_done не сохраняется: терминальное событие может
//! не привести к завершению потока в этой ветке.
//! При ошибке BroadcastStream (включая отставание) поток
//! завершается без структурированного error-события клиенту.
//! Result<Event, Infallible> означает отсутствие представимой
//! ошибки в выдаваемом типе, а не отсутствие внутренних ошибок.
//!
//! ## Условие завершения
//!
//! Completed всегда терминален. StatusChanged в Paused
//! терминален только при stop_on_pause=true.
//! Именно так работает is_terminal_event; документация
//! параметра в трёх местах описывает обратную семантику.
//! Это существенное расхождение, особенно для многоходовых
//! persistent-сессий. В учебном проходе оно не исправлено.
//! Состояние done относится к SSE, не к AgentCore.
//!
//! event_to_sse_stream передаёт None::<()>: поток наблюдения
//! не владеет RequestLifecycle. session_to_sse_stream
//! разбирает RequestSession, оставляя lifecycle внутри unfold.
//! _controller не сохраняется в состоянии потока, зато
//! RequestLifecycle владеет guard контроллера.
//! При прекращении polling и уничтожении body состояние
//! будет Drop, что инициирует cleanup. Это RAII, а не гарантия
//! успешной асинхронной записи или немедленной отмены.
//! Здесь нет отдельного deadline ожидания событий, механизма
//! восстановления потерянных сообщений или гарантии доставки
//! терминального результата. Keep-alive может настраиваться
//! на уровне handler. SSE и завершение агента следует
//! анализировать отдельно. Код сохранён, тесты не запускались.

use async_trait::async_trait;
use axum::response::sse::Event;
use futures::stream::{Stream, StreamExt};
use serde::Serialize;
use shai_core::agent::{AgentEvent, PublicAgentState};
use std::convert::Infallible;
use tokio::sync::broadcast::Receiver;
use tokio_stream::wrappers::BroadcastStream;
use tracing::error;

use crate::session::RequestSession;

/// Trait for formatting AgentEvents into API-specific response formats
#[async_trait]
pub trait EventFormatter: Send {
    type Output: Serialize + Send;

    /// Convert an AgentEvent to API-specific format
    /// Returns None if the event should be filtered out
    async fn format_event(&mut self, event: AgentEvent, session_id: &str) -> Option<Self::Output>;

    /// Get the SSE event name for this output
    /// Default is "message"
    fn event_name(&self, _output: &Self::Output) -> &str {
        "message"
    }
}

/// Internal helper to create SSE stream with optional lifecycle
fn sse_stream_internal<F, L>(
    event_rx: Receiver<AgentEvent>,
    formatter: F,
    session_id: String,
    lifecycle: Option<L>,
    stop_on_pause: bool,
) -> impl Stream<Item = Result<Event, Infallible>>
where
    F: EventFormatter + 'static,
    L: Send + 'static,
{
    // Состояние переносится между вызовами poll вместе с lifecycle.
    futures::stream::unfold(
        (BroadcastStream::new(event_rx), formatter, false, lifecycle),
        move |state| {
            let session_id = session_id.clone();
            async move {
                let (mut rx, mut fmt, done, lifecycle) = state;

                if done {
                    return None;
                }

                loop {
                    match rx.next().await {
                        Some(Ok(event)) => {
                            // Завершение проверяется независимо от фильтрации formatter.
                            let is_terminal = is_terminal_event(&event, stop_on_pause);
                            let formatted = fmt.format_event(event, &session_id).await;
                            let new_done = if is_terminal { true } else { done };

                            if let Some(output) = formatted {
                                match serde_json::to_string(&output) {
                                    Ok(json) => {
                                        // event_name() здесь не используется; только поле data.
                                        let sse_event = Event::default().data(json);
                                        return Some((
                                            Ok(sse_event),
                                            (rx, fmt, new_done, lifecycle),
                                        ));
                                    }
                                    Err(e) => {
                                        error!("[{}] Failed to serialize event: {}", session_id, e);
                                        continue;
                                    }
                                }
                            } else {
                                if new_done {
                                    return None;
                                }
                                continue;
                            }
                        }
                        // Отставание broadcast-подписчика завершает поток.
                        Some(Err(e)) => {
                            error!("[{}] Error receiving event: {}", session_id, e);
                            return None;
                        }
                        None => {
                            return None;
                        }
                    }
                }
            }
        },
    )
}

/// Core SSE stream creation from event receiver
/// Watches events, formats them, and stops on completion or client disconnect
///
/// # Parameters
/// * `stop_on_pause` - If true, only stops on Completed. If false, stops on Completed or StatusChanged to Paused.
pub fn event_to_sse_stream<F>(
    event_rx: Receiver<AgentEvent>,
    formatter: F,
    session_id: String,
    stop_on_pause: bool,
) -> impl Stream<Item = Result<Event, Infallible>>
where
    F: EventFormatter + 'static,
{
    sse_stream_internal(event_rx, formatter, session_id, None::<()>, stop_on_pause)
}

/// Create an SSE stream from a RequestSession
/// Same as sse_stream but keeps lifecycle in scope for session cleanup
///
/// # Parameters
/// * `stop_on_pause` - If true, only stops on Completed. If false, stops on Completed or StatusChanged to Paused.
pub fn session_to_sse_stream<F>(
    request_session: RequestSession,
    formatter: F,
    session_id: String,
    stop_on_pause: bool,
) -> impl Stream<Item = Result<Event, Infallible>>
where
    F: EventFormatter + 'static,
{
    let event_rx = request_session.event_rx;
    let _controller = request_session.controller;
    let lifecycle = request_session.lifecycle;

    sse_stream_internal(
        event_rx,
        formatter,
        session_id,
        Some(lifecycle),
        stop_on_pause,
    )
}

/// Check if an event signals the end of the stream
///
/// # Parameters
/// * `stop_on_pause` - If true, only Completed is terminal. If false, both Completed and Paused are terminal.
fn is_terminal_event(event: &AgentEvent, stop_on_pause: bool) -> bool {
    match event {
        AgentEvent::Completed { .. } => true,
        AgentEvent::StatusChanged {
            new_status: PublicAgentState::Paused,
            ..
        // Фактическое условие: true завершает SSE при Paused.
        } => stop_on_pause,
        _ => false,
    }
}
