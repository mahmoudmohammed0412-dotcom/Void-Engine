//! `log!`, `warn!` and `error!` for scripts and programs. The editor shows the messages in
//! its Console, a built game writes them to `log.txt`.

use std::collections::VecDeque;
use std::fs::File;
use std::io::Write;
use std::path::Path;
use std::sync::{Mutex, MutexGuard, OnceLock, PoisonError};
use std::time::Instant;

/// The file of a built game, next to its program.
pub const FILE: &str = "log.txt";

/// How many messages wait for the editor. Older ones are dropped.
const WAITING_LIMIT: usize = 1000;
/// A script that writes something new in every frame must not fill the disk.
const FILE_LIMIT: usize = 5 * 1024 * 1024;

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Level {
    Info,
    Warning,
    Error,
}

/// The code that wrote the message.
#[derive(Clone, Debug, PartialEq, Eq, Hash)]
pub struct Place {
    pub file: String,
    pub line: u32,
    pub column: u32,
}

#[derive(Clone, Debug, PartialEq, Eq, Hash)]
pub struct Message {
    pub level: Level,
    pub text: String,
    pub place: Option<Place>,
}

/// Writes a message, like `println!`: `log!("speed is {}", self.speed)`.
#[macro_export]
macro_rules! log {
    ($($text:tt)+) => { $crate::write_log!(Info, $($text)+) };
}

/// Writes a yellow message, like `println!`.
#[macro_export]
macro_rules! warn {
    ($($text:tt)+) => { $crate::write_log!(Warning, $($text)+) };
}

/// Writes a red message, like `println!`. The program goes on.
#[macro_export]
macro_rules! error {
    ($($text:tt)+) => { $crate::write_log!(Error, $($text)+) };
}

#[doc(hidden)]
#[macro_export]
macro_rules! write_log {
    ($level:ident, $($text:tt)+) => {
        $crate::log::write(
            $crate::log::Level::$level,
            ::std::format!($($text)+),
            ::std::option::Option::Some($crate::log::Place {
                file: ::std::string::String::from(::std::file!()),
                line: ::std::line!(),
                column: ::std::column!(),
            }),
        )
    };
}

/// A message of the engine or the editor, where the line of code does not help the user.
#[doc(hidden)]
#[macro_export]
macro_rules! report {
    ($level:ident, $($text:tt)+) => {
        $crate::log::write($crate::log::Level::$level, ::std::format!($($text)+), ::std::option::Option::None)
    };
}

/// Text for the terminal or a file. The same message many times is only written once.
#[derive(Default)]
struct Lines {
    last: Option<Message>,
    repeats: usize,
}

impl Lines {
    fn add(&mut self, message: &Message) -> Option<String> {
        if self.last.as_ref() == Some(message) {
            self.repeats += 1;
            return None;
        }
        let mut text = String::new();
        if self.repeats > 0 {
            text = format!("  ({} more times)\n", self.repeats);
        }
        self.repeats = 0;
        self.last = Some(message.clone());
        text += match message.level {
            Level::Info => "",
            Level::Warning => "warning: ",
            Level::Error => "error: ",
        };
        if let Some(Place { file, line, .. }) = &message.place {
            let name = Path::new(file).file_name().unwrap_or_default().to_string_lossy();
            text += &format!("{name}:{line}  ");
        }
        text += message.text.trim_end();
        text.push('\n');
        Some(text)
    }
}

struct LogFile {
    file: File,
    size: usize,
}

struct State {
    waiting: VecDeque<Message>,
    lines: Lines,
    file: Option<LogFile>,
    start: Instant,
}

/// One for the whole program.
pub struct Log(Mutex<State>);

static LOG: OnceLock<&'static Log> = OnceLock::new();

pub fn shared() -> &'static Log {
    LOG.get_or_init(|| {
        Box::leak(Box::new(Log(Mutex::new(State {
            waiting: VecDeque::new(),
            lines: Lines::default(),
            file: None,
            start: Instant::now(),
        }))))
    })
}

/// The library of the scripts has its own copy of the engine, so it gets the log of the editor.
pub fn connect(log: &'static Log) {
    LOG.set(log).ok();
}

fn state() -> MutexGuard<'static, State> {
    shared().0.lock().unwrap_or_else(PoisonError::into_inner)
}

/// `log!`, `warn!` and `error!` use it.
pub fn write(level: Level, text: String, place: Option<Place>) {
    let message = Message { level, text, place };
    let mut state = state();
    if let Some(text) = state.lines.add(&message) {
        // a program without a terminal has nowhere to write
        write!(std::io::stderr(), "{text}").ok();
        let time = state.start.elapsed().as_secs_f32();
        if let Some(file) = &mut state.file {
            file.add(&text, time);
        }
    }
    if state.waiting.len() == WAITING_LIMIT {
        state.waiting.pop_front();
    }
    state.waiting.push_back(message);
}

/// The messages since the last call.
pub fn take() -> Vec<Message> {
    state().waiting.drain(..).collect()
}

/// The same messages again, because the tests run at the same time.
#[cfg(test)]
pub(crate) fn history() -> Vec<Message> {
    state().waiting.iter().cloned().collect()
}

/// Writes all messages from now on to a new file too.
pub fn write_to_file(path: &Path) {
    match File::create(path) {
        Ok(file) => state().file = Some(LogFile { file, size: 0 }),
        // the game works without it, for example in a folder that is read only
        Err(e) => report!(Warning, "[Log] can not write {}: {e}", path.display()),
    }
}

impl LogFile {
    /// Writes at once, so the last message is there after a crash.
    fn add(&mut self, text: &str, time: f32) {
        if self.size > FILE_LIMIT {
            return;
        }
        let mut text = format!("[{time:.2}] {text}");
        self.size += text.len();
        if self.size > FILE_LIMIT {
            text += "The log is full\n";
        }
        self.file.write_all(text.as_bytes()).ok();
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn repeated_messages_are_counted() {
        let place = Place { file: r"src\scripts\enemy.rs".into(), line: 7, column: 1 };
        let hit = Message { level: Level::Error, text: "hit".into(), place: Some(place) };
        let done = Message { level: Level::Info, text: "done".into(), place: None };
        let mut lines = Lines::default();
        assert_eq!(lines.add(&hit).as_deref(), Some("error: enemy.rs:7  hit\n"));
        assert_eq!(lines.add(&hit), None);
        assert_eq!(lines.add(&hit), None);
        assert_eq!(lines.add(&done).as_deref(), Some("  (2 more times)\ndone\n"));
    }

    #[test]
    fn a_message_knows_its_line() {
        warn!("speed is {}", 5);
        let line = line!() - 1;
        let found = history().into_iter().find(|message| message.text == "speed is 5").unwrap();
        let place = found.place.unwrap();
        assert_eq!((found.level, place.line), (Level::Warning, line));
        assert!(place.file.ends_with("log.rs"));
    }
}
