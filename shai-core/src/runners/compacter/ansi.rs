//! # Урок 96. ANSI escape sequences, UTF-8 и Peekable
//!
//! Терминальные программы часто добавляют управляющие последовательности
//! для цвета, очистки строки и перемещения курсора. ESC — управляющий
//! символ U+001B, записываемый в строке Rust как '\x1b'.
//! CSI (Control Sequence Introducer) в распространённом семибитном
//! представлении начинается с ESC и '['. Например ESC[31m выбирает
//! цвет, ESC[0m сбрасывает оформление, ESC[K очищает часть строки.
//! Здесь эти данные удаляются, а не интерпретируются терминалом.
//!
//! strip_ansi принимает &str и создаёт String::with_capacity(input.len()).
//! capacity резервирует память примерно по размеру исходника в байтах,
//! не устанавливая предел длины. input.chars() итерирует Unicode scalar
//! values (char), а не байты UTF-8. Например 'é' занимает два байта,
//! но является одним char. Графема, видимая как один символ, может
//! состоять из нескольких char.
//!
//! peekable() оборачивает итератор так, чтобы peek() позволял посмотреть
//! на следующий элемент без потребления. while let Some(ch)
//! выполняет цикл, пока next() возвращает значение.
//! matches!(chars.peek(), Some('[')) проверяет шаблон Option.
//! При CSI следующая '[' потребляется, затем chars.by_ref()
//! позволяет внутреннему циклу использовать тот же итератор по
//! изменяемой ссылке, не перемещая его окончательно.
//! Диапазон '..=' включает обе границы; код ищет завершающий
//! символ CSI в диапазоне U+0040..U+007E.
//! break завершает внутренний цикл, внешний продолжает чтение.
//! Для прочих ESC пропускается следующий char; обычный текст
//! сохраняется через push(ch).
//!
//! Алгоритм обычно проходит вход один раз (O(n) по длине текста).
//! Он сохраняет корректность UTF-8, но не распознаёт весь стандарт
//! терминальных команд: например OSC и DCS требуют других правил
//! завершения. Незавершённая CSI может поглотить остаток текста,
//! а ESC с другими форматами — удалить часть полезного содержимого.
//! Прочие управляющие символы не фильтруются полностью.
//! Следовательно, функция пригодна как эвристика очистки вывода,
//! но не как полноценная защита терминала от недоверенных данных.
//!
//! Тесты проверяют цвета, обычный текст, смешанные последовательности,
//! очистку строки и сохранение многоязычных символов.
//! Они не охватывают все классы управляющих последовательностей
//! и повреждённые входные данные. Тесты в этом проходе не запускались.

/// Strip ANSI escape sequences from a string.
///
/// Handles CSI (`\x1b[...m`), clear-line (`\x1b[K`), and cursor-movement
/// sequences that commonly appear in tool output. Operates on `char`s so
/// multi-byte UTF-8 content (→, ●, …) is preserved — CSI syntax is pure
/// ASCII and can never collide with UTF-8 continuation bytes.
pub fn strip_ansi(input: &str) -> String {
    // Резервируем байты, но обходим Unicode char, а не сырой UTF-8.
    let mut result = String::with_capacity(input.len());
    // Peekable позволяет проверить следующий элемент без его потребления.
    let mut chars = input.chars().peekable();

    while let Some(ch) = chars.next() {
        if ch == '\x1b' {
            // Распознаём семибитный префикс CSI.
            if matches!(chars.peek(), Some('[')) {
                chars.next();
                // Внутренний цикл заимствует тот же итератор.
                for c in chars.by_ref() {
                    // CSI sequences end at a byte in 0x40..=0x7E ('@'..='~')
                    // Включительные границы диапазона завершающих CSI-символов.
                    if ('\u{40}'..='\u{7e}').contains(&c) {
                        break;
                    }
                }
            } else {
                // ESC followed by single char (e.g. ESC c)
                // Упрощённое правило для остальных ESC, не полный ANSI-парсер.
                chars.next();
            }
        } else {
            // push добавляет Unicode scalar value в корректный UTF-8 String.
            result.push(ch);
        }
    }

    result
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_strip_ansi_color() {
        assert_eq!(strip_ansi("\x1b[31mhello\x1b[0m"), "hello",);
    }

    #[test]
    fn test_strip_ansi_no_codes() {
        assert_eq!(strip_ansi("hello world"), "hello world");
    }

    #[test]
    fn test_strip_ansi_mixed() {
        assert_eq!(
            strip_ansi("\x1b[1;32mOK\x1b[0m: \x1b[33mstuff\x1b[0m"),
            "OK: stuff",
        );
    }

    #[test]
    fn test_strip_ansi_clear_line() {
        assert_eq!(strip_ansi("abc\x1b[Kdef"), "abcdef");
    }

    #[test]
    fn test_strip_ansi_preserves_multibyte_utf8() {
        assert_eq!(strip_ansi("héllo → wörld"), "héllo → wörld");
        assert_eq!(
            strip_ansi("\x1b[36m→\x1b[0m \x1b[1m●\x1b[0m ◆ ✻ ✅"),
            "→ ● ◆ ✻ ✅"
        );
        assert_eq!(
            strip_ansi("\x1b[2m░ model on provider\x1b[0m"),
            "░ model on provider"
        );
    }
}
