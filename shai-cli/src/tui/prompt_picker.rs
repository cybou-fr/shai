// SPDX-License-Identifier: Apache-2.0
// SPDX-FileCopyrightText: OVH SAS

//! # Урок 224. PromptPicker: множественный выбор и stateful widgets
//!
//! PromptPickerAction возвращает Selected(Vec<String>) или
//! Cancelled. В отличие от AgentPicker, здесь одновременно
//! можно активировать несколько инструкций.
//! PromptPickerState владеет Vec<PromptInfo>, active: Vec<usize>,
//! selected и scroll_offset. Индекс курсора и активные индексы
//! решают разные задачи: перемещение по списку не меняет выбор.
//!
//! ## Построение и изменение множества
//!
//! new принимает список prompts по значению и заимствует
//! active: &[String]. enumerate сопоставляет каждый prompt
//! с индексом, any ищет совпадающее имя в исходном списке,
//! filter_map сохраняет подходящие индексы.
//! При N prompts и M активных именах худшая сложность O(N*M).
//! Неизвестные имена пропускаются. Если discovery допускает
//! одинаковые имена, все совпадающие записи становятся активными.
//! toggle ищет индекс через position, remove удаляет его из Vec
//! либо push добавляет новый. Порядок выбранных индексов —
//! сначала порядок discovery, затем порядок новых переключений.
//! Это не HashSet; contains и position линейны.
//! is_active проверяет принадлежность индекса, selected_names
//! преобразует индексы обратно в String имён с безопасным get.
//! Неверный индекс пропускается, повторяющиеся имена
//! не дедуплицируются. Результат — имена, а не содержимое
//! Markdown и не права на выполнение инструментов.
//! Запись настроек и отправка инструкций агенту происходят
//! после закрытия picker в key_handler.rs.
//!
//! ## Рендеринг списка
//!
//! run делегирует общему Modal runner, render игнорирует _area
//! и занимает frame.area(). Title и list делят вертикальную область.
//! Пустой список имеет отдельное сообщение с путями prompts.
//! max_visible=area.height.saturating_sub(2) не вычитает
//! полностью заголовок и обе границы списка; при малом Rect
//! может быть нулём или завышать реальную вместимость.
//! scroll_offset вычисляется в локальной переменной из selected
//! и self.state.scroll_offset. Но затем значение не присваивается
//! обратно в state: при каждом кадре используется старое
//! смещение (обычно ноль). При навигации назад это может
//! перестраивать видимое окно вместо сохранения его позиции.
//! При max_visible=0 формула может дать selected+1,
//! а диапазон будет пустым: нужны тесты малого терминала.
//! Range<usize> задаёт полуинтервал start..end, clone позволяет
//! использовать копию диапазона в map. Для каждой строки
//! формируется "[x]" либо "[ ]", имя и описание.
//! ListItem содержит текст, а highlight_style относится
//! к курсору, не к множеству выбранных инструкций.
//!
//! ListState::default создаётся на каждом кадре.
//! select(Some(highlight_idx)) устанавливает локальный индекс
//! в уже ограниченном списке: selected.saturating_sub(offset).
//! render_stateful_widget получает &mut ListState и может
//! обновить внутреннее смещение, но объект уничтожается после
//! кадра, поэтому это состояние не сохраняется.
//! StatefulWidget в Ratatui означает наличие отдельного mutable
//! state при рендеринге, а не автоматическое хранение между
//! вызовами. Для согласованности нужен один источник scroll
//! и persistent ListState либо полностью ручная геометрия.
//!
//! ## Навигация и подтверждение
//!
//! Modal::Output = PromptPickerAction. Ctrl+C и Esc отменяют,
//! Up/Down и PageUp/PageDown перемещают курсор с ограничением,
//! Home/End выбирают границы, Space переключает активность.
//! Enter возвращает selected_names даже при пустом списке:
//! пустой Vec может осознанно отключить все prompts.
//! Cancelled не передаёт изменённый набор, а локальное
//! состояние уничтожается при закрытии вызывающим.
//! Фильтрацию Press выполняет общий run_alternate_screen.
//! Сам picker не загружает текст инструкций и не подтверждает
//! успех их применения. Выбранные инструкции остаются
//! данными из файлов и требуют доверия.
//! Нет unit-тестов множественного выбора, дублей, отмены,
//! малого экрана и scroll state. Исходная логика и SPDX
//! сохранены, TUI и тесты не запускались.

use crossterm::event::{self, Event, KeyCode, KeyEventKind, KeyModifiers};
use crossterm::{
    execute,
    terminal::{EnterAlternateScreen, LeaveAlternateScreen},
};
use futures::StreamExt;
use ratatui::{
    layout::{Constraint, Layout, Rect},
    prelude::CrosstermBackend,
    style::{Style, Stylize},
    text::{Line, Span},
    widgets::{Block, Borders, List, ListItem, Padding},
    Frame, Terminal,
};
use shai_core::tools::prompts::PromptInfo;
use std::io::{self, stdout, Write};

use super::modal::run_alternate_screen;
use super::theme::ThemePalette;

/// Result of the prompt picker modal.
pub enum PromptPickerAction {
    /// User confirmed the selection. Contains the list of active prompt names.
    Selected(Vec<String>),
    /// User cancelledleld (Esc / Ctrl+C).
    Cancelled,
}

struct PromptPickerState {
    prompts: Vec<PromptInfo>,
    /// Indices of active prompts.
    active: Vec<usize>,
    selected: usize,
    scroll_offset: usize,
}

impl PromptPickerState {
    fn new(prompts: Vec<PromptInfo>, active: &[String]) -> Self {
        let active_indices = prompts
            .iter()
            .enumerate()
            .filter_map(|(i, p)| {
                if active.iter().any(|a| a == &p.name) {
                    Some(i)
                } else {
                    None
                }
            })
            .collect();
        Self {
            prompts,
            active: active_indices,
            selected: 0,
            scroll_offset: 0,
        }
    }

    fn toggle(&mut self, idx: usize) {
        if let Some(pos) = self.active.iter().position(|&x| x == idx) {
            self.active.remove(pos);
        } else {
            self.active.push(idx);
        }
    }

    fn is_active(&self, idx: usize) -> bool {
        self.active.contains(&idx)
    }

    fn selected_names(&self) -> Vec<String> {
        self.active
            .iter()
            .filter_map(|&i| self.prompts.get(i).map(|p| p.name.clone()))
            .collect()
    }
}

pub struct PromptPicker {
    state: PromptPickerState,
    palette: ThemePalette,
}

impl PromptPicker {
    pub fn new(prompts: Vec<PromptInfo>, active: &[String], palette: ThemePalette) -> Self {
        Self {
            state: PromptPickerState::new(prompts, active),
            palette,
        }
    }

    pub fn render(&mut self, frame: &mut Frame, _area: Rect) {
        let area = frame.area();

        let chunks = Layout::vertical([
            Constraint::Length(1), // title
            Constraint::Min(1),    // list
        ])
        .split(area);

        // Title
        let title = Line::from(vec![Span::styled(
            " System Prompts (Space to toggle, Enter to confirm) ",
            Style::default()
                .fg(self.palette.suggestion_selected_fg)
                .bold(),
        )]);
        frame.render_widget(title, chunks[0]);

        if self.state.prompts.is_empty() {
            let empty = Line::from(Span::styled(
                " No system prompts found. Add .md files to .shai/prompts/ or ~/.config/shai/prompts/",
                Style::default().fg(self.palette.placeholder),
            ));
            frame.render_widget(empty, chunks[1]);
            return;
        }

        let max_visible = area.height.saturating_sub(2) as usize;
        let selected = self.state.selected;

        // Adjust scroll_offset so the selected item is always visible
        // Локальный расчёт: новое смещение не сохраняется в self.state.
        let scroll_offset = if self.state.prompts.len() <= max_visible {
            0
        } else if selected < self.state.scroll_offset {
            selected
        } else if selected >= self.state.scroll_offset + max_visible {
            selected - max_visible + 1
        } else {
            self.state.scroll_offset
        };

        let end = (scroll_offset + max_visible).min(self.state.prompts.len());
        let visible_range = scroll_offset..end;

        let items: Vec<ListItem> = visible_range
            .clone()
            .map(|i| {
                let prompt = &self.state.prompts[i];
                let check = if self.state.is_active(i) {
                    "[x]"
                } else {
                    "[ ]"
                };
                let label = if prompt.description.is_empty() {
                    format!("{} {}", check, prompt.name)
                } else {
                    format!("{} {} - {}", check, prompt.name, prompt.description)
                };
                ListItem::new(label)
            })
            .collect();

        let list = List::new(items)
            .block(
                Block::default()
                    .borders(Borders::ALL)
                    .border_style(Style::default().fg(self.palette.border))
                    .padding(Padding::horizontal(1)),
            )
            .highlight_style(
                Style::default()
                    .fg(self.palette.suggestion_selected_fg)
                    .bg(self.palette.suggestion_selected_bg),
            );

        // Manually highlight the selected item
        let highlight_idx = selected.saturating_sub(scroll_offset);
        // StatefulWidget получает новый state на каждом кадре.
        let mut list_state = ratatui::widgets::ListState::default();
        list_state.select(Some(highlight_idx));
        frame.render_stateful_widget(list, chunks[1], &mut list_state);
    }

    pub async fn run(&mut self) -> io::Result<PromptPickerAction> {
        run_alternate_screen(self).await
    }
}

impl crate::tui::modal::Modal for PromptPicker {
    type Output = PromptPickerAction;

    fn draw(&mut self, frame: &mut Frame, area: Rect) {
        self.render(frame, area);
    }

    fn handle_key_event(&mut self, key: crossterm::event::KeyEvent) -> Option<Self::Output> {
        if key.code == KeyCode::Char('c') && key.modifiers.contains(KeyModifiers::CONTROL) {
            return Some(PromptPickerAction::Cancelled);
        }
        match key.code {
            KeyCode::Up => {
                if self.state.selected > 0 {
                    self.state.selected -= 1;
                }
            }
            KeyCode::Down => {
                if self.state.selected + 1 < self.state.prompts.len() {
                    self.state.selected += 1;
                }
            }
            KeyCode::PageUp => {
                self.state.selected = self.state.selected.saturating_sub(10);
            }
            KeyCode::PageDown => {
                self.state.selected =
                    (self.state.selected + 10).min(self.state.prompts.len().saturating_sub(1));
            }
            KeyCode::Home => {
                self.state.selected = 0;
            }
            KeyCode::End => {
                self.state.selected = self.state.prompts.len().saturating_sub(1);
            }
            KeyCode::Char(' ') => {
                if !self.state.prompts.is_empty() {
                    self.state.toggle(self.state.selected);
                }
            }
            KeyCode::Enter => {
                // Подтверждение может вернуть пустой набор активных инструкций.
                return Some(PromptPickerAction::Selected(self.state.selected_names()));
            }
            KeyCode::Esc => {
                return Some(PromptPickerAction::Cancelled);
            }
            _ => {}
        }
        None
    }
}
