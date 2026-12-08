//! # Урок 187. AppHeadless: сборка агента для автоматизации
//!
//! AgentKind различает Coder и Searcher; new выбирает Coder,
//! Searcher оставлен для будущего режима. temperature хранится
//! как Option<f32>: None означает отсутствие явного override.
//! set_temperature принимает &mut self и записывает Some.
//!
//! run принимает initial_trace по значению, настройки tools/remove,
//! флаг вывода trace и имя профиля. Пустая история печатает
//! usage и возвращает Ok, а не ошибку CLI.
//! Ветка Some(agent_name) создаёт агент по конфигурации,
//! добавляет историю, включает .sudo() и build.
//! Переданные tools/remove в этой ветке игнорируются:
//! набор определяется профилем. Sudo — внутренний режим
//! агента, не повышение полномочий ОС.
//!
//! ## Встроенный профиль и инструменты
//!
//! При отсутствии имени сначала загружается ShaiConfig::get_llm
//! и выводится модель/провайдер в stderr.
//! Если задан tools или remove, match выбирает конфигурацию:
//! Some(tools_str) имеет приоритет даже при Some(remove).
//! ToolConfig::new создаёт полный набор, add_tools добавляет
//! отсутствующие, а не заменяет список. Поэтому --tools
//! фактически не ограничивает набор выбранными именами.
//! --remove использует retain в tools.rs и исключает указанные.
//! Затем создаются toolbox и Box<dyn Brain>; Arc владеет
//! LlmClient, model перемещается в выбранную реализацию.
//! AgentBuilder::with_brain устанавливает инструменты и trace.
//! Этот путь не равен полной загрузке профиля через create:
//! используются вручную выбранные компоненты и defaults.
//! При отсутствии overrides вызывается AgentBuilder::default,
//! хотя клиент и model были загружены чуть выше. Начальная
//! строка диагностики не доказывает идентичность фактической
//! конфигурации, а часть работы может повторяться.
//!
//! Если temperature задана, async write() получает guard
//! RwLock агента и изменяет значение через разыменование.
//! После присваивания временный guard освобождается.
//! Однако в изученных ранее стратегиях Function Calling
//! новый request устанавливает 0.3, поэтому фактический
//! эффект CLI override зависит от пути генерации.
//!
//! ## Исполнение и выход
//!
//! with_event_handler подключает StdoutEventManager, который
//! в действительности форматирует события в stderr.
//! run().await возвращает Result<AgentResult, AgentError>.
//! В Ok деструктурируются поля success, message и trace.
//! Префикс _ у имён означает, что значения не используются.
//! При trace=true весь trace сериализуется в stdout как JSON.
//! Он может содержать историю пользователя, аргументы
//! инструментов, результаты файлов и конфиденциальные данные.
//! Без trace выводится только последний Assistant Text
//! или Tool content; другие варианты не печатаются.
//! Последнее сообщение не обязательно является итоговой
//! пользовательской репликой. Err агента только печатается,
//! затем run возвращает Ok. success=false также не даёт
//! ненулевой exit code. Для CI/скриптов это важное ограничение.
//! Ошибки подготовки и сериализации могут вернуться через ?,
//! но main в headless-ветке также подавляет результат handle_fix.
//!
//! Никакой интерактивной авторизации действий в этом пути
//! не предоставляется за счёт TUI; используйте доверенные
//! prompts, ограниченные tools и подходящую среду исполнения.
//! Исходная логика сохранена, агент и API не запускались.

use std::sync::Arc;

use crate::headless::tools::ToolConfig;

use super::tools::{list_all_tools, parse_tools_list, ToolName};
use openai_dive::v1::resources::chat::{ChatMessage, ChatMessageContent};
use shai_core::agent::{
    Agent, AgentBuilder, AgentError, AgentResult, Brain, LoggingConfig, StdoutEventManager,
};
use shai_core::config::agent::AgentConfig;
use shai_core::config::config::ShaiConfig;
use shai_core::runners::coder::coder::CoderBrain;
use shai_core::runners::searcher::searcher::SearcherBrain;
use shai_llm::LlmClient;

pub enum AgentKind {
    Coder,
    #[allow(dead_code)] // TODO: reserved for future "searcher" agent mode
    Searcher,
}

pub struct AppHeadless {
    kind: AgentKind,
    temperature: Option<f32>,
}

impl AppHeadless {
    pub fn new() -> Self {
        Self {
            kind: AgentKind::Coder,
            temperature: None,
        }
    }

    pub fn set_temperature(&mut self, temperature: f32) {
        self.temperature = Some(temperature);
    }

    pub async fn run(
        &self,
        initial_trace: Vec<ChatMessage>,
        tools: Option<String>,
        remove: Option<String>,
        trace: bool,
        agent_name: Option<String>,
    ) -> Result<(), Box<dyn std::error::Error>> {
        // Configure internal debug logging to file
        /*
        let _ = LoggingConfig::default()
            .level("debug")
            .file_path("agent_debug.log")
            .init();
        */

        // Validate that we have some input
        // Некорректный для этого режима ввод печатает usage, но возвращает Ok.
        if initial_trace.is_empty() {
            eprintln!("Error: Please provide a prompt for the coder agent");
            eprintln!(
                "Usage: shai \"your prompt here\" or using pipe echo \"your prompt here\" | shai"
            );
            return Ok(());
        }

        let agent = if let Some(agent_name) = agent_name {
            // Use custom agent from config
            AgentBuilder::create(Some(agent_name))
                .await
                .map_err(|e| format!("Failed to create agent: {}", e))?
                .with_traces(initial_trace)
                .sudo()
                .build()
        } else {
            // Use default agent with provided tools
            let (llm_client, model) = ShaiConfig::get_llm().await?;
            eprintln!(
                "\x1b[2m░ {} on {}\x1b[0m",
                model,
                llm_client.provider().name()
            );

            // Handle tool selection if needed
            if tools.is_some() || remove.is_some() {
                // Need custom tool configuration
                let tools = match (tools, remove) {
                    (Some(tools_str), _) => {
                        let selected_tools = parse_tools_list(&tools_str)?;
                        // new уже содержит все tools, add не превращает список в allowlist.
                        ToolConfig::new().add_tools(selected_tools)
                    }
                    (None, Some(remove_str)) => {
                        let tools_to_remove = parse_tools_list(&remove_str)?;
                        ToolConfig::new().remove_tools(tools_to_remove)
                    }
                    (None, None) => ToolConfig::new(),
                };

                let toolbox = tools.build_toolbox();
                let brain: Box<dyn Brain> = match self.kind {
                    AgentKind::Coder => Box::new(CoderBrain::new(Arc::new(llm_client), model)),
                    AgentKind::Searcher => {
                        Box::new(SearcherBrain::new(Arc::new(llm_client), model))
                    }
                };

                AgentBuilder::with_brain(brain)
                    .tools(toolbox)
                    .with_traces(initial_trace)
                    .sudo()
                    .build()
            } else {
                // Use default agent
                AgentBuilder::default()
                    .await
                    .map_err(|e| format!("Failed to create default agent: {}", e))?
                    .with_traces(initial_trace)
                    .sudo()
                    .build()
            }
        };

        if let Some(temp) = self.temperature {
            // Изменяем общую настройку под асинхронным write guard.
            *agent.temperature.write().await = temp;
        }

        let result = agent
            .with_event_handler(StdoutEventManager::new())
            .run()
            .await;

        match result {
            Ok(AgentResult {
                // Статус агента пока не используется для exit code.
                success: _success,
                message: _message,
                trace: agent_trace,
            }) => {
                // TODO: use `success` to set exit code and `message` for summary output
                if trace {
                    // Полная история в stdout может содержать чувствительные данные.
                    println!("{}", serde_json::to_string_pretty(&agent_trace)?);
                } else {
                    if let Some(message) = agent_trace.last() {
                        match message {
                            ChatMessage::Assistant {
                                content: Some(ChatMessageContent::Text(content)),
                                ..
                            } => {
                                println!("{}", content);
                            }
                            ChatMessage::Tool { content, .. } => {
                                println!("{}", content);
                            }
                            _ => {}
                        }
                    }
                }
            }
            Err(e) => {
                eprintln!("Agent failed: {}", e);
            }
        }
        Ok(())
    }
}
