#![allow(clippy::collapsible_if)]
#![allow(clippy::large_enum_variant)]
#![allow(clippy::collapsible_match)]
//! # Урок 200. App: асинхронный Event Loop и жизненный цикл TUI
//!
//! App — композиция объектов, а не один большой виджет.
//! AppRunningAgent содержит JoinHandle, broadcast Receiver,
//! AgentController и описания tools. Контроллер отправляет команды
//! исполнительному ядру; Receiver получает события в обратном направлении.
//! Option<AppRunningAgent> различает наличие и отсутствие живого агента.
//! Option<Terminal<CrosstermBackend<io::Stdout>>> хранит терминал
//! после его инициализации. Generic backend определяет способ вывода.
//! Lifetime 'a у App связывает заимствованные данные UiState/InputArea;
//! он не задаёт длительность выполнения агента или Tokio-задачи.
//! pub(crate) ограничивает доступ границами этого crate.
//!
//! ## Создание и замена агента
//!
//! start_agent выбирает профиль через Option<&str>. Для заданного имени
//! AgentConfig::load читает настройки, метаданные копируются в AgentMeta,
//! AgentBuilder::from_config асинхронно создаёт компоненты. MCP-статусы
//! копируются из builder до build. В ветке default ShaiConfig::get_llm
//! возвращает клиента и model, coder создаёт готового агента.
//! Box<dyn Agent> скрывает конкретный тип за trait object.
//! В default-ветке старые MCP-статусы явно не очищаются.
//! Баннер формируется из локальных метаданных, не из сетевого ответа.
//!
//! controller() и watch() вызываются до tokio::spawn, поэтому UI
//! имеет канал управления и подписку до начала agent.run().
//! async move переносит agent в отдельную Future. JoinHandle<()>
//! сохраняется, а AgentResult только логируется через Debug:
//! этот путь может записывать чувствительную историю.
//! self.agent = Some(...) публикует комплект ресурсов в App.
//! Список tools сначала пуст, saved_prompts загружаются с диска;
//! ошибка set_active_prompts игнорируется.
//! start_agent сам по себе не очищает старый AgentState.
//! Не следует считать локальные счётчики и метки автоматически
//! синхронизированными со всеми изменениями ядра.
//!
//! swap_agent сначала пытается получить trace, затем Option::take
//! перемещает прежнего агента наружу и оставляет None.
//! terminate и handle.await ожидают завершение, но ошибки подавляются,
//! дедлайн не задаётся. Затем запускается новый агент и загружается trace.
//! Если создание нового агента завершится ошибкой, прежний уже остановлен.
//! Если get_trace или load_trace не удались, история может не перенестись.
//! Нет транзакционного swap с rollback; локальные UI-состояния в этом
//! методе явно не обнуляются.
//!
//! ## Восстановление сессии
//!
//! SessionPersist читает JSON синхронно и преобразует ошибку в io::Error.
//! ID из DTO присваивается SessionManager. Trace клонируется и передаётся
//! контроллеру, но Result load_trace игнорируется: успех функции не
//! доказывает, что ядро действительно восстановило историю.
//! Из User Text filter_map собирает строки для истории ввода.
//! render_restored_trace проецирует только User/Assistant Text;
//! Tool, System, изображения и другие части не отображаются.
//! Assistant добавляется как простой текст с маркером, не тем же путём
//! форматирования, что обычный BrainResult. Rendered history не является
//! полным trace и не должна использоваться для его реконструкции.
//! Метод дописывает отображение, не очищая старое содержимое сам.
//! Прокрутка сбрасывается вниз и обновляется status bar.
//!
//! ## Обработка событий
//!
//! receive_agent_event использует recv().await.ok().
//! У broadcast ошибки Closed и Lagged имеют разный смысл,
//! но обе здесь превращаются в None. Потеря событий не диагностируется
//! и не сопровождается восстановлением полного снимка состояния.
//! После закрытия канала ветка select может постоянно быть готовой,
//! поскольку self.agent остаётся Some; это риск busy loop.
//! AgentState обновляется перед RenderManager, затем App применяет
//! специальные реакции на StatusChanged и TokenUsage.
//! Любой статус кроме Paused помечается как agent_running, включая
//! возможные терминальные статусы; это упрощённая UI-проекция.
//! При Paused контроллер запрашивает trace и запускает detached task
//! с SessionPersist::save_session. std::fs в ней всё равно синхронный,
//! JoinHandle не хранится, порядок параллельных сохранений не гарантирован.
//! StatusBar получает накопленные токены. refresh_status_bar читает CWD
//! и при необходимости синхронно запускает git rev-parse.
//! Неудачное обновление ветки не очищает старое значение здесь,
//! а медленный внешний процесс способен задержать обработку UI.
//!
//! ## Вложенные экраны
//!
//! App::new строит тему, shortcuts, input, renderer и менеджеры.
//! Внутренние объекты могут независимо читать TuiConfig.
//! suspend_event_reader присваивает None и уничтожает EventStream;
//! resume_event_reader создаёт новый. Исходный комментарий объясняет
//! общий reader Crossterm и конфликт двух одновременно активных потоков.
//! Это управление владением ресурсом, а не просто скрытие виджета.
//! Вложенный экран должен возвращать управление основному reader.
//!
//! ## Главный цикл
//!
//! run вызывает try_run().await, затем выполняет DisableMouseCapture,
//! PopKeyboardEnhancementFlags, flush и disable_raw_mode.
//! Ошибки cleanup игнорируются; исходная ошибка try_run печатается,
//! но run возвращает Ok. Здесь нет единого RAII guard,
//! а явный ratatui::restore/LeaveAlternateScreen в этом методе отсутствует;
//! полный эффект зависит от режима и инициализации backend.
//! Паника или отмена Future могут обойти этот обычный путь cleanup.
//!
//! try_run запускает агента до открытия полноэкранного терминала.
//! Ratatui инициализирует backend и viewport, включается mouse capture,
//! в историю добавляются приветствие и баннер. Затем восстанавливается
//! сессия, открывается начальный picker или отправляется initial_prompt.
//! Ошибки отправки initial_prompt игнорируются.
//! interval(100 ms) создаёт тикер анимации, а не поток LLM-токенов.
//!
//! while !ui_state.exit сначала вызывает draw_ui, затем Option::take
//! временно вынимает reader из self. Это позволяет select одновременно
//! заимствовать &mut self для receive_agent_event и отдельно reader.
//! tokio::select! ждёт одну из трёх Future: событие агента,
//! ввод Crossterm или тик. Ветка не означает отдельный OS thread.
//! Невыбранные Future отменяются путём Drop; recv/next должны
//! учитываться с точки зрения cancellation safety.
//! Перед вызовом обработчика reader возвращается в self, чтобы
//! вложенный экран мог suspend/resume его. После обработчика
//! он снова извлекается, а в конце итерации сохраняется.
//! При тике проверяется отложенный Enter. После select вызывается
//! check_permission_queue. Обработчики await выполняются последовательно
//! в основном UI loop; длительная операция задерживает другие события.
//! Ошибки чтения клавиатуры и конец EventStream не обрабатываются
//! отдельно, а ошибка draw_ui заменяется общей строкой без причины.
//! Выход по флагу не вызывает явный terminate/join агента в try_run.
//! Это вопросы для отдельного аудита корректного shutdown.
//! Исходная логика сохранена, TUI и тесты не запускались.

use std::io::{self, Write};

use crossterm::execute;
use crossterm::terminal::{self, disable_raw_mode};
use futures::StreamExt;
use ratatui::prelude::CrosstermBackend;
use ratatui::Terminal;
use ratatui::{TerminalOptions, Viewport};
use shai_core::agent::{AgentController, AgentEvent, PublicAgentState};
use shai_core::runners::coder::coder::coder;
use std::sync::Arc;
use tokio::sync::broadcast;
use tokio::task::JoinHandle;
use tokio::time::{interval, Duration};
use tracing::{debug, warn};

use super::agent_meta::AgentMeta;
use super::agent_state::AgentState;

use super::handler::AgentHandler;
use super::input::InputArea;
use super::renderer::RenderManager;
use super::session_picker::SessionPicker;
use super::shortcuts::Shortcuts;
use super::statusbar::StatusBar;
use super::theme::Theme;
use super::ui_state::UiState;

pub struct AppRunningAgent {
    pub(crate) handle: JoinHandle<()>,
    pub(crate) events: broadcast::Receiver<AgentEvent>,
    pub(crate) controller: AgentController,
    pub(crate) tools: Vec<(String, String)>,
}

pub enum InitialModal {
    None,
    AgentPicker,
    SessionPicker,
}

pub struct App<'a> {
    pub(crate) terminal: Option<Terminal<CrosstermBackend<io::Stdout>>>,
    pub(crate) agent: Option<AppRunningAgent>,
    pub(crate) agent_state: AgentState,
    pub(crate) agent_meta: AgentMeta,
    pub(crate) ui_state: UiState<'a>,
    pub(crate) renderer: RenderManager,
    pub(crate) input: InputArea<'a>,
    pub(crate) shortcuts: Shortcuts,
    pub(crate) status_bar: StatusBar,
    pub(crate) initial_modal: InitialModal,
    pub(crate) initial_prompt: Option<String>,
    pub(crate) event_reader: Option<crossterm::event::EventStream>,
}

impl App<'_> {
    pub async fn start_agent(
        &mut self,
        agent_name: Option<&str>,
    ) -> Result<String, Box<dyn std::error::Error>> {
        use shai_core::agent::builder::AgentBuilder;
        use shai_core::config::agent::AgentConfig;
        use shai_core::config::config::ShaiConfig;

        let mut agent: Box<dyn shai_core::agent::Agent> = if let Some(name) = agent_name {
            let config = AgentConfig::load(name)?;
            self.agent_meta.set_model(config.llm_provider.model.clone());
            self.agent_meta
                .set_provider(config.llm_provider.provider.clone());
            self.agent_meta.set_name(Some(name.to_string()));
            let agent_builder = AgentBuilder::from_config(config).await?;
            self.agent_state
                .mcp_manager_mut()
                .set_servers(agent_builder.mcp_status.clone());
            Box::new(agent_builder.build())
        } else {
            let (llm, model) = ShaiConfig::get_llm().await?;
            self.agent_meta.set_model(model.clone());
            self.agent_meta
                .set_provider(llm.provider().name().to_string());
            self.agent_meta.set_name(None);
            Box::new(coder(Arc::new(llm), model))
        };

        let banner = if let Some(name) = agent_name {
            format!(
                "\x1b[2m░ agent {} - {} on {}\x1b[0m",
                name,
                self.agent_meta.model(),
                self.agent_meta.provider()
            )
        } else {
            format!(
                "\x1b[2m░ {} on {}\x1b[0m",
                self.agent_meta.model(),
                self.agent_meta.provider()
            )
        };

        // Каналы получаем до переноса агента в фоновую Future.
        let controller = agent.controller();
        let events = agent.watch();
        let handle = tokio::spawn(async move {
            match agent.run().await {
                Ok(result) => debug!(target: "agent::loop", "Agent completed: {:?}", result),
                Err(error) => warn!(target: "agent::loop", "Agent failed: {}", error),
            }
        });

        self.agent = Some(AppRunningAgent {
            handle,
            controller: controller.clone(),
            events,
            tools: Vec::new(),
        });

        let saved_prompts = shai_core::tools::prompts::load_active_prompts_from_disk();
        if !saved_prompts.is_empty() {
            let _ = controller.set_active_prompts(saved_prompts).await;
        }

        self.status_bar.set_model(self.agent_meta.model());
        self.status_bar.set_provider(self.agent_meta.provider());
        self.refresh_status_bar();

        Ok(banner)
    }

    async fn receive_agent_event(&mut self) -> Option<AgentEvent> {
        if let Some(ref mut agent) = self.agent {
            // Closed и Lagged превращаются в None: потеря событий не различается.
            agent.events.recv().await.ok()
        } else {
            None
        }
    }

    pub(crate) fn render_restored_trace(
        &mut self,
        trace: &[openai_dive::v1::resources::chat::ChatMessage],
    ) {
        use openai_dive::v1::resources::chat::{ChatMessage, ChatMessageContent};

        for message in trace {
            let formatted = match message {
                ChatMessage::User { content, .. } => match content {
                    ChatMessageContent::Text(text) => {
                        self.renderer
                            .formatter()
                            .format_event(&AgentEvent::UserInput {
                                input: text.clone(),
                            })
                    }
                    _ => None,
                },
                ChatMessage::Assistant { content, .. } => {
                    if let Some(ChatMessageContent::Text(text)) = content {
                        if text.trim().is_empty() {
                            None
                        } else {
                            Some(format!("\n\u{25cf} {}", text))
                        }
                    } else {
                        None
                    }
                }
                _ => None,
            };
            if let Some(text) = formatted {
                self.renderer.history_mut().add_text(&text);
            }
        }
    }

    pub(crate) async fn restore_session(&mut self, session_id: &str) -> io::Result<()> {
        use openai_dive::v1::resources::chat::{ChatMessage, ChatMessageContent};

        let session =
            shai_core::session::SessionPersist::load_session(session_id).map_err(|e| {
                io::Error::other(format!("Failed to load session {}: {}", session_id, e))
            })?;

        self.agent_state
            .session_manager_mut()
            .set_session_id(&session.session_id);

        if let Some(ref agent) = self.agent {
            // Восстановление UI продолжится даже при ошибке загрузки ядра.
            let _ = agent.controller.load_trace(session.trace.clone()).await;
        }

        let user_inputs: Vec<String> = session
            .trace
            .iter()
            .filter_map(|msg| match msg {
                ChatMessage::User {
                    content: ChatMessageContent::Text(text),
                    ..
                } => Some(text.clone()),
                _ => None,
            })
            .collect();
        self.input.set_history(user_inputs);

        self.render_restored_trace(&session.trace);
        self.renderer.history_mut().scroll_to_bottom();
        self.refresh_status_bar();
        Ok(())
    }

    pub async fn swap_agent(
        &mut self,
        agent_name: Option<&str>,
    ) -> Result<(), Box<dyn std::error::Error>> {
        let trace = if let Some(ref agent) = self.agent {
            agent.controller.get_trace().await.ok()
        } else {
            None
        };

        // take переносит прежнего агента и оставляет None.
        if let Some(agent) = self.agent.take() {
            let _ = agent.controller.terminate().await;
            let _ = agent.handle.await;
        }

        self.start_agent(agent_name).await?;

        if let Some(trace) = trace {
            if let Some(ref agent) = self.agent {
                let _ = agent.controller.load_trace(trace).await;
            }
        }

        Ok(())
    }

    async fn handle_agent_event(&mut self, event: AgentEvent) -> io::Result<()> {
        self.agent_state.handle_event(&event).await;
        self.renderer.handle_event(&event).await;

        if let AgentEvent::StatusChanged { new_status, .. } = &event {
            self.input
                .set_agent_running(!matches!(new_status, PublicAgentState::Paused));
            self.status_bar
                .set_agent_mode(&self.input.agent_mode().status_bar_str());
            if matches!(new_status, PublicAgentState::Paused) {
                if let Some(ref agent_ref) = self.agent {
                    if let Ok(trace) = agent_ref.controller.get_trace().await {
                        let sid = self.agent_state.session_manager().session_id().to_string();
                        // Сохранение best-effort; результат фоновой задачи не ожидается.
                        tokio::spawn(async move {
                            if let Err(e) =
                                shai_core::session::SessionPersist::save_session(&sid, trace)
                            {
                                tracing::warn!("Failed to save session {}: {}", sid, e);
                            }
                        });
                    }
                }
            }
        }

        if let AgentEvent::TokenUsage { .. } = &event {
            self.status_bar.set_tokens(
                self.agent_state.token_counter().input_tokens(),
                self.agent_state.token_counter().output_tokens(),
            );
        }

        self.refresh_status_bar();
        Ok(())
    }

    fn refresh_status_bar(&mut self) {
        if let Ok(cwd) = std::env::current_dir() {
            self.status_bar.set_location(cwd.to_string_lossy().as_ref());
        }
        if self.status_bar.git_needs_refresh() {
            if let Ok(output) = std::process::Command::new("git")
                .args(["rev-parse", "--abbrev-ref", "HEAD"])
                .output()
            {
                if output.status.success() {
                    let branch = String::from_utf8_lossy(&output.stdout);
                    self.status_bar.set_git_branch(branch.trim());
                }
            }
        }
        self.status_bar
            .set_tool_call_method(self.input.tool_call_method_str());
    }
}

// UI-related Internals
impl App<'_> {
    pub fn new() -> Self {
        let theme = Theme::from_config();
        let palette = theme.palette();
        let shortcuts = Shortcuts::load();
        let mut input = InputArea::new(palette);
        input.set_shortcuts(
            shortcuts.cancel_task().clone(),
            shortcuts.clear_input().clone(),
            shortcuts.paste().clone(),
        );

        Self {
            terminal: None,
            agent: None,
            agent_state: AgentState::new(),
            agent_meta: AgentMeta::new(),
            ui_state: UiState::new(),
            renderer: RenderManager::new(),
            input,
            shortcuts,
            status_bar: StatusBar::new(theme),
            initial_modal: InitialModal::None,
            initial_prompt: None,
            event_reader: None,
        }
    }

    /// Drop the main event reader so a nested full-screen view (auth,
    /// permission modal, viewer, ...) can create its own.
    ///
    /// Crossterm has a single global event reader behind a mutex, and an idle
    /// [`crossterm::event::EventStream`] keeps that mutex held in its waker
    /// thread while blocked on input. A nested view constructing a second
    /// stream would then deadlock until the next key press, leaving a black
    /// screen. Dropping the stream shuts its waker thread down and releases
    /// the lock; the global reader itself (and any queued events) survives.
    pub(crate) fn suspend_event_reader(&mut self) {
        self.event_reader = None;
    }

    /// Re-create the main event reader after a nested view exited.
    pub(crate) fn resume_event_reader(&mut self) {
        self.event_reader = Some(crossterm::event::EventStream::new());
    }

    pub fn notify(&mut self, msg: &str, duration: std::time::Duration) {
        self.status_bar.set_notification(msg, duration);
    }

    pub async fn run(
        &mut self,
        agent_name: Option<String>,
        restore_session_id: Option<String>,
    ) -> io::Result<()> {
        let x = self.try_run(agent_name, restore_session_id).await;

        let _ = execute!(
            std::io::stdout(),
            crossterm::event::DisableMouseCapture,
            crossterm::event::PopKeyboardEnhancementFlags,
        );
        std::io::stdout().flush().ok();
        let _ = disable_raw_mode();

        if let Err(e) = x {
            println!();
            eprintln!("{}\r\n", e);
        }

        println!();
        println!();
        Ok(())
    }

    async fn try_run(
        &mut self,
        agent_name: Option<String>,
        restore_session_id: Option<String>,
    ) -> Result<(), Box<dyn std::error::Error>> {
        let agent_name_ref = agent_name.as_deref();
        let banner =
            self.start_agent(agent_name_ref)
                .await
                .map_err(|e| -> Box<dyn std::error::Error> {
                    if let Some(name) = agent_name_ref {
                        format!("could not start custom agent '{}': {}", name, e).into()
                    } else {
                        "could not start shai agent, run shai auth first"
                            .to_string()
                            .into()
                    }
                })?;

        self.terminal = Some(ratatui::init_with_options(TerminalOptions {
            viewport: Viewport::Fullscreen,
        }));

        execute!(std::io::stdout(), crossterm::event::EnableMouseCapture)?;

        if let Some(ref mut terminal) = self.terminal {
            terminal.clear()?;
        }

        self.renderer
            .history_mut()
            .add_text(&super::theme::welcome_text());
        if !banner.is_empty() {
            self.renderer.history_mut().add_text(&banner);
        }

        std::io::stdout().flush().ok();

        if let Some(session_id) = restore_session_id {
            self.restore_session(&session_id).await?;
        }

        // Show initial modal if requested
        match self.initial_modal {
            InitialModal::AgentPicker => {
                self.ui_state.agent_picker = Some(super::agent_picker::AgentPicker::new(
                    self.status_bar.palette(),
                ));
            }
            InitialModal::SessionPicker => {
                let sessions =
                    shai_core::session::SessionPersist::list_sessions().unwrap_or_default();
                self.ui_state.session_picker =
                    Some(SessionPicker::new(sessions, self.status_bar.palette()));
            }
            InitialModal::None => {}
        }

        // Send initial prompt if provided (interactive mode)
        if let Some(prompt) = self.initial_prompt.take() {
            if let Some(ref agent) = self.agent {
                let _ = agent.controller.send_user_input(prompt).await;
            }
        }

        let mut animation_timer = interval(Duration::from_millis(100));
        self.resume_event_reader();

        while !self.ui_state.exit {
            self.draw_ui()
                .map_err(|_| -> Box<dyn std::error::Error> { "oops... (x_x)'".into() })?;

            // Отделяем владение reader от &mut self для select.
            let mut reader = self.event_reader.take().unwrap_or_default();

            // Ждём один из трёх источников событий, не три OS threads.
            tokio::select! {
                agent_event = self.receive_agent_event(), if self.agent.is_some() => {
                    self.event_reader = Some(reader);
                    if let Some(event) = agent_event {
                        self.handle_agent_event(event).await?;
                    }
                    reader = self.event_reader.take().unwrap_or_default();
                }

                crossterm_event = reader.next() => {
                    self.event_reader = Some(reader);
                    if let Some(Ok(event)) = crossterm_event {
                        self.handle_crossterm_event(event).await?;
                    }
                    reader = self.event_reader.take().unwrap_or_default();
                }

                _ = animation_timer.tick() => {
                    self.event_reader = Some(reader);
                    if let Some(action) = self.input.check_pending_enter() {
                        self.handle_user_action(action).await?;
                    }
                    reader = self.event_reader.take().unwrap_or_default();
                }
            }

            self.event_reader = Some(reader);
            self.check_permission_queue().await?;
        }
        Ok(())
    }
}
