// SPDX-License-Identifier: Apache-2.0
// SPDX-FileCopyrightText: OVH SAS

//! # Урок 83. Обнаружение промптов, приоритеты и сохранение выбора
//!
//! PromptInfo содержит имя, описание и PathBuf — владеющий путь ОС.
//! Serialize/Deserialize позволяют представить запись в JSON.
//! Debug служит для диагностики, Clone копирует строки и путь.
//! Метаданные описывают файл, но не содержат неизменяемого снимка его тела.
//!
//! ## Разбор текста и обнаружение
//!
//! parse_prompt_frontmatter делегирует работу общему парсеру:
//! он разбирает ограниченный формат name/description, не весь YAML.
//! strip_frontmatter реализован отдельно. trim_start заимствует
//! текст без начальных пробелов. starts_with и find ищут префиксы,
//! не строгие отдельные строки из трёх дефисов. Индексы 3 и end+4
//! пропускают ASCII-разделители; диапазон &rest[body_start..]
//! заимствует оставшийся текст. trim_start_matches('\n') удаляет
//! только начальные LF, а не все пробелы. При отсутствующем
//! закрывающем разделителе возвращается копия исходника.
//! Парсер метаданных и удаление блока не являются строгой
//! валидацией одного и того же формата.
//!
//! discover_prompts_in_dir получает &Path и возвращает Vec<PromptInfo>.
//! read_dir выдаёт Result итератора, каждый элемент также Result.
//! Ошибка открытия каталога даёт пустой список; flatten пропускает
//! ошибки отдельных элементов. Обход не рекурсивный.
//! path.is_file() проверяет тип записи, extension().is_some_and(...)
//! сравнивает расширение с "md". Это буквальная проверка регистра.
//! read_to_string читает целый UTF-8 файл даже для получения только
//! метаданных. При ошибке чтения файл пропускается.
//! Если имя не извлечено, file_stem даёт имя без расширения;
//! to_str возвращает Option, а fallback — "unknown".
//! Эти проверки не ограничивают размер и не устанавливают
//! доверенность файла или целевого объекта символической ссылки.
//!
//! ## Приоритеты областей
//!
//! discover_prompts сначала ищет git root, затем .shai/prompts.
//! Глобальная область находится в HOME/.config/shai/prompts:
//! в этом коде XDG_CONFIG_HOME не учитывается.
//! HashSet<String> хранит имена, уже обнаруженные в проекте.
//! Глобальный промпт с совпадающим именем пропускается.
//! Однако проектные промпты добавляются без проверки результата
//! seen_names.insert: одинаковые проектные имена могут повторяться.
//! Порядок read_dir не сортируется, а последующий find выберет
//! первое совпадение. Неоднозначность внутри проекта не разрешается
//! явным правилом. При отсутствии git root проектная область
//! не обнаруживается через текущий каталог.
//!
//! ## Сохранение и загрузка
//!
//! active_prompts_path возвращает Option<PathBuf> для файла
//! active_prompts.json под домашним каталогом. ? над Option
//! прерывает построение пути при отсутствии HOME.
//! save_active_prompts принимает &[String] — заимствованный срез
//! имён. ok_or_else превращает None в io::ErrorKind::NotFound.
//! create_dir_all создаёт каталог, to_string_pretty сериализует
//! список, map_err преобразует ошибку JSON в io::Error.
//! fs::write заменяет содержимое файла синхронно и не использует
//! атомарную замену через временный файл.
//! load_active_prompts_from_disk возвращает пустой Vec при любой
//! ошибке чтения или JSON; отсутствие выбора и повреждение файла
//! тем самым неразличимы.
//!
//! load_active_prompts повторно обнаруживает файлы, затем в порядке
//! переданных имён ищет первое соответствие через iter().find().
//! При успехе чтения тела сохраняет кортеж (name.clone(), body).
//! Несуществующее имя или ошибка чтения пропускаются.
//! Активное имя может указывать на изменившийся после выбора файл
//! или быть затенено одноимённым проектным промптом. Это выбор по
//! имени, не фиксация доверенного пути, версии или хеша.
//! Содержимое промпта не проверяется на семантическую безопасность.
//!
//! Тесты проверяют удаление frontmatter, обнаружение Markdown и
//! чтение тела. test_load_active_prompts создаёт временный каталог,
//! но глобальный discover_prompts() не получает этот каталог
//! аргументом и не перенастраивается в самом тесте. Поэтому тест
//! зависит от внешнего окружения, а его fixture не гарантирует
//! обнаружение файла. В этом проходе тесты не выполнялись.

use serde::{Deserialize, Serialize};
use std::path::{Path, PathBuf};

/// Metadata extracted from a prompt file's frontmatter.
#[derive(Debug, Clone, Serialize, Deserialize)]
// Метаданные обнаруженного файла, не снимок его содержимого.
pub struct PromptInfo {
    /// Prompt name (from frontmatter `name` or file stem)
    pub name: String,
    /// Short description (from frontmatter `description`)
    pub description: String,
    /// Full path to the prompt file
    pub path: PathBuf,
}

/// Parse a prompt file content to extract name and description from frontmatter.
///
/// Frontmatter format:
/// ```
/// ---
/// name: My Prompt
/// description: A short description
/// ---
/// # Rest of the file...
/// ```
fn parse_prompt_frontmatter(content: &str) -> Option<(String, String)> {
    crate::tools::frontmatter::parse_frontmatter(content)
}

/// Strip the frontmatter block from a prompt file content, returning only the body.
pub fn strip_frontmatter(content: &str) -> String {
    // Заимствуем текст после начальных пробелов без копирования.
    let trimmed = content.trim_start();
    if !trimmed.starts_with("---") {
        return content.to_string();
    }

    let rest = &trimmed[3..];
    let end = match rest.find("\n---") {
        Some(idx) => idx,
        None => return content.to_string(),
    };

    // Пропускаем четыре ASCII-байта: LF и три дефиса.
    let body_start = end + 4; // skip "\n---"
    let body = &rest[body_start..];
    body.trim_start_matches('\n').to_string()
}

/// Discover all prompts in a given directory.
/// Each `.md` file is considered a prompt.
fn discover_prompts_in_dir(dir: &Path) -> Vec<PromptInfo> {
    let mut prompts = Vec::new();

    // Ошибка открытия каталога представляется пустым результатом.
    let entries = match std::fs::read_dir(dir) {
        Ok(e) => e,
        Err(_) => return prompts,
    };

    // Пропускаем ошибки отдельных записей итератора.
    for entry in entries.flatten() {
        let path = entry.path();
        if !path.is_file() {
            continue;
        }

        if path.extension().is_some_and(|ext| ext == "md") {
            let content = match std::fs::read_to_string(&path) {
                Ok(c) => c,
                Err(_) => continue,
            };

            // При отсутствии метаданных используем имя файла.
            let (name, description) = match parse_prompt_frontmatter(&content) {
                Some(parsed) => parsed,
                None => {
                    // Fall back to file stem if no frontmatter
                    let file_stem = path
                        .file_stem()
                        .and_then(|n| n.to_str())
                        .unwrap_or("unknown")
                        .to_string();
                    (file_stem, String::new())
                }
            };

            prompts.push(PromptInfo {
                name,
                description,
                path: path.clone(),
            });
        }
    }

    prompts
}

/// Discover all prompts from both global (`~/.config/shai/prompts/`) and
/// project-local (`.shai/prompts/`) directories.
///
/// Project-local prompts take precedence (they shadow global prompts with the same name).
pub fn discover_prompts() -> Vec<PromptInfo> {
    let mut prompts = Vec::new();
    // Множество имён для приоритета между областями.
    let mut seen_names = std::collections::HashSet::new();

    // Project-local prompts first (higher priority)
    let git_root = crate::runners::coder::env::find_git_root();
    if let Some(root) = git_root {
        let project_prompts_dir = root.join(".shai").join("prompts");
        for prompt in discover_prompts_in_dir(&project_prompts_dir) {
            // Результат insert здесь игнорируется: дубли проекта не отбрасываются.
            seen_names.insert(prompt.name.clone());
            prompts.push(prompt);
        }
    }

    // Global prompts
    let home = std::env::var("HOME").ok();
    if let Some(home) = home {
        let global_prompts_dir = PathBuf::from(home)
            .join(".config")
            .join("shai")
            .join("prompts");
        for prompt in discover_prompts_in_dir(&global_prompts_dir) {
            if !seen_names.contains(&prompt.name) {
                seen_names.insert(prompt.name.clone());
                prompts.push(prompt);
            }
        }
    }

    prompts
}

/// Load the body of a prompt file, stripping the frontmatter.
pub fn load_prompt_body(path: &Path) -> Result<String, std::io::Error> {
    let content = std::fs::read_to_string(path)?;
    Ok(strip_frontmatter(&content))
}

/// Get the path to the active prompts persistence file.
fn active_prompts_path() -> Option<PathBuf> {
    let home = std::env::var("HOME").ok()?;
    Some(
        PathBuf::from(home)
            .join(".config")
            .join("shai")
            .join("active_prompts.json"),
    )
}

/// Save the list of active prompt names to disk so they persist across restarts.
pub fn save_active_prompts(names: &[String]) -> Result<(), std::io::Error> {
    let path = active_prompts_path().ok_or_else(|| {
        std::io::Error::new(
            std::io::ErrorKind::NotFound,
            "Could not determine home directory",
        )
    })?;
    if let Some(parent) = path.parent() {
        std::fs::create_dir_all(parent)?;
    }
    // Сериализуем только активные имена, не тела промптов.
    let content = serde_json::to_string_pretty(names)
        .map_err(|e| std::io::Error::new(std::io::ErrorKind::InvalidData, e.to_string()))?;
    std::fs::write(&path, content)?;
    Ok(())
}

/// Load the list of active prompt names from disk.
pub fn load_active_prompts_from_disk() -> Vec<String> {
    let path = match active_prompts_path() {
        Some(p) => p,
        None => return Vec::new(),
    };
    match std::fs::read_to_string(&path) {
        // Ошибка JSON неотличима от пустого списка.
        Ok(content) => serde_json::from_str(&content).unwrap_or_default(),
        Err(_) => Vec::new(),
    }
}

/// Load the bodies of active prompts by name.
/// Returns a vector of (name, body) pairs.
pub fn load_active_prompts(names: &[String]) -> Vec<(String, String)> {
    let prompts = discover_prompts();
    let mut result = Vec::new();

    for name in names {
        // Первое совпадение имени в заново обнаруженном каталоге.
        if let Some(prompt) = prompts.iter().find(|p| &p.name == name) {
            match load_prompt_body(&prompt.path) {
                Ok(body) => result.push((name.clone(), body)),
                Err(_) => continue,
            }
        }
    }

    result
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::fs;
    use tempfile::TempDir;

    #[test]
    fn test_strip_frontmatter() {
        let content = "---\nname: test\ndescription: test\n---\n\n# Body\n\nContent here.";
        let body = strip_frontmatter(content);
        assert!(body.starts_with("# Body"));
    }

    #[test]
    fn test_strip_frontmatter_no_frontmatter() {
        let content = "# Just a heading\n\nNo frontmatter here.";
        let body = strip_frontmatter(content);
        assert_eq!(body, content);
    }

    #[test]
    fn test_discover_prompts_in_dir() {
        let temp_dir = TempDir::new().unwrap();
        let temp_path = temp_dir.path();

        // Create a prompt file with frontmatter
        fs::write(
            temp_path.join("my-prompt.md"),
            "---\nname: my-prompt\ndescription: A test prompt\n---\n# My Prompt\n",
        )
        .unwrap();

        // Create another prompt without frontmatter
        fs::write(
            temp_path.join("another.md"),
            "# Another Prompt\n\nNo frontmatter.",
        )
        .unwrap();

        // Create a non-md file
        fs::write(temp_path.join("not-a-prompt.txt"), "Not a prompt").unwrap();

        let prompts = discover_prompts_in_dir(temp_path);
        assert_eq!(prompts.len(), 2);

        let names: Vec<&str> = prompts.iter().map(|p| p.name.as_str()).collect();
        assert!(names.contains(&"my-prompt"));
        assert!(names.contains(&"another"));
    }

    #[test]
    fn test_load_prompt_body() {
        let temp_dir = TempDir::new().unwrap();
        let temp_path = temp_dir.path();
        let file_path = temp_path.join("test.md");
        fs::write(
            &file_path,
            "---\nname: test\ndescription: test\n---\n# Body\n\nContent here.",
        )
        .unwrap();

        let body = load_prompt_body(&file_path).unwrap();
        assert!(body.starts_with("# Body"));
        assert!(body.contains("Content here."));
    }

    #[test]
    // Fixture находится в TempDir, но глобальный поиск не получает этот путь.
    fn test_load_active_prompts() {
        let temp_dir = TempDir::new().unwrap();
        let temp_path = temp_dir.path();

        fs::write(
            temp_path.join("caveman.md"),
            "---\nname: caveman\ndescription: Caveman mode\n---\nBe concise.",
        )
        .unwrap();

        let prompts = discover_prompts_in_dir(temp_path);
        let names: Vec<String> = prompts.iter().map(|p| p.name.clone()).collect();
        let loaded = load_active_prompts(&names);
        assert_eq!(loaded.len(), 1);
        assert_eq!(loaded[0].0, "caveman");
        assert!(loaded[0].1.contains("Be concise."));
    }
}
