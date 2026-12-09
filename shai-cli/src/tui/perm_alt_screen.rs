//! # Урок 226. Полноэкранный диалог разрешений
//!
//! AlternateScreenPermissionModal владеет PermissionWidget
//! и отдельной строкой request_id. new принимает &widget,
//! копирует запрос и строит новый виджет с указанной палитрой.
//! В результате сохраняются ID и число запросов, но курсор
//! и прокрутка исходного виджета не переносятся.
//! io::Result в сигнатуре допускает ошибку, хотя текущий
//! конструктор всегда возвращает Ok.
//!
//! Modal::Output = PermissionModalAction связывает generic
//! run_alternate_screen с конкретным результатом окна.
//! draw делегирует виджету область Frame.
//! Ctrl+C перехватывается и возвращает Deny для данного ID,
//! а не завершает весь процесс. contains допускает
//! дополнительные модификаторы. Остальные клавиши передаются
//! widget.handle_key_event; Nope преобразуется в None,
//! чтобы цикл продолжился. Response закрывает окно.
//! Ни один из этих методов сам не исполняет инструмент.
//! Вызывающий App обрабатывает разрешение после закрытия.
//!
//! Drop отправляет LeaveAlternateScreen и flush.
//! Общий modal runner также выходит из alternate screen
//! в обычном пути, поэтому ответственность за восстановление
//! дублируется. Ошибки вывода игнорируются. Это не гарантия
//! восстановления raw mode, состояния мыши или reader.
//! В случае ошибки запуска App формирует Deny, но обычный
//! виджет по умолчанию выбирает Allow.
//! Исходное поведение сохранено, модальное окно не запускалось.

use crossterm::event::{self, Event, KeyCode, KeyEventKind, KeyModifiers};
use crossterm::execute;
use crossterm::terminal::LeaveAlternateScreen;
use ratatui::{layout::Rect, Frame};
use std::io::{self, stdout, Write};

use super::perm::{PermissionModalAction, PermissionWidget};
use super::theme::ThemePalette;

pub struct AlternateScreenPermissionModal<'a> {
    widget: PermissionWidget<'a>,
    request_id: String,
}

impl AlternateScreenPermissionModal<'_> {
    pub fn new(widget: &PermissionWidget, palette: ThemePalette) -> io::Result<Self> {
        // Новый виджет сохраняет ID запроса, но сбрасывает навигацию.
        let request_id = widget.request_id.clone();
        let widget = PermissionWidget::new(
            request_id.clone(),
            widget.request.clone(),
            widget.remaining_perms,
            palette,
        );
        Ok(Self { widget, request_id })
    }

    pub async fn run(&mut self) -> io::Result<PermissionModalAction> {
        crate::tui::modal::run_alternate_screen(self).await
    }
}

impl crate::tui::modal::Modal for AlternateScreenPermissionModal<'_> {
    type Output = PermissionModalAction;

    fn draw(&mut self, frame: &mut Frame, area: Rect) {
        self.widget.draw(frame, area);
    }

    fn handle_key_event(&mut self, key_event: crossterm::event::KeyEvent) -> Option<Self::Output> {
        if key_event.code == KeyCode::Char('c')
            && key_event.modifiers.contains(KeyModifiers::CONTROL)
        {
            return Some(PermissionModalAction::Response {
                request_id: self.request_id.clone(),
                choice: shai_core::agent::PermissionResponse::Deny,
            });
        }

        let action = self.widget.handle_key_event(key_event);
        if !matches!(action, PermissionModalAction::Nope) {
            Some(action)
        } else {
            None
        }
    }
}

impl Drop for AlternateScreenPermissionModal<'_> {
    fn drop(&mut self) {
        let _ = execute!(stdout(), LeaveAlternateScreen);
        let _ = stdout().flush();
    }
}
