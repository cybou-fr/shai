//! # Урок 217. CommandRegistry: внутренние команды, парсинг и оркестрация
//!
//! CommandDef хранит &'static str имени и описания и статический
//! срез аргументов. Литералы существуют на протяжении программы,
//! не требуют нового String при каждом обращении.
//! COMMANDS — таблица из 15 описаний; commands() возвращает
//! заимствованный срез. Это источник справки и автодополнения,
//! но фактический dispatch реализован отдельным match.
//! Добавление описания без новой ветки не создаёт команду.
//! Например /restore принимает аргумент, хотя args в таблице пуст.
//!
//! dispatch разбивает вход split_whitespace, берёт первое слово
//! через unwrap и собирает оставшиеся &str в Vec.
//! Пустой/whitespace-ввод может panic при прямом вызове;
//! обычный InputArea передаёт строки с '/'.
//! Это не shell parser: кавычки и экранирование не разбираются.
//! Большинство веток использует только первый аргумент.
//! Ошибки преобразования в io::Result не гарантируют отображение:
//! handle_user_action в key_handler.rs игнорирует Result dispatch.
//!
//! ## Управление генерацией
//!
//! /exit выставляет флаг выхода App.
//! /tc выбирает Auto, FunctionCall, FunctionCallRequired или
//! StructuredOutput. Контроллер получает запрос set_method;
//! при Ok обновляются локальная метка и status bar.
//! Неизвестные/отсутствующие аргументы и Err здесь молча пропускаются.
//! /temp использует parse::<f32>(), затем set_temperature;
//! локальная проверка конечности и диапазона отсутствует.
//! Фактические ограничения зависят от контроллера и адаптера.
//! Не все стратегии LLM используют эту температуру, см. уроки tool.
//! /regenerate отправляет запрос и показывает уведомление
//! без проверки его результата. /tokens форматирует накопленную
//! статистику TokenCounter, не цену и не текущий размер контекста.
//!
//! ## Темы и история
//!
//! /theme dark/light/toggle меняет Theme в StatusBar и palette InputArea.
//! В отличие от shortcut toggle_theme, здесь не синхронизируется
//! Markdown skin RenderManager и не записывается конфигурация.
//! Старые ANSI-строки истории также остаются прежними.
//! /restore читает SessionPersist::list_sessions. Числовой
//! аргумент сначала трактуется как 1-based индекс, затем
//! как префикс ID; при нескольких совпадениях берётся первый,
//! не запрашивается однозначный выбор.
//! Без аргумента открывается SessionPicker.
//! При выборе старая сессия извлекается через Option::take,
//! terminate отправляется без проверки и без join handle.
//! Новый агент создаётся по текущему профилю, не по сохранённому.
//! load_trace игнорирует ошибку, после чего ID и история UI
//! обновляются и выводится уведомление об успехе.
//! ID сокращается через [..8] без проверки длины/границы UTF-8;
//! SessionPersist допускает более короткие ASCII id.
//! История представления дополняется, не очищается, и путь
//! не обновляет history InputArea так, как App::restore_session.
//! /latest дублирует этот алгоритм для первой сессии.
//! /session только открывает список, если он непустой.
//! Повторение логики восстановления увеличивает риск расхождений
//! между shortcut, picker, CLI startup и slash-командами.
//!
//! ## Справочные команды и авторизация
//!
//! /pwd показывает current_dir, /skills читает список skills,
//! /mcp форматирует локальный снимок статусов.
//! Это системные строки scrollback, не сообщения ядра.
//! /tools клонирует AppRunningAgent.tools; в start_agent
//! этот Vec инициализируется пустым и не заполняется там,
//! поэтому сообщение "No tools available" не доказывает
//! отсутствия инструментов у реального агента.
//! /auth сохраняет имя профиля и пытается получить trace,
//! останавливает прежнего агента и ожидает JoinHandle.
//! Затем освобождает EventStream, запускает AppAuth,
//! воссоздаёт reader и пытается начать нового агента.
//! Ошибки старта и загрузки истории подавляются, но финальное
//! уведомление сообщает об обновлении конфигурации.
//! Это не транзакционная смена профиля с rollback;
//! при ошибке нового запуска UI может остаться без агента.
//! /agent открывает picker для смены профиля.
//! Неизвестная команда показывает короткое уведомление.
//!
//! Вызовы контроллера и вложенного TUI ожидаются через await
//! в основном event loop. Локальная команда не исполняется
//! как shell, но отдельные ветки меняют состояние и конфигурацию.
//! Текст уведомления не является подтверждением выполнения.
//! Нет тестов согласованности таблицы и dispatch или ошибок
//! восстановления. Исходная логика сохранена.

use shai_llm::ToolCallMethod;
use std::{io, time::Duration};

use super::session_picker::SessionPicker;
use super::theme::Theme;
use crate::tui::App;

#[derive(Clone)]
pub struct CommandDef {
    pub name: &'static str,
    pub description: &'static str,
    pub args: &'static [&'static str],
}

const COMMANDS: &[CommandDef] = &[
    CommandDef {
        name: "/exit",
        description: "exit from the tui",
        args: &[],
    },
    CommandDef {
        name: "/tc",
        description: "set the tool call method: [auto | fc | fc2 | so]",
        args: &["method"],
    },
    CommandDef {
        name: "/temp",
        description: "set the sampling temperature (e.g. /temp 0.3)",
        args: &["temperature"],
    },
    CommandDef {
        name: "/tokens",
        description: "display token usage (input/output)",
        args: &[],
    },
    CommandDef {
        name: "/theme",
        description: "set theme: [dark | light | toggle]",
        args: &["mode"],
    },
    CommandDef {
        name: "/restore",
        description: "restore a previous session",
        args: &[],
    },
    CommandDef {
        name: "/session",
        description: "open the session picker",
        args: &[],
    },
    CommandDef {
        name: "/pwd",
        description: "show current working directory",
        args: &[],
    },
    CommandDef {
        name: "/latest",
        description: "restore the most recent session",
        args: &[],
    },
    CommandDef {
        name: "/skills",
        description: "list available skills",
        args: &[],
    },
    CommandDef {
        name: "/regenerate",
        description: "regenerate the last response",
        args: &[],
    },
    CommandDef {
        name: "/tools",
        description: "list all registered tools",
        args: &[],
    },
    CommandDef {
        name: "/mcp",
        description: "list MCP servers and connection status",
        args: &[],
    },
    CommandDef {
        name: "/auth",
        description: "configure AI provider",
        args: &[],
    },
    CommandDef {
        name: "/agent",
        description: "switch agent",
        args: &[],
    },
];

pub struct CommandRegistry;

impl CommandRegistry {
    pub fn commands() -> &'static [CommandDef] {
        COMMANDS
    }

    pub async fn dispatch(command: &str, app: &mut App<'_>) -> io::Result<()> {
        let mut parts = command.split_whitespace();
        // Предполагается непустая slash-команда.
        let cmd = parts.next().unwrap();
        let args: Vec<&str> = parts.collect();

        match cmd {
            "/exit" => {
                app.ui_state.exit = true;
            }
            "/tc" => {
                if let Some(ref agent) = app.agent {
                    match args.into_iter().next() {
                        Some("auto") => {
                            if let Ok(method) = agent
                                .controller
                                .set_method(Some(ToolCallMethod::Auto))
                                .await
                            {
                                app.notify(
                                    "llm will now try all method for tool calls",
                                    Duration::from_secs(3),
                                );
                                app.input.set_tool_call_method(method);
                                app.status_bar
                                    .set_tool_call_method(app.input.tool_call_method_str());
                            }
                        }
                        Some("fc") => {
                            if let Ok(method) = agent
                                .controller
                                .set_method(Some(ToolCallMethod::FunctionCall))
                                .await
                            {
                                app.notify(
                                    "llm will now use function calling api for tool calls",
                                    Duration::from_secs(3),
                                );
                                app.input.set_tool_call_method(method);
                                app.status_bar
                                    .set_tool_call_method(app.input.tool_call_method_str());
                            }
                        }
                        Some("fc2") => {
                            if let Ok(method) = agent
                                .controller
                                .set_method(Some(ToolCallMethod::FunctionCallRequired))
                                .await
                            {
                                app.notify("llm will now use function calling in required mode for tool calls", Duration::from_secs(3));
                                app.input.set_tool_call_method(method);
                                app.status_bar
                                    .set_tool_call_method(app.input.tool_call_method_str());
                            }
                        }
                        Some("so") => {
                            if let Ok(method) = agent
                                .controller
                                .set_method(Some(ToolCallMethod::StructuredOutput))
                                .await
                            {
                                app.notify(
                                    "llm will now use structured output for tool calls",
                                    Duration::from_secs(3),
                                );
                                app.input.set_tool_call_method(method);
                                app.status_bar
                                    .set_tool_call_method(app.input.tool_call_method_str());
                            }
                        }
                        _ => {}
                    }
                }
            }
            "/regenerate" => {
                if let Some(ref agent) = app.agent {
                    let _ = agent.controller.regenerate().await;
                    app.notify("Regenerating last response...", Duration::from_secs(2));
                }
            }
            "/temp" => {
                if let Some(ref agent) = app.agent {
                    match args.into_iter().next() {
                        Some(temp_str) => match temp_str.parse::<f32>() {
                            Ok(temp) => match agent.controller.set_temperature(temp).await {
                                Ok(temp) => {
                                    app.notify(
                                        &format!("Temperature set to {:.1}", temp),
                                        Duration::from_secs(2),
                                    );
                                }
                                Err(e) => {
                                    app.notify(
                                        &format!("Failed to set temperature: {}", e),
                                        Duration::from_secs(3),
                                    );
                                }
                            },
                            Err(_) => {
                                app.notify("Usage: /temp <float>", Duration::from_secs(3));
                            }
                        },
                        None => {
                            app.notify("Usage: /temp <float>", Duration::from_secs(3));
                        }
                    }
                }
            }
            "/tokens" => {
                let tc = app.agent_state.token_counter();
                let msg = format!(
                    "\x1b[1mToken Usage:\x1b[0m\n  \x1b[36m\u{2022}\x1b[0m Input:    {}\n  \x1b[36m\u{2022}\x1b[0m Output:   {}\n  \x1b[36m\u{2022}\x1b[0m Cached:   {}\n  \x1b[36m\u{2022}\x1b[0m Total:    {}",
                    tc.input_tokens(),
                    tc.output_tokens(),
                    tc.cached_tokens(),
                    tc.total()
                );
                app.renderer.history_mut().add_system_text(&msg);
            }
            "/theme" => match args.into_iter().next() {
                Some("dark") => {
                    *app.status_bar.theme_mut() = Theme::Dark;
                    let new_palette = app.status_bar.palette();
                    app.input.set_palette(new_palette);
                    app.notify("Theme set to dark", Duration::from_secs(2));
                }
                Some("light") => {
                    *app.status_bar.theme_mut() = Theme::Light;
                    let new_palette = app.status_bar.palette();
                    app.input.set_palette(new_palette);
                    app.notify("Theme set to light", Duration::from_secs(2));
                }
                Some("toggle") => {
                    app.status_bar.theme_mut().toggle();
                    let new_palette = app.status_bar.palette();
                    app.input.set_palette(new_palette);
                    let theme_name = match app.status_bar.theme() {
                        Theme::Dark => "dark",
                        Theme::Light => "light",
                    };
                    app.notify(
                        &format!("Theme toggled to {}", theme_name),
                        Duration::from_secs(2),
                    );
                }
                _ => {
                    app.notify("Usage: /theme [dark|light|toggle]", Duration::from_secs(3));
                }
            },
            "/restore" => {
                let sessions = shai_core::session::SessionPersist::list_sessions();
                match sessions {
                    Ok(sessions) if !sessions.is_empty() => {
                        if let Some(arg) = args.into_iter().next() {
                            let selected = arg
                                .parse::<usize>()
                                .ok()
                                .and_then(|idx| {
                                    if idx > 0 && idx <= sessions.len() {
                                        Some(&sessions[idx - 1])
                                    } else {
                                        None
                                    }
                                })
                                .or_else(|| {
                                    sessions.iter().find(|s| s.session_id.starts_with(arg))
                                });

                            if let Some(session) = selected {
                                app.notify(
                                    &format!("Restoring session {}...", &session.session_id[..8]),
                                    Duration::from_secs(2),
                                );

                                if let Some(agent) = app.agent.take() {
                                    let _ = agent.controller.terminate().await;
                                }

                                let agent_name = app.agent_meta.name().map(|s| s.to_string());
                                app.start_agent(agent_name.as_deref()).await.map_err(|e| {
                                    io::Error::other(format!("Failed to start agent: {}", e))
                                })?;

                                if let Some(ref agent) = app.agent {
                                    let _ =
                                        agent.controller.load_trace(session.trace.clone()).await;
                                }

                                app.agent_state
                                    .session_manager_mut()
                                    .set_session_id(&session.session_id);
                                app.render_restored_trace(&session.trace);

                                app.notify(
                                    &format!("Session {} restored", &session.session_id[..8]),
                                    Duration::from_secs(2),
                                );
                            } else {
                                app.notify("Invalid session number", Duration::from_secs(2));
                            }
                        } else {
                            let palette = app.status_bar.palette();
                            app.ui_state.session_picker =
                                Some(SessionPicker::new(sessions.clone(), palette));
                        }
                    }
                    Ok(_) => {
                        app.notify("No saved sessions found", Duration::from_secs(2));
                    }
                    Err(e) => {
                        app.notify(
                            &format!("Failed to list sessions: {}", e),
                            Duration::from_secs(3),
                        );
                    }
                }
            }
            "/session" => {
                let sessions = shai_core::session::SessionPersist::list_sessions();
                match sessions {
                    Ok(sessions) if !sessions.is_empty() => {
                        let palette = app.status_bar.palette();
                        app.ui_state.session_picker = Some(SessionPicker::new(sessions, palette));
                    }
                    Ok(_) => {
                        app.notify("No saved sessions found", Duration::from_secs(2));
                    }
                    Err(e) => {
                        app.notify(
                            &format!("Failed to list sessions: {}", e),
                            Duration::from_secs(3),
                        );
                    }
                }
            }
            "/pwd" => match std::env::current_dir() {
                Ok(cwd) => {
                    app.renderer
                        .history_mut()
                        .add_system_text(&cwd.display().to_string());
                }
                Err(_) => {
                    app.notify("Failed to get current directory", Duration::from_secs(3));
                }
            },
            "/latest" => match shai_core::session::SessionPersist::list_sessions() {
                Ok(sessions) if !sessions.is_empty() => {
                    let session = &sessions[0];
                    app.notify(
                        &format!("Restoring session {}...", &session.session_id[..8]),
                        Duration::from_secs(2),
                    );

                    if let Some(agent) = app.agent.take() {
                        let _ = agent.controller.terminate().await;
                    }

                    let agent_name = app.agent_meta.name().map(|s| s.to_string());
                    app.start_agent(agent_name.as_deref())
                        .await
                        .map_err(|e| io::Error::other(format!("Failed to start agent: {}", e)))?;

                    if let Some(ref agent) = app.agent {
                        let _ = agent.controller.load_trace(session.trace.clone()).await;
                    }

                    app.agent_state
                        .session_manager_mut()
                        .set_session_id(&session.session_id);
                    app.render_restored_trace(&session.trace);

                    app.notify(
                        &format!("Session {} restored", &session.session_id[..8]),
                        Duration::from_secs(2),
                    );
                }
                Ok(_) => {
                    app.notify("No saved sessions found", Duration::from_secs(2));
                }
                Err(e) => {
                    app.notify(
                        &format!("Failed to list sessions: {}", e),
                        Duration::from_secs(3),
                    );
                }
            },
            "/skills" => {
                let skills = shai_core::tools::skills::discovery::discover_skills();
                if skills.is_empty() {
                    app.notify("No skills found.", Duration::from_secs(3));
                } else {
                    let mut msg = String::from("\x1b[1mAvailable skills:\x1b[0m\n");
                    for skill in &skills {
                        if skill.description.is_empty() {
                            msg.push_str(&format!(
                                "  \x1b[36m\u{2022}\x1b[0m {} \x1b[90m({})\x1b[0m\n",
                                skill.name,
                                skill.source()
                            ));
                        } else {
                            msg.push_str(&format!(
                                "  \x1b[36m\u{2022}\x1b[0m \x1b[1m{}\x1b[0m \u{2014} {} \x1b[90m({})\x1b[0m\n",
                                skill.name,
                                skill.description,
                                skill.source()
                            ));
                        }
                    }
                    app.renderer.history_mut().add_system_text(&msg);
                }
            }
            "/tools" => {
                let tools = app
                    .agent
                    .as_ref()
                    // Это локальный список UI, не запрос к реестру ядра.
                    .map(|a| a.tools.clone())
                    .unwrap_or_default();
                if tools.is_empty() {
                    app.notify("No tools available.", Duration::from_secs(2));
                } else {
                    let mut msg = String::from("\x1b[1mAvailable tools:\x1b[0m\n");
                    for (name, desc) in &tools {
                        msg.push_str(&format!(
                            "  \x1b[36m\u{2022}\x1b[0m \x1b[1m{}\x1b[0m \u{2014} {}\n",
                            name, desc
                        ));
                    }
                    app.renderer.history_mut().add_system_text(&msg);
                }
            }
            "/mcp" => {
                let mcp = app.agent_state.mcp_manager();
                if mcp.is_empty() {
                    app.notify("No MCP servers configured.", Duration::from_secs(3));
                } else {
                    let msg = format!("{}", mcp);
                    app.renderer.history_mut().add_system_text(&msg);
                }
            }
            "/auth" => {
                // Save agent name and trace before reconfiguring
                let agent_name = app.agent_meta.name().map(|s| s.to_string());
                let trace = if let Some(ref agent) = app.agent {
                    agent.controller.get_trace().await.ok()
                } else {
                    None
                };

                // Terminate current agent
                if let Some(agent) = app.agent.take() {
                    let _ = agent.controller.terminate().await;
                    let _ = agent.handle.await;
                }

                // Run auth TUI. Suspend the main event reader first: crossterm
                // only supports one event reader at a time, and the idle main
                // reader would keep its lock held, deadlocking the auth view's
                // own EventStream (black screen until a key press).
                app.suspend_event_reader();
                let mut auth = crate::tui::auth::auth::AppAuth::new();
                auth.run().await;
                app.resume_event_reader();

                // Recreate agent
                app.start_agent(agent_name.as_deref()).await.ok();

                if let Some(trace) = trace {
                    if let Some(ref agent) = app.agent {
                        let _ = agent.controller.load_trace(trace).await;
                    }
                }

                app.notify("Provider configuration updated", Duration::from_secs(2));
            }
            "/agent" => {
                app.ui_state.agent_picker = Some(super::agent_picker::AgentPicker::new(
                    app.status_bar.palette(),
                ));
            }
            _ => {
                app.notify("command unknown", Duration::from_secs(1));
            }
        }
        Ok(())
    }
}
