//! # Урок 98. Общий алгоритм сжатия: дедупликация, head/tail и бюджет ошибок
//!
//! compact_generic — детерминированное сокращение произвольного вывода.
//! Он сначала удаляет ANSI, затем объединяет последовательные
//! одинаковые строки, а при необходимости применяет head/tail:
//! оставляет начало и конец, а из удаляемой середины старается
//! сохранить важные диагностические строки.
//!
//! Это сжатие с потерями, не алгоритм архивирования. Его качество
//! оценивается не только размером результата, но и сохранением
//! информации, необходимой следующему шагу модели.
//! В Rust String::len() и &str::len() считают байты UTF-8.
//! Названия max_chars и char_budget не меняют эту семантику.
//! Токены LLM вычисляются отдельным токенизатором и не имеют
//! постоянного соотношения с байтами или Unicode-символами.
//!
//! ## Распознавание ошибок
//!
//! ERROR_PATTERN содержит альтернативы строковых признаков.
//! Здесь нет границ слов или общего флага (?i), поэтому возможны
//! ложные совпадения и пропуски других форматов/регистров.
//! OnceLock<Regex> хранит скомпилированный шаблон; get_or_init
//! инициализирует его при первом обращении, в отличие от
//! повторной компиляции в каждом вызове.
//! Это эвристика приоритета, а не классификатор успешности команды.
//!
//! Константы определяют максимум 20 строк ошибок, долю бюджета 1/4,
//! резерв 64 байта для маркеров и предел восьми итераций уточнения.
//! TRUNCATION_SUFFIX содержит многобайтовый символ многоточия.
//! При вычислении размера используются байты, включая этот суффикс.
//!
//! ## Дедупликация соседних строк
//!
//! collapse_duplicate_lines собирает Vec<&str> из input.lines().
//! Итератор peekable позволяет сравнить следующую строку с текущей
//! без её потребления. Пока значения равны, счётчик увеличивается.
//! Серия из N одинаковых строк заменяется строкой с маркером …×N.
//! Разнесённые в разных местах одинаковые строки не объединяются.
//! Порядок остальных строк сохраняется, но исходный CRLF и финальный
//! перевод строки могут не сохраниться. Это важно при обработке
//! вывода, где пробелы или границы строк имеют смысл.
//!
//! compact_generic сравнивает с max_chars длину stripped,
//! а не длину collapsed. Если исходник уже помещается,
//! добавленный маркер для коротких повторов теоретически способен
//! сделать итог больше лимита. Если collapsed уже достаточно короток,
//! вызов truncate_head_tail всё равно возможен. Это отдельный
//! пограничный случай, а не строгое доказательство предела.
//!
//! ## Бюджет начала и конца
//!
//! fit_head_tail получает срез строк и общий бюджет на каждую сторону.
//! Первый цикл отбирает последовательные строки с начала,
//! считая line.len()+1 для перевода строки. Если целая следующая
//! строка не помещается, цикл прерывается. Второй цикл через rev()
//! движется с конца, останавливаясь до пересечения с head.
//! Кортеж (head_count, tail_count) возвращает два числа.
//! Срезы строк не копируют их содержимое. Последовательность
//! длинных строк может оставить обе части пустыми.
//!
//! preserved_block_cost суммирует длину заголовка блока,
//! строк и разделителей. sum::<usize>() явно выбирает тип суммы.
//! collect_preserved резервирует место для заголовка,
//! фильтрует середину по is_error_line и сохраняет первые
//! подходящие диагностики до лимита строк и байтов.
//! При непомещающейся строке берётся допустимый фрагмент,
//! если для него достаточно места, затем цикл прекращается.
//! Это не оптимизация всех комбинаций строк: после большой
//! строки более короткие поздние ошибки уже не рассматриваются.
//!
//! truncate_to_char_boundary уменьшает индекс, пока он не совпадёт
//! с границей UTF-8. is_char_boundary проверяет допустимость
//! байтовой позиции для среза &str; без этого Rust может panic.
//! Функция возвращает заимствованный префикс без копирования.
//! Она не гарантирует сохранение целой графемы или визуального слова.
//!
//! ## Итеративное уточнение
//!
//! truncate_head_tail сначала выделяет четверть max_chars под
//! диагностику. На каждой итерации рассчитывается бюджет одной
//! стороны: (max_chars - reserved - MARKER_RESERVE) / 2.
//! saturating_sub не допускает переполнения при вычитании
//! из usize. Сужение начала/конца расширяет удаляемую середину,
//! в ней могут появиться новые ошибки, меняющие стоимость блока.
//! Алгоритм уточняет reserve до стабилизации (cost <= reserved)
//! либо до MAX_BUDGET_PASSES. Кортежное присваивание обновляет
//! head_count, tail_count и preserved одновременно на уровне
//! выражения. Если сходимость не достигнута, резервируется
//! максимальная доля бюджета для диагностики и расчёт повторяется.
//!
//! После выбора диапазонов omitted вычисляет число полностью
//! пропущенных строк после дедупликации, не исходное число записей.
//! Строка, сохранённая частично, тоже уменьшает этот счётчик.
//! Результат строится в String: начало, маркер, блок диагностики,
//! конец. with_capacity — резерв памяти, не ограничитель.
//! Финальный pop удаляет завершающий LF.
//!
//! ## Гарантии и пограничные случаи
//!
//! Комментарий обещает строгий max_chars, однако при очень маленьком
//! лимите сам обязательный маркер может быть длиннее бюджета.
//! Ветка возврата collapsed при коротком stripped также требует
//! отдельной проверки. Очень длинная строка без признаков ошибки
//! может исчезнуть целиком, поскольку head/tail сохраняет целые строки.
//! В этом алгоритме нет финального измерения токенов, глобальной
//! проверки всех вариантов размера или сохранения смысла JSON/кода.
//! Повторная обработка текста может изменить прежние маркеры.
//! Потребление памяти на исходник и временные Vec не ограничивается
//! самим лимитом выходного текста.
//!
//! Тесты проверяют дедупликацию, ANSI, head/tail, сохранение ошибок,
//! максимум 20 диагностик, обрезку длинных ошибок и UTF-8.
//! Полезны дополнительные проверки нулевого/малого бюджета,
//! коротких повторов, одного большого ряда, CRLF и Unicode-графем.
//! В текущем проходе тесты не выполнялись.

use super::ansi::strip_ansi;
use regex::Regex;
use std::sync::OnceLock;

/// Lines matching this pattern are candidates for preservation during
/// head/tail truncation (subject to the preserved-error budget).
const ERROR_PATTERN: &str = "error|Error|ERROR|failed|FAILED|panic|FATAL|Exception";

/// Maximum number of error/diagnostic lines preserved from the omitted middle.
const MAX_PRESERVED_ERROR_LINES: usize = 20;

/// Fraction of `max_chars` reserved for the preserved-error block.
const PRESERVED_BUDGET_DIVISOR: usize = 4;

/// Room kept aside for marker lines (`[… N lines omitted …]` + preserved header).
const MARKER_RESERVE: usize = 64;

/// Worst-case length of the preserved block header line (count of 2 digits).
const MAX_PRESERVED_HEADER_LEN: usize = 49;

/// Suffix appended to a preserved line truncated to fit the budget.
const TRUNCATION_SUFFIX: &str = " …";

/// Minimum useful fragment length before bothering to truncate a line.
const MIN_TRUNCATED_FRAGMENT: usize = 16;

/// Cap on budget-refinement passes (converges in 2-3 in practice).
const MAX_BUDGET_PASSES: usize = 8;

// Разделяем скомпилированный шаблон между вызовами.
static ERROR_RE: OnceLock<Regex> = OnceLock::new();

fn is_error_line(line: &str) -> bool {
    ERROR_RE
        .get_or_init(|| Regex::new(ERROR_PATTERN).expect("ERROR_PATTERN is a valid regex"))
        .is_match(line)
}

/// Generic compaction applied to every tool result regardless of tool name.
///
/// 1. Strip ANSI escape sequences.
/// 2. Collapse consecutive duplicate lines into `…×N` notation.
/// 3. If the output still exceeds `max_chars`, keep head + tail with a
///    `[… N lines omitted …]` marker. Up to `max_chars / 4` is reserved to
///    also preserve error/diagnostic lines (matching `ERROR_PATTERN`) from
///    the omitted middle. The assembled result never exceeds `max_chars`.
pub fn compact_generic(input: &str, max_chars: usize) -> String {
    // Сначала удаляем распознанные управляющие последовательности.
    let stripped = strip_ansi(input);
    // Объединяем только соседние одинаковые строки.
    let collapsed = collapse_duplicate_lines(&stripped);

    // Проверяется stripped, а не фактическая длина collapsed.
    if stripped.len() <= max_chars {
        return collapsed;
    }

    truncate_head_tail(&collapsed, max_chars)
}

/// Collapse consecutive duplicate lines into `line …×N` notation.
fn collapse_duplicate_lines(input: &str) -> String {
    let lines: Vec<&str> = input.lines().collect();
    if lines.is_empty() {
        return input.to_string();
    }

    let mut result = String::with_capacity(input.len());
    // Смотрим вперёд без потери очередной отличающейся строки.
    let mut iter = lines.iter().peekable();

    while let Some(line) = iter.next() {
        let mut count = 1;
        // Считаем последовательную серию равных значений.
        while iter.peek() == Some(&line) {
            count += 1;
            iter.next();
        }

        if count > 1 {
            result.push_str(line);
            result.push_str(&format!(" …×{}", count));
        } else {
            result.push_str(line);
        }

        if iter.peek().is_some() {
            result.push('\n');
        }
    }

    result
}

/// Count how many lines fit from the start and from the end of `lines`
/// within `char_budget` (each), without overlapping.
// Выбираем число целых строк с обеих сторон без пересечения.
fn fit_head_tail(lines: &[&str], char_budget: usize) -> (usize, usize) {
    let mut head_count = 0;
    let mut head_size = 0;
    for (i, line) in lines.iter().enumerate() {
        // Учитываем байты строки и предполагаемый LF.
        let candidate = head_size + line.len() + 1;
        if candidate > char_budget {
            break;
        }
        head_size = candidate;
        head_count = i + 1;
    }

    let mut tail_count = 0;
    let mut tail_size = 0;
    // Идём с конца, пока не пересекли уже выбранное начало.
    for i in (0..lines.len()).rev() {
        if i < head_count {
            break;
        }
        let candidate = tail_size + lines[i].len() + 1;
        if candidate > char_budget {
            break;
        }
        tail_size = candidate;
        tail_count += 1;
    }

    (head_count, tail_count)
}

fn preserved_header(count: usize) -> String {
    format!("[{} preserved error line(s) from omitted middle:]", count)
}

/// Cost in chars of the preserved block as assembled: header line + one
/// newline per preserved line + the lines themselves.
// Стоимость диагностического блока в байтах вместе с заголовком.
fn preserved_block_cost(block: &[String]) -> usize {
    if block.is_empty() {
        return 0;
    }
    preserved_header(block.len()).len() + 1 + block.iter().map(|line| line.len() + 1).sum::<usize>()
}

/// Collect up to [`MAX_PRESERVED_ERROR_LINES`] error lines from the omitted
/// middle. The returned block (header included) never costs more than
/// `budget` chars; a line that only partially fits is truncated with
/// [`TRUNCATION_SUFFIX`] when a useful fragment remains.
fn collect_preserved(middle: &[&str], budget: usize) -> Vec<String> {
    // Резервируем заголовок; saturating_sub не уходит ниже нуля.
    let line_budget = budget.saturating_sub(MAX_PRESERVED_HEADER_LEN + 1);
    let mut preserved: Vec<String> = Vec::new();
    let mut used = 0;

    // Эвристически выбираем ошибки из удаляемой середины.
    for line in middle.iter().filter(|line| is_error_line(line)) {
        if preserved.len() >= MAX_PRESERVED_ERROR_LINES {
            break;
        }
        if used + line.len() < line_budget {
            used += line.len() + 1;
            preserved.push((*line).to_string());
            continue;
        }
        // Line does not fit whole: keep a truncated fragment if it is
        // still useful, then stop (nothing after can fit either).
        let room = line_budget.saturating_sub(used + 1);
        if room >= TRUNCATION_SUFFIX.len() + MIN_TRUNCATED_FRAGMENT {
            let keep = room - TRUNCATION_SUFFIX.len();
            // Обрезаем по корректной границе UTF-8 перед добавлением суффикса.
            let mut fragment = truncate_to_char_boundary(line, keep).to_string();
            fragment.push_str(TRUNCATION_SUFFIX);
            preserved.push(fragment);
        }
        break;
    }

    preserved
}

/// Truncate `s` to at most `max` bytes without splitting a UTF-8 char.
fn truncate_to_char_boundary(s: &str, max: usize) -> &str {
    if s.len() <= max {
        return s;
    }
    let mut end = max;
    // Отступаем от произвольной байтовой позиции до допустимой границы.
    while end > 0 && !s.is_char_boundary(end) {
        end -= 1;
    }
    &s[..end]
}

/// Truncate `input` to head + tail with a marker, preserving error lines.
///
/// The preserved-error block is allocated from the same `max_chars` budget
/// (up to a quarter of it), then head and tail split the remainder, so the
/// assembled result never exceeds `max_chars`. Shrinking head/tail grows the
/// middle and can change which error lines are preserved, so the allocation
/// is refined over a few passes until the reserved cost stabilizes.
fn truncate_head_tail(input: &str, max_chars: usize) -> String {
    let lines: Vec<&str> = input.lines().collect();
    if lines.is_empty() {
        return input.to_string();
    }

    // Не более четверти бюджета выделяется на диагностический блок.
    let preserved_budget = max_chars / PRESERVED_BUDGET_DIVISOR;

    let mut reserved = 0;
    let mut head_count = 0;
    let mut tail_count = 0;
    let mut preserved: Vec<String> = Vec::new();
    let mut converged = false;

    // Ограничиваем число перерасчётов, чтобы не зациклиться.
    for _ in 0..MAX_BUDGET_PASSES {
        // Остаток после резерва делим между началом и концом.
        let char_budget = max_chars.saturating_sub(reserved + MARKER_RESERVE) / 2;
        let (head, tail) = fit_head_tail(&lines, char_budget);
        if head + tail >= lines.len() {
            return input.to_string();
        }
        // Новые границы середины могут изменить набор сохраняемых ошибок.
        let block = collect_preserved(&lines[head..lines.len() - tail], preserved_budget);
        let cost = preserved_block_cost(&block);
        (head_count, tail_count, preserved) = (head, tail, block);
        // Зарезервированного объёма уже достаточно для выбранного блока.
        if cost <= reserved {
            converged = true;
            break;
        }
        reserved = cost;
    }

    // Запасной расчёт с максимальной долей резерва.
    if !converged {
        // Pathological input kept growing the reserved cost; fall back to the
        // worst-case reservation so the size guarantee still holds.
        reserved = preserved_budget;
        let char_budget = max_chars.saturating_sub(reserved + MARKER_RESERVE) / 2;
        let (head, tail) = fit_head_tail(&lines, char_budget);
        if head + tail >= lines.len() {
            return input.to_string();
        }
        preserved = collect_preserved(&lines[head..lines.len() - tail], preserved_budget);
        (head_count, tail_count) = (head, tail);
    }

    let head_lines = &lines[..head_count];
    let tail_lines = &lines[lines.len() - tail_count..];
    // Число полностью пропущенных строк после дедупликации.
    let omitted = lines.len() - head_count - tail_count - preserved.len();

    // capacity не ограничивает последующие push_str; малый бюджет требует проверки.
    let mut result = String::with_capacity(max_chars);
    for line in head_lines {
        result.push_str(line);
        result.push('\n');
    }
    result.push_str(&format!("[… {} lines omitted …]\n", omitted));
    if !preserved.is_empty() {
        result.push_str(&preserved_header(preserved.len()));
        result.push('\n');
        for line in &preserved {
            result.push_str(line);
            result.push('\n');
        }
    }
    for line in tail_lines {
        result.push_str(line);
        result.push('\n');
    }

    // Remove trailing newline
    if result.ends_with('\n') {
        result.pop();
    }

    result
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_collapse_duplicate_lines() {
        let input = "foo\nfoo\nfoo\nbar\nbaz\nbaz";
        let result = collapse_duplicate_lines(input);
        assert_eq!(result, "foo …×3\nbar\nbaz …×2");
    }

    #[test]
    fn test_collapse_no_duplicates() {
        let input = "foo\nbar\nbaz";
        assert_eq!(collapse_duplicate_lines(input), "foo\nbar\nbaz");
    }

    #[test]
    fn test_truncate_preserves_short_input() {
        let input = "short\noutput";
        assert_eq!(compact_generic(input, 8000), "short\noutput");
    }

    #[test]
    fn test_truncate_large_output() {
        let mut input = String::new();
        for i in 0..1000 {
            input.push_str(&format!("line {}\n", i));
        }
        let result = compact_generic(&input, 100);
        assert!(result.contains("lines omitted"));
        assert!(result.lines().count() < 100);
    }

    #[test]
    fn test_strip_ansi_applied() {
        let input = "\x1b[31mhello\x1b[0m";
        assert_eq!(compact_generic(input, 8000), "hello");
    }

    #[test]
    fn test_truncate_preserves_error_lines_from_middle() {
        let mut lines: Vec<String> = (0..500)
            .map(|i| format!("info line number {}", i))
            .collect();
        lines.insert(
            250,
            "error[E0308]: mismatched types at the middle".to_string(),
        );
        let input = lines.join("\n");

        let result = compact_generic(&input, 2000);
        assert!(result.contains("error[E0308]: mismatched types at the middle"));
        assert!(result.contains("lines omitted"));
        // Non-error middle lines stay omitted
        assert!(!result.contains("info line number 250"));
        assert!(!result.contains("info line number 249"));
    }

    #[test]
    fn test_truncate_caps_preserved_error_lines() {
        let mut lines: Vec<String> = (0..600).map(|i| format!("padding line {}", i)).collect();
        for i in 0..30 {
            lines.insert(300 + i * 2, format!("ERROR unique diagnostic {}", i));
        }
        let input = lines.join("\n");

        let result = compact_generic(&input, 4000);
        assert_eq!(
            result.matches("ERROR unique diagnostic").count(),
            MAX_PRESERVED_ERROR_LINES
        );
        assert!(result.len() <= 4000);
    }

    #[test]
    fn test_preserved_error_lines_respect_max_chars() {
        // 25 long error lines in the middle: the preserved block must stay
        // within the budget, truncating individual lines as needed.
        let mut lines: Vec<String> = (0..600).map(|i| format!("padding line {}", i)).collect();
        for i in 0..25 {
            lines.insert(300 + i * 2, format!("error diagnostic {:0>1000}", i));
        }
        let input = lines.join("\n");

        let result = compact_generic(&input, 2000);
        assert!(
            result.len() <= 2000,
            "result of {} chars exceeds max_chars",
            result.len()
        );
        assert!(result.contains("preserved error line"));
        assert!(result.contains(TRUNCATION_SUFFIX));
    }

    #[test]
    fn test_preserved_block_empty_when_no_errors_in_middle() {
        let lines: Vec<String> = (0..1000).map(|i| format!("plain line {}", i)).collect();
        let input = lines.join("\n");

        let result = compact_generic(&input, 500);
        assert!(result.len() <= 500);
        assert!(result.contains("lines omitted"));
        assert!(!result.contains("preserved error line"));
    }

    #[test]
    fn test_truncate_to_char_boundary_multibyte() {
        let s = "ééééé"; // 10 bytes, 5 chars
        assert_eq!(truncate_to_char_boundary(s, 4), "éé");
        assert_eq!(truncate_to_char_boundary(s, 100), s);
    }
}
