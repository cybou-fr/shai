//! # Урок 85. Встроенные ресурсы, include_str! и время жизни
//!
//! BuiltinSkill хранит fallback_name и content как &'static str.
//! Это ссылки на данные, доступные в течение жизни программы,
//! а не владеющие String, требующие отдельного выделения памяти.
//! Тип приватный: внешний код получает уже преобразованный SkillInfo.
//!
//! BUILTIN_SKILLS — константный срез структур. include_str! —
//! встроенный макрос Rust, читающий UTF-8 файл во время компиляции
//! и включающий его содержимое как &'static str в программу.
//! Путь относителен исходному файлу с вызовом макроса.
//! Если файл отсутствует или не является UTF-8, сборка не удастся.
//! Для изменения встроенного текста необходимо пересобрать бинарник;
//! изменение внешнего файла после сборки не меняет встроенные данные.
//!
//! Сейчас в срезе только memory. Проектно-специфичные примеры
//! не включаются в этот список. builtin_skills проходит по ссылкам
//! на элементы, разбирает метаданные и строит SkillInfo.
//! unwrap_or_else лениво использует запасное имя и пустое описание.
//! PathBuf::new — пустой путь, content: Some(skill.content)
//! позволяет загрузчику выбрать встроенный текст вместо диска.
//! Сам каталог возвращает Vec владеющих метаданных, но содержание
//! встроенной инструкции остаётся статической ссылкой.
//!
//! Встроенный источник имеет самый низкий приоритет, поэтому
//! одноимённый дисковый навык может его заменить при обнаружении.
//! Встроенность означает происхождение из сборки, а не абсолютную
//! безопасность или неизменность выбранной инструкции.
//!
//! Тесты проверяют наличие memory, описания и встроенного тела,
//! исключение проектных примеров и уникальность имён.
//! sort_unstable сортирует без гарантии сохранения порядка равных
//! элементов; dedup удаляет соседние повторы после сортировки.
//! Сравнение длин фиксирует отсутствие повторов в данном наборе.

use std::path::PathBuf;

use super::discovery::{parse_skill_frontmatter, SkillInfo};

/// A skill bundled inside the binary, keyed by directory name.
// Статические ссылки на встроенные данные.
struct BuiltinSkill {
    fallback_name: &'static str,
    content: &'static str,
}

/// Built-in skills, embedded at compile time.
///
/// Only generic, project-agnostic skills belong here: they ship with every
/// shai binary (no install step needed) and sit at the lowest priority tier —
/// a skill with the same name in `.shai/skills/` or `~/.config/shai/skills/`
/// shadows them. Shai/Rust-specific sample skills live in
/// `shai-core/examples/skills/` instead and are NOT embedded.
// include_str! считывает ресурс во время компиляции.
const BUILTIN_SKILLS: &[BuiltinSkill] = &[BuiltinSkill {
    fallback_name: "memory",
    content: include_str!("../../../skills/memory/SKILL.md"),
}];

/// List the built-in skills with frontmatter parsed.
pub fn builtin_skills() -> Vec<SkillInfo> {
    BUILTIN_SKILLS
        .iter()
        // Формируем владеющие метаданные вокруг статического текста.
        .map(|skill| {
            let (name, description) = parse_skill_frontmatter(skill.content)
                .unwrap_or_else(|| (skill.fallback_name.to_string(), String::new()));
            SkillInfo {
                name,
                description,
                path: PathBuf::new(),
                // Some позволяет загрузчику не обращаться к файловой системе.
                content: Some(skill.content),
            }
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_builtin_skills_are_embedded() {
        let skills = builtin_skills();
        let names: Vec<&str> = skills.iter().map(|s| s.name.as_str()).collect();
        assert!(names.contains(&"memory"), "memory skill must be built-in");
        // Every built-in has embedded content and a parsed description
        for skill in &skills {
            assert!(
                skill.content.is_some(),
                "{} has no embedded content",
                skill.name
            );
            assert!(
                !skill.description.is_empty(),
                "{} has no frontmatter description",
                skill.name
            );
        }
    }

    #[test]
    fn test_shai_specific_samples_are_not_builtin() {
        let skills = builtin_skills();
        let names: Vec<&str> = skills.iter().map(|s| s.name.as_str()).collect();
        for sample in ["code-review", "testing", "release", "rust-lint"] {
            assert!(
                !names.contains(&sample),
                "'{}' is a shai-specific sample and must stay in examples/, not built-in",
                sample
            );
        }
    }

    #[test]
    fn test_builtin_skill_names_are_unique() {
        let skills = builtin_skills();
        let mut names: Vec<&str> = skills.iter().map(|s| s.name.as_str()).collect();
        let total = names.len();
        // После сортировки повторяющиеся имена становятся соседними.
        names.sort_unstable();
        names.dedup();
        assert_eq!(names.len(), total, "duplicate built-in skill names");
    }
}
