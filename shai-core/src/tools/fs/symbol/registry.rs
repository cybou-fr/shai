//! # Урок 55. Реестр грамматик, Tree-sitter queries и macro_rules!
//!
//! LanguageRegistry связывает расширение файла с TagsConfiguration
//! и текстовым названием языка. HashMap<K,V> — ассоциативная
//! коллекция; поиск по ключу обычно эффективнее линейного обхода.
//! Ключи &'static str ссылаются на строковые литералы, которые
//! живут всё время программы. Значения TagsConfigEntry принадлежат
//! самому реестру. Приватный struct скрывает детали от потребителей.
//!
//! Грамматика описывает допустимые синтаксические конструкции языка.
//! Tree-sitter использует грамматику для построения дерева узлов,
//! а query сопоставляет шаблоны с узлами дерева. Это не regex над
//! всем исходным текстом: шаблон учитывает структуру синтаксиса.
//! TagsConfiguration объединяет язык и запросы для извлечения
//! символов. Bash использует собственный BASH_TAGS_QUERY:
//! function_definition и variable_assignment — виды узлов,
//! name: — именованное поле, (_) — любой именованный узел,
//! @name и @definition.function — именованные захваты.
//! #set! задаёт свойство шаблона, а не изменяет исходный файл.
//! Сырая строка r#"..."# позволяет хранить кавычки без экранирования.
//! Запрос переменных здесь не содержит ограничения на верхний уровень.
//!
//! macro_rules! — декларативный макрос Rust, отличный от процедурного
//! #[tool]. $ext:expr и другие параметры сопоставляются с выражениями;
//! => разделяет образец и шаблон генерируемого кода. При раскрытии
//! каждого register! создаётся вызов configs.insert. Это уменьшает
//! повторение, но не запускает динамическую регистрацию при импорте.
//! TagsConfiguration::new(...)? может завершить конструктор ошибкой;
//! Result<Self, Box<dyn Error>> допускает разные типы ошибок.
//! .into() преобразует экспортированную языковую константу в нужный
//! тип через Into/From. Некоторые расширения используют одну грамматику.
//!
//! config_for_path извлекает расширение и через Option::map возвращает
//! ссылку на хранящуюся конфигурацию. ? над Option возвращает None,
//! если расширение отсутствует или не преобразуется в &str.
//! is_some_and проверяет наличие и условие одним выражением.
//! Расширение сравнивается буквально, без приведения регистра.
//! TSX в текущем коде использует LANGUAGE_TYPESCRIPT, а не отдельную
//! грамматику TSX: соответствие JSX-синтаксису стоит проверять тестом.
//! Имя языка выбирается по расширению, не анализом содержимого.
//!
//! Тесты проверяют инициализацию, несколько поддерживаемых расширений,
//! отсутствие конфигурации для неизвестных файлов и имя языка.
//! Они не проверяют точность выделения символов каждого языка.
//! Смотрите outline.rs для фактического применения конфигурации.

use std::collections::HashMap;
use std::path::Path;
use tree_sitter_tags::TagsConfiguration;

/// Custom tags query for Bash — captures functions and top-level variables.
// Структурный запрос Tree-sitter, записанный как сырая строка Rust.
const BASH_TAGS_QUERY: &str = r#"
(function_definition
  name: (_) @name
  (#set! tag.kind "function")) @definition.function

(variable_assignment
  name: (_) @name
  (#set! tag.kind "constant")) @definition.constant
"#;

/// Registry mapping file extensions to tree-sitter tags configurations.
///
/// Each configuration knows how to parse a specific language and extract
/// symbol tags (functions, classes, methods, etc.) from source code.
// Карта владеет конфигурациями, ключи заимствуют статические литералы.
pub struct LanguageRegistry {
    configs: HashMap<&'static str, TagsConfigEntry>,
}

struct TagsConfigEntry {
    config: TagsConfiguration,
    language_name: &'static str,
}

impl LanguageRegistry {
    /// Create a new registry with all supported languages pre-loaded.
    pub fn new() -> Result<Self, Box<dyn std::error::Error>> {
        let mut configs = HashMap::new();

        // Декларативная генерация повторяющихся вставок в карту.
        macro_rules! register {
            ($ext:expr, $lang_name:expr, $language:expr, $query:expr) => {
                configs.insert(
                    $ext,
                    TagsConfigEntry {
                        // Ошибка конфигурации прерывает создание всего реестра через ?.
                        config: TagsConfiguration::new($language, $query, "")?,
                        language_name: $lang_name,
                    },
                );
            };
        }

        register!(
            "rs",
            "rust",
            tree_sitter_rust::LANGUAGE.into(),
            tree_sitter_rust::TAGS_QUERY
        );
        register!(
            "py",
            "python",
            tree_sitter_python::LANGUAGE.into(),
            tree_sitter_python::TAGS_QUERY
        );
        register!(
            "js",
            "javascript",
            tree_sitter_javascript::LANGUAGE.into(),
            tree_sitter_javascript::TAGS_QUERY
        );
        register!(
            "jsx",
            "javascript",
            tree_sitter_javascript::LANGUAGE.into(),
            tree_sitter_javascript::TAGS_QUERY
        );
        register!(
            "ts",
            "typescript",
            tree_sitter_typescript::LANGUAGE_TYPESCRIPT.into(),
            tree_sitter_typescript::TAGS_QUERY
        );
        register!(
            "tsx",
            "typescript",
            tree_sitter_typescript::LANGUAGE_TYPESCRIPT.into(),
            tree_sitter_typescript::TAGS_QUERY
        );
        register!(
            "go",
            "go",
            tree_sitter_go::LANGUAGE.into(),
            tree_sitter_go::TAGS_QUERY
        );
        register!(
            "rb",
            "ruby",
            tree_sitter_ruby::LANGUAGE.into(),
            tree_sitter_ruby::TAGS_QUERY
        );
        register!(
            "c",
            "c",
            tree_sitter_c::LANGUAGE.into(),
            tree_sitter_c::TAGS_QUERY
        );
        register!(
            "h",
            "c",
            tree_sitter_c::LANGUAGE.into(),
            tree_sitter_c::TAGS_QUERY
        );
        register!(
            "cpp",
            "cpp",
            tree_sitter_cpp::LANGUAGE.into(),
            tree_sitter_cpp::TAGS_QUERY
        );
        register!(
            "cc",
            "cpp",
            tree_sitter_cpp::LANGUAGE.into(),
            tree_sitter_cpp::TAGS_QUERY
        );
        register!(
            "cxx",
            "cpp",
            tree_sitter_cpp::LANGUAGE.into(),
            tree_sitter_cpp::TAGS_QUERY
        );
        register!(
            "hpp",
            "cpp",
            tree_sitter_cpp::LANGUAGE.into(),
            tree_sitter_cpp::TAGS_QUERY
        );
        register!(
            "java",
            "java",
            tree_sitter_java::LANGUAGE.into(),
            tree_sitter_java::TAGS_QUERY
        );
        register!(
            "php",
            "php",
            tree_sitter_php::LANGUAGE_PHP.into(),
            tree_sitter_php::TAGS_QUERY
        );
        register!(
            "lua",
            "lua",
            tree_sitter_lua::LANGUAGE.into(),
            tree_sitter_lua::TAGS_QUERY
        );
        register!(
            "sh",
            "bash",
            tree_sitter_bash::LANGUAGE.into(),
            BASH_TAGS_QUERY
        );
        register!(
            "bash",
            "bash",
            tree_sitter_bash::LANGUAGE.into(),
            BASH_TAGS_QUERY
        );

        Ok(Self { configs })
    }

    /// Get the tags configuration for a given file path extension.
    /// Returns None if the file type is not supported.
    // Возвращаем ссылку на значение карты, не копируем грамматику.
    pub fn config_for_path(&self, path: &str) -> Option<&TagsConfiguration> {
        let ext = Path::new(path).extension().and_then(|e| e.to_str())?;

        // map меняет содержимое Some, сохраняя None для неизвестного ключа.
        self.configs.get(ext).map(|entry| &entry.config)
    }

    /// Get the language name for a given file path extension.
    /// Returns None if the file type is not supported.
    pub fn language_name_for_path(&self, path: &str) -> Option<&str> {
        let ext = Path::new(path).extension().and_then(|e| e.to_str())?;

        self.configs.get(ext).map(|entry| entry.language_name)
    }

    /// Check if a file path is supported by the registry.
    pub fn is_supported(&self, path: &str) -> bool {
        Path::new(path)
            .extension()
            .and_then(|e| e.to_str())
            // Проверяем одновременно наличие расширения и его поддержку.
            .is_some_and(|ext| self.configs.contains_key(ext))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_registry_creates_successfully() {
        let registry = LanguageRegistry::new();
        assert!(registry.is_ok());
    }

    #[test]
    fn test_supported_extensions() {
        let registry = LanguageRegistry::new().unwrap();

        assert!(registry.is_supported("foo.rs"));
        assert!(registry.is_supported("foo.py"));
        assert!(registry.is_supported("foo.js"));
        assert!(registry.is_supported("foo.ts"));
        assert!(registry.is_supported("foo.go"));
        assert!(registry.is_supported("foo.rb"));
        assert!(registry.is_supported("foo.c"));
        assert!(registry.is_supported("foo.cpp"));
        assert!(registry.is_supported("foo.java"));
        assert!(registry.is_supported("foo.php"));
        assert!(registry.is_supported("foo.lua"));
        assert!(registry.is_supported("foo.sh"));
        assert!(registry.is_supported("foo.bash"));
    }

    #[test]
    fn test_unsupported_extensions() {
        let registry = LanguageRegistry::new().unwrap();

        assert!(!registry.is_supported("foo.txt"));
        assert!(!registry.is_supported("foo.md"));
        assert!(!registry.is_supported("foo.json"));
        assert!(!registry.is_supported("foo"));
    }

    #[test]
    fn test_language_name_for_path() {
        let registry = LanguageRegistry::new().unwrap();

        assert_eq!(registry.language_name_for_path("foo.rs"), Some("rust"));
        assert_eq!(registry.language_name_for_path("foo.py"), Some("python"));
        assert_eq!(registry.language_name_for_path("foo.txt"), None);
    }
}
