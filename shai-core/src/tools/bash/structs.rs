//! # Урок 28. Параметры Bash, конфигурация и Option
//!
//! BashToolConfig — настройки оператора, а BashToolParams — аргументы
//! конкретного запроса модели. Это разные уровни доверия. u32 хранит
//! целые неотрицательные значения от 0 до 2^32-1. Option<u32> отличает
//! отсутствие значения от явного числа. HashMap<String, String> хранит
//! пары имени и значения переменных окружения.
//!
//! Serde Deserialize читает конфигурацию, Serialize записывает её.
//! #[serde(default = "...")] вызывает указанную функцию для отсутствующего
//! поля. Реализация Default использует те же функции, чтобы значения
//! при создании через Rust и при чтении неполного JSON совпадали.
//! JsonSchema у параметров описывает ожидаемые аргументы модели.
//!
//! resolve_timeout_secs — чистая функция: она не запускает процесс,
//! не обращается к часам и не меняет config. match Some(0) | None
//! объединяет два шаблона, Some(n) извлекает явное значение.
//! Обычный default равен 300 секундам, max — 1800. Положительное
//! значение ограничивается через min, если max не равен нулю.
//! Ноль от модели трактуется как отсутствие, а нулевой default
//! оператора возвращает None ещё до проверки max. Это важная
//! особенность реальной семантики: в данном случае ограничения нет,
//! даже если max положительный. None здесь обозначает отсутствие таймера.
//!
//! Тесты проверяют отсутствующий аргумент, ноль, верхнюю границу,
//! и конфигурацию оператора без тайм-аута. Контроль времени ограничивает
//! длительность операции, но не права процесса и не объём его побочных
//! эффектов. Реальное применение таймера находится в bash.rs.

use schemars::JsonSchema;
use serde::{Deserialize, Serialize};
use std::collections::HashMap;

/// Per-agent bash tool limits. Nested under `AgentConfig.tools.bash`.
#[derive(Debug, Clone, Serialize, Deserialize)]
// Политика оператора: отделена от параметров одного вызова.
pub struct BashToolConfig {
    /// Applied when the tool call omits `timeout` (or when the model passes
    /// `0`, which is ignored — unlimited is operator-config only). Set to `0`
    /// here to disable the default timeout for this agent. Default: 300.
    #[serde(default = "default_bash_default_timeout_secs")]
    pub default_timeout_secs: u32,
    /// Hard cap on any model-requested timeout (including the default).
    /// Default: 1800. `0` means no cap (operator only).
    #[serde(default = "default_bash_max_timeout_secs")]
    pub max_timeout_secs: u32,
}

// Default — стандартный trait, а не автоматическое чтение файла.
impl Default for BashToolConfig {
    fn default() -> Self {
        Self {
            default_timeout_secs: default_bash_default_timeout_secs(),
            max_timeout_secs: default_bash_max_timeout_secs(),
        }
    }
}

fn default_bash_default_timeout_secs() -> u32 {
    300
}

fn default_bash_max_timeout_secs() -> u32 {
    1800
}

#[derive(Debug, Clone, Deserialize, JsonSchema)]
// Типизированные параметры, получаемые из JSON.
pub struct BashToolParams {
    /// The bash command to execute
    pub command: String,
    /// Timeout in seconds. Omit to use the agent default (300s). Values are
    /// capped by `tools.bash.max_timeout_secs` (default 1800). `0` is **not**
    /// unlimited — it is ignored and the agent default applies (unlimited is
    /// operator-config only via `tools.bash.default_timeout_secs = 0`).
    pub timeout: Option<u32>,
    /// Working directory for command execution (optional)
    pub working_dir: Option<String>,
    /// Environment variables to set (optional)
    #[serde(default)]
    pub env: HashMap<String, String>,
}

/// Resolve the effective timeout for a bash call.
///
/// - `params_timeout == Some(0)` → **ignored** (model cannot opt out); treat as omit
/// - `params_timeout == Some(n)` → `min(n, max)` (or uncapped if operator max is 0)
/// - `params_timeout == None` → default; `default_timeout_secs == 0` → no limit (operator)
pub fn resolve_timeout_secs(params_timeout: Option<u32>, config: &BashToolConfig) -> Option<u32> {
    // Option позволяет различать отсутствие и явное число.
    let requested = match params_timeout {
        // A model-facing `timeout: 0` must not disable the hang fix.
        Some(0) | None => {
            if config.default_timeout_secs == 0 {
                // Ранний возврат: ветвь не доходит до сравнения с max.
                return None;
            }
            config.default_timeout_secs
        }
        Some(n) => n,
    };
    if config.max_timeout_secs == 0 {
        Some(requested)
    } else {
        // min выбирает меньшее из двух чисел.
        Some(requested.min(config.max_timeout_secs))
    }
}

#[cfg(test)]
// Чистая функция проверяется без запуска процессов.
mod resolve_tests {
    use super::*;

    #[test]
    fn omitted_uses_default_capped_by_max() {
        let cfg = BashToolConfig::default();
        assert_eq!(resolve_timeout_secs(None, &cfg), Some(300));
        let cfg = BashToolConfig {
            default_timeout_secs: 5000,
            max_timeout_secs: 1800,
        };
        assert_eq!(resolve_timeout_secs(None, &cfg), Some(1800));
    }

    #[test]
    fn model_zero_uses_default_not_unlimited() {
        let cfg = BashToolConfig::default();
        assert_eq!(resolve_timeout_secs(Some(0), &cfg), Some(300));
        let cfg = BashToolConfig {
            default_timeout_secs: 60,
            max_timeout_secs: 1800,
        };
        assert_eq!(resolve_timeout_secs(Some(0), &cfg), Some(60));
    }

    #[test]
    fn explicit_capped_by_max() {
        let cfg = BashToolConfig::default();
        assert_eq!(resolve_timeout_secs(Some(60), &cfg), Some(60));
        assert_eq!(resolve_timeout_secs(Some(99999), &cfg), Some(1800));
    }

    #[test]
    fn operator_default_zero_means_unlimited_when_omitted() {
        let cfg = BashToolConfig {
            default_timeout_secs: 0,
            max_timeout_secs: 1800,
        };
        assert_eq!(resolve_timeout_secs(None, &cfg), None);
        // Model still cannot pass 0 to mean unlimited when operator default is 0:
        // Some(0) is treated as omit → still None (operator unlimited).
        assert_eq!(resolve_timeout_secs(Some(0), &cfg), None);
        assert_eq!(resolve_timeout_secs(Some(10), &cfg), Some(10));
    }
}
