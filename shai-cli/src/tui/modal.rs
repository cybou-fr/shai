//! # Урок 205. Modal: generic окно в alternate screen
//!
//! Modal имеет associated type Output: каждое окно выбирает
//! собственный тип результата. draw получает &mut Frame и Rect,
//! а handle_key_event возвращает Option<Output>.
//! None означает продолжить работу, Some — закончить с результатом.
//! Вызывающий передаёт &mut M, поэтому окно остаётся у него
//! после завершения функции. M: Modal — статическое ограничение
//! generic-типа, не trait object.
//!
//! run_alternate_screen выполняет EnterAlternateScreen,
//! создаёт Terminal<CrosstermBackend> и отдельный EventStream.
//! Alternate screen — отдельный экран терминала, не отдельное
//! окно ОС. Raw mode этот helper самостоятельно не включает.
//! Вложенный async block позволяет использовать ? внутри loop
//! и получить Result, сохраняя обычную ветку восстановления экрана.
//! terminal.draw принимает замыкание, вызывающее modal.draw
//! для всей frame.area(). После отрисовки next().await ждёт ввод.
//! Только KeyEventKind::Press передаётся в modal; повтор клавиши,
//! release и прочие события игнорируются. Resize приводит
//! к следующей перерисовке, отдельный layout здесь не вычисляется.
//! При None или Err из reader цикл не завершён: закрытый поток
//! может вызвать непрерывные перерисовки без нового ввода.
//!
//! LeaveAlternateScreen вызывается после результата async block,
//! но ошибка этой команды подавляется. Если Terminal::new
//! возвращает Err до блока, экран не восстанавливается этим путём.
//! Паника или Drop Future тоже обходят обычный cleanup.
//! Для строгой RAII-семантики нужен отдельный guard.
//! Вызывающий должен освободить основной EventStream до создания
//! вложенного reader, как описано в App.
//! Исходное поведение сохранено, модальные окна не запускались.

use std::io::{self, stdout};

use crossterm::event::{self, Event, KeyEventKind};
use crossterm::execute;
use crossterm::terminal::{EnterAlternateScreen, LeaveAlternateScreen};
use futures::StreamExt;
use ratatui::{layout::Rect, prelude::CrosstermBackend, Frame, Terminal};

pub trait Modal {
    type Output;
    fn draw(&mut self, frame: &mut Frame, area: Rect);
    fn handle_key_event(&mut self, key: crossterm::event::KeyEvent) -> Option<Self::Output>;
}

pub async fn run_alternate_screen<M: Modal>(modal: &mut M) -> io::Result<M::Output> {
    execute!(stdout(), EnterAlternateScreen)?;

    let mut terminal = Terminal::new(CrosstermBackend::new(stdout()))?;
    let mut reader = event::EventStream::new();

    // ? внутри блока возвращает результат к обычной ветке cleanup.
    let result = async {
        loop {
            terminal.draw(|frame| {
                modal.draw(frame, frame.area());
            })?;

            if let Some(Ok(event)) = reader.next().await {
                match event {
                    Event::Key(key_event) if key_event.kind == KeyEventKind::Press => {
                        if let Some(result) = modal.handle_key_event(key_event) {
                            return Ok(result);
                        }
                    }
                    Event::Resize(..) => {}
                    _ => {}
                }
            }
        }
    }
    .await;

    let _ = execute!(stdout(), LeaveAlternateScreen);

    result
}
