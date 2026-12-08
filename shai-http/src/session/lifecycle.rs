//! # Урок 169. RequestLifecycle: RAII и асинхронная очистка
//!
//! RequestLifecycle — enum Background/Ephemeral с одинаковыми
//! полями: OwnedMutexGuard<AgentController>, request_id,
//! session_id. new сопоставляет bool с вариантом и перемещает
//! данные. Владение guard обеспечивает эксклюзивность запроса
//! до уничтожения lifecycle, в том числе когда клиент
//! перестаёт читать SSE и HTTP body освобождается.
//!
//! ## Drop и задачи Tokio
//!
//! Drop::drop получает &mut self и не может быть async.
//! Поэтому код клонирует AgentController и session_id,
//! запускает tokio::spawn(async move {...}) и возвращается.
//! Guard освобождается при уничтожении полей enum, а не
//! передаётся в задачу. Spawn требует работающего Tokio runtime;
//! вне него такой вызов может panic. JoinHandle не сохраняется,
//! поэтому завершение cleanup не ожидается вызывающим.
//! Логи Stream completed не различают нормальный конец,
//! ошибку и отключение клиента.
//!
//! Background запрашивает trace и вызывает
//! SessionPersist::save_session. Ошибки выводятся через warn.
//! Несмотря на комментарий async, файловая запись внутри
//! задачи синхронная. Следующий HTTP-запрос может получить
//! guard до завершения get_trace/save_session; история
//! может измениться, а несколько сохранений могут конкурировать.
//! Атомарная замена файла не устраняет потерю обновлений.
//!
//! Ephemeral выполняет тот же save, затем terminate().await.
//! Следовательно, ephemeral означает уничтожение живого
//! агента после запроса, а не отсутствие следов на диске.
//! При выключенном SessionPersist запись будет no-op.
//! Если получение trace долго ожидает ответ, terminate
//! тоже откладывается. Ошибка terminate игнорируется.
//! Manager удаляет сессию после завершения agent.run,
//! а не непосредственно при Drop lifecycle.
//!
//! Эта схема демонстрирует RAII для синхронного guard,
//! но асинхронная очистка best-effort: завершение HTTP
//! не подтверждает долговечную запись или остановку агента.
//! Нужны отдельные тесты на disconnect, concurrent requests,
//! shutdown runtime и ошибки сохранения.
//! Исходная логика сохранена.

use shai_core::agent::AgentController;
use tokio::sync::OwnedMutexGuard;
use tracing::{info, warn};

use crate::session::logger::colored_session_id;
use shai_core::session::SessionPersist;

pub enum RequestLifecycle {
    Background {
        controller_guard: OwnedMutexGuard<AgentController>,
        request_id: String,
        session_id: String,
    },
    Ephemeral {
        controller_guard: OwnedMutexGuard<AgentController>,
        request_id: String,
        session_id: String,
    },
}

impl RequestLifecycle {
    pub fn new(
        ephemeral: bool,
        controller_guard: OwnedMutexGuard<AgentController>,
        request_id: String,
        session_id: String,
    ) -> Self {
        match ephemeral {
            true => Self::Ephemeral {
                controller_guard,
                request_id,
                session_id,
            },
            false => Self::Background {
                controller_guard,
                request_id,
                session_id,
            },
        }
    }
}

impl Drop for RequestLifecycle {
    fn drop(&mut self) {
        match self {
            Self::Background {
                controller_guard,
                request_id,
                session_id,
            } => {
                info!(
                    "[{}] - {} Stream completed, releasing controller lock (background session)",
                    request_id,
                    colored_session_id(session_id)
                );

                // Save session to disk (async)
                // Клонируем контроллер, но не передаём guard в async cleanup.
                let ctrl = controller_guard.clone();
                let sid = session_id.clone();
                // Drop синхронен; задача очистки не ожидается здесь.
                tokio::spawn(async move {
                    match ctrl.get_trace().await {
                        Ok(trace) => {
                            if let Err(e) = SessionPersist::save_session(&sid, trace) {
                                warn!("Failed to save session {}: {}", sid, e);
                            }
                        }
                        Err(e) => {
                            warn!("Failed to get trace for session {}: {}", sid, e);
                        }
                    }
                });
            }
            Self::Ephemeral {
                controller_guard,
                request_id,
                session_id,
            } => {
                info!(
                    "[{}] - {} Stream completed, destroying agent (ephemeral session)",
                    request_id,
                    colored_session_id(session_id)
                );

                // Clone before moving into async task
                let ctrl = controller_guard.clone();
                let sid = session_id.clone();
                tokio::spawn(async move {
                    // Save session to disk
                    match ctrl.get_trace().await {
                        Ok(trace) => {
                            if let Err(e) = SessionPersist::save_session(&sid, trace) {
                                warn!("Failed to save session {}: {}", sid, e);
                            }
                        }
                        Err(e) => {
                            warn!("Failed to get trace for session {}: {}", sid, e);
                        }
                    }

                    // Terminate the agent
                    // Ephemeral завершает живого агента после попытки сохранения trace.
                    let _ = ctrl.terminate().await;
                });
            }
        }
    }
}
