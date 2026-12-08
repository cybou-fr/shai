//! # Урок 56. Извлечение символов и байтовые координаты
//!
//! Symbol — упрощённое представление определения: name, kind,
//! начальная и конечная строки. String владеет текстом; u32 хранит
//! неотрицательные номера строк. Это не таблица символов компилятора:
//! нет типов, областей видимости, связей ссылок и определений.
//!
//! extract_symbols получает &str и ссылку на готовую конфигурацию.
//! TagsContext создаёт контекст обработки запроса. content.as_bytes()
//! представляет UTF-8 как срез байтов без копирования. generate_tags
//! возвращает Result с кортежем; match извлекает итератор, а второе
//! значение игнорируется шаблоном _. Ошибка возвращает пустой Vec.
//! flatten у итератора Result пропускает отдельные ошибки, поэтому
//! пустой результат не обязательно означает отсутствие определений.
//!
//! is_definition отделяет определения от других тегов. name_range
//! задаёт диапазон байтов имени. clone диапазона нужен, чтобы передать
//! его по значению и не потреблять поле исходной записи. extract_name
//! проверяет некоторые границы, затем извлекает &[u8] и декодирует
//! через from_utf8_lossy: невалидные последовательности заменяются
//! символом U+FFFD. Диапазон a..b включает a и исключает b.
//! Ожидается корректный порядок границ от Tree-sitter.
//!
//! byte_to_line ограничивает индекс длиной строки, берёт префикс
//! и считает .lines(). Это не надёжная универсальная формула
//! номера строки: после завершающего LF lines() не возвращает
//! дополнительную пустую строку. На начале новой строки координата
//! может быть меньше ожидаемой. Кроме того, min не гарантирует
//! границу UTF-8, необходимую для среза &str. Парсер обычно выдаёт
//! корректные границы узлов, но точность стоит проверить тестами.
//! Повторный обход префикса для каждого символа также имеет стоимость.
//! Альтернативный источник координат — позиции строк в самом дереве.
//!
//! kind сейчас заполняется пустой строкой, несмотря на наличие поля.
//! format_outline выводит диапазон и имя, но не kind. Один номер
//! форматируется как L12, диапазон — L1-L10. {:10} задаёт минимальную
//! ширину поля, push_str дописывает текст в существующий String.
//! Пустой список имеет отдельное сообщение. Outline — сжатое
//! представление, не полная копия исходника и не гарантия компиляции.
//!
//! Тесты проверяют наличие хотя бы одного символа для Rust, Python
//! и Bash, а также форматирование заранее заданных диапазонов.
//! Они не проверяют точность вычисления диапазонов реальных тегов
//! и различие между ошибкой парсинга и пустым результатом.

use tree_sitter_tags::{TagsConfiguration, TagsContext};

/// A single extracted symbol from a source file.
#[derive(Debug, Clone)]
// Компактная запись определения, не семантическая таблица символов.
pub struct Symbol {
    pub name: String,
    pub kind: String,
    pub line_start: u32,
    pub line_end: u32,
}

/// Extract symbols from source code using a pre-loaded tags configuration.
///
/// Returns an empty vector if parsing fails or no symbols are found.
pub fn extract_symbols(content: &str, config: &TagsConfiguration) -> Vec<Symbol> {
    let mut context = TagsContext::new();
    // Байтовый срез заимствует исходник без копии.
    let source = content.as_bytes();

    // Разбор Result: ошибка представляется пустым списком.
    let tags_iter = match context.generate_tags(config, source, None) {
        Ok((iter, _)) => iter,
        Err(_) => return Vec::new(),
    };

    let mut symbols = Vec::new();

    // flatten пропускает Err отдельных записей итератора.
    for tag in tags_iter.flatten() {
        // Ссылки на символы не включаются в outline.
        if !tag.is_definition {
            continue;
        }

        let name = extract_name(source, tag.name_range.clone());
        if name.is_empty() {
            continue;
        }

        // Преобразуем байтовые позиции в отображаемые номера строк.
        let line_start = byte_to_line(content, tag.range.start);
        let line_end = byte_to_line(content, tag.range.end);

        symbols.push(Symbol {
            name,
            kind: String::new(), // kind is determined by syntax_type_id
            line_start,
            line_end,
        });
    }

    symbols
}

/// Extract the name string from source bytes given a byte range.
// Диапазон передаётся по значению, исходник заимствуется.
fn extract_name(source: &[u8], range: std::ops::Range<usize>) -> String {
    if range.start >= source.len() || range.end > source.len() {
        return String::new();
    }
    // Декодируем только выбранные байты, допускаем символ замены.
    String::from_utf8_lossy(&source[range]).to_string()
}

/// Convert a byte offset to a 1-based line number.
// Важно: lines() не считает пустую строку после завершающего LF.
fn byte_to_line(content: &str, byte_offset: usize) -> u32 {
    content[..byte_offset.min(content.len())]
        .lines()
        .count()
        .max(1) as u32
}

/// Format symbols as a compact outline string.
///
/// Example output:
/// ```text
/// === src/tools/fs/read/read.rs ===
///   L1-L134    struct ReadTool
///   L18-L20    fn new()
///   L22-L114   fn read_file_content()
/// ```
pub fn format_outline(symbols: &[Symbol], path: &str) -> String {
    if symbols.is_empty() {
        return format!("=== {} ===\n(no symbols found)", path);
    }

    let mut output = format!("=== {} ===\n", path);

    // Срез итерируется по ссылкам; имена не перемещаются.
    for symbol in symbols {
        let line_range = if symbol.line_start == symbol.line_end {
            format!("L{}", symbol.line_start)
        } else {
            format!("L{}-L{}", symbol.line_start, symbol.line_end)
        };

        // Добавляем форматированную строку в накопленный String.
        output.push_str(&format!("  {:10} {}\n", line_range, symbol.name));
    }

    output
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_extract_symbols_rust() {
        let registry = super::super::registry::LanguageRegistry::new().unwrap();
        let config = registry.config_for_path("test.rs").unwrap();

        let source = r#"
pub struct Foo {
    x: i32,
}

impl Foo {
    pub fn bar(&self) -> i32 {
        self.x
    }
}

fn main() {
    println!("hello");
}
"#;

        let symbols = extract_symbols(source, config);
        assert!(!symbols.is_empty(), "should extract at least one symbol");
    }

    #[test]
    fn test_extract_symbols_python() {
        let registry = super::super::registry::LanguageRegistry::new().unwrap();
        let config = registry.config_for_path("test.py").unwrap();

        let source = r#"
class Foo:
    def bar(self):
        return 42

def main():
    print("hello")
"#;

        let symbols = extract_symbols(source, config);
        assert!(!symbols.is_empty(), "should extract at least one symbol");
    }

    #[test]
    fn test_extract_symbols_bash() {
        let registry = super::super::registry::LanguageRegistry::new().unwrap();
        let config = registry.config_for_path("test.sh").unwrap();

        let source = r#"
function greet() {
    echo "hello"
}

NAME="world"
"#;

        let symbols = extract_symbols(source, config);
        assert!(!symbols.is_empty(), "should extract at least one symbol");
    }

    #[test]
    fn test_format_outline_empty() {
        let outline = format_outline(&[], "empty.rs");
        assert!(outline.contains("no symbols found"));
    }

    #[test]
    fn test_format_outline_nonempty() {
        let symbols = vec![
            Symbol {
                name: "foo".to_string(),
                kind: "function".to_string(),
                line_start: 1,
                line_end: 10,
            },
            Symbol {
                name: "bar".to_string(),
                kind: "function".to_string(),
                line_start: 12,
                line_end: 12,
            },
        ];

        let outline = format_outline(&symbols, "test.rs");
        assert!(outline.contains("=== test.rs ==="));
        assert!(outline.contains("L1-L10"));
        assert!(outline.contains("L12"));
        assert!(outline.contains("foo"));
        assert!(outline.contains("bar"));
    }
}
