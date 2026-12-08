//! # Урок 58. Синтаксическая подсветка: Parser, QueryCursor и ANSI
//!
//! SyntaxTheme связывает категории синтаксиса с ANSI escape-кодами.
//! &'static str хранит ссылки на литералы; const fn dark может
//! вычисляться в константном контексте. Escape \x1b — байт ESC,
//! последовательности управления меняют оформление терминала.
//! Они не изменяют смысл исходного Rust, но добавляют байты в вывод.
//!
//! static REGISTRY: OnceLock<HighlightRegistry> — однократная
//! потокобезопасная инициализация. get_or_init вызывает замыкание,
//! если значение ещё не установлено, и возвращает общую ссылку.
//! expect здесь паникует при ошибке создания реестра.
//! capture_to_ansi берёт первую часть имени через split('.').next()
//! и сопоставляет её с темой. Option<&'static str> позволяет
//! не назначать цвет неизвестной категории.
//!
//! ## Конвейер Tree-sitter
//!
//! highlight_content принимает исходник и путь. Сначала выбирает
//! грамматику; для неизвестного языка возвращает копию исходника.
//! Parser::new создаёт парсер, set_language задаёт грамматику,
//! parse строит CST. Второй аргумент None означает отсутствие
//! предыдущего дерева: здесь не применяется инкрементальное
//! повторное использование разбора. Tree-sitter допускает дерево
//! с узлами ошибок; наличие дерева не доказывает корректность кода.
//! Query::new компилирует структурный запрос для выбранного языка.
//! При ошибке настройки/разбора/запроса возвращается исходный текст.
//!
//! QueryCursor выполняет запрос от root_node. StreamingIterator
//! позволяет получать заимствованные результаты, связанные со
//! состоянием итератора, без требования обычного Iterator
//! выдать независимый владеющий элемент. while let Some(mat)
//! обходит совпадения. capture.index указывает на имя захвата
//! в массиве query.capture_names(). start_byte/end_byte — позиции
//! в байтах, а не номера символов; это важно для UTF-8.
//! Кортеж (usize, usize, &str) хранит диапазон и ссылку на категорию.
//!
//! ## Приоритет диапазонов и вывод
//!
//! sort_by сначала сортирует по началу, затем по концу в обратном
//! порядке: более длинный диапазон с тем же началом идёт первым.
//! then_with вычисляет второе сравнение только при равенстве первого.
//! Последующий цикл отбрасывает перекрывающиеся захваты:
//! предпочтение получает первый сохранённый диапазон, а не
//! обязательно наиболее специфичный цвет. В том числе диапазон,
//! который позже не получит цвет, может скрыть вложенный захват.
//! Это упрощённая политика подсветки.
//!
//! String::with_capacity резервирует примерный объём, не устанавливая
//! верхнюю границу длины. last_end — конец обработанного фрагмента.
//! Сначала копируются промежутки без захвата, затем при необходимости
//! цвет, исходный срез и reset. *start и *end разыменовывают ссылки
//! на позиции в кортежах. Последний push_str добавляет хвост.
//! Срезы &str предполагают границы UTF-8, полученные от парсера.
//! Существующие управляющие последовательности исходного текста
//! не экранируются здесь: безопасное отображение недоверенного
//! содержимого терминала требует отдельного решения.
//!
//! Тесты проверяют наличие ANSI и отдельных исходных слов для Rust
//! и Python, а также возврат неизменного текста без грамматики.
//! Они не доказывают точное восстановление исходника после удаления
//! добавленных ANSI-кодов и корректность всех перекрытий.

use std::sync::OnceLock;
use streaming_iterator::StreamingIterator;
use tree_sitter::{Parser, Query, QueryCursor};

use super::fs::symbol::HighlightRegistry;

/// ANSI color codes for syntax highlighting themes.
// Статические ссылки на терминальные escape-последовательности.
struct SyntaxTheme {
    keyword: &'static str,
    string: &'static str,
    number: &'static str,
    comment: &'static str,
    function: &'static str,
    type_name: &'static str,
    property: &'static str,
    operator: &'static str,
    punctuation: &'static str,
    variable: &'static str,
    constant: &'static str,
    reset: &'static str,
}

impl SyntaxTheme {
    const fn dark() -> Self {
        Self {
            keyword: "\x1b[34m",     // Blue
            string: "\x1b[32m",      // Green
            number: "\x1b[33m",      // Yellow
            comment: "\x1b[90m",     // Dim gray
            function: "\x1b[36m",    // Cyan
            type_name: "\x1b[35m",   // Magenta
            property: "\x1b[36m",    // Cyan
            operator: "\x1b[37m",    // White
            punctuation: "\x1b[37m", // White
            variable: "\x1b[37m",    // White
            constant: "\x1b[33m",    // Yellow
            reset: "\x1b[0m",
        }
    }
}

// Однократная инициализация общего реестра при первом обращении.
static REGISTRY: OnceLock<HighlightRegistry> = OnceLock::new();

fn registry() -> &'static HighlightRegistry {
    REGISTRY
        .get_or_init(|| HighlightRegistry::new().expect("Failed to initialize HighlightRegistry"))
}

/// Map a tree-sitter capture name to an ANSI color prefix.
///
/// Capture names are dot-separated (e.g. "keyword.function").
/// Returns `None` if the capture should not be highlighted.
fn capture_to_ansi(capture: &str, theme: &SyntaxTheme) -> Option<&'static str> {
    // keyword.function сводится к общей категории keyword.
    let capture = capture.split('.').next().unwrap_or(capture);
    match capture {
        "keyword" => Some(theme.keyword),
        "string" => Some(theme.string),
        "comment" => Some(theme.comment),
        "number" => Some(theme.number),
        "function" => Some(theme.function),
        "type" => Some(theme.type_name),
        "property" => Some(theme.property),
        "operator" => Some(theme.operator),
        "punctuation" => Some(theme.punctuation),
        "variable" => Some(theme.variable),
        "constant" => Some(theme.constant),
        "constructor" => Some(theme.function),
        "boolean" => Some(theme.keyword),
        "module" => Some(theme.type_name),
        "tag" => Some(theme.keyword),
        "attribute" => Some(theme.property),
        // These captures don't add color themselves
        "embedded" | "escape" | "error" | "markup" => None,
        _ => None,
    }
}

/// Highlight source code content with ANSI escape codes.
///
/// Returns the content unchanged if the file type is not supported or highlighting fails.
pub fn highlight_content(content: &str, file_path: &str) -> String {
    let entry = match registry().entry_for_path(file_path) {
        Some(entry) => entry,
        None => return content.to_string(),
    };

    // Новый парсер для данного вызова; язык задаётся отдельно.
    let mut parser = Parser::new();
    if parser.set_language(entry.language()).is_err() {
        return content.to_string();
    }

    // None в аргументе parse означает отсутствие предыдущего дерева.
    let tree = match parser.parse(content.as_bytes(), None) {
        Some(t) => t,
        None => return content.to_string(),
    };

    // Компилируем запрос подсветки для конкретной грамматики.
    let query = match Query::new(entry.language(), entry.highlights_query()) {
        Ok(q) => q,
        Err(_) => return content.to_string(),
    };

    let mut cursor = QueryCursor::new();
    // Запрос выполняется на корневом узле построенного дерева.
    let mut matches = cursor.matches(&query, tree.root_node(), content.as_bytes());

    // Collect all captures: (start_byte, end_byte, capture_name)
    let mut highlights: Vec<(usize, usize, &str)> = Vec::new();
    let capture_names = query.capture_names();
    // Потоковый итератор даёт заимствованное текущее совпадение.
    while let Some(mat) = matches.next() {
        for capture in mat.captures.iter() {
            let capture_name = capture_names
                .get(capture.index as usize)
                .map(|s| s.as_ref())
                .unwrap_or("");
            let node = capture.node;
            // Сохраняем координаты в байтах и ссылку на имя capture.
            highlights.push((node.start_byte(), node.end_byte(), capture_name));
        }
    }

    // Sort by start position, then by end position (descending = longer ranges first)
    // Сначала начало по возрастанию, затем конец по убыванию.
    highlights.sort_by(|a, b| a.0.cmp(&b.0).then_with(|| b.1.cmp(&a.1)));

    // Remove overlapping captures — keep the first (longest) at each position
    let mut filtered: Vec<(usize, usize, &str)> = Vec::new();
    // Потребляем Vec; неперекрывающиеся диапазоны переносим в filtered.
    for cap in highlights {
        if filtered.is_empty() || cap.0 >= filtered.last().unwrap().1 {
            filtered.push(cap);
        }
    }

    // Build highlighted string
    let theme = SyntaxTheme::dark();
    // Резервирование памяти — не ограничение итогового размера.
    let mut result = String::with_capacity(content.len() + content.len() / 4);
    let mut last_end = 0;

    for (start, end, capture_name) in &filtered {
        if start < &last_end {
            continue;
        }
        // Копируем участок исходника между захватами без подсветки.
        result.push_str(&content[last_end..*start]);
        let color = capture_to_ansi(capture_name, &theme);
        if let Some(color) = color {
            result.push_str(color);
            result.push_str(&content[*start..*end]);
            // Сброс оформления после окрашенного диапазона.
            result.push_str(theme.reset);
        } else {
            result.push_str(&content[*start..*end]);
        }
        last_end = *end;
    }
    // Сохраняем оставшийся текст после последнего захвата.
    result.push_str(&content[last_end..]);

    result
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_highlight_rust() {
        let content = "fn main() { let x = 42; }";
        let result = highlight_content(content, "test.rs");
        // Should contain some ANSI escape codes
        assert!(result.contains("\x1b["));
        // Should still contain the original text
        assert!(result.contains("fn"));
        assert!(result.contains("main"));
    }

    #[test]
    fn test_highlight_python() {
        let content = "def hello():\n    return 42";
        let result = highlight_content(content, "test.py");
        assert!(result.contains("\x1b["));
        assert!(result.contains("def"));
    }

    #[test]
    fn test_highlight_unsupported_extension() {
        let content = "some random text";
        let result = highlight_content(content, "test.xyz");
        assert_eq!(result, content);
    }

    #[test]
    fn test_highlight_no_extension() {
        let content = "some random text";
        let result = highlight_content(content, "testfile");
        assert_eq!(result, content);
    }
}
