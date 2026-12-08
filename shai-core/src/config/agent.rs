//! # Урок 149. AgentConfig: параметры агента и значения по умолчанию
//!
//! AgentProviderConfig описывает провайдер, переменные, модель
//! и стратегию tool calling. McpToolConfig объединяет транспорт,
//! списки разрешённых/исключённых инструментов и required:
//! последний флаг используется при построении агента.
//! AgentTools содержит builtin, builtin_excluded, MCP-карту
//! и настройки Bash. Это декларативная конфигурация, не сама
//! система проверки полномочий. Реальное исполнение находится
//! в agent/builder.rs и agent/actions/tools.rs.
//!
//! ## Serde и Default
//!
//! #[serde(default)] заполняет отсутствующее поле через Default;
//! #[serde(default = "имя_функции")] использует указанный helper.
//! Это не то же самое, что вызов Default для всей структуры.
//! Например AgentTools::default() включает builtin=["*"],
//! но десериализация объекта tools={} получает пустой Vec
//! для builtin. Отсутствующий целиком tools вызывает Default.
//! У CompactionConfig::default() max_cached_commands=50,
//! но при десериализации compaction={} это поле получает 0
//! через обычный usize::default(). Такие различия важны при
//! частичных конфигурациях. null не всегда эквивалентен
//! отсутствию поля; для Option он обычно означает None.
//!
//! AgentConfig требует name и description, остальные поля
//! имеют defaults. max_tokens=4096, temperature=0.0.
//! default_system_prompt возвращает маркер CODER_BASE_PROMPT,
//! который обрабатывается при формировании промпта.
//! default_llm_provider вызывает ShaiConfig::load, при ошибке
//! использует глобальный Default. expect требует существования
//! выбранного профиля; успешно загруженный пустой providers
//! может вызвать panic. Десериализация профиля агента таким
//! образом может выполнять файловое чтение через default helper.
//! env_vars копируются вместе с возможными секретами.
//!
//! ## Compaction и Verification
//!
//! CompactionConfig по умолчанию включает сокращение результатов:
//! 8000 байт текста на output, 85000 на trace, Some(100) вызовов
//! инструментов за ход, 50 записей кэша команд и 100 чтений.
//! Названия max_*_chars не меняют семантику String::len() —
//! в реализации compacter это преимущественно байтовые оценки,
//! не строгие лимиты токенов. Option<usize> различает конкретный
//! предел и отсутствие значения. find_exclude_patterns содержит
//! подстроки путей, а не полноценные glob-шаблоны.
//! Эти параметры сами по себе не доказывают, что каждая ветка
//! исполнения их учитывает. Например стратегии Function Calling
//! могут пересоздавать запрос и терять параметры генерации.
//!
//! VerificationConfig по умолчанию выключен, timeout_secs=30.
//! HashMap<String, Vec<String>> сопоставляет язык с программой
//! и аргументами. cargo check и go build ./... проверяют проект;
//! другие команды используют маркер {files} для отдельных файлов.
//! Синтаксическая проверка Python через compile не запускает
//! скомпилированный пользовательский модуль и не создаёт
//! обычный pyc, но всё равно запускается процесс Python.
//! tsc --noEmit с аргументом файла не равен проектной проверке
//! с tsconfig. Команды могут требовать установленных программ,
//! выполнять build scripts и иметь побочные эффекты.
//! Пользовательские команды конфигурации требуют доверия.
//! Верификация не является sandbox или доказательством безопасности.
//!
//! ## Сохранение и обнаружение профилей
//!
//! agents_dir выбирает XDG_CONFIG_HOME или home/.config,
//! создаёт shai/agents и возвращает PathBuf.
//! agent_config_path добавляет имя и суффикс .config.json;
//! legacy использует .config. В отличие от SessionPersist,
//! здесь нет проверки имени на допустимые компоненты пути.
//! Если имя поступает из недоверенного источника, файловые
//! операции требуют дополнительной проверки границ каталога.
//! load сначала проверяет новый файл, затем legacy только
//! при отсутствии нового. StripComments читает JSON с комментариями.
//! save пишет форматированный JSON напрямую, без атомарной
//! замены, отдельного chmod или шифрования.
//! Файл может содержать значения ключей и MCP-токены.
//!
//! list_agents читает каталог, извлекает Unicode-имя файла,
//! удаляет известный суффикс, сортирует и dedup удаляет
//! соседние равные имена. Не проверяется, что запись —
//! корректный файл конфигурации, а не каталог или ссылка.
//! exists подавляет ошибки вычисления пути и использует оба
//! варианта имени. delete удаляет первый найденный формат;
//! если существуют оба, legacy может остаться доступным.
//!
//! ## Проверка инструментов
//!
//! is_builtin_tool_enabled использует буквальный contains
//! и не учитывает "*" либо builtin_excluded.
//! is_mcp_tool_enabled аналогично проверяет enabled_tools
//! без wildcard и excluded_tools. get_all_enabled_mcp_tools
//! собирает имена через values().flat_map().cloned().collect()
//! без дедупликации, сортировки или применения исключений.
//! Это ограниченные helpers, а не полный алгоритм builder.
//! Тесты verification_default_tests проверяют наличие
//! ожидаемых аргументов Python/TypeScript, но не запускают
//! эти программы и не доказывают успешную компиляцию.
//! В этом учебном проходе тесты не запускались.

use super::config::ShaiConfig;
use crate::tools::mcp::McpConfig;
use crate::tools::BashToolConfig;
use json_comments::StripComments;
use serde::{Deserialize, Serialize};
use shai_llm::ToolCallMethod;
use std::collections::HashMap;
use std::path::PathBuf;

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct AgentProviderConfig {
    pub provider: String,
    pub env_vars: HashMap<String, String>,
    pub model: String,
    pub tool_method: ToolCallMethod,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct McpToolConfig {
    pub config: McpConfig,
    #[serde(default = "default_enabled_tools")]
    pub enabled_tools: Vec<String>,
    #[serde(default)]
    pub excluded_tools: Vec<String>,
    /// Whether this MCP server is required to start successfully (default: false)
    /// If false, connection errors will be logged as warnings and agent will continue
    #[serde(default)]
    pub required: bool,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct AgentTools {
    #[serde(default)]
    pub builtin: Vec<String>,
    #[serde(default)]
    pub builtin_excluded: Vec<String>,
    #[serde(default)]
    pub mcp: HashMap<String, McpToolConfig>,
    /// Limits for the built-in bash tool (default / max timeout).
    #[serde(default)]
    pub bash: BashToolConfig,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct AgentConfig {
    pub name: String,
    pub description: String,
    #[serde(default = "default_llm_provider")]
    pub llm_provider: AgentProviderConfig,
    #[serde(default)]
    pub tools: AgentTools,
    #[serde(default = "default_system_prompt")]
    pub system_prompt: String,
    #[serde(default = "default_max_tokens")]
    pub max_tokens: u32,
    #[serde(default = "default_temperature")]
    pub temperature: f32,
    #[serde(default)]
    pub compaction: CompactionConfig,
    #[serde(default)]
    pub verification: VerificationConfig,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
// Ограничения конфигурации; их фактическая семантика зависит от исполнителя.
pub struct CompactionConfig {
    #[serde(default = "default_true")]
    pub enabled: bool,
    #[serde(default = "default_max_output_chars")]
    pub max_output_chars: usize,
    #[serde(default = "default_max_tool_calls_per_turn")]
    pub max_tool_calls_per_turn: Option<usize>,
    #[serde(default)]
    // serde(default) для usize даёт 0 при частичном JSON, не 50 из Default.
    pub max_cached_commands: usize,
    #[serde(default = "default_max_trace_chars")]
    pub max_trace_chars: usize,
    /// Maximum number of cached read results (per file path + line range)
    #[serde(default = "default_max_cached_reads")]
    pub max_cached_reads: usize,
    /// Default exclusion patterns for the find tool (substrings matched against file paths)
    #[serde(default = "default_find_exclude_patterns")]
    pub find_exclude_patterns: Vec<String>,
}

impl Default for CompactionConfig {
    fn default() -> Self {
        Self {
            enabled: true,
            max_output_chars: 8000,
            max_tool_calls_per_turn: Some(100),
            max_cached_commands: 50,
            max_trace_chars: 85000,
            max_cached_reads: 100,
            find_exclude_patterns: default_find_exclude_patterns(),
        }
    }
}

fn default_max_cached_reads() -> usize {
    100
}

fn default_find_exclude_patterns() -> Vec<String> {
    vec![
        ".git".to_string(),
        "target".to_string(),
        "node_modules".to_string(),
        ".next".to_string(),
        "dist".to_string(),
    ]
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct VerificationConfig {
    /// Whether post-edit verification is enabled (default: false)
    #[serde(default)]
    pub enabled: bool,
    /// Maximum time in seconds to wait for the verification command to complete
    #[serde(default = "default_verification_timeout_secs")]
    pub timeout_secs: u64,
    /// Mapping of language name to verification command.
    /// Defaults use stdlib-only tools. Users can override per-language.
    #[serde(default = "default_verification_commands")]
    pub commands: HashMap<String, Vec<String>>,
}

impl Default for VerificationConfig {
    fn default() -> Self {
        Self {
            enabled: false,
            timeout_secs: 30,
            commands: default_verification_commands(),
        }
    }
}

fn default_verification_timeout_secs() -> u64 {
    30
}

fn default_verification_commands() -> HashMap<String, Vec<String>> {
    let mut commands = HashMap::new();
    // Project-scoped verifiers: run once, no file arguments
    commands.insert("rust".to_string(), vec!["cargo".into(), "check".into()]);
    commands.insert(
        "go".to_string(),
        vec!["go".into(), "build".into(), "./...".into()],
    );
    // Per-file verifiers: `{files}` is replaced with each edited file and the
    // command runs once per file (several of these only check the first file
    // argument when given many)
    // Syntax-only check via `compile()`: unlike `python -m py_compile` it does
    // not write `__pycache__/*.pyc` artifacts next to the edited sources.
    commands.insert(
        "python".to_string(),
        vec![
            "python".into(),
            "-c".into(),
            "import sys; compile(open(sys.argv[1], encoding='utf-8').read(), sys.argv[1], 'exec')"
                .into(),
            "{files}".into(),
        ],
    );
    // Per-file check that understands TypeScript syntax (`node --check` only
    // parses JavaScript and rejects valid TS). Note: with file arguments tsc
    // ignores tsconfig.json; projects that want a project-scoped check can
    // override this with e.g. ["tsc", "-p", ".", "--noEmit"].
    commands.insert(
        "typescript".to_string(),
        vec!["tsc".into(), "--noEmit".into(), "{files}".into()],
    );
    commands.insert(
        "javascript".to_string(),
        vec!["node".into(), "--check".into(), "{files}".into()],
    );
    commands.insert(
        "perl".to_string(),
        vec!["perl".into(), "-c".into(), "{files}".into()],
    );
    commands.insert(
        "ruby".to_string(),
        vec!["ruby".into(), "-c".into(), "{files}".into()],
    );
    commands.insert(
        "bash".to_string(),
        vec!["bash".into(), "-n".into(), "{files}".into()],
    );
    commands.insert(
        "php".to_string(),
        vec!["php".into(), "-l".into(), "{files}".into()],
    );
    commands.insert(
        "lua".to_string(),
        vec!["luac".into(), "-p".into(), "{files}".into()],
    );
    commands
}

fn default_true() -> bool {
    true
}

fn default_max_output_chars() -> usize {
    8000
}

fn default_max_tool_calls_per_turn() -> Option<usize> {
    Some(100)
}

fn default_max_trace_chars() -> usize {
    85000
}

// Default-helper может выполнять чтение глобального файла.
fn default_llm_provider() -> AgentProviderConfig {
    let shai_config = ShaiConfig::load().unwrap_or_else(|e| {
        tracing::warn!("Failed to load config, using default: {}", e);
        ShaiConfig::default()
    });

    let provider_config = shai_config
        .get_selected_provider()
        .expect("No provider configured in default config");

    AgentProviderConfig {
        provider: provider_config.provider.clone(),
        env_vars: provider_config.env_vars.clone(),
        model: provider_config.model.clone(),
        tool_method: provider_config.tool_method,
    }
}

fn default_system_prompt() -> String {
    "{{CODER_BASE_PROMPT}}".to_string()
}

fn default_max_tokens() -> u32 {
    4096
}

fn default_temperature() -> f32 {
    0.0
}

fn default_enabled_tools() -> Vec<String> {
    vec!["*".to_string()]
}

impl Default for AgentTools {
    fn default() -> Self {
        Self {
            builtin: vec!["*".to_string()],
            builtin_excluded: Vec::new(),
            mcp: HashMap::new(),
            bash: BashToolConfig::default(),
        }
    }
}

impl AgentConfig {
    /// Get the agents directory path
    pub fn agents_dir() -> Result<PathBuf, Box<dyn std::error::Error>> {
        let config_dir = std::env::var("XDG_CONFIG_HOME")
            .map(PathBuf::from)
            .or_else(|_| {
                dirs::home_dir()
                    .map(|home| home.join(".config"))
                    .ok_or("Could not find home directory")
            })?;

        let agents_dir = config_dir.join("shai").join("agents");
        std::fs::create_dir_all(&agents_dir)?;
        Ok(agents_dir)
    }

    /// Get the path for a specific agent config file
    pub fn agent_config_path(agent_name: &str) -> Result<PathBuf, Box<dyn std::error::Error>> {
        let agents_dir = Self::agents_dir()?;
        // Имя здесь не проходит отдельную проверку компонентов пути.
        Ok(agents_dir.join(format!("{}.config.json", agent_name)))
    }

    /// Get the legacy path for a specific agent config file
    fn legacy_agent_config_path(agent_name: &str) -> Result<PathBuf, Box<dyn std::error::Error>> {
        let agents_dir = Self::agents_dir()?;
        Ok(agents_dir.join(format!("{}.config", agent_name)))
    }

    /// Load an agent config from file
    pub fn load(agent_name: &str) -> Result<Self, Box<dyn std::error::Error>> {
        let config_path = Self::agent_config_path(agent_name)?;

        if config_path.exists() {
            let content_bytes = std::fs::read(config_path)?;
            let content_stripped = StripComments::new(&content_bytes[..]);
            let config: AgentConfig = serde_json::from_reader(content_stripped)?;
            return Ok(config);
        }

        let legacy_path = Self::legacy_agent_config_path(agent_name)?;
        if legacy_path.exists() {
            let content_bytes = std::fs::read(legacy_path)?;
            let content_stripped = StripComments::new(&content_bytes[..]);
            let config: AgentConfig = serde_json::from_reader(content_stripped)?;
            return Ok(config);
        }

        Err(format!("Agent config '{}' does not exist", agent_name).into())
    }

    /// Save the agent config to file
    pub fn save(&self) -> Result<(), Box<dyn std::error::Error>> {
        let config_path = Self::agent_config_path(&self.name)?;
        let content = serde_json::to_string_pretty(self)?;
        // Прямая запись профиля, включая возможные секретные значения.
        std::fs::write(&config_path, content)?;
        Ok(())
    }

    /// List all available agents
    pub fn list_agents() -> Result<Vec<String>, Box<dyn std::error::Error>> {
        let agents_dir = Self::agents_dir()?;
        let mut agents = Vec::new();

        if agents_dir.exists() {
            for entry in std::fs::read_dir(agents_dir)? {
                let entry = entry?;
                let path = entry.path();

                if let Some(filename) = path.file_name().and_then(|n| n.to_str()) {
                    if let Some(agent_name) = filename
                        .strip_suffix(".config.json")
                        .or_else(|| filename.strip_suffix(".config"))
                    {
                        agents.push(agent_name.to_string());
                    }
                }
            }
        }

        agents.sort();
        agents.dedup();
        Ok(agents)
    }

    /// Check if an agent config exists
    pub fn exists(agent_name: &str) -> bool {
        Self::agent_config_path(agent_name)
            .map(|p| p.exists())
            .unwrap_or(false)
            || Self::legacy_agent_config_path(agent_name)
                .map(|p| p.exists())
                .unwrap_or(false)
    }

    /// Delete an agent config
    pub fn delete(agent_name: &str) -> Result<(), Box<dyn std::error::Error>> {
        let config_path = Self::agent_config_path(agent_name)?;
        let legacy_path = Self::legacy_agent_config_path(agent_name)?;

        if config_path.exists() {
            std::fs::remove_file(config_path)?;
            return Ok(());
        }

        if legacy_path.exists() {
            std::fs::remove_file(legacy_path)?;
            return Ok(());
        }

        Err(format!("Agent config '{}' does not exist", agent_name).into())
    }

    /// Check if a builtin tool is enabled
    pub fn is_builtin_tool_enabled(&self, tool_name: &str) -> bool {
        // Буквальное совпадение, не обработка wildcard и исключений.
        self.tools.builtin.contains(&tool_name.to_string())
    }

    /// Check if a specific MCP tool is enabled
    pub fn is_mcp_tool_enabled(&self, mcp_name: &str, tool_name: &str) -> bool {
        self.tools
            .mcp
            .get(mcp_name)
            .map(|mcp_tool| mcp_tool.enabled_tools.contains(&tool_name.to_string()))
            .unwrap_or(false)
    }

    /// Get all enabled MCP tool names across all MCP configs
    pub fn get_all_enabled_mcp_tools(&self) -> Vec<String> {
        self.tools
            .mcp
            .values()
            .flat_map(|mcp_tool| &mcp_tool.enabled_tools)
            .cloned()
            .collect()
    }
}

#[cfg(test)]
mod verification_default_tests {
    use super::default_verification_commands;

    #[test]
    fn python_default_does_not_emit_bytecode_artifacts() {
        let cmds = default_verification_commands();
        let python = cmds.get("python").expect("python default present");
        // py_compile writes __pycache__/*.pyc next to the edited sources; the
        // default must use the side-effect-free compile() syntax check instead.
        assert!(
            !python.iter().any(|a| a.contains("py_compile")),
            "python default must not use py_compile: {:?}",
            python
        );
        assert!(python.iter().any(|a| a == "{files}"));
    }

    #[test]
    fn typescript_default_understands_ts_syntax() {
        let cmds = default_verification_commands();
        let ts = cmds.get("typescript").expect("typescript default present");
        // `node --check` only parses JavaScript and rejects valid TypeScript;
        // the default must use a TS-aware checker.
        assert!(
            !(ts.first().map(|s| s == "node").unwrap_or(false)
                && ts.iter().any(|a| a == "--check")),
            "typescript default must not be `node --check`: {:?}",
            ts
        );
        assert_eq!(ts.first().map(|s| s.as_str()), Some("tsc"));
        assert!(ts.iter().any(|a| a == "--noEmit"));
        assert!(ts.iter().any(|a| a == "{files}"));
    }
}
