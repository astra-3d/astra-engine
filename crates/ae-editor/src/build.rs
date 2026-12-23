//! Builds the game again when its code changes, while the editor goes on.

use crate::code;
use crate::log::{self, Level};
use serde_json::Value;
use std::hash::{DefaultHasher, Hash, Hasher};
use std::io::{BufRead, BufReader, Read};
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex, PoisonError};
use std::time::{Duration, SystemTime};

/// Under this name the console has what the compiler says.
pub const COMPILER: &str = "compiler";
const LOOK: Duration = Duration::from_millis(400);
/// Files that are looked at. A project with more has something in it that is no code.
const MOST: usize = 20_000;
const DEEPEST: usize = 16;

/// How the program with the editor was built, so that it can be built again. Made by
/// [`source!`](crate::source).
#[derive(Clone, Copy, Debug)]
pub struct Source {
    #[doc(hidden)]
    pub cargo: &'static str,
    #[doc(hidden)]
    pub folder: &'static str,
    #[doc(hidden)]
    pub package: &'static str,
    #[doc(hidden)]
    pub program: &'static str,
    #[doc(hidden)]
    pub file: &'static str,
    #[doc(hidden)]
    pub is_release: bool,
}

/// How the program that this is written in was built. For
/// [`Project::scripts`](crate::Project::scripts).
#[macro_export]
macro_rules! source {
    () => {
        $crate::Source {
            cargo: ::core::env!("CARGO"),
            folder: ::core::env!("CARGO_MANIFEST_DIR"),
            package: ::core::env!("CARGO_PKG_NAME"),
            program: ::core::env!("CARGO_BIN_NAME"),
            file: ::core::file!(),
            is_release: !::core::cfg!(debug_assertions),
        }
    };
}

/// How far the scripts are.
#[derive(Clone, Debug, Default, PartialEq)]
pub enum State {
    /// The program that runs has the newest ones.
    #[default]
    Current,
    Building,
    /// They have mistakes, which are in the console.
    Wrong,
    /// There is a program with the newest ones.
    Ready(PathBuf),
}

struct Shared {
    project: PathBuf,
    source: Source,
    /// When the program that runs was built.
    own: Option<SystemTime>,
    state: Mutex<State>,
    /// Somebody wants to know now.
    hurry: AtomicBool,
}
impl Shared {
    fn state(&self) -> State {
        let state = self.state.lock();
        state.unwrap_or_else(PoisonError::into_inner).clone()
    }
    fn set(&self, state: State) {
        *self.state.lock().unwrap_or_else(PoisonError::into_inner) = state;
    }
}

/// Watches the code of a game, and builds it.
pub struct Builder {
    shared: Arc<Shared>,
    print: Mutex<u64>,
}
impl Builder {
    pub fn start(project: &Path, source: Source) -> Arc<Self> {
        let builder = Self::idle(project, source);
        // What was changed while no editor ran is not in this program.
        let listed = code::sync(project);
        let (print, newest) = look(&builder.shared);
        let is_old =
            matches!(listed, Ok(true)) || builder.shared.own.is_some_and(|own| newest > Some(own));
        if is_old {
            builder.shared.set(State::Building);
        }
        *builder.print() = if is_old { 0 } else { print };
        let weak = Arc::downgrade(&builder);
        let work = std::thread::Builder::new().name("scripts".into());
        // Without it scripts are only built by hand, which the console then says.
        let started = work.spawn(move || {
            while let Some(builder) = weak.upgrade() {
                builder.turn();
                drop(builder);
                std::thread::sleep(LOOK);
            }
        });
        if let Err(e) = started {
            log::say(
                Level::ERROR,
                "editor",
                format!("Scripts are not built: {e}"),
            );
        }
        builder
    }
    /// One that builds nothing, for pictures of the window.
    pub fn idle(project: &Path, source: Source) -> Arc<Self> {
        let own = std::env::current_exe().and_then(std::fs::metadata);
        let own = own.and_then(|m| m.modified()).ok();
        let shared = Shared {
            project: project.into(),
            source,
            own,
            state: Mutex::default(),
            hurry: AtomicBool::new(false),
        };
        Arc::new(Self {
            shared: Arc::new(shared),
            print: Mutex::new(0),
        })
    }
    fn print(&self) -> std::sync::MutexGuard<'_, u64> {
        self.print.lock().unwrap_or_else(PoisonError::into_inner)
    }
    pub fn state(&self) -> State {
        self.shared.state()
    }
    pub fn source(&self) -> Source {
        self.shared.source
    }
    /// Looks for changes at once, so that nobody plays with old code.
    pub fn check(&self) -> State {
        let state = self.state();
        if state != State::Building && look(&self.shared).0 != *self.print() {
            self.shared.hurry.store(true, Ordering::Relaxed);
            self.shared.set(State::Building);
        }
        self.state()
    }
    /// The program that was ready does not start.
    pub fn refuse(&self) {
        self.shared.set(State::Wrong);
    }
    fn turn(&self) {
        let shared = &self.shared;
        let hurry = shared.hurry.swap(false, Ordering::Relaxed);
        let (now, _) = look(shared);
        if now == *self.print() {
            if hurry {
                shared.set(State::Current);
            }
            return;
        }
        shared.set(State::Building);
        // Programs often write a file in several steps.
        let mut now = now;
        loop {
            std::thread::sleep(Duration::from_millis(120));
            let (next, _) = look(shared);
            if next == now {
                break;
            }
            now = next;
        }
        if let Err(e) = code::sync(&shared.project) {
            log::say(Level::ERROR, "editor", e);
        }
        let (now, _) = look(shared);
        let state = build(shared);
        *self.print() = now;
        // What was changed in the meantime is built in the next turn.
        if look(shared).0 == now {
            shared.set(state);
        }
    }
}

/// A number that is another one after any change of the code, and when the last change was.
fn look(shared: &Shared) -> (u64, Option<SystemTime>) {
    let own = PathBuf::from(shared.source.folder);
    let mut waiting = vec![(shared.project.clone(), 0)];
    if !own.starts_with(&shared.project) {
        waiting.push((own, 0));
    }
    let mut files = vec![];
    while let Some((folder, depth)) = waiting.pop() {
        for entry in std::fs::read_dir(folder).into_iter().flatten().flatten() {
            let name = entry.file_name();
            let name = name.to_string_lossy();
            let Ok(kind) = entry.file_type() else {
                continue;
            };
            if name.starts_with('.') || files.len() >= MOST {
                continue;
            }
            if kind.is_dir() && name != "target" && name != "node_modules" && depth < DEEPEST {
                waiting.push((entry.path(), depth + 1));
            } else if kind.is_file() && (name.ends_with(".rs") || name == "Cargo.toml") {
                let about = entry.metadata().ok();
                let changed = about.as_ref().and_then(|m| m.modified().ok());
                files.push((entry.path(), changed, about.map_or(0, |m| m.len())));
            }
        }
    }
    files.sort();
    files.dedup();
    let newest = files.iter().filter_map(|(_, changed, _)| *changed).max();
    let mut print = DefaultHasher::new();
    files.hash(&mut print);
    // 0 stands for never.
    (print.finish().max(1), newest)
}

fn command(shared: &Shared) -> Command {
    let source = shared.source;
    let cargo = Path::new(source.cargo);
    let cargo = if cargo.is_file() {
        cargo
    } else {
        Path::new("cargo")
    };
    let mut command = Command::new(cargo);
    command.current_dir(source.folder).args([
        "build",
        "--message-format=json",
        "--package",
        source.package,
    ]);
    let file = source.file.replace('\\', "/");
    let is_example = file.starts_with("examples/") || file.contains("/examples/");
    command.args([
        if is_example { "--example" } else { "--bin" },
        source.program,
    ]);
    if source.is_release {
        command.arg("--release");
    }
    if cfg!(target_os = "windows") {
        // A program that runs cannot be replaced there.
        let folder = Path::new(source.folder).join("target/editor");
        command.arg("--target-dir").arg(folder);
    }
    // `cargo run` has set these for the program, and they are not meant for another build.
    for (name, _) in std::env::vars_os() {
        let text = name.to_string_lossy();
        if ["CARGO_PKG_", "CARGO_MANIFEST_", "CARGO_BIN_"]
            .iter()
            .any(|own| text.starts_with(own))
        {
            command.env_remove(&name);
        }
    }
    command
}

fn build(shared: &Shared) -> State {
    log::forget(COMPILER);
    let started = command(shared)
        .stdin(Stdio::null())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn();
    let mut child = match started {
        Ok(child) => child,
        Err(e) => {
            let text = format!("Scripts cannot be built, as cargo does not start: {e}");
            log::say(Level::ERROR, COMPILER, text);
            return State::Wrong;
        }
    };
    let mut said = child.stderr.take();
    // Both at the same time, as either would stop when it is full.
    let said = std::thread::spawn(move || {
        let mut text = String::new();
        let _ = said.as_mut().map(|s| s.read_to_string(&mut text));
        text
    });
    let (mut program, mut has_errors) = (None, false);
    for line in BufReader::new(child.stdout.take().expect("it was asked for")).lines() {
        let Ok(line) = line else { break };
        match read(&line, shared.source) {
            Some(Said::Program(path)) => program = Some(path),
            Some(Said::Message(message)) => {
                has_errors |= message.level == Level::ERROR;
                log::say_at(message.level, COMPILER, message.text, message.at);
            }
            None => {}
        }
    }
    let is_done = child.wait().is_ok_and(|status| status.success());
    let said = said.join().unwrap_or_default();
    match program {
        Some(program) if is_done => {
            // Not everything in the folder belongs to the program.
            let built = std::fs::metadata(&program).and_then(|m| m.modified()).ok();
            if built.is_some() && built == shared.own {
                State::Current
            } else {
                State::Ready(program)
            }
        }
        _ => {
            if !has_errors {
                log::say(Level::ERROR, COMPILER, said.trim().into());
            }
            State::Wrong
        }
    }
}

struct Message {
    level: Level,
    text: String,
    at: Option<log::At>,
}
enum Said {
    Program(PathBuf),
    Message(Message),
}
/// Reads a line of cargo.
fn read(line: &str, source: Source) -> Option<Said> {
    let line: Value = serde_json::from_str(line).ok()?;
    match line["reason"].as_str()? {
        "compiler-artifact" => {
            let is_ours = line["target"]["name"] == source.program;
            let program = line["executable"].as_str().filter(|_| is_ours)?;
            Some(Said::Program(program.into()))
        }
        "compiler-message" => {
            let message = &line["message"];
            let level = match message["level"].as_str()? {
                "error" => Level::ERROR,
                "warning" => Level::WARN,
                _ => return None,
            };
            let first = message["message"].as_str()?;
            let spans = message["spans"].as_array()?;
            let main = spans
                .iter()
                .find(|s| s["is_primary"] == true)
                .map(outermost);
            let Some(main) = main else {
                // Only counts the others.
                return None.or_else(|| {
                    let counts = ["aborting due to", "generated"].map(|c| first.contains(c));
                    let is_new = level == Level::ERROR && counts == [false; 2];
                    is_new.then(|| {
                        Said::Message(Message {
                            level,
                            text: first.into(),
                            at: None,
                        })
                    })
                });
            };
            let name = main["file_name"].as_str()?;
            let number = main["line_start"].as_u64()? as u32;
            let short = name.rsplit(['/', '\\']).next().unwrap_or(name);
            let rendered = message["rendered"].as_str().unwrap_or_default();
            let file = code::find(Path::new(source.folder), name);
            Some(Said::Message(Message {
                level,
                text: format!("{short}:{number}  {first}\n\n{}", rendered.trim_end()),
                at: file.map(|file| log::At { file, line: number }),
            }))
        }
        _ => None,
    }
}
/// A mistake inside of a macro is shown where the macro is used.
fn outermost(mut span: &Value) -> &Value {
    while span["expansion"]["span"].is_object() {
        span = &span["expansion"]["span"];
    }
    span
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn what_cargo_says_is_understood() {
        let source = Source {
            cargo: "cargo",
            folder: env!("CARGO_MANIFEST_DIR"),
            package: "game",
            program: "game",
            file: file!(),
            is_release: false,
        };
        let span = |name: &str, line: u32, more: &str| {
            format!(r#"{{"is_primary":true,"file_name":"{name}","line_start":{line}{more}}}"#)
        };
        let outer = span("crates/ae-editor/src/build.rs", 7, "");
        let inner = span(
            "/rustc/core.rs",
            1,
            &format!(r#","expansion":{{"span":{outer}}}"#),
        );
        let line = format!(
            r#"{{"reason":"compiler-message","message":{{"level":"error","message":"no",
            "rendered":"error: no\n","spans":[{inner}]}}}}"#
        );
        let Some(Said::Message(message)) = read(&line, source) else {
            panic!("a message");
        };
        assert_eq!(message.text, "build.rs:7  no\n\nerror: no");
        let at = message.at.unwrap();
        assert!(at.line == 7 && at.file.ends_with("src/build.rs"));
        let line = r#"{"reason":"compiler-artifact","target":{"name":"game"},"executable":"/x"}"#;
        assert!(matches!(read(line, source), Some(Said::Program(p)) if p == Path::new("/x")));
        assert!(read("not from cargo", source).is_none());
        let text = r#"{"reason":"compiler-message","message":{"level":"error","spans":[],
            "message":"aborting due to 1 previous error"}}"#;
        assert!(read(text, source).is_none());
    }
}
