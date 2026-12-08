//! # Урок 196. Termios: raw mode, ioctl и RAII
//!
//! TerminalManager хранит исходную libc::termios.
//! Это структура C ABI с настройками терминального драйвера.
//! unsafe std::mem::zeroed создаёт нулевое представление;
//! корректность такого начального значения зависит от типа FFI.
//! tcgetattr заполняет структуру по указателю &mut termios
//! для STDIN_FILENO (обычно fd 0). -1 означает ошибку;
//! здесь errno не включается в диагностическую строку.
//! let original = termios копирует структуру до изменения.
//!
//! cfmakeraw изменяет флаги, отключая обычную каноническую
//! обработку строк, echo и часть обработки управляющих клавиш.
//! tcsetattr(..., TCSANOW, ...) применяет настройки сразу.
//! Raw mode нужен для передачи клавиш приложению как байтов,
//! но не означает автоматическое отключение всех механизмов ОС.
//! Если stdin не терминал, tcgetattr может завершиться ошибкой.
//!
//! get_window_size использует ioctl с TIOCGWINSZ на stdout,
//! заполняя libc::winsize (строки, столбцы и дополнительные поля).
//! set_window_size передаёт TIOCSWINSZ для заданного fd.
//! ioctl — системный интерфейс с параметрами, зависящими от
//! запроса; Rust не проверяет тип аргумента для каждого номера.
//! unsafe не отменяет необходимость проверять указатели,
//! валидность дескриптора и контракт C-функции.
//!
//! restore применяет сохранённый termios, игнорируя результат.
//! Drop вызывает restore — RAII: ресурс связывается с жизнью
//! объекта, включая обычный выход и раскрутку panic.
//! Это не гарантия cleanup при process::exit, abort, SIGKILL
//! или ошибке самого системного вызова.
//! Явный restore и Drop могут повторно применить настройки;
//! для одного terminal это обычно допустимо, но ошибки
//! не диагностируются. В данном проходе терминал не менялся.

extern crate libc;

pub struct TerminalManager {
    original_termios: libc::termios,
}

impl TerminalManager {
    pub fn new() -> Result<Self, Box<dyn std::error::Error>> {
        let original_termios = Self::setup_raw_mode()?;
        Ok(Self { original_termios })
    }

    fn setup_raw_mode() -> Result<libc::termios, Box<dyn std::error::Error>> {
        let mut termios: libc::termios = unsafe { std::mem::zeroed() };

        if unsafe { libc::tcgetattr(libc::STDIN_FILENO, &mut termios) } == -1 {
            return Err("Failed to get terminal attributes".into());
        }

        // Сохраняем исходные параметры до включения raw mode.
        let original = termios;

        // Set raw mode
        unsafe { libc::cfmakeraw(&mut termios) };

        if unsafe { libc::tcsetattr(libc::STDIN_FILENO, libc::TCSANOW, &termios) } == -1 {
            return Err("Failed to set terminal attributes".into());
        }

        Ok(original)
    }

    pub fn get_window_size() -> Result<libc::winsize, Box<dyn std::error::Error>> {
        let mut ws: libc::winsize = unsafe { std::mem::zeroed() };

        if unsafe { libc::ioctl(libc::STDOUT_FILENO, libc::TIOCGWINSZ, &mut ws) } == -1 {
            return Err("Failed to get window size".into());
        }

        Ok(ws)
    }

    pub fn set_window_size(fd: i32, ws: &libc::winsize) -> Result<(), Box<dyn std::error::Error>> {
        if unsafe { libc::ioctl(fd, libc::TIOCSWINSZ, ws) } == -1 {
            return Err("Failed to set window size".into());
        }
        Ok(())
    }

    pub fn restore(&self) {
        unsafe {
            libc::tcsetattr(libc::STDIN_FILENO, libc::TCSANOW, &self.original_termios);
        }
    }
}

impl Drop for TerminalManager {
    fn drop(&mut self) {
        self.restore();
    }
}
