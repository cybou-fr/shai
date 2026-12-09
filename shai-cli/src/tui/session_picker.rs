// SPDX-License-Identifier: Apache-2.0
// SPDX-FileCopyrightText: OVH SAS

//! # Урок 223. SessionPicker: snapshot истории и стабильность идентификаторов
//!
//! SessionPicker принимает Vec<SessionData> по значению.
//! Каждый DTO содержит trace и метаданные, поэтому виджет
//! владеет полными историями, хотя рисует только имя и ID.
//! Для больших сохранённых сессий это может расходовать
//! заметную память. Нет ленивого чтения отдельных метаданных.
//! ThemePalette хранится как снимок, selected и scroll_offset
//! начинаются с нуля. Порядок задаётся входным Vec:
//! сам picker не сортирует по дате.
//!
//! ## Контракт выбора
//!
//! SessionPickerAction::Selected(usize) возвращает индекс
//! в исходном списке, не идентификатор сессии.
//! В отличие от AgentPicker, этот ключ действителен только
//! для того же snapshot. В key_handler.rs список повторно
//! читается с диска; между отображением и выбором возможны
//! новые сохранения, удаления и изменение сортировки.
//! Следовательно, правильнее передавать стабильный session_id
//! либо сам выбранный DTO. Это не изменение текущего кода.
//! Cancelled возвращается при Esc; Ctrl+C не обработан
//! непосредственно, несмотря на комментарий к enum.
//! Глобальный exit App может завершить всё приложение.
//! Press фильтрует release/repeat. Up/Down не выходят за
//! пределы, PageUp/Down меняют индекс на 10, Home/End —
//! на крайние значения. Enter при непустом Vec возвращает
//! текущий индекс. Инвариант границ поддерживает навигация.
//!
//! ## Отображение
//!
//! Заголовок занимает один ряд, список получает Min(1).
//! Из высоты вычитается 3 (заголовок и две границы),
//! результат через max(1) становится числом видимых записей.
//! scroll_offset пересчитывается так, чтобы selected попадал
//! в окно, и сохраняется в self между кадрами.
//! skip/take ограничивают итерацию, enumerate создаёт индекс
//! относительно окна. idx = offset+i восстанавливает общий индекс.
//! При пустом списке draw выводит сообщение и возвращается.
//!
//! session.name.as_deref() преобразует Option<String> под ссылкой
//! в Option<&str>. unwrap_or("unnamed") применяется к None,
//! но не к Some пустой строки.
//! id_short = &session_id[..8.min(session_id.len())] защищает
//! короткий ID от выхода за длину. Однако len — байты:
//! для невалидного с точки зрения формата ID Unicode срез
//! может попасть внутрь символа и вызвать panic.
//! SessionPersist проверяет запрашиваемый ID пути, но содержимое
//! DTO на диске не всегда проверяется на соответствие.
//! Номер строки начинается с единицы, а Selected использует
//! ноль. format!("{:<50}", name) не обрезает длинный заголовок;
//! узкий экран может скрыть ID. Подсветка через фон ListItem
//! не означает проверку доступности сессии или её владельца.
//! Текст истории может быть конфиденциальным даже в имени.
//! Отдельных тестов picker нет. Исходная логика и лицензия
//! сохранены, восстановление сессий не выполнялось.

use crossterm::event::{KeyCode, KeyEvent, KeyEventKind};
use ratatui::{
    layout::{Constraint, Layout, Rect},
    style::{Style, Stylize},
    text::{Line, Span},
    widgets::{Block, Borders, List, ListItem, Padding},
    Frame,
};
use shai_core::session::SessionData;

use super::theme::ThemePalette;

/// Result of the session picker modal.
pub enum SessionPickerAction {
    /// User selected a session by index into the provided list.
    Selected(usize),
    /// User cancelled (Esc / Ctrl+C).
    Cancelled,
}

pub struct SessionPicker {
    sessions: Vec<SessionData>,
    selected: usize,
    scroll_offset: usize,
    palette: ThemePalette,
}

impl SessionPicker {
    pub fn new(sessions: Vec<SessionData>, palette: ThemePalette) -> Self {
        Self {
            sessions,
            selected: 0,
            scroll_offset: 0,
            palette,
        }
    }

    /// Handle a key event. Returns `Some(SessionPickerAction)` if the picker
    /// should close, or `None` to keep it open.
    pub fn handle_key_event(&mut self, key: KeyEvent) -> Option<SessionPickerAction> {
        if key.kind != KeyEventKind::Press {
            return None;
        }

        match key.code {
            KeyCode::Up => {
                if self.selected > 0 {
                    self.selected -= 1;
                }
            }
            KeyCode::Down => {
                if self.selected + 1 < self.sessions.len() {
                    self.selected += 1;
                }
            }
            KeyCode::PageUp => {
                self.selected = self.selected.saturating_sub(10);
            }
            KeyCode::PageDown => {
                self.selected = (self.selected + 10).min(self.sessions.len().saturating_sub(1));
            }
            KeyCode::Home => {
                self.selected = 0;
            }
            KeyCode::End => {
                self.selected = self.sessions.len().saturating_sub(1);
            }
            KeyCode::Enter => {
                if !self.sessions.is_empty() {
                    // Индекс имеет смысл только в текущем снимке sessions.
                    return Some(SessionPickerAction::Selected(self.selected));
                }
            }
            KeyCode::Esc => {
                return Some(SessionPickerAction::Cancelled);
            }
            _ => {}
        }

        None
    }

    pub fn draw(&mut self, frame: &mut Frame, area: Rect) {
        let chunks = Layout::vertical([
            Constraint::Length(1), // title
            Constraint::Min(1),    // list
        ])
        .split(area);

        // Title
        let title = Line::from(vec![Span::styled(
            " Restore Session ",
            Style::default()
                .fg(self.palette.suggestion_selected_fg)
                .bold(),
        )]);
        frame.render_widget(title, chunks[0]);

        if self.sessions.is_empty() {
            let empty = Line::from(Span::styled(
                " No saved sessions found.",
                Style::default().fg(self.palette.placeholder),
            ));
            frame.render_widget(empty, chunks[1]);
            return;
        }

        // Account for: title (1) + top border (1) + bottom border (1) = 3
        let max_visible = area.height.saturating_sub(3) as usize;
        let max_visible = max_visible.max(1);

        // Adjust scroll_offset so the selected item is always visible
        if self.sessions.len() <= max_visible {
            self.scroll_offset = 0;
        } else if self.selected < self.scroll_offset {
            self.scroll_offset = self.selected;
        } else if self.selected >= self.scroll_offset + max_visible {
            self.scroll_offset = self.selected - max_visible + 1;
        }

        let visible_count = self.sessions.len().min(max_visible);
        let items: Vec<ListItem> = self
            .sessions
            .iter()
            .skip(self.scroll_offset)
            .take(visible_count)
            .enumerate()
            .map(|(i, session)| {
                let idx = self.scroll_offset + i;
                let name = session.name.as_deref().unwrap_or("unnamed");
                // Защита короткого ID, но байтовая граница UTF-8 не проверяется.
                let id_short = &session.session_id[..8.min(session.session_id.len())];

                let line = Line::from(vec![
                    Span::styled(
                        format!("{:>2}. ", idx + 1),
                        Style::default().fg(self.palette.placeholder),
                    ),
                    Span::styled(
                        format!("{:<50} ", name),
                        Style::default().fg(self.palette.input_text),
                    ),
                    Span::styled(
                        format!("({})", id_short),
                        Style::default().fg(self.palette.placeholder),
                    ),
                ]);

                if idx == self.selected {
                    ListItem::new(line)
                        .style(Style::default().bg(self.palette.suggestion_selected_bg))
                } else {
                    ListItem::new(line)
                }
            })
            .collect();

        let list = List::new(items).block(
            Block::default()
                .borders(Borders::ALL)
                .border_set(ratatui::symbols::border::ROUNDED)
                .border_style(Style::default().fg(self.palette.border))
                .bg(self.palette.background)
                .padding(Padding::new(1, 1, 0, 0)),
        );

        frame.render_widget(list, chunks[1]);
    }
}
