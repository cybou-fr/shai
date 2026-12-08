// SPDX-License-Identifier: Apache-2.0
// SPDX-FileCopyrightText: OVH SAS

//! # Урок 73. Frontmatter: метаданные Markdown и простой парсер
//!
//! Frontmatter — блок метаданных в начале текстового документа,
//! обычно отделённый строками из трёх дефисов. В SHAI нужны имя
//! и описание для обнаружения Skills и промптов. Эта функция
//! реализует узкий собственный формат, а не полноценный YAML-парсер.
//!
//! parse_frontmatter получает &str и возвращает Option<(String, String)>:
//! Some содержит кортеж имени и описания, None означает, что подходящие
//! метаданные не извлечены. trim_start возвращает заимствованный срез
//! без начальных пробельных символов. starts_with проверяет префикс,
//! но не требует, чтобы открывающий разделитель занимал отдельную строку.
//! &trimmed[3..] берёт байтовый срез после трёх ASCII-дефисов.
//! find("\n---") возвращает Option<usize> позиции закрывающего
//! префикса, ? над Option немедленно возвращает None при отсутствии.
//! Он тоже не проверяет полную строку разделителя.
//!
//! Цикл lines() заимствует строки; trim убирает окружающие пробелы.
//! let line = line.trim() затеняет имя, не меняя исходное содержимое.
//! strip_prefix("name:") возвращает остаток строки либо None.
//! trim_matches('"') удаляет кавычки на краях, но не разбирает
//! экранирование или вложенные YAML-значения.
//! to_string создаёт владеющее значение для возврата.
//! Повторяющийся ключ перезаписывает предыдущий; неизвестные ключи
//! игнорируются. Пустое name отклоняется, description может быть пустым.
//!
//! Тесты проверяют обычные метаданные, отсутствие блока, кавычки,
//! отсутствие имени и пустой документ. Многострочные YAML-значения,
//! комментарии, дубли ключей и строгая проверка разделителей не
//! реализованы как полноценный синтаксис YAML. Парсер метаданных
//! не устанавливает доверенность содержания документа.
//! Сборка и тесты не выполнялись.

/// Parse frontmatter from a markdown file content.
///
/// Frontmatter format:
/// ```
/// ---
/// name: My Name
/// description: A short description
/// ---
/// # Rest of the file...
/// ```
// Узкий строковый парсер, не универсальная реализация YAML.
pub fn parse_frontmatter(content: &str) -> Option<(String, String)> {
    // trim_start возвращает ссылку на часть исходного текста.
    let trimmed = content.trim_start();
    if !trimmed.starts_with("---") {
        return None;
    }

    let rest = &trimmed[3..];
    // ? над Option завершает функцию при отсутствии разделителя.
    let end = rest.find("\n---")?;
    let frontmatter = &rest[..end];

    let mut name = String::new();
    let mut description = String::new();

    // Обрабатываем метаданные построчно, игнорируя неизвестные ключи.
    for line in frontmatter.lines() {
        let line = line.trim();
        if let Some(val) = line.strip_prefix("name:") {
            name = val.trim().trim_matches('"').to_string();
        } else if let Some(val) = line.strip_prefix("description:") {
            description = val.trim().trim_matches('"').to_string();
        }
    }

    if name.is_empty() {
        return None;
    }

    // Возвращаем две владеющие строки в кортеже.
    Some((name, description))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_parse_frontmatter_with_metadata() {
        let content = r#"---
name: my-skill
description: A test skill
---

# My Skill

Some content here.
"#;
        let result = parse_frontmatter(content);
        assert!(result.is_some());
        let (name, desc) = result.unwrap();
        assert_eq!(name, "my-skill");
        assert_eq!(desc, "A test skill");
    }

    #[test]
    fn test_parse_frontmatter_no_frontmatter() {
        let content = "# Just a heading\n\nNo frontmatter here.";
        let result = parse_frontmatter(content);
        assert!(result.is_none());
    }

    #[test]
    fn test_parse_frontmatter_quoted_values() {
        let content =
            "---\nname: \"quoted-name\"\ndescription: \"A quoted description\"\n---\n# Body";
        let result = parse_frontmatter(content);
        assert!(result.is_some());
        let (name, desc) = result.unwrap();
        assert_eq!(name, "quoted-name");
        assert_eq!(desc, "A quoted description");
    }

    #[test]
    fn test_parse_frontmatter_missing_name() {
        let content = "---\ndescription: No name\n---\n# Body";
        let result = parse_frontmatter(content);
        assert!(result.is_none());
    }

    #[test]
    fn test_parse_frontmatter_empty() {
        let result = parse_frontmatter("");
        assert!(result.is_none());
    }
}
