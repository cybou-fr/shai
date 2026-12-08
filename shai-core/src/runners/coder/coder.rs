//! # Урок 91. CoderBrain: контекст, бюджет и решение агента
//!
//! CoderBrain не является самой нейросетью и не исполняет команды.
//! Он соединяет LlmClient с интерфейсом Brain и определяет,
//! как из текущего состояния получить следующее решение агента.
//! Arc<LlmClient> разделяет владение API-клиентом, String хранит
//! имя модели и шаблон системного промпта. Option<String>
//! cached_prompt различает ещё не сформированный и готовый текст.
//! #[derive(Clone)] клонирует поля: Arc остаётся общим,
//! а владеющие строки копируются.
//!
//! new выбирает стандартный шаблон {{CODER_BASE_PROMPT}},
//! with_custom_prompt позволяет задать свой текст. В структуре
//! есть temperature, но next_step строит запрос с context.temperature,
//! а не с self.temperature. Поэтому значение конструктора само
//! по себе не определяет температуру фактического запроса.
//! Temperature управляет вариативностью выборки модели; ноль
//! не гарантирует полностью воспроизводимый ответ.
//!
//! ## Подготовка истории
//!
//! next_step принимает &mut self, позволяя изменить кэш,
//! а также владеющий ThinkerContext и снимок ToolBudgetRef.
//! context.trace.clone() создаёт копию вектора сообщений.
//! При положительном max_trace_chars клонируется карта метаданных
//! под read guard, затем вызывается compact_trace_if_needed.
//! Сжатие применяется к локальной копии истории, не изменяя
//! исходный trace этим вызовом. Лимит выражен в символах по
//! контракту контекста, а не в токенах модели; точную семантику
//! метрики нужно смотреть в реализации Compacter.
//!
//! ## Статический и динамический контекст
//!
//! match по &self.cached_prompt заимствует Option. При первом шаге
//! render_system_prompt_template формирует базовый текст, который
//! сохраняется в кэше. При следующих шагах он клонируется.
//! Это уменьшает повторную работу, но окружение, Git-снимок,
//! память, каталог Skills и проектные инструкции внутри базового
//! текста могут устареть. Автоматического сброса кэша здесь нет.
//! Это локальный кэш String, не кэш внимания модели и не
//! серверное кэширование токенов.
//!
//! system_prompt_full получает изменяемую копию базового промпта.
//! Если доступен todo_read, get_todo_read вызывает его напрямую
//! и добавляет актуальный список. Plan mode дополняет текст
//! правилами планирования. Активные промпты загружаются с диска
//! заново по именам и добавляются после этих инструкций.
//! Таким образом, часть контекста динамическая, часть кэшируется.
//! Текстовые инструкции не являются технической изоляцией.
//!
//! ## Бюджет инструментов
//!
//! budget.count — число вызовов, soft_limit — необязательный
//! мягкий предел. Ветви if/else if выбирают одно предупреждение:
//! на пределе и каждые пять вызовов после него — критическое,
//! при достижении 90% и 70% — предупреждения, иначе периодические
//! контрольные точки. Целочисленные вычисления процентов
//! округляются вниз. is_multiple_of проверяет кратность.
//! Без soft_limit контрольная точка появляется через десять
//! вызовов. Это подсказки для модели, не принудительная остановка.
//! Жёсткий предел проверяется управляющим слоем AgentCore.
//!
//! ## Запрос к модели и решение
//!
//! trace.insert(0, ...) добавляет System-сообщение в начало
//! локального списка. Вставка в начало Vec сдвигает элементы.
//! Builder получает имя модели, историю и температуру;
//! build() возвращает Result, map_err преобразует ошибку
//! в AgentError::LlmError. chat_with_tools получает запрос,
//! представление доступных инструментов и выбранный метод
//! tool calling. .await ожидает ответ провайдера; именно здесь
//! модель принимает решение на основе отправленного контекста.
//!
//! usage.as_ref().map(...) извлекает необязательную статистику:
//! prompt_tokens, completion_tokens и cached_tokens. Отсутствующие
//! числа заменяются нулём, что не всегда означает фактический ноль.
//! Кэшированные токены в usage — статистика API, отличная от
//! cached_prompt в Rust. Кортеж передаётся в ThinkerDecision.
//!
//! choices.into_iter().next().unwrap() потребляет первый вариант
//! ответа и предполагает непустой список. Пустой ответ провайдера
//! может вызвать panic; это отдельный вопрос надёжности.
//! Если сообщение Assistant не содержит tool calls либо список
//! пуст, возвращается agent_pause. Иначе — agent_continue.
//! Не-Assistant сообщение тоже попадает в ветку continue.
//! Pause здесь не гарантирует, что задача пользователя выполнена:
//! это решение на основании формы ответа, а не независимая оценка
//! качества результата. Реальный переход состояния и исполнение
//! выбранных инструментов выполняются управляющим слоем агента.
//!
//! Фабрика coder создаёт журнал файлов, стандартный набор tools
//! и TodoStorage, затем передаёт их AgentBuilder. Возвращаемый
//! AgentCore может быть дополнительно настроен вызывающим кодом.
//! Так связаны конфигурация, Brain и инфраструктура исполнения.
//! В данном проходе изменены только комментарии.

use std::sync::Arc;

use async_trait::async_trait;
use openai_dive::v1::resources::chat::{
    ChatCompletionParametersBuilder, ChatMessage, ChatMessageContent,
};
use shai_llm::client::LlmClient;
use shai_llm::tool::LlmToolCall;
use tracing::debug;

use crate::agent::brain::ThinkerDecision;
use crate::agent::brain::ToolBudgetRef;
use crate::agent::{AgentBuilder, AgentCore, AgentError, Brain, ThinkerContext};
use crate::tools::types::{ContainsAnyTool, IntoToolBox};

use super::prompt::{get_todo_read, render_system_prompt_template, PLAN_MODE_PROMPT};
use crate::runners::compacter::compact_trace_if_needed;

#[derive(Clone)]
// Brain хранит клиента, параметры и кэш сформированного текста.
pub struct CoderBrain {
    pub llm: Arc<LlmClient>,
    pub model: String,
    pub system_prompt_template: String,
    pub temperature: f32,
    pub cached_prompt: Option<String>,
}

impl CoderBrain {
    pub fn new(llm: Arc<LlmClient>, model: String) -> Self {
        debug!(target: "brain::coder", provider =?llm.provider_name(), model = ?model);
        Self {
            llm,
            model,
            system_prompt_template: "{{CODER_BASE_PROMPT}}".to_string(),
            temperature: 0.0,
            cached_prompt: None,
        }
    }

    pub fn with_custom_prompt(
        llm: Arc<LlmClient>,
        model: String,
        system_prompt_template: String,
        temperature: f32,
    ) -> Self {
        debug!(target: "brain::coder", provider =?llm.provider_name(), model = ?model);
        Self {
            llm,
            model,
            system_prompt_template,
            temperature,
            cached_prompt: None,
        }
    }
}

#[async_trait]
impl Brain for CoderBrain {
    async fn next_step(
        &mut self,
        context: ThinkerContext,
        budget: ToolBudgetRef,
    ) -> Result<ThinkerDecision, AgentError> {
        // Работаем с копией истории для текущего запроса.
        let mut trace = context.trace.clone();

        // Apply session-level trace compaction if needed
        if context.max_trace_chars > 0 {
            // Снимок метаданных под read guard, затем локальное сжатие.
            let metadata = context.tool_call_metadata.read().await.clone();
            compact_trace_if_needed(&mut trace, context.max_trace_chars, &metadata);
        }

        // Render the user's system prompt template (cached after first call)
        // Базовый текст формируется один раз на экземпляр Brain.
        let system_prompt = match &self.cached_prompt {
            Some(cached) => cached.clone(),
            None => {
                let rendered = render_system_prompt_template(&self.system_prompt_template);
                // Копируем текст в кэш, оставляя rendered для данного шага.
                self.cached_prompt = Some(rendered.clone());
                rendered
            }
        };

        // Add todo status if available
        // Динамические дополнения не записываются обратно в базовый кэш.
        let mut system_prompt_full = system_prompt.clone();
        // Внутреннее чтение текущего Todo для контекста модели.
        if let Some(tool) = context.available_tools.get_tool("todo_read") {
            let todo_status = get_todo_read(&tool).await;
            system_prompt_full += &todo_status;
        }

        // Add plan mode instructions
        // Текстовое правило; фактическая политика определяется исполнителем.
        if context.is_plan_mode {
            system_prompt_full += "\n\n";
            system_prompt_full += PLAN_MODE_PROMPT;
        }

        // Inject active system prompts
        if !context.active_prompts.is_empty() {
            // Загружаем активные инструкции заново для каждого шага.
            let loaded = crate::tools::prompts::load_active_prompts(&context.active_prompts);
            for (name, body) in loaded {
                system_prompt_full += "\n\n--- Active system prompt: ";
                system_prompt_full += &name;
                system_prompt_full += " ---\n";
                system_prompt_full += &body;
            }
        }

        // Inject dynamic budget awareness hints
        // Снимок счётчика; soft_limit используется для подсказок.
        let tool_calls = budget.count;
        if let Some(soft_budget) = budget.soft_limit {
            if tool_calls >= soft_budget {
                // Critical notice every 5 calls once soft budget is exceeded
                // Критическая подсказка на пределе и затем каждые пять вызовов.
                if tool_calls == soft_budget || (tool_calls - soft_budget).is_multiple_of(5) {
                    system_prompt_full += "\n\n--- CRITICAL ---\n";
                    system_prompt_full += &format!(
                        "You have made {} tool calls — you may be going too deep. Step back and assess whether you already have the information you need.",
                        tool_calls
                    );
                }
            } else if tool_calls >= soft_budget * 9 / 10 {
                system_prompt_full += "\n\n--- BUDGET WARNING ---\n";
                system_prompt_full += &format!(
                    "You have used {}/{} tool calls. Prioritize completing the task immediately.",
                    tool_calls, soft_budget
                );
            } else if tool_calls >= soft_budget * 7 / 10 {
                system_prompt_full += "\n\n--- Progress note ---\n";
                system_prompt_full += &format!(
                    "You have used {}/{} tool calls. Be efficient with your remaining calls.",
                    tool_calls, soft_budget
                );
            } else if tool_calls > 0 && tool_calls.is_multiple_of(5) {
                // Gentle reminder every 5 calls below soft budget
                system_prompt_full += "\n\n--- Progress Checkpoint ---\n";
                system_prompt_full += &format!(
                    "You have made {} tool calls so far. Briefly assess your progress: what have you accomplished, what remains, and what is the most efficient path forward?",
                    tool_calls
                );
            }
        } else {
            // No soft budget configured — use periodic checkpoint every 10 calls
            if tool_calls > 0 && tool_calls.is_multiple_of(10) {
                system_prompt_full += "\n\n--- Progress Checkpoint ---\n";
                system_prompt_full += &format!(
                    "You have made {} tool calls so far. Briefly assess your progress: what have you accomplished, what remains, and what is the most efficient path forward?",
                    tool_calls
                );
            }
        }

        // Помещаем системное сообщение перед остальной историей.
        trace.insert(
            0,
            ChatMessage::System {
                content: ChatMessageContent::Text(system_prompt_full),
                name: None,
            },
        );

        // get next step with custom temperature
        debug!(target: "brain::coder", temperature = context.temperature, "temperature");
        let request = ChatCompletionParametersBuilder::default()
            .model(&self.model)
            .messages(trace)
            // Фактическая температура берётся из контекста, не из поля Brain.
            .temperature(context.temperature)
            .build()
            .map_err(|e| AgentError::LlmError(e.to_string()))?;

        let brain_decision = self
            .llm
            // Делегируем модели выбор текста и/или инструментов.
            .chat_with_tools(
                request,
                &context.available_tools.into_toolbox(),
                context.method,
            )
            .await
            .map_err(|e| AgentError::LlmError(shai_llm::describe_llm_error(&e.to_string())))?;

        // Extract token usage information
        // Необязательная статистика провайдера превращается в кортеж.
        let token_usage = brain_decision.usage.as_ref().map(|usage| {
            let input = usage.prompt_tokens.unwrap_or(0);
            let output = usage.completion_tokens.unwrap_or(0);
            let cached = usage
                .prompt_tokens_details
                .as_ref()
                .map(|d| d.cached_tokens)
                .unwrap_or(0);
            (input, output, cached)
        });

        debug!(target: "brain::coder", usage = ?brain_decision.usage, "LLM response usage");

        // stop here if there's no other tool calls
        // Предполагаем непустой choices; это место возможного panic.
        let message = brain_decision.choices.into_iter().next().unwrap().message;
        if let ChatMessage::Assistant { tool_calls, .. } = &message {
            // Отсутствие новых вызовов означает паузу, не доказанное достижение цели.
            if tool_calls.as_ref().is_none_or(|calls| calls.is_empty()) {
                return Ok(match token_usage {
                    Some((input_tokens, output_tokens, cached_tokens)) => {
                        ThinkerDecision::agent_pause_with_tokens(
                            message,
                            input_tokens,
                            output_tokens,
                            cached_tokens,
                        )
                    }
                    None => ThinkerDecision::agent_pause(message),
                });
            }
        }
        Ok(match token_usage {
            Some((input_tokens, output_tokens, cached_tokens)) => {
                ThinkerDecision::agent_continue_with_tokens(
                    message,
                    input_tokens,
                    output_tokens,
                    cached_tokens,
                )
            }
            None => ThinkerDecision::agent_continue(message),
        })
    }
}

/// Coder agent factory — returns AgentCore directly so callers can configure working_dir.
pub fn coder(llm: Arc<LlmClient>, model: String) -> AgentCore {
    let fs_log = Arc::new(crate::tools::FsOperationLog::new());
    // Формируем инструменты и общее хранилище для нового агента.
    let (tools, todo_storage) = AgentBuilder::create_default_tools(fs_log);

    AgentBuilder::with_brain(Box::new(CoderBrain::new(llm.clone(), model)))
        .tools(tools)
        .set_todo_storage(todo_storage)
        .build()
}
