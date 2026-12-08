//! # Урок 191. UnixStream-клиент: синхронный RPC
//!
//! ShaiSessionClient хранит String пути /tmp/shai_history_<id>.
//! new лишь формирует имя, не подключается и не проверяет ID.
//! session_exists проверяет Path::exists, а не тип файла,
//! доступность сервера или личность другой стороны.
//! Устаревший socket path может существовать после остановки.
//!
//! Каждый метод открывает отдельный UnixStream::connect,
//! пишет один ShaiRequest и читает один ShaiResponse.
//! Это простой синхронный request/response RPC.
//! map_err заменяет исходную ошибку connect общим сообщением,
//! поэтому причина errno теряется. ? распространяет остальные
//! ошибки транспорта/сериализации вызывающему.
//! match отдельно проверяет прикладной Error и ожидаемый Ok.
//! Для GetAllCmd/GetLastCmd ожидается Commands, для Status — Stats.
//! Clear, PreCmd, PostCmd принимают любой Ok без проверки data.
//! Аргументы cmd копируются из &str в владеющий String.
//!
//! Пустой Vec команд превращается в AllocRingBuffer::new(1),
//! а не буфер нулевой ёмкости. Непустой Vec преобразуется
//! через Into; исходная ёмкость серверного буфера не передаётся.
//! Это локальная копия истории, не живое заимствование.
//! Обычный Drop UnixStream закрывает дескриптор соединения.
//!
//! Методы блокирующие: вызов из async-функции без отдельной
//! изоляции может задержать Tokio worker. Нет тайм-аутов
//! подключения/чтения/записи, повторов или проверки peer credentials.
//! Права на путь зависят от файловой системы и настройки сервера.
//! ID и наличие сокета не заменяют аутентификацию.
//! История может включать команды с секретами и вывод файлов.
//! Не следует отправлять её в LLM без проверки содержимого.
//! Поведение клиента сохранено, IPC не запускался.

use std::os::unix::net::UnixStream;
use std::path::Path;

use ringbuffer::AllocRingBuffer;

use crate::fc::history::{CommandEntry, CommandHistory, HistoryStats};
use crate::fc::protocol::{ResponseData, ShaiProtocol, ShaiRequest, ShaiResponse};

/// Client for querying the command history via Unix socket
pub struct ShaiSessionClient {
    socket_path: String,
}

impl ShaiSessionClient {
    pub fn new(session_id: &str) -> Self {
        let socket_path = format!("/tmp/shai_history_{}", session_id);
        Self { socket_path }
    }

    pub fn get_last_commands(
        &self,
        n: usize,
    ) -> Result<CommandHistory, Box<dyn std::error::Error>> {
        let mut stream = UnixStream::connect(&self.socket_path)
            .map_err(|_| "Could not connect to SHAI history session (is server running?)")?;

        let request = ShaiRequest::GetLastCmd { n };
        ShaiProtocol::write_request(&mut stream, &request)?;

        let response = ShaiProtocol::read_response(&mut stream)?;

        match response {
            ShaiResponse::Ok {
                data: ResponseData::Commands(entries),
            } => {
                if entries.is_empty() {
                    Ok(AllocRingBuffer::new(1))
                } else {
                    Ok(entries.into())
                }
            }
            ShaiResponse::Ok { .. } => Err("Unexpected response type".into()),
            ShaiResponse::Error { message } => Err(message.into()),
        }
    }

    #[allow(dead_code)] // used by tests
    pub fn get_all_commands(&self) -> Result<CommandHistory, Box<dyn std::error::Error>> {
        let mut stream = UnixStream::connect(&self.socket_path)
            .map_err(|_| "Could not connect to SHAI history session (is server running?)")?;

        let request = ShaiRequest::GetAllCmd;
        ShaiProtocol::write_request(&mut stream, &request)?;

        let response = ShaiProtocol::read_response(&mut stream)?;

        match response {
            ShaiResponse::Ok {
                data: ResponseData::Commands(entries),
            } => {
                if entries.is_empty() {
                    Ok(AllocRingBuffer::new(1))
                } else {
                    Ok(entries.into())
                }
            }
            ShaiResponse::Ok { .. } => Err("Unexpected response type".into()),
            ShaiResponse::Error { message } => Err(message.into()),
        }
    }

    #[allow(dead_code)] // used by tests
    pub fn clear(&self) -> Result<(), Box<dyn std::error::Error>> {
        let mut stream = UnixStream::connect(&self.socket_path)
            .map_err(|_| "Could not connect to SHAI history session (is server running?)")?;

        let request = ShaiRequest::Clear;
        ShaiProtocol::write_request(&mut stream, &request)?;

        let response = ShaiProtocol::read_response(&mut stream)?;

        match response {
            ShaiResponse::Ok { .. } => Ok(()),
            ShaiResponse::Error { message } => Err(message.into()),
        }
    }

    #[allow(dead_code)] // used by tests
    pub fn get_status(&self) -> Result<HistoryStats, Box<dyn std::error::Error>> {
        let mut stream = UnixStream::connect(&self.socket_path)
            .map_err(|_| "Could not connect to SHAI history session (is server running?)")?;

        let request = ShaiRequest::Status;
        ShaiProtocol::write_request(&mut stream, &request)?;

        let response = ShaiProtocol::read_response(&mut stream)?;

        match response {
            ShaiResponse::Ok {
                data: ResponseData::Stats(stats),
            } => Ok(stats),
            ShaiResponse::Ok { .. } => Err("Unexpected response type".into()),
            ShaiResponse::Error { message } => Err(message.into()),
        }
    }

    pub fn pre_command(&self, cmd: &str) -> Result<(), Box<dyn std::error::Error>> {
        let mut stream = UnixStream::connect(&self.socket_path)
            .map_err(|_| "Could not connect to SHAI history session (is server running?)")?;

        let request = ShaiRequest::PreCmd {
            cmd: cmd.to_string(),
        };
        ShaiProtocol::write_request(&mut stream, &request)?;

        let response = ShaiProtocol::read_response(&mut stream)?;

        match response {
            ShaiResponse::Ok { .. } => Ok(()),
            ShaiResponse::Error { message } => Err(message.into()),
        }
    }

    pub fn post_command(
        &self,
        exit_code: i32,
        cmd: &str,
    ) -> Result<(), Box<dyn std::error::Error>> {
        let mut stream = UnixStream::connect(&self.socket_path)
            .map_err(|_| "Could not connect to SHAI history session (is server running?)")?;

        let request = ShaiRequest::PostCmd {
            cmd: cmd.to_string(),
            exit_code,
        };
        ShaiProtocol::write_request(&mut stream, &request)?;

        let response = ShaiProtocol::read_response(&mut stream)?;

        match response {
            ShaiResponse::Ok { .. } => Ok(()),
            ShaiResponse::Error { message } => Err(message.into()),
        }
    }

    pub fn session_exists(&self) -> bool {
        Path::new(&self.socket_path).exists()
    }
}
