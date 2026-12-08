//! # Урок 190. IPC: MessagePack, framing и порядок байтов
//!
//! ShaiRequest — enum команд протокола: PreCmd/PostCmd отмечают
//! границы выполнения, остальные варианты читают или очищают
//! историю. ShaiResponse разделяет Ok и Error на уровне данных.
//! Это не тот же Result, который возвращают операции чтения.
//! ResponseData — untagged enum: Serde выбирает вариант по
//! структуре, а не явному тегу; варианты могут быть неоднозначны.
//! В частности, стандартное компактное кодирование структур
//! MessagePack как массивов требует проверки совместимости
//! с untagged-десериализацией. Версия протокола не передаётся.
//!
//! UnixStream — двунаправленный поток байтов, не очередь
//! готовых сообщений. Один write не обязан соответствовать
//! одному read. Поэтому вводится framing: четыре байта длины
//! payload в little-endian, затем ровно столько байтов MessagePack.
//! Little-endian означает младший байт первым; для длины 258
//! префикс равен 02 01 00 00 в шестнадцатеричном представлении.
//! Этот префикс не является частью самого MessagePack.
//!
//! write_message<T: Serialize> — generic helper для обоих DTO.
//! T определяется при компиляции; ограничение Serialize требует
//! поддержку сериализации. &T не передаёт владение сообщением.
//! Serializer::new(&mut buf) пишет в растущий Vec<u8>.
//! buf.len() as u32 — непроверенное сужающее преобразование.
//! Если размер не помещается, заголовок не соответствует телу.
//! write_all повторяет частичные записи, пока весь буфер не
//! передан или не возникнет ошибка. flush не подтверждает,
//! что удалённый процесс обработал запрос.
//! Несколько параллельных писателей на одном сокете потребовали
//! бы отдельной синхронизации framing.
//!
//! read_exact заполняет весь len_buf или возвращает ошибку.
//! from_le_bytes преобразует четыре байта в u32; затем создаётся
//! vec![0u8; len]. Длина принимается без верхнего предела,
//! до проверки содержимого, что создаёт риск исчерпания памяти.
//! Отдельных read/write timeout здесь нет; неполный frame
//! может удерживать читающий поток. Десериализатор читает
//! из среза &buf[..]; нет явной проверки полного потребления
//! payload. MessagePack — бинарное представление, не шифрование,
//! а framing не обеспечивает целостность или аутентификацию.
//! Все ошибки I/O и Serde распространяются через ? в boxed Error.
//! Схема, порядок полей и тип usize также требуют согласованности
//! версий клиента и сервера. Исходный протокол сохранён.

use rmp_serde::{Deserializer, Serializer};
use serde::{Deserialize, Serialize};
use std::io::{Read, Write};
use std::os::unix::net::UnixStream;

use crate::fc::history::{CommandEntry, HistoryStats};

#[derive(Debug, Serialize, Deserialize)]
pub enum ShaiRequest {
    // send signals
    PreCmd { cmd: String },
    PostCmd { cmd: String, exit_code: i32 },

    // request data
    GetAllCmd,
    GetLastCmd { n: usize },
    Clear,
    Status,
}

#[derive(Debug, Serialize, Deserialize)]
pub enum ShaiResponse {
    Ok { data: ResponseData },
    Error { message: String },
}

#[derive(Debug, Serialize, Deserialize)]
#[serde(untagged)]
pub enum ResponseData {
    Commands(Vec<CommandEntry>),
    Stats(HistoryStats),
    Empty,
}

pub struct ShaiProtocol;

impl ShaiProtocol {
    pub fn write_request(
        stream: &mut UnixStream,
        request: &ShaiRequest,
    ) -> Result<(), Box<dyn std::error::Error>> {
        Self::write_message(stream, request)
    }

    pub fn read_request(
        stream: &mut UnixStream,
    ) -> Result<ShaiRequest, Box<dyn std::error::Error>> {
        Self::read_message_request(stream)
    }

    pub fn write_response(
        stream: &mut UnixStream,
        response: &ShaiResponse,
    ) -> Result<(), Box<dyn std::error::Error>> {
        Self::write_message(stream, response)
    }

    pub fn read_response(
        stream: &mut UnixStream,
    ) -> Result<ShaiResponse, Box<dyn std::error::Error>> {
        Self::read_message_response(stream)
    }

    // Generic write method - eliminates duplication for writing
    fn write_message<T: Serialize>(
        stream: &mut UnixStream,
        message: &T,
    ) -> Result<(), Box<dyn std::error::Error>> {
        let mut buf = Vec::new();
        message.serialize(&mut Serializer::new(&mut buf))?;

        // Write length prefix (4 bytes) then data
        // Четыре байта длины; as u32 не проверяет переполнение.
        stream.write_all(&(buf.len() as u32).to_le_bytes())?;
        stream.write_all(&buf)?;
        stream.flush()?;

        Ok(())
    }

    // Specific read method for requests
    fn read_message_request(
        stream: &mut UnixStream,
    ) -> Result<ShaiRequest, Box<dyn std::error::Error>> {
        // Read length prefix
        let mut len_buf = [0u8; 4];
        stream.read_exact(&mut len_buf)?;
        let len = u32::from_le_bytes(len_buf) as usize;

        // Read data
        // Размер поступает от peer без отдельного верхнего предела.
        let mut buf = vec![0u8; len];
        stream.read_exact(&mut buf)?;

        let mut de = Deserializer::new(&buf[..]);
        let request = ShaiRequest::deserialize(&mut de)?;

        Ok(request)
    }

    // Specific read method for responses
    fn read_message_response(
        stream: &mut UnixStream,
    ) -> Result<ShaiResponse, Box<dyn std::error::Error>> {
        // Read length prefix
        let mut len_buf = [0u8; 4];
        stream.read_exact(&mut len_buf)?;
        let len = u32::from_le_bytes(len_buf) as usize;

        // Read data
        let mut buf = vec![0u8; len];
        stream.read_exact(&mut buf)?;

        let mut de = Deserializer::new(&buf[..]);
        let response = ShaiResponse::deserialize(&mut de)?;

        Ok(response)
    }
}
