//! # Урок 87. Загрузка навыка по имени: от схемы до ToolResult
//!
//! SkillToolParams содержит String name; JsonSchema описывает
//! аргумент для LLM, Deserialize читает его из JSON.
//! SkillTool — unit-like struct без полей. #[tool] создаёт
//! интерфейсы Tool и ToolDescription, а new возвращает Self.
//! В атрибуте не задан список capabilities; текущий макрос
//! создаёт пустой список, который слой исполнения разрешает
//! без дополнительного интерактивного согласования.
//! Это загрузка текста, а не непосредственный запуск процедуры.
//!
//! execute проверяет, не пусто ли имя после trim.
//! discover_skills снова перечисляет доступные инструкции,
//! а iter().find(...) ищет первое точное совпадение имени.
//! Сравнение чувствительно к регистру; внешние пробелы запроса
//! игнорируются. Это выбор из каталога, не произвольное открытие
//! пути, переданного непосредственно моделью.
//!
//! match по Option<&SkillInfo> отделяет найденный навык от
//! отсутствующего. Для встроенного Some(embedded) копируется
//! статический текст; для None используется fs::read_to_string
//! с ранее обнаруженным путём. Ошибка чтения становится
//! ToolResult::Error с диагностикой. Дисковое чтение синхронно,
//! несмотря на async-сигнатуру. Путь не фиксирует версию файла:
//! содержимое может измениться между обнаружением и загрузкой.
//!
//! strip_frontmatter удаляет метаданные через starts_with,
//! find и байтовый срез. Здесь trim_start удаляет все начальные
//! пробельные символы тела, в отличие от промптов, где удаляются
//! только LF. Неполный блок возвращается неизменённым.
//! Функция не разбирает полноценный YAML; одинаковые алгоритмы
//! в разных файлах могут расходиться в пограничных случаях.
//! ToolResult::success получает только тело, хотя описание
//! инструмента обещает полный SKILL.md. При неизвестном имени
//! возвращается список доступных имён, собранный через map/collect.
//!
//! Встроенные и дисковые инструкции — текст, который модель
//! интерпретирует в контексте. Загрузка не означает выдачу
//! разрешения на команды, сеть или файловую запись.
//! Размер тела явно не ограничен в данном методе; provenance,
//! согласие на действия и защита от prompt injection требуют
//! отдельного контроля. Текст результата не должен самостоятельно
//! повышать полномочия агента.
//!
//! Тесты проверяют удаление метаданных, пустое/несуществующее имя
//! и получение memory. Последний сценарий использует реальное
//! обнаружение, поэтому одноимённый пользовательский навык может
//! затенить встроенный и изменить ожидаемый результат.
//! Тесты в этом проходе не запускались.

use std::fs;

use crate::tools::tool;
use crate::tools::types::ToolResult;
use schemars::JsonSchema;
use serde::{Deserialize, Serialize};

use super::discovery::discover_skills;

/// Parameters for loading a skill by name.
#[derive(Debug, Clone, Serialize, Deserialize, JsonSchema)]
// Модель выбирает имя из каталога, а не передаёт путь напрямую.
pub struct SkillToolParams {
    /// The name of the skill to load.
    pub name: String,
}

/// SkillTool — load a skill's full SKILL.md body on demand.
///
/// Only the skill catalog (name + description) is injected into the system
/// prompt. This tool loads the full body when the model decides it needs
/// the detailed instructions.
#[derive(Clone)]
pub struct SkillTool;

#[tool(
    name = "skill",
    description = r#"Load and display the full instructions of a named skill. Use this when you need the detailed procedure described by a skill from the catalog. Returns the full SKILL.md content.

**Examples:**
```json
{"name": "my-skill-name"}
```
"#
)]
impl SkillTool {
    pub fn new() -> Self {
        Self
    }

    async fn execute(&self, params: SkillToolParams) -> ToolResult {
        // trim не изменяет String; проверяется заимствованный срез.
        if params.name.trim().is_empty() {
            return ToolResult::error("Skill name cannot be empty".to_string());
        }

        // Повторно разрешаем имя согласно текущим приоритетам.
        let skills = discover_skills();
        let skill = skills.iter().find(|s| s.name == params.name.trim());

        match skill {
            Some(skill_info) => {
                // Built-in skills are embedded in the binary; disk skills are read on demand
                // Some означает встроенный текст, None — чтение с диска.
                let content = match skill_info.content {
                    Some(embedded) => embedded.to_string(),
                    None => match fs::read_to_string(&skill_info.path) {
                        Ok(c) => c,
                        Err(e) => {
                            return ToolResult::error(format!(
                                "Failed to read skill file '{}': {}",
                                skill_info.path.display(),
                                e
                            ));
                        }
                    },
                };

                // Strip the frontmatter — return only the body after the closing `---`
                // Возвращаем тело инструкции, не её метаданные.
                let body = strip_frontmatter(&content);
                ToolResult::success(body)
            }
            None => {
                // Копируем имена для диагностического сообщения.
                let available: Vec<String> = skills.iter().map(|s| s.name.clone()).collect();
                ToolResult::error(format!(
                    "Skill '{}' not found. Available skills: {}",
                    params.name,
                    if available.is_empty() {
                        "(none)".to_string()
                    } else {
                        available.join(", ")
                    }
                ))
            }
        }
    }
}

impl Default for SkillTool {
    fn default() -> Self {
        Self::new()
    }
}

/// Remove YAML frontmatter (``---\n...\n---``) from the beginning of a SKILL.md.
fn strip_frontmatter(content: &str) -> String {
    let trimmed = content.trim_start();
    if !trimmed.starts_with("---") {
        return content.to_string();
    }

    let rest = &trimmed[3..];
    if let Some(end) = rest.find("\n---") {
        let after_frontmatter = &rest[end + 4..];
        // Skip the trailing newline(s) after the closing ---
        // Удаляются все начальные пробельные символы тела.
        return after_frontmatter.trim_start().to_string();
    }

    // Malformed frontmate — return as-is
    content.to_string()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_strip_frontmatter_with_metadata() {
        let content = "---\nname: my-skill\ndescription: test\n---\n# My Skill\n\nBody content";
        let result = strip_frontmatter(content);
        assert!(result.contains("# My Skill"));
        assert!(result.contains("Body content"));
        assert!(!result.contains("name:"));
    }

    #[test]
    fn test_strip_frontmatter_without_frontmatter() {
        let content = "# Just a heading\n\nNo frontmatter";
        let result = strip_frontmatter(content);
        assert_eq!(result, "# Just a heading\n\nNo frontmatter");
    }

    #[tokio::test]
    async fn test_skill_tool_empty_name_rejected() {
        let tool = SkillTool::new();
        let result = tool
            .execute(SkillToolParams {
                name: "   ".to_string(),
            })
            .await;
        assert!(result.is_error());
    }

    #[tokio::test]
    async fn test_skill_tool_nonexistent_skill() {
        let tool = SkillTool::new();
        let result = tool
            .execute(SkillToolParams {
                name: "nonexistent-skill-xyz".to_string(),
            })
            .await;
        assert!(result.is_error());
    }

    #[tokio::test]
    // Реальное обнаружение может выбрать одноимённый дисковый навык.
    async fn test_skill_tool_loads_builtin_memory_skill() {
        let tool = SkillTool::new();
        let result = tool
            .execute(SkillToolParams {
                name: "memory".to_string(),
            })
            .await;
        match result {
            ToolResult::Success { output, .. } => {
                // Frontmatter must be stripped, body served from the embedded copy
                assert!(!output.contains("name: memory"));
                assert!(output.contains("MEMORY.md"));
            }
            other => panic!("expected success, got {:?}", other),
        }
    }
}
