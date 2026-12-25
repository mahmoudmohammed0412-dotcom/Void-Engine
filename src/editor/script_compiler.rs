use std::path::{Path, PathBuf};
use std::sync::mpsc::{Receiver, Sender, channel};
use std::time::{Duration, Instant, SystemTime};

use serde_json::Value;

use super::code_editor::CodePlace;
use super::project::{project_folder, source_folder};
use super::rust_tools::RustTools;
use super::script_files::{scripts_in, update_list};
use VOID::live_scripts::BUILD_ID;

/// How often the source files are checked.
const CHECK_TIME: Duration = Duration::from_millis(500);
const LIBRARY: &str = "target/rust/scripts.dll";
/// Which editor the library was compiled for.
const LIBRARY_ID: &str = "target/rust/engine.txt";

#[derive(Clone, Debug, PartialEq, Eq)]
pub(super) struct ScriptError {
    pub text: String,
    pub place: Option<CodePlace>,
}

#[derive(Debug)]
pub(super) enum ScriptEvent {
    Compiling,
    /// The library with the new scripts.
    Ready(PathBuf),
    Failed(Vec<ScriptError>),
    /// The code of the engine itself was saved. It can not change while it runs.
    EngineChanged,
}

/// Compiles the scripts again each time one is saved.
/// It works on another thread, so the editor does not wait.
pub(super) struct ScriptCompiler {
    events: Receiver<ScriptEvent>,
}

/// The number of files, and when the last one changed.
type Snapshot = (usize, SystemTime);
/// The scripts, and when each one changed.
type Scripts = Vec<(String, SystemTime)>;

fn look_at_engine(engine: &Path) -> Snapshot {
    look(["src/engine", "src/editor", "macros/src"].map(|folder| engine.join(folder)).into())
}

/// Another engine, or another program of the same one, can not load the library.
fn editor_id() -> String {
    let program = std::env::current_exe().unwrap_or_default();
    let made = std::fs::metadata(&program).and_then(|data| data.modified()).ok();
    let made = made.and_then(|time| time.duration_since(SystemTime::UNIX_EPOCH).ok());
    let id = BUILD_ID.trim_end_matches('\0');
    format!("{id} {} {}", made.unwrap_or_default().as_secs(), program.display())
}

/// The library from the last time, when nothing has changed since then.
fn find_library(project: &Path, scripts: &Scripts) -> Option<PathBuf> {
    let library = project.join(LIBRARY);
    let id = std::fs::read_to_string(project.join(LIBRARY_ID)).ok()?;
    let made = std::fs::metadata(&library).and_then(|data| data.modified()).ok()?;
    // a script can be new or gone
    let is_same_list = update_list(project) == Ok(false);
    let is_old = scripts.iter().any(|(_, time)| *time >= made);
    (id == editor_id() && is_same_list && !is_old).then_some(library)
}

fn look_at_scripts(project: &Path) -> Scripts {
    let with_time = |file: String| {
        let time = std::fs::metadata(project.join(&file)).and_then(|data| data.modified());
        (file, time.unwrap_or(SystemTime::UNIX_EPOCH))
    };
    scripts_in(project).into_iter().map(with_time).collect()
}

fn look(mut folders: Vec<PathBuf>) -> Snapshot {
    let mut snapshot = (0, SystemTime::UNIX_EPOCH);
    while let Some(folder) = folders.pop() {
        for file in std::fs::read_dir(folder).into_iter().flatten().flatten() {
            let path = file.path();
            let Ok(data) = file.metadata() else { continue };
            if data.is_dir() {
                folders.push(path);
            } else if path.extension().is_some_and(|extension| extension == "rs") {
                snapshot.0 += 1;
                snapshot.1 = snapshot.1.max(data.modified().unwrap_or(snapshot.1));
            }
        }
    }
    snapshot
}

impl ScriptCompiler {
    /// None without a project.
    pub fn start() -> Option<Self> {
        let project = project_folder()?;
        let (sender, events) = channel();
        let scripts = look_at_scripts(&project);
        let is_compiled = scripts.is_empty() || {
            let library = find_library(&project, &scripts);
            let is_found = library.is_some();
            // before the first frame, so no scene opens without its scripts
            let event = library.map_or(ScriptEvent::Compiling, ScriptEvent::Ready);
            sender.send(event).ok()?;
            is_found
        };
        let compiled = is_compiled.then_some(scripts);
        std::thread::spawn(move || watch(&project, compiled, &sender));
        Some(Self { events })
    }

    pub fn events(&self) -> impl Iterator<Item = ScriptEvent> {
        self.events.try_iter()
    }
}

/// Ends when the editor does.
fn watch(project: &Path, mut compiled: Option<Scripts>, sender: &Sender<ScriptEvent>) {
    let source = source_folder();
    let look_at_engine = || source.as_deref().map(look_at_engine);
    let mut engine = look_at_engine();
    let mut tools = None;
    // the first compile does not wait
    let mut wait = if compiled.is_none() { Duration::ZERO } else { CHECK_TIME };
    loop {
        std::thread::sleep(std::mem::replace(&mut wait, CHECK_TIME));
        let now = look_at_engine();
        if now != engine {
            engine = now;
            if sender.send(ScriptEvent::EngineChanged).is_err() {
                return;
            }
        }
        let now = Some(look_at_scripts(project));
        if now == compiled {
            continue;
        }
        // wait until all files are saved
        std::thread::sleep(CHECK_TIME / 2);
        if Some(look_at_scripts(project)) != now {
            continue;
        }
        compiled = now;
        if sender.send(ScriptEvent::Compiling).is_err() {
            return;
        }
        let result = compile(project, &mut tools);
        // changed again: this result is old
        if Some(look_at_scripts(project)) != compiled {
            continue;
        }
        let event = match result {
            Ok(library) => ScriptEvent::Ready(library),
            Err(errors) => ScriptEvent::Failed(errors),
        };
        if sender.send(event).is_err() {
            return;
        }
    }
}

fn report_time(started: Instant) {
    report!(Info, "[Scripts] compiled in {:.1} s", started.elapsed().as_secs_f32());
}

pub(super) fn compile_scripts(
    tools: &RustTools,
    project: &Path,
    output: &Path,
    for_game: bool,
) -> Result<(), Vec<ScriptError>> {
    let started = Instant::now();
    let mut command = tools.compile_command(project, output, for_game).map_err(failed)?;
    let result = command.output().map_err(|e| failed(format!("can not start Rust: {e}")))?;
    if result.status.success() {
        report_time(started);
        return Ok(());
    }
    let text = String::from_utf8_lossy(&result.stderr);
    let messages = text.lines().filter_map(|line| serde_json::from_str::<Value>(line).ok());
    let errors: Vec<_> = messages.filter_map(|message| read_error(project, &message)).collect();
    if errors.is_empty() {
        return Err(failed(format!("the Rust compiler failed: {text}")));
    }
    Err(only_with_place(errors))
}

fn failed(text: String) -> Vec<ScriptError> {
    vec![ScriptError { text, place: None }]
}

/// "aborting due to 2 errors" says nothing new.
fn only_with_place(mut errors: Vec<ScriptError>) -> Vec<ScriptError> {
    if errors.iter().any(|error| error.place.is_some()) {
        errors.retain(|error| error.place.is_some());
    }
    errors
}

/// `tools` is found once, the engine can not change while the editor runs.
fn compile(project: &Path, tools: &mut Option<RustTools>) -> Result<PathBuf, Vec<ScriptError>> {
    let tools = match tools {
        Some(tools) => tools,
        None => tools.insert(RustTools::find(false).map_err(failed)?),
    };
    let (library, id) = (project.join(LIBRARY), project.join(LIBRARY_ID));
    std::fs::remove_file(&id).ok();
    update_list(project).map_err(failed)?;
    compile_scripts(tools, project, &library, false)?;
    // without it the scripts are compiled again the next time
    std::fs::write(id, editor_id()).ok();
    Ok(library)
}

/// An error inside a macro of Rust is shown where the script uses the macro.
fn span_in_script(span: &Value) -> &Value {
    let in_script = |span: &&Value| {
        let file = span["file_name"].as_str().unwrap_or_default();
        file.replace('\\', "/").starts_with("Assits/")
    };
    std::iter::successors(Some(span), |span| span["expansion"].get("span"))
        .find(in_script)
        .unwrap_or(span)
}

fn read_error(project: &Path, message: &Value) -> Option<ScriptError> {
    if message["level"] != "error" {
        return None;
    }
    let text = message["message"].as_str()?;
    // the words before a message of `#[derive(Behaviour)]`
    let mut text = text.strip_prefix("evaluation panicked: ").unwrap_or(text).to_string();
    let spans = message["spans"].as_array()?;
    let span = spans.iter().find(|span| span["is_primary"] == true);
    if let Some(label) = span.and_then(|span| span["label"].as_str()) {
        text = format!("{text}: {label}");
    }
    let place = span.map(span_in_script).and_then(|span| {
        Some(CodePlace {
            path: project.join(span["file_name"].as_str()?),
            line: span["line_start"].as_u64()? as usize,
            column: span["column_start"].as_u64()? as usize,
        })
    });
    Some(ScriptError { text, place })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn errors_know_their_place() {
        let span = serde_json::json!({
            "file_name": "Assits/Guns/a.rs", "line_start": 7, "column_start": 3,
            "is_primary": true, "label": "expected f32",
        });
        let message = |level: &str| {
            serde_json::json!({
                "level": level, "message": "mismatched types", "spans": [span],
            })
        };
        let error = read_error(Path::new("p"), &message("error")).unwrap();
        assert_eq!(error.text, "mismatched types: expected f32");
        let place = error.place.unwrap();
        assert_eq!((place.line, place.column), (7, 3));
        assert_eq!(place.path, Path::new("p").join("Assits/Guns/a.rs"));

        let in_macro = serde_json::json!({"level": "error", "message": "evaluation panicked: no",
            "spans": [{"file_name": "/rustc/panic.rs", "line_start": 61, "column_start": 1,
                "is_primary": true, "expansion": {"span": span}}]});
        let error = read_error(Path::new("p"), &in_macro).unwrap();
        assert_eq!((error.text.as_str(), error.place.unwrap().line), ("no", 7));

        assert!(read_error(Path::new("p"), &message("warning")).is_none());
        assert!(read_error(Path::new("p"), &serde_json::json!({"reason": "x"})).is_none());
    }
}
