// SPDX-License-Identifier: Apache-2.0
// SPDX-FileCopyrightText: OVH SAS

//! # Урок 153. SessionPersist: сериализация, идентификаторы и атомарная замена
//!
//! SessionData — DTO сохранённой сессии: session_id, Option имени,
//! created_at, updated_at и Vec<ChatMessage>.
//! DateTime<Utc> хранит время с UTC, Serialize/Deserialize
//! преобразуют структуру в JSON. Это история сообщений,
//! а не снимок памяти всего агента. Здесь нет состояния
//! активного процесса, списка прав или схемы версий файла.
//! Debug и Clone работают с полной историей, включая
//! потенциально конфиденциальный контекст.
//!
//! ## Имена сессий
//!
//! generate_session_name_from_trace использует iter().find_map:
//! первое непустое текстовое User-сообщение даёт заголовок.
//! trim убирает окружающие пробелы, lines().next() берёт строку.
//! chars().count() и take(60) работают с Unicode scalar values,
//! не байтами или графемами. Многоточие увеличивает результат
//! до 61 char при усечении. Нетекстовые части пропускаются.
//! Имя может содержать приватный текст пользовательского запроса.
//!
//! generate_session_name использует SystemTime, наносекунды
//! после UNIX_EPOCH и приведение к u64. wrapping_mul выполняет
//! умножение с определённым циклическим переполнением;
//! остаток от деления на длину массива выбирает индекс.
//! Несмотря на комментарий о RNG, это детерминированная
//! функция от времени, а не криптографический генератор.
//! Списки имеют повтор noble, возможны одинаковые имена.
//! Имя — интерфейсная метка, не уникальный идентификатор.
//!
//! ## Проверка идентификатора и пути
//!
//! SessionPersist — unit-like struct без полей, методы статические.
//! PersistError стирает конкретный тип ошибки через Box<dyn Error
//! + Send + Sync>. validate_session_id требует непустой ASCII
//! идентификатор длиной до 128 байт, содержащий только буквы,
//! цифры, '-' и '_'. Поскольку символы ASCII, здесь байтовая
//! длина совпадает с количеством char.
//! Allowlist исключает разделители пути и точки, защищая
//! от непосредственного выхода через имя файла.
//! Ошибка InvalidInput не повторяет недоверенный ввод в тексте.
//! session_file_path проверяет id, присоединяет суффикс .json
//! и дополнительно вызывает Path::starts_with.
//! Это лексическая проверка компонентов, не canonicalize:
//! она не доказывает отсутствие symlink, подмены каталога
//! или гонки между проверкой и файловой операцией.
//! На Windows остаются вопросы зарезервированных имён
//! и регистронезависимых коллизий. Идентификатор также
//! не является механизмом авторизации доступа к чужой сессии.
//!
//! ## Конфигурация и запись
//!
//! is_enabled читает SHAI_SESSION_PERSIST_ENABLE; при отсутствии
//! или ошибке чтения persistence включена по умолчанию.
//! folder берёт SHAI_SESSION_PERSIST_FOLDER либо .shai/sessions
//! относительно рабочего каталога. Путь может быть задан
//! конфигурацией и не является гарантированно изолированным.
//! При отключённом persistence save возвращает Ok без записи,
//! даже не валидируя идентификатор.
//! При включённом проверка пути выполняется до обработки trace.
//! Пустой trace удаляет прежний файл, но ошибка удаления
//! игнорируется. Ok в этой ветке не подтверждает удаление.
//!
//! Для непустой истории создаётся каталог. Если файл уже
//! существует и успешно разбирается, сохраняются его created_at
//! и name, обновляется updated_at. Ошибка чтения/JSON
//! сбрасывает метаданные в новые даты и None, но не генерирует
//! новое имя. Для нового файла берётся заголовок из trace
//! или название на основе времени.
//! trace передаётся по значению и перемещается в SessionData.
//! serde_json::to_string_pretty создаёт полную строку JSON
//! в памяти. Нет ограничения размера или числа сообщений.
//!
//! Временный файл получает имя из UUID в том же каталоге.
//! fs::write записывает JSON, fs::rename заменяет целевой путь.
//! Это типичный шаблон атомарной публикации файла в пределах
//! подходящей файловой системы: читатель не должен видеть
//! половину нового JSON при успешной атомарной замене.
//! Однако атомарность rename не равна долговечности:
//! нет sync_all для файла и каталога, блокировки писателей,
//! проверки версии или очистки temp при ошибке rename.
//! Одновременные записи одного id могут потерять изменения.
//! Открытие временного файла не использует create_new.
//! Отдельные ограниченные права доступа и шифрование отсутствуют.
//! Все операции std::fs синхронные.
//!
//! ## Чтение, удаление и перечисление
//!
//! load_session при отключённой записи возвращает ошибку.
//! После проверки id и exists читает весь файл и разбирает JSON.
//! Внутренний session_id не сравнивается с запрошенным.
//! Успешный разбор не проверяет достоверность trace или
//! порядок всех сообщений. Загруженный контекст следует
//! считать данными, а не новым разрешением на действия.
//! delete_session возвращает (), при неправильном id просто
//! завершает работу; ошибки удаления лишь логируются.
//! Удаление файла не является гарантированным стиранием
//! всех копий на диске, в бэкапах и логах.
//!
//! list_sessions читает все записи с расширением json,
//! разбирает каждую полную историю и отбрасывает пустые trace.
//! Ошибки чтения логируются, ошибки JSON молча пропускаются.
//! Нет проверки имени файла против id DTO, ограничения
//! размера, числа файлов или отдельного чтения метаданных.
//! Чтение может следовать файловым ссылкам.
//! sort_by_key с Reverse(updated_at) сортирует новые сессии
//! раньше старых; это O(N log N) сравнений после загрузки.
//! Объём памяти зависит от суммарного размера историй.
//!
//! ## Тесты
//!
//! Проверяются допустимые и недопустимые форматы id,
//! save/load roundtrip и отказ от выхода за каталог, включая
//! ветку пустого trace. TempDir очищает временные данные при Drop.
//! Тест сохраняет прежние значения двух env и восстанавливает
//! их в конце, но panic до cleanup может оставить окружение
//! изменённым. Это глобальные настройки процесса.
//! Проверка roundtrip утверждает id и длину trace, но не
//! полное равенство всех данных. Не проверяются symlink,
//! конкурентная запись, долговечность, большие файлы
//! и восстановление после ошибки записи.
//! В данном проходе тесты не запускались.

use chrono::{DateTime, Utc};
use openai_dive::v1::resources::chat::ChatMessage;
use serde::{Deserialize, Serialize};
use std::fs;
use std::io::{self, ErrorKind};
use std::path::PathBuf;
use tracing::{debug, error};
use uuid::Uuid;

/// Session data stored on disk
#[derive(Debug, Clone, Serialize, Deserialize)]
// Храним историю и метаданные, но не весь runtime агента.
pub struct SessionData {
    pub session_id: String,
    pub name: Option<String>,
    pub created_at: DateTime<Utc>,
    pub updated_at: DateTime<Utc>,
    pub trace: Vec<ChatMessage>,
}

const ADJECTIVES: &[&str] = &[
    "swift", "clever", "bright", "calm", "eager", "fancy", "gentle", "happy", "jolly", "lively",
    "merry", "noble", "proud", "silly", "witty", "brave", "cosmic", "dazzling", "frosty", "golden",
    "lucky", "magic", "noble", "vivid",
];

const NOUNS: &[&str] = &[
    "otter", "falcon", "panda", "tiger", "wolf", "eagle", "fox", "bear", "lynx", "raven", "swan",
    "hawk", "lion", "owl", "panther", "whale", "comet", "river", "meadow", "canyon", "forest",
    "summit", "harbor", "glacier",
];

/// Derive a short title from the first user message in the trace.
/// If the trace is empty or has no user text, falls back to a random name.
fn generate_session_name_from_trace(trace: &[ChatMessage]) -> Option<String> {
    // Ищем первый подходящий текст, пропуская остальные сообщения.
    let first_user_text = trace.iter().find_map(|msg| match msg {
        openai_dive::v1::resources::chat::ChatMessage::User { content, .. } => match content {
            openai_dive::v1::resources::chat::ChatMessageContent::Text(t)
                if !t.trim().is_empty() =>
            {
                Some(t.trim())
            }
            _ => None,
        },
        _ => None,
    });

    match first_user_text {
        Some(text) => {
            // Take first line, trim to a reasonable length
            let title = text.lines().next().unwrap_or(text);
            let title = title.trim();
            if title.is_empty() {
                None
            } else {
                // Truncate to 60 chars and add ellipsis if needed
                let max_len = 60;
                // Считаем Unicode scalar values, а не UTF-8 байты.
                if title.chars().count() > max_len {
                    let truncated: String = title.chars().take(max_len).collect();
                    Some(format!("{}…", truncated))
                } else {
                    Some(title.to_string())
                }
            }
        }
        None => None,
    }
}

/// Generate a random fancy session name (adjective-noun).
fn generate_session_name() -> String {
    // Use thread-local RNG for simplicity; we don't need cryptographic randomness.
    use std::time::{SystemTime, UNIX_EPOCH};
    let seed = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .unwrap_or_default()
        .as_nanos();
    let seed = seed as u64;
    let adj = ADJECTIVES[(seed.wrapping_mul(2654435761) % ADJECTIVES.len() as u64) as usize];
    let noun = NOUNS[(seed.wrapping_mul(40503) % NOUNS.len() as u64) as usize];
    format!("{}-{}", adj, noun)
}

/// Handle session persistence to disk
pub struct SessionPersist;

type PersistError = Box<dyn std::error::Error + Send + Sync>;

/// Maximum length of a session id
const MAX_SESSION_ID_LEN: usize = 128;

/// Validate a session id before it is used in a filesystem path.
///
/// Session ids come from user-controlled inputs (HTTP path segments, CLI
/// arguments). Restricting them to `[A-Za-z0-9_-]` makes path traversal
/// structurally impossible. Generated ids (UUIDs, `resp_<uuid>`) comply.
fn validate_session_id(session_id: &str) -> Result<(), PersistError> {
    // Allowlist для имени файла: исключаем разделители и точки.
    let valid = !session_id.is_empty()
        && session_id.len() <= MAX_SESSION_ID_LEN
        && session_id
            .chars()
            .all(|c| c.is_ascii_alphanumeric() || c == '-' || c == '_');
    if valid {
        Ok(())
    } else {
        // Generic message: do not echo the (potentially hostile) input back
        Err(io::Error::new(ErrorKind::InvalidInput, "invalid session id").into())
    }
}

impl SessionPersist {
    /// Check if session persistence is enabled via environment variable
    pub fn is_enabled() -> bool {
        std::env::var("SHAI_SESSION_PERSIST_ENABLE")
            .map(|v| v.to_lowercase() == "true")
            .unwrap_or(true)
    }

    /// Get the folder path for session storage
    pub fn folder() -> PathBuf {
        std::env::var("SHAI_SESSION_PERSIST_FOLDER")
            .map(PathBuf::from)
            .unwrap_or_else(|_| PathBuf::from(".shai/sessions"))
    }

    /// Get the file path for a specific session, after validating the id.
    ///
    /// Defense in depth: beyond the charset validation, the joined path is
    /// checked to remain inside the session folder.
    fn session_file_path(session_id: &str) -> Result<PathBuf, PersistError> {
        validate_session_id(session_id)?;
        let folder = Self::folder();
        let path = folder.join(format!("{}.json", session_id));
        // Лексическая проверка пути не устраняет symlink и гонки.
        if !path.starts_with(&folder) {
            return Err(io::Error::new(
                ErrorKind::InvalidInput,
                "session id escapes session folder",
            )
            .into());
        }
        Ok(path)
    }

    /// Save a session to disk (atomic write using temp file)
    pub fn save_session(session_id: &str, trace: Vec<ChatMessage>) -> Result<(), PersistError> {
        if !Self::is_enabled() {
            return Ok(());
        }

        // Validate up-front so hostile ids never reach the filesystem,
        // including the empty-trace deletion branch below
        // Валидируем id до ветки удаления пустой истории.
        let file_path = Self::session_file_path(session_id)?;

        // Don't keep empty trace files around — delete if one already exists
        if trace.is_empty() {
            if file_path.exists() {
                let _ = fs::remove_file(&file_path);
            }
            return Ok(());
        }

        let folder = Self::folder();

        // Create directory if it doesn't exist
        if let Err(e) = fs::create_dir_all(&folder) {
            error!("Failed to create session directory: {}", e);
            return Err(e.into());
        }

        // Load existing data to preserve created_at and name, or create new
        let (created_at, updated_at, name) = if file_path.exists() {
            match fs::read_to_string(&file_path) {
                Ok(content) => match serde_json::from_str::<SessionData>(&content) {
                    Ok(existing) => (existing.created_at, Utc::now(), existing.name),
                    Err(_) => (Utc::now(), Utc::now(), None),
                },
                Err(_) => (Utc::now(), Utc::now(), None),
            }
        } else {
            // For new sessions, derive a title from the first user message,
            // falling back to a random name if none found.
            let name =
                generate_session_name_from_trace(&trace).unwrap_or_else(generate_session_name);
            (Utc::now(), Utc::now(), Some(name))
        };

        let session_data = SessionData {
            session_id: session_id.to_string(),
            name,
            created_at,
            updated_at,
            trace,
        };

        // Serialize to JSON
        // Сериализуем всю историю, включая потенциально чувствительный текст.
        let json = serde_json::to_string_pretty(&session_data)?;

        // Atomic write: write to temp file, then rename
        // Уникальное имя временного файла в том же каталоге.
        let temp_path = folder.join(format!("{}.tmp", Uuid::new_v4()));
        fs::write(&temp_path, json)?;
        // Публикация через rename; без fsync это не гарантия долговечности.
        fs::rename(&temp_path, &file_path)?;

        debug!("Session saved to disk: {}", file_path.display());
        Ok(())
    }

    /// Load a single session from disk by session_id
    /// Returns the session data if found, or an error if not found or failed to load
    pub fn load_session(session_id: &str) -> Result<SessionData, PersistError> {
        if !Self::is_enabled() {
            return Err(io::Error::other("Session persistence is not enabled").into());
        }

        let file_path = Self::session_file_path(session_id)?;

        // If file doesn't exist, return error
        if !file_path.exists() {
            debug!("Session file does not exist: {}", file_path.display());
            return Err(io::Error::new(
                ErrorKind::NotFound,
                format!("Session file not found: {}", session_id),
            )
            .into());
        }

        // Read and parse the session file
        let content = fs::read_to_string(&file_path)?;
        let session_data: SessionData = serde_json::from_str(&content)?;

        debug!("Loaded session from disk: {}", session_id);
        Ok(session_data)
    }

    /// Delete a session file from disk
    pub fn delete_session(session_id: &str) {
        if !Self::is_enabled() {
            return;
        }

        let Ok(file_path) = Self::session_file_path(session_id) else {
            debug!("Refusing to delete session with invalid id");
            return;
        };

        if file_path.exists() {
            match fs::remove_file(&file_path) {
                Ok(_) => debug!("Deleted session file: {}", file_path.display()),
                Err(e) => error!("Failed to delete session file {:?}: {}", file_path, e),
            }
        }
    }

    /// List all saved sessions IDs from disk
    pub fn list_sessions() -> Result<Vec<SessionData>, PersistError> {
        if !Self::is_enabled() {
            return Err(io::Error::other("Session persistence is not enabled").into());
        }

        let folder = Self::folder();
        if !folder.exists() {
            return Ok(Vec::new());
        }

        let mut sessions = Vec::new();
        for entry in fs::read_dir(&folder)? {
            let entry = entry?;
            let path = entry.path();
            if path.extension().is_some_and(|ext| ext == "json") {
                match fs::read_to_string(&path) {
                    Ok(content) => {
                        if let Ok(session_data) = serde_json::from_str::<SessionData>(&content) {
                            sessions.push(session_data);
                        }
                    }
                    Err(e) => {
                        error!("Failed to read session file {:?}: {}", path, e);
                    }
                }
            }
        }

        // Filter out sessions with empty traces
        let mut sessions: Vec<SessionData> = sessions
            .into_iter()
            .filter(|s| !s.trace.is_empty())
            .collect();

        // Sort by updated_at descending (most recent first)
        // Reverse меняет порядок сортировки на убывающий.
        sessions.sort_by_key(|b| std::cmp::Reverse(b.updated_at));
        Ok(sessions)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_validate_session_id_accepts_generated_formats() {
        assert!(validate_session_id(&Uuid::new_v4().to_string()).is_ok());
        assert!(validate_session_id(&format!("resp_{}", Uuid::new_v4())).is_ok());
        assert!(validate_session_id("abc-DEF_123").is_ok());
    }

    #[test]
    fn test_validate_session_id_rejects_hostile_ids() {
        let too_long = "x".repeat(MAX_SESSION_ID_LEN + 1);
        for id in [
            "../evil",
            "..",
            ".",
            "",
            "a/b",
            "a\\b",
            "foo.bar",
            "foo:bar",
            "id with space",
            &too_long,
        ] {
            assert!(validate_session_id(id).is_err(), "should reject {:?}", id);
        }
    }

    // Single test touches SHAI_SESSION_PERSIST_FOLDER to avoid env-var races
    // between parallel tests.
    #[test]
    fn test_session_persist_roundtrip_and_traversal() {
        let temp = tempfile::TempDir::new().unwrap();
        let prev_folder = std::env::var("SHAI_SESSION_PERSIST_FOLDER").ok();
        let prev_enable = std::env::var("SHAI_SESSION_PERSIST_ENABLE").ok();
        std::env::set_var("SHAI_SESSION_PERSIST_FOLDER", temp.path());
        std::env::set_var("SHAI_SESSION_PERSIST_ENABLE", "true");

        let id = Uuid::new_v4().to_string();
        let trace = vec![ChatMessage::User {
            content: openai_dive::v1::resources::chat::ChatMessageContent::Text(
                "hello".to_string(),
            ),
            name: None,
        }];

        // save -> load roundtrip
        SessionPersist::save_session(&id, trace.clone()).unwrap();
        let loaded = SessionPersist::load_session(&id).unwrap();
        assert_eq!(loaded.session_id, id);
        assert_eq!(loaded.trace.len(), 1);

        // delete removes the session
        SessionPersist::delete_session(&id);
        assert!(SessionPersist::load_session(&id).is_err());

        // traversal attempts are rejected and never touch the filesystem
        let outside = temp.path().parent().unwrap().join("evil.json");
        assert!(SessionPersist::save_session("../evil", trace.clone()).is_err());
        assert!(!outside.exists());
        assert!(!temp.path().join("evil.json").exists());
        assert!(SessionPersist::load_session("../../etc/passwd").is_err());
        SessionPersist::delete_session("../evil"); // no-op, must not panic

        // empty-trace save with a hostile id must not delete anything either
        assert!(SessionPersist::save_session("../evil", Vec::new()).is_err());

        // Cleanup
        match prev_folder {
            Some(v) => std::env::set_var("SHAI_SESSION_PERSIST_FOLDER", v),
            None => std::env::remove_var("SHAI_SESSION_PERSIST_FOLDER"),
        }
        match prev_enable {
            Some(v) => std::env::set_var("SHAI_SESSION_PERSIST_ENABLE", v),
            None => std::env::remove_var("SHAI_SESSION_PERSIST_ENABLE"),
        }
    }
}
