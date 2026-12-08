//! # Урок 48. Поиск: regex, обход файлов и контекст
//!
//! FindTool хранит default_exclude_patterns. with_exclude_patterns
//! потребляет mut self и возвращает настроенный экземпляр.
//! Regex — скомпилированный шаблон; он позволяет многократно проверять
//! строки без повторной компиляции для каждого файла.
//!
//! ## Фильтры
//!
//! should_include_file принимает &Path и ссылки на Option<String>.
//! to_string_lossy создаёт Cow<str>: корректный текст может
//! заимствоваться, некорректный преобразуется с заменой символов.
//! Исключения проверяются через contains на всём строковом пути,
//! не через glob или regex. Встроенные и пользовательские исключения
//! объединяются логически. Расширения сравниваются с точным текстом,
//! после split(',') и trim; отсутствие совпадения отклоняет файл.
//! Фильтр не устанавливает границу доступа ОС.
//!
//! ## Поиск по содержимому и имени
//!
//! BufReader::lines() выдаёт Result каждой строки. collect::<Result<Vec<_>, _>>()
//! собирает весь файл в память либо возвращает первую ошибку;
//! unwrap_or_default при ошибке даёт пустой Vec, теряя диагностику.
//! Это не потоковый поиск с постоянным объёмом памяти.
//! pattern.is_match(line) проверяет наличие совпадения, не считает
//! все совпадения в строке. enumerate нумерует с нуля, +1 — для вывода.
//! saturating_sub и min ограничивают диапазоны контекста;
//! [start..line_num] не включает найденную строку, а следующий срез
//! начинается после неё. to_vec копирует строки контекста.
//! В search_filename оператор ? над Option возвращает None,
//! если последний компонент пути отсутствует.
//!
//! ## Основной цикл
//!
//! execute собирает метаданные и выбирает путь по умолчанию ".".
//! Флаг (?i) включает поиск без учёта регистра. При whole_word
//! regex::escape превращает вход в буквальный текст, а границы \b
//! определяют границы слова по правилам regex. В этом режиме вход
//! уже не интерпретируется как произвольное регулярное выражение.
//! Regex::new возвращает Result; синтаксическая ошибка становится
//! ToolResult::Error с диагностикой.
//!
//! WalkDir обходит дерево, follow_links(false) отключает обход ссылок
//! самим итератором, filter_map(e.ok()) пропускает ошибки обхода.
//! Проверка is_dir и фильтры применяются после получения записи,
//! поэтому исключение не обязательно предотвращает обход поддерева.
//! Открытие файлов и разрешение путей средствами std::fs требуют
//! отдельного анализа ссылок и границы рабочего каталога.
//! Content, Filename и Both выбирают разные источники совпадений.
//! Vec::append переносит элементы другого Vec, оставляя его пустым.
//! Итог усекается через truncate; это лимит записей, не байтов,
//! памяти, числа прочитанных файлов или времени работы.
//!
//! В описании обещана сортировка по времени изменения, но в этой
//! реализации сортировки нет; результаты идут в порядке обхода.
//! Синхронный I/O и сбор всех строк могут нагружать async runtime.
//! Ошибки открытия и чтения отдельных файлов могут выглядеть как
//! отсутствие совпадений. Встроенный тест проверяет наличие полей схемы,
//! а соседний tests.rs — фактические поисковые сценарии.

use super::structs::{FindToolParams, FindType, SearchResult};
use crate::tools::{tool, ToolResult};
use regex::Regex;
use serde_json::json;
use std::collections::HashMap;
use std::fs;
use std::io::{BufRead, BufReader};
use std::path::Path;
use walkdir::WalkDir;

pub struct FindTool {
    default_exclude_patterns: Vec<String>,
}

impl Default for FindTool {
    fn default() -> Self {
        Self::new()
    }
}

impl FindTool {
    pub fn new() -> Self {
        Self {
            default_exclude_patterns: Vec::new(),
        }
    }

    pub fn with_exclude_patterns(mut self, patterns: Vec<String>) -> Self {
        self.default_exclude_patterns = patterns;
        self
    }

    fn should_include_file(
        &self,
        path: &Path,
        include_extensions: &Option<String>,
        exclude_patterns: &Option<String>,
    ) -> bool {
        // Текстовое представление пути может содержать замену некорректных байтов.
        let path_str = path.to_string_lossy();

        // Check default exclude patterns from config
        for pattern in &self.default_exclude_patterns {
            // Исключение по буквальной подстроке всего пути.
            if path_str.contains(pattern.as_str()) {
                return false;
            }
        }

        // Check per-call exclude patterns
        if let Some(exclude) = exclude_patterns {
            // split даёт заимствованные сегменты без создания Vec.
            for pattern in exclude.split(',') {
                let pattern = pattern.trim();
                if !pattern.is_empty() && path_str.contains(pattern) {
                    return false;
                }
            }
        }

        // Check include extensions
        if let Some(include) = include_extensions {
            if let Some(ext) = path.extension() {
                let ext_str = ext.to_string_lossy();
                for allowed_ext in include.split(',') {
                    let allowed_ext = allowed_ext.trim();
                    if !allowed_ext.is_empty() && ext_str == allowed_ext {
                        return true;
                    }
                }
                return false; // Has extension but not in allowed list
            } else {
                return false; // No extension but extensions are specified
            }
        }

        true
    }

    fn search_file_content(
        &self,
        file_path: &Path,
        pattern: &Regex,
        params: &FindToolParams,
    ) -> Vec<SearchResult> {
        let mut results = Vec::new();

        let file = match fs::File::open(file_path) {
            Ok(file) => file,
            Err(_) => return results,
        };

        let reader = BufReader::new(file);
        // Сначала загружаем все строки; ошибка преобразуется в пустой список.
        let lines: Vec<String> = reader
            .lines()
            .collect::<Result<Vec<_>, _>>()
            .unwrap_or_default();

        // Индекс с нуля нужен для безопасных срезов контекста.
        for (line_num, line) in lines.iter().enumerate() {
            if pattern.is_match(line) {
                let line_number = (line_num + 1) as u32;
                let context_lines = params.context_lines.unwrap_or(0);

                let mut context_before = Vec::new();
                let mut context_after = Vec::new();

                if context_lines > 0 {
                    // Левая граница не может стать отрицательной.
                    let start = line_num.saturating_sub(context_lines as usize);
                    let end = std::cmp::min(line_num + context_lines as usize + 1, lines.len());

                    // Копируем только соседние строки, исключая совпавшую.
                    context_before = lines[start..line_num].to_vec();
                    context_after = lines[line_num + 1..end].to_vec();
                }

                results.push(SearchResult {
                    file_path: file_path.to_string_lossy().to_string(),
                    line_number: if params.show_line_numbers {
                        Some(line_number)
                    } else {
                        None
                    },
                    line_content: Some(line.clone()),
                    context_before,
                    context_after,
                    match_type: "content".to_string(),
                });

                if results.len() >= params.max_results as usize {
                    break;
                }
            }
        }

        results
    }

    fn search_filename(&self, file_path: &Path, pattern: &Regex) -> Option<SearchResult> {
        // Здесь ? работает с Option, а не Result.
        let filename = file_path.file_name()?.to_string_lossy();

        if pattern.is_match(&filename) {
            Some(SearchResult {
                file_path: file_path.to_string_lossy().to_string(),
                line_number: None, // Always None for filename searches
                line_content: None,
                context_before: vec![],
                context_after: vec![],
                match_type: "filename".to_string(),
            })
        } else {
            None
        }
    }
}

#[tool(name = "find", description = r#"A high-performance search utility for locating files or specific text within files across the project.

**Core Functionality:**
- Employs regular expressions for powerful content searches, allowing for complex pattern matching.
- Can also locate files based on a pattern in their name.
- Use the `find_type` parameter (`'content'`, `'filename'`, or `'both'`) to control the search mode.

**Filtering and Scope:**
- Narrow your search to specific file types by providing a comma-separated list of extensions to `include_extensions` (e.g., 'rs,js,py').
- Exclude irrelevant directories and files (like `target` or `.git`) using the `exclude_patterns` parameter to speed up the search.

**Output:**
- Returns a list of matching file paths, sorted with the most recently modified files appearing first. This helps prioritize recently changed files.

**IMPORTANT:** This is the preferred tool for searching files by name or content. Do not use `bash` with `grep` or `find` commands — use this tool instead.

**Examples:**
Search file contents for a pattern:
```json
{"pattern": "fn main", "find_type": "content"}
```
Search filenames matching a pattern:
```json
{"pattern": "\\.rs$", "find_type": "filename"}
```
Search only in specific file types:
```json
{"pattern": "TODO", "find_type": "content", "include_extensions": "rs,py"}
```
"#, capabilities = [ToolCapability::Read])]

impl FindTool {
    async fn execute(&self, params: FindToolParams) -> ToolResult {
        let mut meta = HashMap::new();
        meta.insert("pattern".to_string(), json!(params.pattern));
        let default_path = ".".to_string();
        let search_path = params.path.as_ref().unwrap_or(&default_path);
        meta.insert("path".to_string(), json!(search_path));
        meta.insert("case_sensitive".to_string(), json!(params.case_sensitive));
        meta.insert("max_results".to_string(), json!(params.max_results));
        meta.insert(
            "find_type".to_string(),
            json!(format!("{:?}", params.find_type)),
        );

        // Create regex pattern
        // Пустой префикс или встроенный флаг нечувствительности к регистру.
        let regex_flags = if params.case_sensitive { "" } else { "(?i)" };

        // whole_word экранирует пользовательский текст перед построением regex.
        let pattern_str = if params.whole_word {
            format!("{}\\b{}\\b", regex_flags, regex::escape(&params.pattern))
        } else {
            format!("{}{}", regex_flags, params.pattern)
        };

        // Компилируем шаблон один раз; синтаксическая ошибка возвращается явно.
        let pattern = match Regex::new(&pattern_str) {
            Ok(regex) => regex,
            Err(e) => {
                return ToolResult::Error {
                    error: format!("Invalid regex pattern: {}", e),
                    metadata: Some(meta),
                };
            }
        };

        let mut all_results = Vec::new();

        // Walk through directory
        // Обход дерева; ошибки итератора отбрасываются через filter_map.
        for entry in WalkDir::new(search_path)
            .follow_links(false)
            .into_iter()
            .filter_map(|e| e.ok())
        {
            let path = entry.path();

            // Skip directories for content search
            if path.is_dir() {
                continue;
            }

            // Apply file filters
            // Фильтруем полученный путь, а не обязательно само поддерево.
            if !self.should_include_file(path, &params.include_extensions, &params.exclude_patterns)
            {
                continue;
            }

            // Search based on find_type
            // Both объединяет два вида записей, не дедуплицируя файл.
            match params.find_type {
                FindType::Content => {
                    let mut content_results = self.search_file_content(path, &pattern, &params);
                    all_results.append(&mut content_results);
                }
                FindType::Filename => {
                    if let Some(filename_result) = self.search_filename(path, &pattern) {
                        all_results.push(filename_result);
                    }
                }
                FindType::Both => {
                    // Search filename first
                    if let Some(filename_result) = self.search_filename(path, &pattern) {
                        all_results.push(filename_result);
                    }
                    // Then search content
                    let mut content_results = self.search_file_content(path, &pattern, &params);
                    all_results.append(&mut content_results);
                }
            }

            if all_results.len() >= params.max_results as usize {
                break;
            }
        }

        // Truncate results to max_results
        // Ограничиваем число записей, а не суммарный объём JSON.
        all_results.truncate(params.max_results as usize);

        meta.insert("results_count".to_string(), json!(all_results.len()));

        ToolResult::Success {
            output: serde_json::to_string_pretty(&all_results).unwrap_or_default(),
            metadata: Some(meta),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use shai_llm::ToolDescription;

    #[test]
    fn test_find_schema_required_fields() {
        let tool = FindTool::new();
        let schema = tool.parameters_schema();

        // Verify all expected properties exist
        let props = schema["properties"]
            .as_object()
            .expect("properties should be an object");
        assert!(props.contains_key("pattern"));
        assert!(props.contains_key("path"));
        assert!(props.contains_key("include_extensions"));
        assert!(props.contains_key("exclude_patterns"));
        assert!(props.contains_key("max_results"));
        assert!(props.contains_key("case_sensitive"));
        assert!(props.contains_key("find_type"));
        assert!(props.contains_key("show_line_numbers"));
        assert!(props.contains_key("context_lines"));
        assert!(props.contains_key("whole_word"));
    }
}
