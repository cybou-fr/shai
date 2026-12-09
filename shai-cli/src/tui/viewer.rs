//! # Урок 221. AlternateScreenViewer: просмотр результата и прокрутка
//!
//! Viewer владеет content: String, необязательным путём и offset.
//! new принимает их по значению, поэтому отдельная копия владельцу
//! не нужна. Option пути помогает выбрать подсветку и заголовок.
//! Путь используется как контекст highlight_content, а не для
//! чтения файла. Показанный текст — переданный snapshot,
//! не гарантия актуального содержимого на диске.
//! run делегирует generic run_alternate_screen(self).await.
//! Modal::Output=() означает завершение без полезного результата.
//! Some(()) закрывает окно, None продолжает цикл.
//!
//! ## Рендеринг
//!
//! render принимает Rect, но игнорирует _area и использует
//! frame.area(): viewer занимает полный кадр.
//! При Some(path) highlight_content анализирует текст с выбранной
//! грамматикой; при None клонируется String.
//! На каждом кадре выполняются подсветка/копирование и разбор
//! ANSI через IntoText. Кэширования нет, стоимость зависит
//! от полного объёма content даже при маленьком viewport.
//! При ошибке parsing unwrap_or_else создаёт Text со стилем White.
//! Тема App сюда не передаётся, цвета рамки и fallback фиксированы.
//! Это может ухудшить читаемость на светлом фоне.
//!
//! Borders::TOP | Borders::BOTTOM объединяет два битовых флага.
//! Без боковых рамок и горизонтальных отступов пользователю
//! проще выделять строки терминала. Это не программный clipboard:
//! выделение зависит от терминала и режима mouse capture.
//! Block::inner рассчитывает область после рамки и Padding.
//! visible_height — число доступных терминальных рядов.
//!
//! ## Единицы прокрутки
//!
//! total_lines = text.lines.len() — логические строки.
//! max_offset = total_lines.saturating_sub(visible_height).
//! clamped_offset ограничивает локальное значение, но не записывает
//! его обратно в self.scroll_offset. Многократный Down за нижней
//! границей накапливает скрытое смещение; затем Up может долго
//! не менять видимый экран. Resize также меняет предел без
//! нормализации сохранённого состояния.
//! checked_mul(100) и checked_div(max_offset) возвращают Option,
//! поэтому деление на ноль и переполнение не вызывают panic.
//! None скрывает процент. Процент — доля логических строк,
//! а не доля байтов или фактических перенесённых рядов.
//! Paragraph::wrap(Wrap { trim:false }) переносит длинный текст,
//! но max_offset не учитывает эти переносы. При одной длинной
//! строке viewer может считать прокрутку ненужной, хотя она
//! занимает много рядов. End устанавливает число исходных
//! логических строк, поэтому конец длинного текста может
//! оказаться недоступным. cast as u16 не проверяет диапазон:
//! очень большой scrollback может дать циклическое сужение.
//!
//! ## Навигация и cleanup
//!
//! Up/Down меняют offset на один, PageUp/PageDown — на 20,
//! независимо от видимой высоты. saturating_sub/add защищают
//! границы usize. Home=0, End берёт content.lines().count().
//! Esc, q и Ctrl+C возвращают Some(()); прочие клавиши None.
//! Фильтрация KeyEventKind выполняется общим Modal runner.
//! Drop дополнительно выполняет LeaveAlternateScreen,
//! хотя run_alternate_screen уже делает это при нормальном
//! завершении. Двойной cleanup и Drop объекта, который ещё
//! не открывал экран, требуют согласования владельца ресурса.
//! Ошибки LeaveAlternateScreen подавляются.
//! Нет тестов scroll, resize, Unicode, темы или cleanup.
//! Исходная логика сохранена, viewer не запускался.

use ansi_to_tui::IntoText;
use crossterm::event::{self, Event, KeyCode, KeyEventKind, KeyModifiers};
use crossterm::execute;
use crossterm::terminal::LeaveAlternateScreen;
use futures::StreamExt;
use ratatui::layout::Rect;
use ratatui::prelude::CrosstermBackend;
use ratatui::style::{Color, Modifier, Style, Stylize};
use ratatui::text::{Line, Text};
use ratatui::widgets::{Block, Borders, Padding, Paragraph, Wrap};
use ratatui::Frame as RataFrame;
use ratatui::Terminal;
use shai_core::tools::highlight::highlight_content;
use std::io::{self, stdout};

use super::modal::run_alternate_screen;

/// An expandable full-screen viewer for tool output with syntax highlighting.
///
/// Renders the given content in an alternate terminal screen with scroll support.
/// The user can navigate with arrow keys, Page Up/Down, and Home/End.
/// Press Escape or 'q' to exit.
pub struct AlternateScreenViewer {
    content: String,
    file_path: Option<String>,
    scroll_offset: usize,
}

impl AlternateScreenViewer {
    pub fn new(content: String, file_path: Option<String>) -> Self {
        Self {
            content,
            file_path,
            scroll_offset: 0,
        }
    }

    pub async fn run(&mut self) -> io::Result<()> {
        run_alternate_screen(self).await
    }

    pub fn render(&mut self, frame: &mut RataFrame, _area: Rect) {
        let area = frame.area();

        let display_content = match &self.file_path {
            Some(path) => highlight_content(&self.content, path),
            None => self.content.clone(),
        };

        let title = match &self.file_path {
            Some(path) => format!(" {} ", path),
            None => " Tool Output ".to_string(),
        };

        let text = display_content.into_text().unwrap_or_else(|_| {
            Text::styled(
                display_content.to_string(),
                Style::default().fg(Color::White),
            )
        });
        // Логические строки; Paragraph ниже дополнительно переносит текст.
        let total_lines = text.lines.len();

        // Lay out the frame first so we know the visible height, then build the
        // footer (which carries the scroll %) into the bottom border line.
        //
        // Only TOP/BOTTOM borders are drawn: the left/right border characters
        // would otherwise be copied along with the content when the user selects
        // multiple lines (the whole point of this raw viewer). Horizontal padding
        // is likewise zero so copied lines are flush.
        let block = Block::default()
            .borders(Borders::TOP | Borders::BOTTOM)
            .padding(Padding::new(0, 0, 1, 1));
        let inner = block.inner(area);
        let visible_height = inner.height as usize;

        // Ограничение только локального offset, self.scroll_offset не меняется.
        let clamped_offset = if total_lines > visible_height {
            self.scroll_offset
                .min(total_lines.saturating_sub(visible_height))
        } else {
            0
        };

        // Scroll position as a percentage, shown in the bottom border so selecting
        // content never picks up extra UI glyphs.
        let max_offset = total_lines.saturating_sub(visible_height);
        let scroll_hint = clamped_offset
            .checked_mul(100)
            .and_then(|v| v.checked_div(max_offset))
            .map(|percent| format!(" | {}%", percent))
            .unwrap_or_default();
        let footer = format!(
            " \u{2191}\u{2193} Scroll | PageUp/PageDown | q/Esc Close{}",
            scroll_hint
        );

        let block = block
            .border_style(Style::default().fg(Color::Cyan))
            .title(Line::from(title.trim()).add_modifier(Modifier::BOLD))
            .title_bottom(Line::from(footer).fg(Color::DarkGray));
        frame.render_widget(block, area);

        let paragraph = Paragraph::new(text)
            .wrap(Wrap { trim: false })
            // Сужение usize до u16 без проверки диапазона.
            .scroll((clamped_offset as u16, 0));
        frame.render_widget(paragraph, inner);
    }
}

impl crate::tui::modal::Modal for AlternateScreenViewer {
    type Output = ();

    fn draw(&mut self, frame: &mut RataFrame, area: Rect) {
        self.render(frame, area);
    }

    fn handle_key_event(&mut self, key_event: crossterm::event::KeyEvent) -> Option<Self::Output> {
        match key_event.code {
            KeyCode::Char('c') if key_event.modifiers.contains(KeyModifiers::CONTROL) => Some(()),
            KeyCode::Char('q') | KeyCode::Esc => Some(()),
            KeyCode::Up => {
                self.scroll_offset = self.scroll_offset.saturating_sub(1);
                None
            }
            KeyCode::Down => {
                self.scroll_offset = self.scroll_offset.saturating_add(1);
                None
            }
            KeyCode::PageUp => {
                self.scroll_offset = self.scroll_offset.saturating_sub(20);
                None
            }
            KeyCode::PageDown => {
                self.scroll_offset = self.scroll_offset.saturating_add(20);
                None
            }
            KeyCode::Home => {
                self.scroll_offset = 0;
                None
            }
            KeyCode::End => {
                self.scroll_offset = self.content.lines().count();
                None
            }
            _ => None,
        }
    }
}

impl Drop for AlternateScreenViewer {
    fn drop(&mut self) {
        let _ = execute!(stdout(), LeaveAlternateScreen);
    }
}
