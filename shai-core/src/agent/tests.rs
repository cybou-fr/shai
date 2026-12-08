//! # Урок 157. Интеграционные тесты AgentCore без реальной LLM
//!
//! Тесты используют управляемые реализации Brain, чтобы проверять
//! агентный цикл отдельно от нестабильных ответов провайдера.
//! Это dependency injection: AgentBuilder получает Box<dyn Brain>,
//! поэтому настоящий CoderBrain можно заменить тестовым объектом.
//! #[tokio::test] создаёт runtime для async-функции.
//! init_test_logging настраивает диагностику.
//!
//! ## Тестовый инструмент и Brain
//!
//! SleepParams выводит Serialize, Deserialize и JsonSchema.
//! Отсутствующее duration_ms получает 1000 через serde(default).
//! SleepingTool хранит собственное duration_ms, переданное new.
//! #[tool(...)] — процедурный макрос из shai-macros,
//! создающий адаптацию метода к интерфейсу инструментов.
//! execute принимает _params, но игнорирует значение параметра:
//! длительность выбирается из поля self. Вызов sleep().await
//! приостанавливает задачу, не блокируя поток обычным sleep.
//! ToolResult::success возвращает синтетический текст.
//!
//! SleepingThinker хранит bool called_tool. Первый next_step
//! возвращает Assistant с ToolCall, последующие — agent_pause
//! с текстом we are done. &mut self позволяет менять флаг.
//! ThinkerContext и ToolBudgetRef игнорируются, поэтому этот
//! Brain не зависит от результата инструмента и не проверяет цель.
//! Состояние флага не сбрасывается при новом пользовательском ходе.
//! Вызов инструмента здесь заранее запрограммирован, а не
//! получен от LLM.
//!
//! ## Отмена и возобновление
//!
//! test_stop_current_task создаёт инструмент на 5000 мс,
//! агента с goal и sudo. Sudo означает обход интерактивного
//! разрешения приложения, а не повышение прав ОС.
//! controller предоставляет канал управления AgentCore.
//! tokio::spawn(async move { agent.run().await }) переносит
//! агента в отдельную Future и возвращает JoinHandle.
//! Instant::now измеряет прошедшее время монотонным способом.
//! После 500 мс тест получает состояние агента.
//! Если тот уже успешно завершился, тест возвращается раньше
//! и фактически не проверяет отмену. Drop JoinHandle не является
//! явной отменой задачи; runtime завершает оставшиеся задачи
//! согласно своему жизненному циклу.
//!
//! StopCurrentTask отправляется через контроллер.
//! Проверка elapsed < 3000 мс измеряет время от запуска
//! до ответа на запрос, а не независимо подтверждённое завершение
//! самого инструмента. Финальное состояние печатается, но
//! не утверждается через assert. Затем после задержки
//! отправляется SendUserInput, контроллер закрывается,
//! а handle.await ожидает результат задачи.
//! Этот сценарий проверяет путь stop/resume/drop, но не строго
//! отсутствие фоновой работы или конкретный результат отмены.
//! expect на отправке проверяет Result, а не каждый вариант
//! AgentResponse.
//!
//! ## Нормальное завершение и события
//!
//! test_tool_completes_normally запускает инструмент на 1000 мс.
//! Время измеряется после spawn и проверяется широким диапазоном
//! от 10 мс до 5 секунд. Порог не доказывает ровно одну секунду
//! работы. handle.await.unwrap() снимает JoinError, затем
//! match обрабатывает Result самого агента.
//! Проверяются success, непустой trace и наличие Assistant content,
//! но не точное соответствие Tool-ответа ожидаемому результату.
//!
//! test_event_handling использует Arc<tokio::sync::Mutex<Vec<String>>>.
//! Клон Arc переносится в замыкание on_event через move.
//! try_lock не ждёт: при занятом Mutex событие пропускается.
//! Debug превращает событие в строку, которая затем проверяется
//! через contains. После завершения агента тест ждёт 100 мс,
//! но эта задержка не является детерминированным барьером
//! доставки всех событий. Проверяется наличие StatusChanged
//! и слова Running, а не точная последовательность переходов.
//! Результат агента после снятия JoinError игнорируется.
//!
//! ## Реальные файловые инструменты
//!
//! RealToolsThinker увеличивает step и на первом шаге
//! генерирует ls для ".", на втором — read для "./Cargo.toml",
//! затем возвращает заранее заданный успех через agent_pause.
//! JSON arguments сериализуются строкой. Реальный ReadTool
//! в проекте ожидает свою схему; тестовый объект с path
//! верхнего уровня следует сопоставить с актуальным ReadParams.
//! В тесте используются настоящие LsTool и ReadTool, но
//! нет собственного TempDir/CWD: результат зависит от окружения.
//! Проверки ищут имена ls/read в Assistant tool_calls,
//! не подтверждают успешные ToolResult или содержание файла.
//! Следовательно, даже ошибка выполнения может не быть
//! замечена заранее запрограммированным Brain.
//!
//! Эти тесты полезны для проверки проводки AgentCore,
//! но более строгая проверка требует assertions по событиям,
//! состояниям, реальным результатам и cancellation, а также
//! детерминированной фикстуры и тайм-аутов.
//! Никакие тесты в данном проходе не запускались.

use super::brain::{Brain, ThinkerContext, ToolBudgetRef};
use super::builder::AgentBuilder;
use super::error::AgentError;
use super::{AgentRequest, PublicAgentState, ThinkerDecision};
use crate::agent::Agent;
use crate::tools::tool;
use crate::tools::{AnyTool, LsTool, ReadTool, ToolResult};
use async_trait::async_trait;
use openai_dive::v1::resources::chat::{ChatMessage, ChatMessageContent, Function, ToolCall};
use schemars::JsonSchema;
use serde::{Deserialize, Serialize};
use std::sync::Arc;
use std::time::Duration;
use tokio::sync::Mutex;

use crate::runners::test_helpers::init_test_logging;

// Parameters for the sleeping tool
#[derive(Serialize, Deserialize, JsonSchema)]
struct SleepParams {
    #[serde(default = "default_duration")]
    duration_ms: u64,
}

fn default_duration() -> u64 {
    1000
}

// Test tool that sleeps for a specified duration
struct SleepingTool {
    duration_ms: u64,
}

impl SleepingTool {
    fn new(duration_ms: u64) -> Self {
        Self { duration_ms }
    }
}

#[tool(
    name = "sleeping_tool",
    description = "A tool that sleeps for a specified duration"
)]
impl SleepingTool {
    // Длительность берётся из self, а не из аргумента инструмента.
    async fn execute(&self, _params: SleepParams) -> ToolResult {
        tokio::time::sleep(Duration::from_millis(self.duration_ms)).await;
        ToolResult::success("Finished sleeping".to_string())
    }
}

// Test thinker that calls the sleeping tool once then completes
struct SleepingThinker {
    called_tool: bool,
}

impl SleepingThinker {
    fn new() -> Self {
        Self { called_tool: false }
    }
}

#[async_trait]
impl Brain for SleepingThinker {
    async fn next_step(
        &mut self,
        _: ThinkerContext,
        _: ToolBudgetRef,
    ) -> Result<ThinkerDecision, AgentError> {
        // Детерминированный Brain вместо обращения к LLM.
        if !self.called_tool {
            self.called_tool = true;
            // On first call, use the sleeping tool
            Ok(ThinkerDecision::agent_continue(ChatMessage::Assistant {
                content: None,
                reasoning: None,
                reasoning_content: None,
                tool_calls: Some(vec![ToolCall {
                    id: "call_1".to_string(),
                    r#type: "function".to_string(),
                    function: Function {
                        name: "sleeping_tool".to_string(),
                        arguments: "{}".to_string(),
                    },
                }]),
                name: None,
                audio: None,
                refusal: None,
            }))
        } else {
            Ok(ThinkerDecision::agent_pause(ChatMessage::Assistant {
                content: Some(ChatMessageContent::Text("we are done".to_string())),
                reasoning: None,
                reasoning_content: None,
                tool_calls: None,
                name: None,
                audio: None,
                refusal: None,
            }))
        }
    }
}

#[tokio::test]
async fn test_stop_current_task() {
    init_test_logging();

    let sleeping_tool: Box<dyn AnyTool> = Box::new(SleepingTool::new(5000)); // 5 seconds
    let mut agent = AgentBuilder::with_brain(Box::new(SleepingThinker::new()))
        .id("test-stop-task-agent")
        .goal("Test goal to start running")
        .tools(vec![sleeping_tool])
        .sudo()
        .build();

    let mut controller = agent.controller();
    let start_time = std::time::Instant::now();
    // Переносим агента в асинхронную задачу.
    let handle = tokio::spawn(async move { agent.run().await });

    // Give the agent some time to start thinking or executing tool
    tokio::time::sleep(Duration::from_millis(500)).await;

    // Check current state through our event monitor
    let current_status = controller.get_state().await.unwrap();
    println!("Current status after 500ms: {:?}", current_status);

    // If agent completed already, skip the stop test
    if matches!(
        current_status,
        PublicAgentState::Completed { success: true }
    ) {
        println!("Agent completed quickly - skipping stop test");
        return;
    }

    // Now stop the current task using controller
    println!("Stopping current task...");
    controller
        .send(AgentRequest::StopCurrentTask)
        .await
        .expect("Failed to stop current task");

    // Check that task was cancelled quickly
    // Измеряем интервал от старта, не отдельно завершение отмены.
    let elapsed = start_time.elapsed();
    assert!(
        elapsed < Duration::from_millis(3000),
        "Task took too long to cancel: {:?}",
        elapsed
    );

    // Check final state - should be paused or completed
    let current_status = controller.get_state().await.unwrap();
    println!("Final status after stop: {:?}", current_status);

    // wait
    tokio::time::sleep(Duration::from_millis(500)).await;

    // run a command to resume
    controller
        .send(AgentRequest::SendUserInput {
            input: "hello".to_string(),
        })
        .await
        .expect("Failed to resume");

    // droping controller and wait for completion
    controller
        .drop()
        .await
        .expect("failed to drop the controller");
    let result = handle.await.unwrap();
    match result {
        Ok(agent_result) => {
            println!("Agent result: {:?}", agent_result);
        }
        Err(e) => {
            panic!("Agent should complete successfully: {:?}", e);
        }
    }
}

// This test is redundant with test_stop_current_task which already covers pause/resume behavior
// Removing to avoid duplicate testing and hanging issues

#[tokio::test]
async fn test_tool_completes_normally() {
    init_test_logging();

    let sleeping_tool: Box<dyn AnyTool> = Box::new(SleepingTool::new(1000)); // 1 second
    let tools = vec![sleeping_tool];

    let mut agent = AgentBuilder::with_brain(Box::new(SleepingThinker::new()))
        .id("test-normal-completion-agent")
        .goal("Test goal to start running")
        .tools(tools)
        .sudo()
        .build();

    let handle = tokio::spawn(async move { agent.run().await });

    let start_time = std::time::Instant::now();

    // Don't cancel this time - let it run to completion
    let result = handle.await.unwrap();
    let elapsed = start_time.elapsed();

    // The task should complete normally - no strict timing requirements since thinker controls flow
    assert!(
        elapsed >= Duration::from_millis(10),
        "Task completed too quickly: {:?}",
        elapsed
    );
    assert!(
        elapsed < Duration::from_millis(5000),
        "Task took too long: {:?}",
        elapsed
    );

    // The result should indicate successful completion
    match result {
        Ok(agent_result) => {
            println!("Agent result: {:?}", agent_result);
            assert!(agent_result.success, "Agent should complete successfully");

            // Check that there are messages in trace (tool calls are handled internally now)
            assert!(
                !agent_result.trace.is_empty(),
                "Trace should contain messages"
            );

            // Look for assistant messages that might contain tool call results
            let assistant_messages: Vec<_> = agent_result
                .trace
                .iter()
                .filter_map(|msg| {
                    if let ChatMessage::Assistant { content, .. } = msg {
                        content.as_ref()
                    } else {
                        None
                    }
                })
                .collect();

            // Should have at least some content
            assert!(
                !assistant_messages.is_empty(),
                "Should have assistant messages in trace"
            );
        }
        Err(e) => {
            panic!("Agent should complete successfully: {:?}", e);
        }
    }
}

#[tokio::test]
async fn test_event_handling() {
    init_test_logging();

    let sleeping_tool: Box<dyn AnyTool> = Box::new(SleepingTool::new(500)); // 0.5 seconds
    let tools = vec![sleeping_tool];

    // Create channel to capture events for debugging
    let received_events = Arc::new(Mutex::new(Vec::<String>::new()));
    let events_clone = received_events.clone();

    let mut agent = AgentBuilder::with_brain(Box::new(SleepingThinker::new()))
        .id("test-event-handling-agent")
        .goal("Test goal to generate events")
        .tools(tools)
        .sudo()
        .build();

    agent = agent.on_event(move |event| {
        let event_str = format!("{:?}", event);
        // При занятом Mutex событие не сохраняется.
        if let Ok(mut events) = events_clone.try_lock() {
            events.push(event_str);
        }
    });

    // Spawn agent with event handler and a goal so it starts running
    let handle = tokio::spawn(async move { agent.run().await });

    // Wait for agent to complete
    let _ = handle.await.unwrap();

    // Give events time to be processed
    tokio::time::sleep(Duration::from_millis(100)).await;

    // Check that we received events
    let events = received_events.lock().await;
    assert!(!events.is_empty(), "Should have received some events");

    // Should have at least some StatusChanged events
    let status_change_events: Vec<_> = events
        .iter()
        .filter(|event| event.contains("StatusChanged"))
        .collect();

    assert!(
        !status_change_events.is_empty(),
        "Should have received StatusChanged events, got events: {:?}",
        *events
    );

    // Should see transition to Running status
    let has_running_status = events
        .iter()
        .any(|event| event.contains("StatusChanged") && event.contains("Running"));

    assert!(
        has_running_status,
        "Should have seen transition to Running status in events: {:?}",
        *events
    );
}

// Test thinker that uses real tools from the toolkit
struct RealToolsThinker {
    step: u32,
}

impl RealToolsThinker {
    fn new() -> Self {
        Self { step: 0 }
    }
}

#[async_trait]
impl Brain for RealToolsThinker {
    async fn next_step(
        &mut self,
        _: ThinkerContext,
        _: ToolBudgetRef,
    ) -> Result<ThinkerDecision, AgentError> {
        self.step += 1;

        match self.step {
            1 => {
                // First step: List current directory
                Ok(ThinkerDecision::agent_continue(ChatMessage::Assistant {
                    content: None,
                    reasoning: None,
                    reasoning_content: None,
                    tool_calls: Some(vec![ToolCall {
                        id: "call_ls".to_string(),
                        r#type: "function".to_string(),
                        function: Function {
                            name: "ls".to_string(),
                            arguments: serde_json::to_string(&serde_json::json!({
                                "path": "."
                            }))
                            .unwrap(),
                        },
                    }]),
                    name: None,
                    audio: None,
                    refusal: None,
                }))
            }
            2 => {
                // Second step: Read a file (if it exists) - let's try a common file
                Ok(ThinkerDecision::agent_continue(ChatMessage::Assistant {
                    content: None,
                    reasoning: None,
                    reasoning_content: None,
                    tool_calls: Some(vec![ToolCall {
                        id: "call_read".to_string(),
                        r#type: "function".to_string(),
                        function: Function {
                            name: "read".to_string(),
                            arguments: serde_json::to_string(&serde_json::json!({
                                "path": "./Cargo.toml"
                            }))
                            .unwrap(),
                        },
                    }]),
                    name: None,
                    audio: None,
                    refusal: None,
                }))
            }
            _ => {
                // Done after two tool calls
                Ok(ThinkerDecision::agent_pause(ChatMessage::Assistant {
                    content: Some(ChatMessageContent::Text(
                        "Successfully used real tools".to_string(),
                    )),
                    reasoning: None,
                    reasoning_content: None,
                    tool_calls: None,
                    name: None,
                    audio: None,
                    refusal: None,
                }))
            }
        }
    }
}

#[tokio::test]
async fn test_agent_with_real_tools() {
    init_test_logging();

    // Create tools from the actual toolkit
    let fs_log = Arc::new(crate::tools::FsOperationLog::new());
    let read_tool: Box<dyn AnyTool> = Box::new(ReadTool::new(fs_log));
    let ls_tool: Box<dyn AnyTool> = Box::new(LsTool::new());
    let tools = vec![read_tool, ls_tool];

    let mut agent = AgentBuilder::with_brain(Box::new(RealToolsThinker::new()))
        .id("test-real-tools-agent")
        .goal("Test using real tools from toolkit")
        .tools(tools)
        .sudo()
        .build();

    // Create agent with real tools thinker
    let handle = tokio::spawn(async move { agent.run().await });

    // Wait for completion
    let result = handle.await.unwrap();

    match result {
        Ok(agent_result) => {
            println!("Agent result: {:?}", agent_result);
            assert!(
                agent_result.success,
                "Agent should complete successfully with real tools"
            );

            // Check that both tools were called by looking at assistant messages
            // Имена предложенных вызовов не доказывают успех их выполнения.
            let all_tool_calls: Vec<_> = agent_result
                .trace
                .iter()
                .filter_map(|msg| {
                    if let ChatMessage::Assistant { tool_calls, .. } = msg {
                        tool_calls.as_ref()
                    } else {
                        None
                    }
                })
                .flatten()
                .collect();

            assert!(
                all_tool_calls.len() >= 2,
                "Should have called at least 2 tools, got: {:?}",
                all_tool_calls
            );

            // Check that ls tool was called
            let has_ls = all_tool_calls.iter().any(|tc| tc.function.name == "ls");
            assert!(has_ls, "Should have called ls tool");

            // Check that read tool was called
            let has_read = all_tool_calls.iter().any(|tc| tc.function.name == "read");
            assert!(has_read, "Should have called read tool");

            // Should have executed successfully (completion message should indicate success)
            assert!(agent_result.success, "Agent should complete successfully");
        }
        Err(e) => {
            panic!(
                "Agent should complete successfully with real tools: {:?}",
                e
            );
        }
    }
}
