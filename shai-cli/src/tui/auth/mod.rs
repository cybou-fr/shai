//! # Урок 227. Auth TUI: карта модулей и расчёт высоты ошибки
//!
//! auth.rs управляет состояниями мастера настройки провайдера.
//! config_list показывает сохранённые профили, config_providers —
//! типы провайдеров, config_env — параметры подключения,
//! config_model — доступные модели. pub use auth::AppAuth повторно экспортирует тип
//! AppAuth через родительский модуль.
//! Это конфигурация клиента LLM, не аутентификация HTTP-клиентов
//! SHAI и не реализация OAuth для MCP.
//!
//! error_height — общий helper для высоты сообщения.
//! width.max(1) исключает деление на ноль, затем width
//! преобразуется в usize для арифметики длин.
//! lines() разбивает по логическим строкам, chars().count()
//! считает Unicode scalar values. div_ceil вычисляет
//! округление деления вверх: 25/10 даёт 3 ряда.
//! max(1) сохраняет один ряд для пустой внутренней строки.
//! sum объединяет оценки, затем высота ограничивается 1..8.
//! Это приближение: число char не равно экранной ширине,
//! а перенос слов в Paragraph может отличаться.
//! Ограничение до восьми строк не предоставляет прокрутку,
//! поэтому часть длинной ошибки может быть скрыта.
//! Тесты покрывают ASCII, пустой ввод, несколько строк,
//! нулевую ширину и cap, но не широкие Unicode-символы.
//! Исходная логика сохранена, тесты не запускались.

pub mod auth;
pub mod config_env;
pub mod config_list;
pub mod config_model;
pub mod config_providers;

pub use auth::AppAuth;

/// Maximum number of rows an error message may occupy in the auth modals.
const MAX_ERROR_HEIGHT: u16 = 8;

/// Number of rows needed to display `error` wrapped at `width` columns.
///
/// Each input line takes at least one row, plus one extra row per `width`
/// columns it spans. The result is at least 1 and capped at [`MAX_ERROR_HEIGHT`].
pub(super) fn error_height(error: &str, width: u16) -> u16 {
    // Не допускаем деления на ноль при оценке переноса.
    let width = width.max(1) as usize;
    let lines: usize = error
        .lines()
        .map(|line| line.chars().count().div_ceil(width).max(1))
        .sum();
    (lines.max(1).min(MAX_ERROR_HEIGHT as usize)) as u16
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn single_line_fits_in_one_row() {
        assert_eq!(error_height("boom", 80), 1);
    }

    #[test]
    fn long_single_line_wraps() {
        assert_eq!(error_height(&"x".repeat(25), 10), 3);
    }

    #[test]
    fn multiline_counts_each_line() {
        let error = "line one\nline two\nline three";
        assert_eq!(error_height(error, 80), 3);
    }

    #[test]
    fn blank_lines_count_as_one_row() {
        assert_eq!(error_height("a\n\nb", 80), 3);
    }

    #[test]
    fn multiline_with_wrapping() {
        let error = format!("{}\n{}", "x".repeat(25), "y".repeat(11));
        // 25 chars at width 10 -> 3 rows, 11 chars -> 2 rows
        assert_eq!(error_height(&error, 10), 5);
    }

    #[test]
    fn empty_error_takes_one_row() {
        assert_eq!(error_height("", 80), 1);
        assert_eq!(error_height("\n", 80), 1);
    }

    #[test]
    fn zero_width_is_treated_as_one() {
        assert_eq!(error_height("abc", 0), 3);
    }

    #[test]
    fn height_is_capped() {
        let error = (0..50)
            .map(|i| format!("line {i}"))
            .collect::<Vec<_>>()
            .join("\n");
        assert_eq!(error_height(&error, 80), MAX_ERROR_HEIGHT);
    }
}
