//! # Урок 99. Конвейер сокращения отдельного ToolResult
//!
//! compact_tool_result принимает имя инструмента, необязательную
//! ссылку на карту JSON-метаданных, текст и CompactionConfig.
//! &str и &CompactionConfig заимствуют входы; результат String
//! владеет новым представлением. Option<&HashMap<...>> позволяет
//! не передавать метаданные без копирования всей карты.
//!
//! Если enabled=false, функция сразу возвращает копию исходника.
//! Даже удаление ANSI в этом случае не выполняется.
//! Это ранний выход (early return), исключающий лишнюю обработку.
//!
//! Если tool_name == "bash", цепочка and_then последовательно
//! извлекает запись "command", затем текст из serde_json::Value.
//! Каждый and_then возвращает None при отсутствии или несовпадении
//! типа; unwrap_or("") задаёт пустой fallback.
//! compact_bash выбирает специализированную эвристику по команде.
//! Для остальных инструментов создаётся копия исходника.
//! Обе ветви if возвращают String, который присваивается after_bash.
//!
//! После этого compact_generic выполняет очистку ANSI,
//! дедупликацию и сокращение head/tail для всех инструментов.
//! Порядок важен: специализированный фильтр видит исходные ANSI
//! и может пропустить цветную диагностику до её очистки.
//! Успешное сохранение ошибки в специализированной ветке не
//! гарантирует её полное сохранение после generic.
//!
//! Функция принимает только текст результата, не проверяет его
//! exit status и не меняет исходный ToolResult на уровне этого API.
//! Это локальная эвристика подготовки контекста, а не проверка
//! безопасности данных или формат-специфичная сериализация.
//! Например усечение JSON может сделать его непригодным для разбора.
//! Лимит вывода не ограничивает память, уже затраченную инструментом
//! на получение оригинала, и не является лимитом токенов модели.
//!
//! Тесты проверяют отключённый режим и очистку ANSI в Bash
//! и остальных инструментах. Они не проверяют все комбинации
//! порогов, метаданных или форматов диагностики.
//! Смотрите generic.rs и trace.rs для алгоритмов и ограничений.

use crate::config::agent::CompactionConfig;

use super::bash_aware::compact_bash;
use super::generic::compact_generic;

/// Compact tool output before it enters the trace.
///
/// Returns the compacted string. If compaction is disabled, returns the
/// original output unchanged.
pub fn compact_tool_result(
    tool_name: &str,
    tool_metadata: Option<&std::collections::HashMap<String, serde_json::Value>>,
    output: &str,
    config: &CompactionConfig,
) -> String {
    // Ранний выход: даже ANSI остаётся неизменным при отключении.
    if !config.enabled {
        return output.to_string();
    }

    // Tier B: bash command-aware compaction
    // Специализированная ветка только для Bash.
    let after_bash = if tool_name == "bash" {
        // Извлекаем необязательное поле command из JSON-метаданных.
        let command = tool_metadata
            .and_then(|m| m.get("command"))
            .and_then(|v| v.as_str())
            .unwrap_or("");
        // Первый проход ориентирован на формат известной команды.
        compact_bash(command, output, config.max_output_chars)
    } else {
        output.to_string()
    };

    // Tier A: generic compaction (ANSI strip, dedup, head/tail truncate)
    // Общий проход применяется ко всем результатам после специализированного.
    compact_generic(&after_bash, config.max_output_chars)
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::collections::HashMap;

    fn default_config() -> CompactionConfig {
        CompactionConfig::default()
    }

    #[test]
    fn test_disabled_returns_unchanged() {
        let mut config = default_config();
        config.enabled = false;
        let result = compact_tool_result("bash", None, "\x1b[31mhello\x1b[0m", &config);
        assert_eq!(result, "\x1b[31mhello\x1b[0m");
    }

    #[test]
    fn test_bash_compaction_strips_ansi() {
        let mut metadata = HashMap::new();
        metadata.insert("command".to_string(), serde_json::json!("echo hi"));
        let result = compact_tool_result(
            "bash",
            Some(&metadata),
            "\x1b[32mok\x1b[0m",
            &default_config(),
        );
        assert_eq!(result, "ok");
    }

    #[test]
    fn test_non_bash_strips_ansi() {
        let result = compact_tool_result("ls", None, "\x1b[31mhello\x1b[0m", &default_config());
        assert_eq!(result, "hello");
    }
}
