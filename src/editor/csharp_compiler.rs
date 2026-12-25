use std::hash::{DefaultHasher, Hash, Hasher};
use std::path::{Path, PathBuf};
use std::sync::mpsc::{Receiver, Sender, channel};
use std::time::{Duration, Instant, SystemTime};

use super::code_editor::CodePlace;
use super::csharp_files::write_help;
use super::project::project_folder;
use super::script_compiler::ScriptError;
use VOID::assets::CSHARP_EXTENSION;
use VOID::csharp::{CompileError, Sdk};
use VOID::scripting::ScriptLibrary;

/// How often the files are checked.
const CHECK_TIME: Duration = Duration::from_millis(300);
pub(super) const OUTPUT: &str = "target/csharp";

#[derive(Debug)]
pub(super) enum CSharpEvent {
    Compiling,
    Ready(ScriptLibrary),
    Failed(Vec<ScriptError>),
}

/// Compiles the scripts in C# again each time one is saved.
/// It works on another thread, so the editor does not wait.
pub(super) struct CSharpCompiler {
    events: Receiver<CSharpEvent>,
}

/// The files, and when they changed.
type Snapshot = Vec<(PathBuf, SystemTime)>;

fn look(folder: &Path, files: &mut Snapshot) {
    for file in std::fs::read_dir(folder).into_iter().flatten().flatten() {
        let (path, Ok(data)) = (file.path(), file.metadata()) else { continue };
        if data.is_dir() {
            look(&path, files);
        } else if path.extension().is_some_and(|extension| extension == CSHARP_EXTENSION) {
            files.push((path, data.modified().unwrap_or(SystemTime::UNIX_EPOCH)));
        }
    }
}

pub(super) fn sources_in(assets: &Path) -> Vec<PathBuf> {
    let mut files = Snapshot::new();
    look(assets, &mut files);
    files.sort();
    files.into_iter().map(|(path, _)| path).collect()
}

/// The place in the project, so the Console can open the file.
fn to_script_error(project: &Path, error: CompileError) -> ScriptError {
    let place = error.place.map(|place| CodePlace {
        path: project.join(place.file),
        line: place.line as usize,
        column: place.column as usize,
    });
    ScriptError { text: error.text, place }
}

impl CSharpCompiler {
    /// None when there is no folder for the compiled files.
    pub fn start(assets: &Path) -> Option<Self> {
        let project = project_folder()?;
        let assets = std::path::absolute(assets).ok()?;
        let (sender, events) = channel();
        std::thread::spawn(move || watch(&project, &assets, &sender));
        Some(Self { events })
    }

    pub fn events(&self) -> impl Iterator<Item = CSharpEvent> {
        self.events.try_iter()
    }
}

/// Ends when the editor does.
fn watch(project: &Path, assets: &Path, sender: &Sender<CSharpEvent>) {
    let look_at_scripts = || {
        let mut files = Snapshot::new();
        look(assets, &mut files);
        files.sort();
        files
    };
    let mut compiled = Snapshot::new();
    loop {
        let now = look_at_scripts();
        if now == compiled {
            std::thread::sleep(CHECK_TIME);
            continue;
        }
        // wait until all files are saved, but not when the editor starts
        if !compiled.is_empty() {
            std::thread::sleep(CHECK_TIME / 2);
            if look_at_scripts() != now {
                continue;
            }
        }
        compiled = now;
        if sender.send(CSharpEvent::Compiling).is_err() {
            return;
        }
        let sources: Vec<_> = compiled.iter().map(|(path, _)| path.clone()).collect();
        let result = compile(project, &sources);
        // changed again: this result is old
        if look_at_scripts() != compiled {
            continue;
        }
        let event = match result {
            Ok(library) => CSharpEvent::Ready(library),
            Err(errors) => CSharpEvent::Failed(errors),
        };
        if sender.send(event).is_err() {
            return;
        }
    }
}

/// Changes with the text of the scripts and with the program, which has the C# engine inside.
fn id_of(sources: &[PathBuf]) -> std::io::Result<String> {
    let mut hasher = DefaultHasher::new();
    let program = std::env::current_exe()?;
    (std::fs::metadata(&program)?.modified()?, &program).hash(&mut hasher);
    for path in sources {
        (path, std::fs::read(path)?).hash(&mut hasher);
    }
    Ok(format!("{:016x}", hasher.finish()))
}

fn compile(project: &Path, sources: &[PathBuf]) -> Result<ScriptLibrary, Vec<ScriptError>> {
    let started = Instant::now();
    let output = project.join(OUTPUT);
    let failed = |text: String| vec![ScriptError { text, place: None }];
    let sdk = Sdk::find().map_err(failed)?;
    if !sources.is_empty()
        && let Err(reason) = write_help(project, &sdk)
    {
        report!(Warning, "[Scripts] Zed does not know the engine: {reason}");
    }
    // nothing changed since the last time, so the editor starts faster
    let id = id_of(sources).map_err(|e| failed(e.to_string()))?;
    let id_file = output.join("compiled.txt");
    if let Some(library) = sdk.compiled(&output)
        && std::fs::read_to_string(&id_file).is_ok_and(|old| old == id)
    {
        return Ok(library);
    }
    let library = sdk.compile(project, sources, &output, false).map_err(|errors| {
        errors.into_iter().map(|error| to_script_error(project, error)).collect::<Vec<_>>()
    })?;
    // without it, the scripts are only compiled once more
    std::fs::write(&id_file, id).ok();
    report!(Info, "[Scripts] C# compiled in {:.1} s", started.elapsed().as_secs_f32());
    Ok(library)
}
