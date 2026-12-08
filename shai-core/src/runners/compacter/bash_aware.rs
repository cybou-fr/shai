//! # Урок 97. Специализированное сжатие вывода команд
//!
//! BashTool может возвращать большой объём логов. Для агента полезнее
//! сохранить ошибки и итоговые строки, чем тысячи сообщений о ходе
//! сборки. compact_bash выбирает эвристику по тексту команды;
//! никакой shell здесь не запускается. Это преобразование уже
//! полученного вывода, а не анализ синтаксического дерева команд.
//!
//! command.trim() возвращает заимствованный срез без окружающих
//! пробелов. starts_with сравнивает буквальный префикс.
//! cargo test/cargo t, cargo build/check/clippy, pytest и grep/rg
//! выбирают специальные функции. Неизвестная команда возвращает
//! копию вывода. Git status/diff не выделены отдельной веткой,
//! но проходят через этот fallback. Распознавание не проверяет
//! границы всех слов и не учитывает shell quoting, обёртки,
//! переадресации и составные команды. Например отдельный "cargo t"
//! без последующего пробела не совпадёт с проверкой "cargo t ".
//! Это классификация текста, не полноценный парсер shell.
//!
//! ## Регулярные выражения и тестовые логи
//!
//! ERROR_LINE_PATTERN — сырая строка r"...": обратные косые черты
//! в ней не нужно дополнительно экранировать для Rust.
//! (?i) включает поиск без учёта регистра, ^ привязывает шаблон
//! к началу строки, \s* допускает пробельные символы,
//! группа через | задаёт альтернативы признаков ошибки.
//! Regex::new компилирует фиксированный шаблон; unwrap полагается
//! на его корректность. is_match проверяет наличие совпадения.
//!
//! compact_cargo_test сохраняет распознанные строки ошибок,
//! строки с "test ", "test result:" и "running ". Поэтому в
//! результате остаются и некоторые успешно пройденные тесты,
//! а подробности panic, backtrace и assertion могут исчезнуть.
//! Если ничего не распознано, возвращается оригинал.
//! Аргумент _max_chars не используется в этой функции:
//! окончательный размер обрабатывается общим Compacter.
//!
//! compact_cargo_build сначала сравнивает output.len() с лимитом.
//! Если вывод короткий, возвращается без фильтрации.
//! Иначе split("\n\n") делит его на блоки по двойному LF.
//! Vec<&str> хранит ссылки на участки исходника, не копии строк.
//! any прекращает поиск при первом совпадении ошибки или warning.
//! Целый подходящий блок сохраняется: это лучше для location,
//! note/help и фрагментов исходника, чем отбор отдельных строк.
//! Однако формат блоков эвристический, CRLF и произвольная
//! структура диагностики могут изменить результат.
//! При отсутствии распознанных ошибок исходник сохраняется.
//!
//! compact_pytest оставляет строки ошибок и заголовки разделов.
//! Это не сохранение целых секций traceback; контекст может теряться.
//! limit_matches собирает строки и при превышении limit оставляет
//! префикс с маркером количества пропущенных совпадений.
//! В compact_bash предел равен 50 строкам, не 50 совпадениям
//! regex внутри этих строк. Полный Vec создаётся до сокращения.
//!
//! ## Ограничения
//!
//! Специализированный проход выполняется раньше удаления ANSI
//! в compact.rs. Цветовые последовательности в начале строк могут
//! мешать распознаванию ошибок, особенно в шаблонах с ^.
//! Успех команды должен определяться отдельным exit status,
//! а не только наличием слова error или Finished в тексте.
//! Этот модуль не проверяет код выхода и не доказывает, что
//! сохранены все ошибки. После него применяется generic compaction,
//! которая может дополнительно сокращать сохранённую диагностику.
//!
//! Тесты используют синтетические строки: failures, ошибки
//! компиляции, позиции исходника, note/help, ограничение поиска,
//! короткий вывод и passthrough Git. Они не запускают Cargo или
//! pytest и не доказывают полноту сохранения реальных логов.
//! В этом проходе тесты не запускались.

use regex::Regex;

/// Lines matching this pattern indicate errors/failures that must be preserved.
// Фиксированный regex для эвристического распознавания ошибок.
const ERROR_LINE_PATTERN: &str = r"(?i)^\s*(error|failed|failure|panic|fatal|exception|traceback)";

/// Bash command-aware compaction.
///
/// Inspects the command and applies targeted reformatting:
/// - `cargo test` / `cargo t`: keep FAILED lines + summary.
/// - `cargo build` / `cargo check` / `cargo clippy`: keep error/warning lines.
/// - `pytest`: keep FAILED/ERROR sections + summary.
/// - `git status`: pass through (already compact).
/// - `git diff`: pass through (already diff-targeted).
/// - `grep`/`rg`: limit to first 50 matches.
/// - Default: fall through to generic compaction.
pub fn compact_bash(command: &str, output: &str, max_chars: usize) -> String {
    // Срез без окружающих пробелов; исходная команда не исполняется.
    let cmd = command.trim();

    // Выбор эвристики по префиксу, а не по AST shell-команды.
    if cmd.starts_with("cargo test") || cmd.starts_with("cargo t ") {
        return compact_cargo_test(output, max_chars);
    }
    if cmd.starts_with("cargo build")
        || cmd.starts_with("cargo check")
        || cmd.starts_with("cargo clippy")
    {
        return compact_cargo_build(output, max_chars);
    }
    if cmd.starts_with("pytest") {
        return compact_pytest(output, max_chars);
    }
    if cmd.starts_with("grep") || cmd.starts_with("rg ") {
        return limit_matches(output, 50);
    }
    // git status, git diff — already compact, pass through
    output.to_string()
}

/// Extract failed test lines and the summary from `cargo test` output.
fn compact_cargo_test(output: &str, _max_chars: usize) -> String {
    let mut kept = Vec::new();
    // Шаблон константный; unwrap предполагает его корректность.
    let error_re = Regex::new(ERROR_LINE_PATTERN).unwrap();

    for line in output.lines() {
        let trimmed = line.trim();
        // Отбираем строки по текстовым признакам, не по коду выхода.
        if error_re.is_match(trimmed)
            || trimmed.starts_with("test ")
            || trimmed.contains("test result:")
            || trimmed.contains("running ")
        {
            kept.push(line.to_string());
        }
    }

    if kept.is_empty() {
        return output.to_string();
    }
    kept.join("\n")
}

/// Extract error/warning blocks from `cargo build`/`clippy` output.
///
/// Parses the output into blocks separated by blank lines and keeps any
/// block that contains an `error` or `warning` line. This preserves the
/// full context around each issue: `-->` file locations, `note:`/`help:`
/// annotations, and code snippets.
///
/// If no error/warning lines are found (success case), returns the output
/// unchanged so the agent sees the `Finished` line and exit status.
fn compact_cargo_build(output: &str, max_chars: usize) -> String {
    // len() считает байты UTF-8, не количество токенов.
    if output.len() <= max_chars {
        return output.to_string();
    }

    let error_re = Regex::new(r"(?i)^\s*(error|warning)\b").unwrap();
    // Ссылки на блоки исходника, разделённые двойным LF.
    let blocks: Vec<&str> = output.split("\n\n").collect();
    let mut kept = Vec::new();

    for block in &blocks {
        // any завершает поиск после первого подходящего признака.
        let has_error = block.lines().any(|line| {
            let trimmed = line.trim();
            error_re.is_match(trimmed)
                || trimmed.starts_with("error[")
                || trimmed.starts_with("warning[")
        });
        if has_error {
            // Сохраняем весь блок диагностики вместе с окружающим текстом.
            kept.push(*block);
        }
    }

    if kept.is_empty() {
        return output.to_string();
    }
    kept.join("\n\n")
}

/// Extract FAILED/ERROR sections from pytest output.
// Линейный отбор строк; полный traceback не гарантирован.
fn compact_pytest(output: &str, _max_chars: usize) -> String {
    let mut kept = Vec::new();
    let error_re = Regex::new(ERROR_LINE_PATTERN).unwrap();

    for line in output.lines() {
        let trimmed = line.trim();
        if error_re.is_match(trimmed) || trimmed.starts_with("===") || trimmed.starts_with("---") {
            kept.push(line.to_string());
        }
    }

    if kept.is_empty() {
        return output.to_string();
    }
    kept.join("\n")
}

/// Limit grep/rg output to first N matches, appending a marker if truncated.
fn limit_matches(output: &str, limit: usize) -> String {
    // Собираем ссылки на все строки перед ограничением результата.
    let lines: Vec<&str> = output.lines().collect();
    if lines.len() <= limit {
        return output.to_string();
    }

    // Берём префикс среза; правая граница исключается.
    let mut result = lines[..limit].join("\n");
    result.push_str(&format!(
        "\n… ({} more matches omitted)",
        lines.len() - limit
    ));
    result
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_cargo_test_keep_failures() {
        let output = "running tests\ntest foo ... ok\ntest bar ... FAILED\n\ntest result: FAILED. 1 passed; 1 failed\n";
        let result = compact_bash("cargo test", output, 8000);
        assert!(result.contains("test bar ... FAILED"));
        assert!(result.contains("test result:"));
    }

    #[test]
    fn test_cargo_build_keep_errors() {
        let output = "   Compiling foo\n\nerror[E0308]: mismatched types\nwarning: unused variable\nnote: stuff";
        let result = compact_bash("cargo build", output, 10);
        assert!(result.contains("error[E0308]"));
        assert!(result.contains("warning: unused variable"));
        assert!(result.contains("note: stuff"));
        assert!(!result.contains("Compiling"));
    }

    #[test]
    fn test_cargo_build_keep_error_location() {
        let output = "   Compiling foo v0.1.0\n\nerror[E0277]: the trait `Debug` is not implemented for `ThinkerDecision`\n  --> src/agent/actions/brain.rs:50:47\n   |\n50 |         let ThinkerDecision{message, flow, token_usage} = self.handle_brain_error(result).await?;\n   |                    ^^^^^^^^^^^^\n\nerror: aborting due to previous error";
        let result = compact_bash("cargo check", output, 10);
        assert!(result.contains("error[E0277]"));
        assert!(result.contains("--> src/agent/actions/brain.rs:50:47"));
        assert!(result.contains("error: aborting"));
        assert!(!result.contains("Compiling"));
    }

    #[test]
    fn test_cargo_build_short_output_passthrough() {
        let output = "   Compiling foo v0.1.10\n    Finished `dev` profile";
        let result = compact_bash("cargo check", output, 8000);
        assert_eq!(result, output);
    }

    #[test]
    fn test_cargo_build_preserves_blocks() {
        let output = "   Compiling foo v0.1.10\n    Finished `dev` profile\n\nerror[E0277]: missing field\n  --> src/main.rs:10:5\n   |\n10 |     let x = foo;\n   |         ^^^         missing field\n   |\nnote: consider adding\nhelp: try\n\nwarning: unused";
        let result = compact_bash("cargo check", output, 10);
        assert!(result.contains("error[E0277]"));
        assert!(result.contains("--> src/main.rs:10:5"));
        assert!(result.contains("note: consider adding"));
        assert!(result.contains("help: try"));
        assert!(result.contains("warning: unused"));
        assert!(!result.contains("Compiling"));
        assert!(!result.contains("Finished"));
    }

    #[test]
    fn test_pytest_keep_failures() {
        let output = "==== FAILURES ====\n---- test_foo ----\npassed = 1\n==== short test summary ====\nFAILED test_foo::test_bar";
        let result = compact_pytest(output, 8000);
        assert!(result.contains("FAILURES"));
        assert!(result.contains("FAILED"));
    }

    #[test]
    fn test_grep_limit() {
        let mut output = String::new();
        for i in 0..100 {
            output.push_str(&format!("match {}\n", i));
        }
        let result = limit_matches(&output, 10);
        assert!(result.contains("match 9"));
        assert!(result.contains("more matches omitted"));
    }

    #[test]
    fn test_git_status_passthrough() {
        let output = "On branch main\nnothing to commit";
        assert_eq!(compact_bash("git status", output, 8000), output);
    }
}
