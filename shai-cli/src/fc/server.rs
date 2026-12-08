//! # Урок 193. UnixListener: потоки ОС, Mutex и границы истории
//!
//! ShaiSessionServer содержит Arc<Mutex<CommandHistory>>,
//! путь сокета, Arc<AtomicBool> остановки, отдельный Mutex
//! для pending_command и ёмкость вывода.
//! Это std::sync, не async Tokio Mutex. Потоки ОС могут
//! блокироваться при ожидании lock. Poison после panic
//! обрабатывается как прикладная ошибка или пропуск данных.
//! Два Mutex защищают отдельные значения, но не делают
//! совместное изменение атомарной транзакцией.
//!
//! start удаляет существующий путь и bind создаёт UnixListener.
//! Нет отдельной проверки, что прежний объект принадлежит
//! этому серверу. Путь строится в общем /tmp; явные права
//! сокета, приватный каталог и проверка peer credentials
//! не задаются. Защита зависит от ОС и umask.
//! Затем thread::spawn запускает accept loop; для каждого
//! соединения создаётся ещё один detached thread.
//! JoinHandle не сохраняются. Лимитов числа клиентов и
//! тайм-аутов обработки сообщения нет.
//! handle_client читает один frame, обрабатывает запрос,
//! пишет один ответ. Ошибка логируется в stderr.
//!
//! stop выставляет AtomicBool через Ordering::Relaxed.
//! Для отдельного флага достаточно атомарности доступа,
//! но это не публикация всех остальных данных или join.
//! Дополнительное connect будит блокирующий accept.
//! Если соединение не удалось, остановка не подтверждена.
//! После выхода accept loop удаляет путь; активные клиентские
//! потоки могут продолжать работу. Drop вызывает stop,
//! а не ждёт завершения этих потоков. Повторный start и
//! повторное использование имени не координируются отдельно.
//!
//! ## Атрибуция вывода
//!
//! add_output берёт lock истории и добавляет байты в последнюю
//! запись только при exit_code=None. Это эвристика, а не
//! корреляция вывода по отдельному ID процесса.
//! PTY вывод и IPC hooks приходят независимо: поздний вывод
//! может быть пропущен или отнесён к другой команде.
//! Фоновые процессы и shell prompts усложняют атрибуцию.
//!
//! PreCmd записывает pending=Some(cmd.clone()), затем отдельно
//! enqueue создаёт CommandEntry. PostCmd проверяет текст,
//! очищает pending даже при несовпадении, затем отдельно
//! устанавливает exit_code у последнего элемента.
//! Новый PreCmd между этими операциями может изменить запись.
//! Нет уникального ID команды и проверки последнего cmd
//! при обновлении. Clear очищает историю, но не pending.
//! Состояние одной команды не защищено одной транзакцией.
//! Длительность не вычисляется: вызывается только set_exit_code.
//!
//! ## Чтение и статистика
//!
//! GetAllCmd клонирует все записи, GetLastCmd разворачивает
//! итератор, берёт n, снова разворачивает для исходного порядка
//! и клонирует результат. При n больше len возвращаются все.
//! Это снимок истории, не поток обновлений.
//! Status считает успешные через is_success (None считается
//! успехом), failed=total-successful.
//! Суммируются только Some(duration_ms), но знаменатель —
//! все команды. При непустой истории без длительностей
//! получается Some(0), не None; среднее может быть искажено.
//! Все запросы, включая Clear и PreCmd/PostCmd, доступны
//! после соединения без дополнительной проверки прав.
//! Нужны согласованная модель состояния, квоты клиентов,
//! проверка доступа и управляемое завершение сервера.
//! Исходная логика сохранена, сервер не запускался.

use std::os::unix::net::{UnixListener, UnixStream};
use std::path::Path;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex};
use std::thread;

use crate::fc::history::{CommandEntry, CommandHistory};
use crate::fc::protocol::{ResponseData, ShaiProtocol, ShaiRequest, ShaiResponse};
use ringbuffer::RingBuffer;

/// Socket server for serving command history data
pub struct ShaiSessionServer {
    history: Arc<Mutex<CommandHistory>>,
    socket_path: String,
    shutdown: Arc<AtomicBool>,
    pending_command: Arc<Mutex<Option<String>>>,
    output_buffer_size: usize,
}

impl ShaiSessionServer {
    pub fn new(session_id: &str, history_size: usize, output_buffer_size: usize) -> Self {
        Self {
            history: Arc::new(Mutex::new(CommandHistory::new(history_size))),
            socket_path: format!("/tmp/shai_history_{}", session_id),
            shutdown: Arc::new(AtomicBool::new(false)),
            pending_command: Arc::new(Mutex::new(None)),
            output_buffer_size,
        }
    }

    pub fn stop(&self) {
        // Атомарный флаг остановки, не ожидание завершения потоков.
        self.shutdown.store(true, Ordering::Relaxed);
        let _ = UnixStream::connect(&self.socket_path);
    }

    pub fn start(&self) -> Result<(), Box<dyn std::error::Error>> {
        if Path::new(&self.socket_path).exists() {
            std::fs::remove_file(&self.socket_path)?;
        }

        // Unix socket; отдельная проверка прав клиента здесь отсутствует.
        let listener = UnixListener::bind(&self.socket_path)?;
        let history = Arc::clone(&self.history);
        let socket_path = self.socket_path.clone();
        let shutdown = Arc::clone(&self.shutdown);
        let pending_command = Arc::clone(&self.pending_command);
        let output_buffer_size = self.output_buffer_size;

        thread::spawn(move || {
            for stream in listener.incoming() {
                if shutdown.load(Ordering::Relaxed) {
                    break;
                }

                match stream {
                    Ok(stream) => {
                        let history = Arc::clone(&history);
                        let pending_command = Arc::clone(&pending_command);
                        let output_buffer_size = output_buffer_size;
                        thread::spawn(move || {
                            if let Err(e) = Self::handle_client(
                                stream,
                                history,
                                pending_command,
                                output_buffer_size,
                            ) {
                                eprintln!("Error handling client: {}", e);
                            }
                        });
                    }
                    Err(_) => break,
                }
            }

            let _ = std::fs::remove_file(&socket_path);
        });

        Ok(())
    }

    pub fn add_output(&self, data: &[u8]) {
        if let Ok(mut history) = self.history.lock() {
            if let Some(last_entry) = history.back_mut() {
                if last_entry.exit_code.is_none() {
                    last_entry.add_output(data);
                }
            }
        }
    }

    fn handle_client(
        mut stream: UnixStream,
        history: Arc<Mutex<CommandHistory>>,
        pending_command: Arc<Mutex<Option<String>>>,
        output_buffer_size: usize,
    ) -> Result<(), Box<dyn std::error::Error>> {
        let request = ShaiProtocol::read_request(&mut stream)?;

        let response =
            Self::process_request(request, &history, &pending_command, output_buffer_size);
        ShaiProtocol::write_response(&mut stream, &response)?;

        Ok(())
    }

    fn process_request(
        request: ShaiRequest,
        history_ref: &Arc<Mutex<CommandHistory>>,
        pending_command_ref: &Arc<Mutex<Option<String>>>,
        output_buffer_size: usize,
    ) -> ShaiResponse {
        match request {
            ShaiRequest::GetAllCmd => {
                let history = match history_ref.lock() {
                    Ok(h) => h,
                    Err(_) => {
                        return ShaiResponse::Error {
                            message: "Lock error".to_string(),
                        }
                    }
                };

                let entries: Vec<CommandEntry> = history.iter().cloned().collect();

                ShaiResponse::Ok {
                    data: ResponseData::Commands(entries),
                }
            }

            ShaiRequest::GetLastCmd { n } => {
                let history = match history_ref.lock() {
                    Ok(h) => h,
                    Err(_) => {
                        return ShaiResponse::Error {
                            message: "Lock error".to_string(),
                        }
                    }
                };

                let entries: Vec<CommandEntry> = history
                    .iter()
                    .rev()
                    .take(n)
                    .collect::<Vec<_>>()
                    .into_iter()
                    .rev()
                    .cloned()
                    .collect();

                ShaiResponse::Ok {
                    data: ResponseData::Commands(entries),
                }
            }

            ShaiRequest::Clear => match history_ref.lock() {
                Ok(mut history) => {
                    history.clear();
                    ShaiResponse::Ok {
                        data: ResponseData::Empty,
                    }
                }
                Err(_) => ShaiResponse::Error {
                    message: "Lock error".to_string(),
                },
            },

            ShaiRequest::Status => {
                let history = match history_ref.lock() {
                    Ok(h) => h,
                    Err(_) => {
                        return ShaiResponse::Error {
                            message: "Lock error".to_string(),
                        }
                    }
                };

                let all_commands: Vec<&CommandEntry> = history.iter().collect();
                let total = all_commands.len();
                let successful = all_commands.iter().filter(|e| e.is_success()).count();
                let failed = total - successful;

                let avg_duration = if total > 0 {
                    let total_duration: u64 =
                        all_commands.iter().filter_map(|e| e.duration_ms).sum();
                    Some(total_duration / total as u64)
                } else {
                    None
                };

                let stats = crate::fc::history::HistoryStats {
                    total_commands: total,
                    successful_commands: successful,
                    failed_commands: failed,
                    average_duration_ms: avg_duration,
                };
                ShaiResponse::Ok {
                    data: ResponseData::Stats(stats),
                }
            }

            ShaiRequest::PreCmd { cmd } => {
                // Store the pending command and add it to history
                match pending_command_ref.lock() {
                    Ok(mut pending) => *pending = Some(cmd.clone()),
                    Err(_) => {
                        return ShaiResponse::Error {
                            message: "Lock error".to_string(),
                        }
                    }
                }

                match history_ref.lock() {
                    Ok(mut history) => {
                        let entry = CommandEntry::new(cmd, output_buffer_size);
                        history.enqueue(entry);
                        ShaiResponse::Ok {
                            data: ResponseData::Empty,
                        }
                    }
                    Err(_) => ShaiResponse::Error {
                        message: "Lock error".to_string(),
                    },
                }
            }

            ShaiRequest::PostCmd { cmd, exit_code } => {
                // Verify the command matches the pending one
                let pending_matches = match pending_command_ref.lock() {
                    Ok(mut pending) => {
                        let matches = pending.as_ref() == Some(&cmd);
                        *pending = None; // Clear pending command
                        matches
                    }
                    Err(_) => {
                        return ShaiResponse::Error {
                            message: "Lock error".to_string(),
                        }
                    }
                };

                if !pending_matches {
                    return ShaiResponse::Error {
                        message: "PostCmd command doesn't match pending PreCmd".to_string(),
                    };
                }

                // Update the last command with exit code and duration
                match history_ref.lock() {
                    Ok(mut history) => {
                        if let Some(last_entry) = history.back_mut() {
                            // Устанавливается код выхода, но не длительность.
                            last_entry.set_exit_code(exit_code);
                        }
                        ShaiResponse::Ok {
                            data: ResponseData::Empty,
                        }
                    }
                    Err(_) => ShaiResponse::Error {
                        message: "Lock error".to_string(),
                    },
                }
            }
        }
    }
}

impl Drop for ShaiSessionServer {
    fn drop(&mut self) {
        self.stop();
    }
}
