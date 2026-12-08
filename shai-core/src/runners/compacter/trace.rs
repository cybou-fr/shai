//! # Урок 100. Сжатие истории агента: progressive и priority-based
//!
//! Trace — последовательность ChatMessage, представляющая историю
//! взаимодействия. Контекстное окно LLM ограничено токенами, поэтому
//! длинные результаты инструментов могут вытеснять полезный контекст
//! или делать запрос слишком большим. В этом модуле применяется
//! сжатие старых Tool-сообщений, не генеративная суммаризация диалога.
//!
//! ## Оценка размера
//!
//! estimate_trace_chars получает &[ChatMessage], заимствованный срез.
//! iter().map(...) вычисляет длину каждого сообщения, sum()
//! складывает значения. match по enum выделяет System, User,
//! Tool, Assistant и Developer. Шаблон | объединяет варианты
//! с одинаковой обработкой. Для Assistant поле content является
//! Option, поэтому as_ref и and_then извлекают только Text.
//! unwrap_or(0) даёт ноль для отсутствующего или иного содержимого.
//!
//! Функция измеряет байты текста через s.len(), не Unicode-символы
//! и не токены. Она не включает аргументы tool calls, идентификаторы,
//! нетекстовый контент, служебные поля JSON, схемы инструментов
//! и прочие части запроса. CoderBrain добавляет System-сообщение
//! после сокращения локального trace. Поэтому даже соблюдённый
//! max_chars не гарантирует попадание полного запроса в окно модели.
//!
//! ## Прогрессивное сокращение
//!
//! compact_trace_progressive получает &mut [ChatMessage],
//! то есть изменяемый срез. pct = total * 100 / max_chars.max(1)
//! вычисляет целочисленный процент; max(1) защищает деление
//! от нуля, но не переполнение умножения для огромных значений.
//! Выбирается целевой бюджет одного старого Tool-сообщения:
//! - менее 50%: ничего;
//! - от 50%: 4000 байтов;
//! - от 70%: 2000 байтов;
//! - от 85%: 500 байтов.
//!
//! keep_recent=100 защищает последние сто сообщений, не ходов
//! пользователя и не групп вызовов. Если сообщений не больше ста,
//! сокращение не применяется независимо от объёма текста.
//! cutoff отделяет старую часть истории. iter_mut().take(cutoff)
//! даёт изменяемые ссылки на элементы старого префикса.
//! if let выбирает только Tool с Text. Уже помеченные
//! "[compacted]" и достаточно короткие строки пропускаются.
//! *s = compact_generic(...) заменяет содержимое, сохраняя
//! роль и остальные поля сообщения. _tool_metadata не используется.
//! Флаг compacted показывает, что была выполнена замена, а не
//! обязательно точное число сэкономленных байтов.
//!
//! ## Жёсткое сокращение
//!
//! compact_trace_if_needed сначала вызывает прогрессивную стадию.
//! Её bool не сохраняется: если новая оценка уже под лимитом,
//! функция возвращает false, даже если история была изменена.
//! Если лимит превышен, снова выделяется старый префикс.
//! Собирается Vec<(usize, usize)> с индексами Tool-сообщений
//! и их длиной. Размер сравнивается с длиной "[compacted]":
//! это не проверка префикса, поэтому некоторые уже сокращённые
//! записи с метаданными могут повторно попасть в кандидаты.
//!
//! sort_by_key с std::cmp::Reverse(size) сортирует по убыванию
//! размера. Это жадная стратегия (greedy): сначала выбираются
//! наиболее крупные результаты, а не наиболее неважные по смыслу.
//! Сортировка M кандидатов требует порядка O(M log M) сравнений;
//! предварительное сканирование истории линейно по числу сообщений.
//! Алгоритм не анализирует семантику пользовательской цели.
//!
//! Цикл останавливается при достижении max_chars или исчерпании
//! кандидатов. Для выбранного Tool берётся tool_call_id, затем
//! HashMap метаданных позволяет восстановить название инструмента
//! и primary_param. Примеры текстовых заглушек:
//! "[compacted] read(src/main.rs)" или просто "[compacted]".
//! Option::map строит строку при наличии записи,
//! unwrap_or_else лениво использует запасной вариант.
//! Сохраняется исходный tool_call_id, что важно для связи результата
//! с запросом Assistant. Роль Tool и позиция в последовательности
//! также сохраняются; исходное содержимое теряется.
//!
//! current_total обновляется вычитанием old_size и прибавлением
//! new_size. Если заглушка из метаданных длиннее оригинала,
//! общий размер может вырасти. Здесь нет проверки, что замена
//! действительно короче. Функция возвращает bool выполненных замен,
//! не гарантию достижения лимита.
//!
//! ## Почему лимит не является строгим
//!
//! Последние 100 сообщений никогда не сокращаются этой функцией.
//! Старые User/System/Assistant/Developer и нетекстовые данные
//! не являются кандидатами. Если их объём превышает бюджет,
//! даже полная замена старых Tool-результатов не решит задачу.
//! Поэтому название hard compaction обозначает более сильную
//! эвристику, а не математический hard cap.
//! Сжатие сохраняет структуру связей, но может потерять факты,
//! ошибки и результаты, нужные для последующих решений.
//! В CoderBrain этот алгоритм работает над копией истории,
//! а не удаляет исходные сообщения непосредственно из AgentCore.
//!
//! Метаданные primary_param могут содержать путь или другой текст,
//! который также включается в заглушку. Сокращение не является
//! обезличиванием или гарантированным удалением секретов.
//!
//! ## Тестирование
//!
//! Тесты проверяют отсутствие ненужной обработки, сохранение
//! последних 100 сообщений, замену старых результатов, пороги
//! progressive и совместное применение стадий.
//! Некоторые проверки слабее заявленного намерения:
//! при 50%/70% входные строки уже меньше целевого бюджета,
//! поэтому тесты не доказывают фактическое сокращение.
//! Тест largest-first ищет любую заглушку, не идентификатор
//! конкретного крупнейшего сообщения. Тесты с одиночными
//! длинными строками не проверяют качество сохранения смысла.
//! Нужны отдельные проверки bool при одной progressive-стадии,
//! недостижимого лимита, повторных заглушек и полного бюджета
//! запроса в токенах. В этом проходе тесты не запускались.

use std::collections::HashMap;

use openai_dive::v1::resources::chat::{ChatMessage, ChatMessageContent};

use super::generic::compact_generic;
use crate::agent::agent::ToolCallInfo;

/// Estimate the total character length of a trace by summing message content lengths.
// Оценка суммарного текста в байтах, не полного запроса в токенах.
fn estimate_trace_chars(trace: &[ChatMessage]) -> usize {
    trace
        .iter()
        // Каждое сообщение преобразуется в числовую оценку размера.
        .map(|msg| {
            let text = match msg {
                ChatMessage::System { content, .. }
                | ChatMessage::User { content, .. }
                | ChatMessage::Tool { content, .. } => match content {
                    ChatMessageContent::Text(s) => s.len(),
                    _ => 0,
                },
                ChatMessage::Assistant { content, .. } => content
                    .as_ref()
                    .and_then(|c| match c {
                        ChatMessageContent::Text(s) => Some(s.len()),
                        _ => None,
                    })
                    .unwrap_or(0),
                ChatMessage::Developer { content, .. } => match content {
                    ChatMessageContent::Text(s) => s.len(),
                    _ => 0,
                },
            };
            text
        })
        .sum()
}

/// Progressively shrink old tool results before the hard limit is reached.
///
/// Applies `compact_generic` head/tail truncation to tool messages older than
/// `keep_recent`, using a target budget determined by trace size relative to
/// `max_chars`:
///
///   - 50%–70% of max_chars → shrink to 4000 chars
///   - 70%–85% of max_chars → shrink to 2000 chars
///   - 85%+ of max_chars    → shrink to 500 chars
///
/// Already-compacted entries (starting with `[compacted]`) are skipped.
fn compact_trace_progressive(
    trace: &mut [ChatMessage],
    max_chars: usize,
    _tool_metadata: &HashMap<String, ToolCallInfo>,
) -> bool {
    let total = estimate_trace_chars(trace);
    // Целочисленный процент; max(1) защищает деление от нуля.
    let pct = total * 100 / max_chars.max(1);

    // Чем ближе к пределу, тем меньше бюджет старого результата.
    let target_budget = if pct >= 85 {
        500
    } else if pct >= 70 {
        2000
    } else if pct >= 50 {
        4000
    } else {
        return false;
    };

    // Защищаем последние сообщения, а не последние сто ходов.
    let keep_recent = 100;
    if trace.len() <= keep_recent {
        return false;
    }

    let cutoff = trace.len() - keep_recent;
    let mut compacted = false;

    // Изменяем только старый префикс заимствованного среза.
    for msg in trace.iter_mut().take(cutoff) {
        if let ChatMessage::Tool {
            content: ChatMessageContent::Text(s),
            ..
        } = msg
        {
            if s.starts_with("[compacted]") || s.len() <= target_budget {
                continue;
            }
            // Меняем текст Tool, сохраняя идентификатор и роль.
            *s = compact_generic(s, target_budget);
            compacted = true;
        }
    }

    compacted
}

/// Compact older tool results in the trace when it exceeds `max_chars`.
///
/// Uses priority-based compaction: the largest tool results are compacted first
/// until the trace fits within `max_chars`. The most recent `keep_recent` messages
/// are always preserved. Compacted entries are replaced with a descriptive message
/// that includes the tool name and primary parameter (e.g. file path) so the LLM
/// knows what was compacted.
pub fn compact_trace_if_needed(
    trace: &mut [ChatMessage],
    max_chars: usize,
    tool_metadata: &HashMap<String, ToolCallInfo>,
) -> bool {
    // Progressive compaction first — shrink old tool results before hitting the hard limit
    // Результат bool первой стадии здесь не учитывается.
    compact_trace_progressive(trace, max_chars, tool_metadata);

    let total = estimate_trace_chars(trace);
    if total <= max_chars {
        return false;
    }

    let keep_recent = 100;
    if trace.len() <= keep_recent {
        return false;
    }

    let cutoff = trace.len() - keep_recent;

    // Collect indices of compactable tool messages (older than keep_recent) with their sizes
    // Кандидаты хранят индекс сообщения и его размер, не копию текста.
    let mut tool_indices: Vec<(usize, usize)> = Vec::new();
    for (i, msg) in trace.iter().enumerate().take(cutoff) {
        if let ChatMessage::Tool { content, .. } = msg {
            let size = match content {
                ChatMessageContent::Text(s) => s.len(),
                _ => 0,
            };
            // Only compact messages that are not already compacted
            // Сравнение длины не проверяет, начинается ли текст с маркера.
            if size > "[compacted]".len() {
                tool_indices.push((i, size));
            }
        }
    }

    // Sort by size descending — compact the largest entries first
    // Reverse меняет порядок сравнения: большие результаты идут первыми.
    tool_indices.sort_by_key(|&(_, size)| std::cmp::Reverse(size));

    let mut compacted = false;
    // Поддерживаем оценку инкрементально после каждой замены.
    let mut current_total = total;

    for &(idx, _size) in &tool_indices {
        if current_total <= max_chars {
            break;
        }

        let old_size = match &trace[idx] {
            ChatMessage::Tool { content, .. } => match content {
                ChatMessageContent::Text(s) => s.len(),
                _ => 0,
            },
            _ => continue,
        };

        if let ChatMessage::Tool { tool_call_id, .. } = &trace[idx] {
            // Строим короткую заглушку с информацией об исходном вызове.
            let replacement = tool_metadata
                .get(tool_call_id)
                .map(|info| match &info.primary_param {
                    Some(param) => format!("[compacted] {}({})", info.tool_name, param),
                    None => format!("[compacted] {}", info.tool_name),
                })
                .unwrap_or_else(|| "[compacted]".to_string());

            let new_size = replacement.len();
            // Сохраняем исходный tool_call_id, заменяя содержимое.
            trace[idx] = ChatMessage::Tool {
                tool_call_id: tool_call_id.clone(),
                content: ChatMessageContent::Text(replacement),
            };
            // Не проверяется, что новая заглушка действительно короче.
            current_total = current_total - old_size + new_size;
            compacted = true;
        }
    }

    // Возвращаем факт замены, а не доказательство достижения лимита.
    compacted
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_no_compaction_needed() {
        let mut trace = vec![ChatMessage::User {
            content: ChatMessageContent::Text("hello".to_string()),
            name: None,
        }];
        let metadata = HashMap::new();
        let result = compact_trace_if_needed(&mut trace, 10000, &metadata);
        assert!(!result);
    }

    #[test]
    fn test_compaction_replaces_old_tool_results() {
        let mut trace = Vec::new();
        let mut metadata = HashMap::new();
        for i in 0..120 {
            let id = format!("call-{}", i);
            trace.push(ChatMessage::Tool {
                tool_call_id: id.clone(),
                content: ChatMessageContent::Text("x".repeat(1000)),
            });
            metadata.insert(
                id,
                ToolCallInfo {
                    tool_name: "read".to_string(),
                    primary_param: Some(format!("src/file_{}.rs", i)),
                },
            );
        }
        let result = compact_trace_if_needed(&mut trace, 5000, &metadata);
        assert!(result);

        let compacted_count = trace.iter().filter(|m| {
            matches!(m, ChatMessage::Tool { content, .. } if matches!(content, ChatMessageContent::Text(t) if t.starts_with("[compacted]")))
        }).count();
        assert!(compacted_count > 0);
    }

    #[test]
    fn test_keeps_recent_messages_intact() {
        let mut trace = Vec::new();
        let mut metadata = HashMap::new();
        for i in 0..120 {
            let id = format!("call-{}", i);
            trace.push(ChatMessage::Tool {
                tool_call_id: id.clone(),
                content: ChatMessageContent::Text("x".repeat(1000)),
            });
            metadata.insert(
                id,
                ToolCallInfo {
                    tool_name: "read".to_string(),
                    primary_param: Some("src/file.rs".to_string()),
                },
            );
        }
        let _ = compact_trace_if_needed(&mut trace, 5000, &metadata);

        // Last 100 messages should still be the original content
        for msg in trace.iter().skip(trace.len().saturating_sub(100)) {
            if let ChatMessage::Tool { content, .. } = msg {
                match content {
                    ChatMessageContent::Text(t) => assert_eq!(t, &("x".repeat(1000))),
                    _ => panic!("Expected text content"),
                }
            }
        }
    }

    #[test]
    // Тест намерения largest-first; итоговая проверка ищет любую заглушку.
    fn test_priority_compaction_largest_first() {
        let mut trace = Vec::new();
        let mut metadata = HashMap::new();

        // Small tool result
        trace.push(ChatMessage::Tool {
            tool_call_id: "small".to_string(),
            content: ChatMessageContent::Text("x".repeat(100)),
        });
        // Large tool result
        trace.push(ChatMessage::Tool {
            tool_call_id: "large".to_string(),
            content: ChatMessageContent::Text("y".repeat(5000)),
        });
        // Small tool result
        trace.push(ChatMessage::Tool {
            tool_call_id: "small2".to_string(),
            content: ChatMessageContent::Text("z".repeat(100)),
        });

        metadata.insert(
            "small".to_string(),
            ToolCallInfo {
                tool_name: "read".to_string(),
                primary_param: Some("small.rs".to_string()),
            },
        );
        metadata.insert(
            "large".to_string(),
            ToolCallInfo {
                tool_name: "read".to_string(),
                primary_param: Some("large.rs".to_string()),
            },
        );
        metadata.insert(
            "small2".to_string(),
            ToolCallInfo {
                tool_name: "read".to_string(),
                primary_param: Some("small2.rs".to_string()),
            },
        );

        // Add padding to exceed keep_recent
        for i in 0..110 {
            let id = format!("pad-{}", i);
            trace.push(ChatMessage::Tool {
                tool_call_id: id.clone(),
                content: ChatMessageContent::Text("p".repeat(200)),
            });
            metadata.insert(
                id,
                ToolCallInfo {
                    tool_name: "bash".to_string(),
                    primary_param: None,
                },
            );
        }

        let result = compact_trace_if_needed(&mut trace, 10000, &metadata);
        assert!(result);

        // The large entry should be compacted (it's the biggest)
        let large_compacted = trace.iter().any(|m| {
            matches!(m, ChatMessage::Tool { content, .. } 
                if matches!(content, ChatMessageContent::Text(t) if t.contains("[compacted]")))
        });
        assert!(large_compacted);
    }

    #[test]
    fn test_progressive_no_compaction_under_50pct() {
        let mut trace = Vec::new();
        let metadata = HashMap::new();
        for _ in 0..110 {
            trace.push(ChatMessage::Tool {
                tool_call_id: "id".to_string(),
                content: ChatMessageContent::Text("x".repeat(100)),
            });
        }
        // total ≈ 11000 chars, max_chars = 100000 → ~11%
        compact_trace_progressive(&mut trace, 100000, &metadata);
        for msg in &trace {
            if let ChatMessage::Tool {
                content: ChatMessageContent::Text(s),
                ..
            } = msg
            {
                assert_eq!(s.len(), 100, "should not be compacted");
            }
        }
    }

    #[test]
    // Вход уже меньше целевого 4000, поэтому проверка не доказывает уменьшение.
    fn test_progressive_shrinks_at_50pct() {
        let mut trace = Vec::new();
        let metadata = HashMap::new();
        // 120 messages × 1000 chars = 120000 chars; max = 200000 → 60%
        for i in 0..120 {
            trace.push(ChatMessage::Tool {
                tool_call_id: format!("call-{}", i),
                content: ChatMessageContent::Text("x".repeat(1000)),
            });
        }
        compact_trace_progressive(&mut trace, 200000, &metadata);
        // First 20 messages should be shrunk to ≤ 4000
        for (i, msg) in trace.iter().take(20).enumerate() {
            if let ChatMessage::Tool {
                content: ChatMessageContent::Text(s),
                ..
            } = msg
            {
                assert!(
                    s.len() <= 4000,
                    "entry {} should be ≤4000, got {}",
                    i,
                    s.len()
                );
            }
        }
    }

    #[test]
    fn test_progressive_shrinks_at_70pct() {
        let mut trace = Vec::new();
        let metadata = HashMap::new();
        // 150 messages × 1000 chars = 150000; max = 200000 → 75%
        for i in 0..150 {
            trace.push(ChatMessage::Tool {
                tool_call_id: format!("call-{}", i),
                content: ChatMessageContent::Text("x".repeat(1000)),
            });
        }
        compact_trace_progressive(&mut trace, 200000, &metadata);
        // First 50 messages should be shrunk to ≤ 2000
        for (i, msg) in trace.iter().take(50).enumerate() {
            if let ChatMessage::Tool {
                content: ChatMessageContent::Text(s),
                ..
            } = msg
            {
                assert!(
                    s.len() <= 2000,
                    "entry {} should be ≤2000, got {}",
                    i,
                    s.len()
                );
            }
        }
    }

    #[test]
    fn test_progressive_shrinks_at_85pct() {
        let mut trace = Vec::new();
        let metadata = HashMap::new();
        // 180 messages × 1000 chars = 180000; max = 200000 → 90%
        for i in 0..180 {
            trace.push(ChatMessage::Tool {
                tool_call_id: format!("call-{}", i),
                content: ChatMessageContent::Text("x".repeat(1000)),
            });
        }
        compact_trace_progressive(&mut trace, 200000, &metadata);
        // First 80 messages should be shrunk to ≤ 500
        for (i, msg) in trace.iter().take(80).enumerate() {
            if let ChatMessage::Tool {
                content: ChatMessageContent::Text(s),
                ..
            } = msg
            {
                assert!(
                    s.len() <= 500,
                    "entry {} should be ≤500, got {}",
                    i,
                    s.len()
                );
            }
        }
    }

    #[test]
    fn test_progressive_skips_already_compacted() {
        let mut trace = Vec::new();
        let metadata = HashMap::new();
        // First message is already compacted
        trace.push(ChatMessage::Tool {
            tool_call_id: "already".to_string(),
            content: ChatMessageContent::Text("[compacted] read(src/main.rs)".to_string()),
        });
        // Rest are large
        for i in 0..120 {
            trace.push(ChatMessage::Tool {
                tool_call_id: format!("call-{}", i),
                content: ChatMessageContent::Text("x".repeat(1000)),
            });
        }
        compact_trace_progressive(&mut trace, 200000, &metadata);
        // Already-compacted entry should be unchanged
        if let ChatMessage::Tool {
            content: ChatMessageContent::Text(s),
            ..
        } = &trace[0]
        {
            assert_eq!(s, "[compacted] read(src/main.rs)");
        }
    }

    #[test]
    fn test_progressive_keeps_recent() {
        let mut trace = Vec::new();
        let metadata = HashMap::new();
        for i in 0..120 {
            trace.push(ChatMessage::Tool {
                tool_call_id: format!("call-{}", i),
                content: ChatMessageContent::Text("x".repeat(1000)),
            });
        }
        compact_trace_progressive(&mut trace, 200000, &metadata);
        // Last 100 messages should be unchanged
        for (i, msg) in trace.iter().enumerate().skip(20).take(100) {
            if let ChatMessage::Tool {
                content: ChatMessageContent::Text(s),
                ..
            } = msg
            {
                assert_eq!(s.len(), 1000, "recent entry {} should be unchanged", i);
            }
        }
    }

    #[test]
    fn test_progressive_then_hard_compaction() {
        let mut trace = Vec::new();
        let mut metadata = HashMap::new();
        // Large enough to trigger both progressive and hard compaction
        for i in 0..200 {
            let id = format!("call-{}", i);
            trace.push(ChatMessage::Tool {
                tool_call_id: id.clone(),
                content: ChatMessageContent::Text("x".repeat(10000)),
            });
            metadata.insert(
                id,
                ToolCallInfo {
                    tool_name: "read".to_string(),
                    primary_param: Some(format!("src/file_{}.rs", i)),
                },
            );
        }
        // max_chars is small enough that hard compaction will also kick in
        compact_trace_if_needed(&mut trace, 50000, &metadata);
        // Some entries should be hard-compacted
        let compacted_count = trace
            .iter()
            .filter(|m| {
                matches!(m, ChatMessage::Tool { content, .. } 
                if matches!(content, ChatMessageContent::Text(t) if t.starts_with("[compacted]")))
            })
            .count();
        assert!(compacted_count > 0, "expected hard compaction to occur");
    }
}
