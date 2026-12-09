//! # Урок 228. AppAuth: конечный автомат мастера конфигурации
//!
//! NavAction — маленький enum Back, Next, Done, None.
//! AuthState содержит реальные объекты экранов Start,
//! SelectProvider, EnvConfig, ModelSelection либо Done.
//! Enum обеспечивает единственное активное состояние мастера;
//! это не набор независимых bool. AppAuth владеет состоянием,
//! optional Terminal и флагом exit.
//! derive Debug на AuthState использует Debug вложенных
//! объектов, где могут находиться настройки и API-ключи.
//! Не выводите это состояние целиком в диагностику.
//!
//! ## Цикл терминала
//!
//! run ожидает try_run, удаляет Terminal через присваивание None,
//! затем выполняет LeaveAlternateScreen и печатает ошибку.
//! Возвращаемый unit не сообщает вызывающему, была ли настройка
//! успешной, отменена или завершилась ошибкой.
//! try_run входит в alternate screen, инициализирует Ratatui
//! с Fullscreen viewport, создаёт EventStream и interval 100 ms.
//! Инициализация Ratatui сама управляет частью настроек терминала;
//! здесь нет единого guard, который гарантированно восстанавливает
//! всё при отмене Future или panic. LeaveAlternateScreen не
//! равнозначен disable_raw_mode.
//! tokio::select! ждёт клавиатуру или tick. Закрытие/ошибка
//! reader не обрабатывается отдельно.
//! Tick выполняет перерисовку и poll_fetch, если открыт EnvConfig.
//! Ok(models) переводит мастер на выбор модели, Err остаётся
//! в текущем экране, где poll_fetch уже записал ошибку.
//! Медленный обработчик клавиши задерживает основной цикл.
//! При глобальном Ctrl+C выставляется exit до обработки экрана.
//! Это не вызывает abort для fetch_task: Drop JoinHandle
//! отсоединяет Tokio-задачу, а не отменяет её.
//!
//! ## Переходы и владение
//!
//! Start делегирует ModalConfig. Next повторно загружает
//! ShaiConfig и список ProviderInfo, затем создаёт ModalProviders.
//! Состояние не обязательно совпадает с предыдущим снимком.
//! Back/Done завершают loop. Esc в Start перехватывается раньше.
//! В других состояниях Back возвращает на предыдущий экран.
//!
//! std::mem::replace(&mut self.state, AuthState::Done) заменяет
//! значение и возвращает старое по владению. Это позволяет
//! переместить поля экрана, не клонируя весь объект и не
//! оставляя неинициализированное поле структуры.
//! if let извлекает ожидаемый вариант, затем формируется новый.
//! Done здесь временный placeholder; если ожидаемый pattern
//! не совпадёт, мастер останется в терминальном состоянии.
//! При переходе EnvConfig -> ModelSelection передаются
//! модели, provider, env_values и config; config.clone()
//! создаёт дополнительную копию настроек, включая секреты.
//! При Back из ModelSelection новый ModalEnvs строится
//! только из config/providers/provider, а env_values не
//! передаются: ранее введённые поля становятся пустыми.
//! Back из EnvConfig тоже уничтожает ввод и выбор провайдера
//! сбрасывается на первый элемент в новом ModalProviders.
//!
//! ## Добавление профиля
//!
//! add_provider_to_config получает общие ссылки и клонирует
//! ShaiConfig. add_provider добавляет профиль с выбранным
//! model, возвращает индекс, set_selected_provider проверяет его.
//! Затем set_env_vars изменяет глобальное окружение процесса
//! и только после этого save пишет конфигурацию.
//! Если save не удался, переменные уже изменены: нет rollback.
//! Старые ключи другого профиля могут оставаться в окружении.
//! Это не транзакция между памятью, env и файловой системой.
//! Переданные env_values хранят обычные строки, а не
//! секретное хранилище; формат JSON и права см. урок 148.
//! Проверка дубликата выполнялась в ModalModel, но этот
//! метод не повторяет её для актуального дискового снимка.
//! Конкурентное изменение config может быть перезаписано.
//!
//! После попытки добавления App создаёт ModalConfig снова,
//! передавая ошибку при её наличии. Успех возвращает на список,
//! а не автоматически завершает мастер. Уведомление внешнего
//! App о завершении /auth не доказывает успешную запись.
//! Здесь нет отдельного подтверждения живого запроса к модели:
//! получение каталога и выбор ID не гарантируют chat completion.
//! Исходная логика сохранена, конфигурация и сеть не изменялись.

use super::config_env::ModalEnvs;
use super::config_list::ModalConfig;
use super::config_model::ModalModel;
use super::config_providers::ModalProviders;
use crossterm::event::{self, Event, KeyCode, KeyEvent, KeyEventKind};
use crossterm::execute;
use crossterm::terminal::{EnterAlternateScreen, LeaveAlternateScreen};
use futures::StreamExt;
use ratatui::{
    layout::Rect, prelude::CrosstermBackend, Frame, Terminal, TerminalOptions, Viewport,
};
use shai_core::config::config::ShaiConfig;
use shai_llm::client::LlmClient;
use shai_llm::provider::ProviderInfo;
use std::collections::HashMap;
use std::io;

pub enum NavAction {
    Back,
    Next,
    Done,
    None,
}

#[derive(Debug)]
pub enum AuthState {
    Start(ModalConfig),
    SelectProvider(ModalProviders),
    EnvConfig(ModalEnvs),
    ModelSelection(ModalModel),
    Done,
}

pub struct AppAuth {
    terminal: Option<Terminal<CrosstermBackend<io::Stdout>>>,
    state: AuthState,
    exit: bool,
}

impl AppAuth {
    pub fn new() -> Self {
        let config_list = ModalConfig::new();

        Self {
            terminal: None,
            state: AuthState::Start(config_list),
            exit: false,
        }
    }

    pub async fn run(&mut self) {
        let result = self.try_run().await;

        self.terminal = None;
        let _ = execute!(io::stdout(), LeaveAlternateScreen);

        if let Err(e) = result {
            println!();
            eprintln!("\x1b[2m{}\x1b[0m\r\n", e);
        }
    }

    pub async fn try_run(&mut self) -> Result<(), Box<dyn std::error::Error>> {
        let _ = execute!(io::stdout(), EnterAlternateScreen);
        self.terminal = Some(ratatui::init_with_options(TerminalOptions {
            viewport: Viewport::Fullscreen,
        }));

        // Отдельный reader требует освобождения основного EventStream.
        let mut reader = crossterm::event::EventStream::new();
        let mut redraw_timer = tokio::time::interval(std::time::Duration::from_millis(100));

        while !self.exit && !matches!(self.state, AuthState::Done) {
            self.draw_ui()?;

            tokio::select! {
                crossterm_event = reader.next() => {
                    if let Some(Ok(event)) = crossterm_event {
                        self.handle_crossterm_event(event).await?;
                    }
                }

                // Periodic redraw: some terminals report their size late, so the
                // very first frame can render into a zero-area buffer and appear
                // black until the first input event. Re-drawing on a tick lets
                // autoresize() pick up the real size and repaint promptly.
                _ = redraw_timer.tick() => {
                    if let AuthState::EnvConfig(ref mut modal_envs) = &mut self.state {
                        if modal_envs.is_fetching() {
                            if let Some(Ok(models)) = modal_envs.poll_fetch() {
                                if let AuthState::EnvConfig(modal_envs) = std::mem::replace(&mut self.state, AuthState::Done) {
                                    let (config, providers, provider, env_values) = modal_envs.extract_state();
                                    let modal_model = ModalModel::new(models, config.clone(), providers, provider, env_values);
                                    self.state = AuthState::ModelSelection(modal_model);
                                }
                            }
                        }
                    }
                }
            }
        }

        Ok(())
    }

    async fn handle_crossterm_event(&mut self, event: Event) -> io::Result<()> {
        match event {
            Event::Resize(..) => {
                if let Some(ref mut terminal) = self.terminal {
                    terminal.autoresize()?;
                }
            }
            Event::Key(key_event) if key_event.kind == KeyEventKind::Press => {
                self.handle_key_event(key_event).await?;
            }
            _ => {}
        }
        Ok(())
    }

    async fn handle_key_event(&mut self, key_event: KeyEvent) -> io::Result<()> {
        // Global key handling
        if matches!(key_event.code, KeyCode::Char('c'))
            && key_event
                .modifiers
                .contains(crossterm::event::KeyModifiers::CONTROL)
        {
            self.exit = true;
            return Ok(());
        }

        // Handle Esc in the Start state as exit
        if matches!(key_event.code, KeyCode::Esc) && matches!(self.state, AuthState::Start(_)) {
            self.exit = true;
            return Ok(());
        }

        // Handle current state event
        match &mut self.state {
            AuthState::Start(ref mut modal_config) => {
                match modal_config.handle_event(key_event).await {
                    NavAction::Back | NavAction::Done => {
                        self.exit = true;
                    }
                    NavAction::Next => {
                        let (config, load_error) = ShaiConfig::load_or_default();
                        let providers = LlmClient::list_providers();
                        let modal_providers = match load_error {
                            Some(error) => ModalProviders::new_with_error(config, providers, error),
                            None => ModalProviders::new(config, providers),
                        };
                        self.state = AuthState::SelectProvider(modal_providers);
                    }
                    NavAction::None => {}
                }
            }
            AuthState::SelectProvider(ref mut modal_providers) => {
                match modal_providers.handle_event(key_event).await {
                    NavAction::Back => {
                        let modal_config = ModalConfig::new();
                        self.state = AuthState::Start(modal_config);
                    }
                    NavAction::Next => {
                        if let AuthState::SelectProvider(modal_providers) =
                            std::mem::replace(&mut self.state, AuthState::Done)
                        {
                            let (config, providers, selected_provider) =
                                modal_providers.extract_state();
                            let modal_envs = ModalEnvs::new(config, providers, selected_provider);
                            self.state = AuthState::EnvConfig(modal_envs);
                        }
                    }
                    _ => {}
                }
            }
            AuthState::EnvConfig(ref mut modal_envs) => {
                if let NavAction::Back = modal_envs.handle_event(key_event).await {
                    if let AuthState::EnvConfig(modal_envs) =
                        std::mem::replace(&mut self.state, AuthState::Done)
                    {
                        let (config, providers, _provider, _env_values) =
                            modal_envs.extract_state();
                        let modal_providers = ModalProviders::new(config, providers);
                        self.state = AuthState::SelectProvider(modal_providers);
                    }
                }
            }
            AuthState::ModelSelection(ref mut modal_model) => {
                match modal_model.handle_event(key_event).await {
                    NavAction::Back => {
                        if let AuthState::ModelSelection(modal_model) =
                            std::mem::replace(&mut self.state, AuthState::Done)
                        {
                            let modal_envs = ModalEnvs::new(
                                modal_model.config,
                                modal_model.providers,
                                modal_model.provider,
                            );
                            self.state = AuthState::EnvConfig(modal_envs);
                        }
                    }
                    NavAction::Done => {
                        if let AuthState::ModelSelection(modal_model) =
                            std::mem::replace(&mut self.state, AuthState::Done)
                        {
                            let add_error = self
                                .add_provider_to_config(
                                    &modal_model.config,
                                    modal_model.provider.name,
                                    &modal_model.env_values,
                                    &modal_model,
                                )
                                .await
                                .err()
                                .map(|e| format!("Failed to add provider: {}", e));

                            let modal_config = match add_error {
                                Some(error) => ModalConfig::new_with_error(error),
                                None => ModalConfig::new(),
                            };
                            self.state = AuthState::Start(modal_config);
                        }
                    }
                    _ => {}
                }
            }
            AuthState::Done => {}
        }

        Ok(())
    }

    async fn add_provider_to_config(
        &self,
        config: &ShaiConfig,
        provider_name: &str,
        env_values: &HashMap<String, String>,
        modal_model: &ModalModel,
    ) -> Result<(), Box<dyn std::error::Error>> {
        let mut config = config.clone();

        // Add the new provider and get its index
        let new_provider_index = config.add_provider(
            provider_name.to_string(),
            env_values.clone(),
            modal_model.selected_model(),
        );

        // Set the newly added provider as selected
        config.set_selected_provider(new_provider_index)?;

        // Set environment variables for immediate use
        // Изменяем окружение до записи; ошибка save не откатит env.
        config.set_env_vars();

        // Save the updated config
        config.save()?;

        Ok(())
    }

    fn draw_ui(&mut self) -> io::Result<()> {
        if let Some(ref mut terminal) = self.terminal {
            terminal.draw(|frame| {
                let area = frame.area();
                match &mut self.state {
                    AuthState::Start(modal_config) => modal_config.draw(frame, area),
                    AuthState::SelectProvider(modal_providers) => modal_providers.draw(frame, area),
                    AuthState::EnvConfig(modal_envs) => modal_envs.draw(frame, area),
                    AuthState::ModelSelection(modal_model) => modal_model.draw(frame, area),
                    AuthState::Done => {}
                }
            })?;
        }
        Ok(())
    }
}
