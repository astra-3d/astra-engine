//! Changing over to a program with newer scripts without anybody losing the window.
//!
//! The program that is started has no window. It starts itself again as the editor, and later
//! starts the next editor beside it. Only when that one shows its window does the old one
//! close, so new code that does not start takes nothing away.

use crate::document::{Document, Tool};
use crate::eye::Eye;
use astra::{Size, WindowPlace};
use astra_engine_client::scene::{ObjectId, SceneFile};
use serde::{Deserialize, Serialize};
use std::io::{BufRead, BufReader, Write};
use std::path::{Path, PathBuf};
use std::process::{Child, ChildStdin, Command, Stdio};
use std::sync::mpsc::{Receiver, Sender, channel};

/// Tells an editor that somebody waits for what it says, and where its state is.
const EDITOR: &str = "ASTRA_EDITOR_RELAY";
const STATE: &str = "ASTRA_EDITOR_STATE";
/// Begins lines that are not meant for people.
const MARK: &str = "\u{1}astra-editor ";
/// Steps of the history that are taken along. Each is a whole scene.
const STEPS: usize = 60;

/// What the starter tells an editor.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Order {
    /// The next one is there, or the starter has ended.
    Close,
    /// The next one did not start, and why, if it could say.
    GoOn(String),
}

/// Whether this program is an editor that was started by a starter.
pub fn is_editor() -> bool {
    std::env::var_os(EDITOR).is_some()
}

struct Editor {
    child: Child,
    orders: ChildStdin,
    is_there: bool,
}
fn start(
    program: &Path,
    state: Option<&str>,
    number: usize,
    tell: &Sender<Heard>,
) -> std::io::Result<Editor> {
    let mut command = Command::new(program);
    command
        .args(std::env::args_os().skip(1))
        .env(EDITOR, "1")
        .stdin(Stdio::piped())
        .stdout(Stdio::piped());
    match state {
        Some(state) => command.env(STATE, state),
        None => command.env_remove(STATE),
    };
    let mut child = command.spawn()?;
    let orders = child.stdin.take().expect("it was asked for");
    let said = child.stdout.take().expect("it was asked for");
    let tell = tell.clone();
    std::thread::spawn(move || {
        for line in BufReader::new(said).split(b'\n') {
            let Ok(line) = line else { break };
            let line = String::from_utf8_lossy(&line);
            match line.strip_prefix(MARK) {
                Some(mark) => {
                    let _ = tell.send((number, Some(mark.trim_end().into())));
                }
                None => println!("{line}"),
            }
        }
        let _ = tell.send((number, None));
    });
    Ok(Editor {
        child,
        orders,
        is_there: false,
    })
}
/// Which editor, and what it said. Nothing once it has ended.
type Heard = (usize, Option<String>);

/// Runs editors one after the other until the last one is closed, and ends the program then.
pub fn lead() -> std::io::Result<std::convert::Infallible> {
    let (tell, hear) = channel();
    let mut editors: Vec<Option<Editor>> = vec![];
    editors.push(Some(start(&std::env::current_exe()?, None, 0, &tell)?));
    let mut code = 0;
    let mut reason = String::new();
    while editors.iter().any(Option::is_some) {
        let Ok((number, said)) = hear.recv() else {
            break;
        };
        let order = |editor: &mut Option<Editor>, order: &str| {
            if let Some(editor) = editor {
                // One that has just been closed needs no order.
                let _ = writeln!(editor.orders, "{order}");
            }
        };
        match said
            .as_deref()
            .map(|s| s.split_once('\t').unwrap_or((s, "")))
        {
            Some(("here", _)) => {
                if let Some(editor) = &mut editors[number] {
                    editor.is_there = true;
                }
                for old in &mut editors[..number] {
                    order(old, "close");
                }
            }
            Some(("no", why)) => reason = why.into(),
            Some(("enough", _)) => {
                for next in editors[number + 1..].iter_mut().flatten() {
                    reason = "It took too long.".into();
                    // It may just have ended.
                    let _ = next.child.kill();
                }
            }
            Some(("next", what)) => {
                reason.clear();
                let (program, state) = what.split_once('\t').unwrap_or((what, ""));
                let next = editors.len();
                match start(Path::new(program), Some(state), next, &tell) {
                    Ok(editor) => editors.push(Some(editor)),
                    Err(e) => {
                        eprintln!("{program}: {e}");
                        order(&mut editors[number], &format!("go on\t{e}"));
                    }
                }
            }
            Some(_) => {}
            None => {
                let Some(mut editor) = editors[number].take() else {
                    continue;
                };
                // It said nothing more, so it ends now or has ended.
                drop(editor.orders);
                let status = editor.child.wait()?;
                if editor.is_there || number == 0 {
                    code = status.code().unwrap_or(1);
                } else if let Some(before) =
                    editors[..number].iter_mut().rev().find(|e| e.is_some())
                {
                    order(before, &format!("go on\t{reason}"));
                }
            }
        }
    }
    std::process::exit(code)
}

/// Listens to the starter.
pub fn listen() -> Receiver<Order> {
    let (tell, hear) = channel();
    std::thread::spawn(move || {
        for line in std::io::stdin().lines().map_while(Result::ok) {
            let order = match line.split_once('\t') {
                None if line.trim() == "close" => Order::Close,
                Some(("go on", why)) => Order::GoOn(why.into()),
                _ => continue,
            };
            if tell.send(order).is_err() {
                return;
            }
        }
        let _ = tell.send(Order::Close);
    });
    hear
}

fn say(what: &str) {
    let mut out = std::io::stdout().lock();
    // Without a starter nobody has to know.
    let _ = writeln!(out, "{MARK}{what}").and_then(|()| out.flush());
}
/// Says that the window of this editor is there.
pub fn here() {
    say("here");
}
/// Ends this editor, as the game does not work with the new scripts. The one before goes on.
pub fn give_up(why: &str) -> ! {
    say(&format!("no\t{}", why.lines().next().unwrap_or_default()));
    std::process::exit(1)
}
/// Has the next editor stopped, which takes too long.
pub fn enough() {
    say("enough");
}

/// Everything that the next editor needs to look like this one.
#[derive(Debug, Serialize, Deserialize)]
pub struct State {
    scene: SceneFile,
    /// The scene as it is in its file, if it is another one.
    saved: Option<SceneFile>,
    file: Option<PathBuf>,
    past: Vec<SceneFile>,
    future: Vec<SceneFile>,
    selection: Vec<ObjectId>,
    closed: Vec<ObjectId>,
    eye: [f32; 6],
    tool: u8,
    /// World, snap, grid and signs.
    switches: [bool; 4],
    /// What the picture shows, and whether there are numbers over it.
    #[serde(default)]
    shows: (u8, bool),
    pub plays: bool,
    window: Option<Window>,
}
#[derive(Debug, Serialize, Deserialize)]
struct Window {
    corner: Option<[i32; 2]>,
    size: [f32; 2],
    is_full: [bool; 2],
}

const TOOLS: [Tool; 3] = [Tool::Move, Tool::Turn, Tool::Size];

impl State {
    pub fn of(document: Document, place: Option<WindowPlace>, plays: bool) -> Self {
        let (scene, saved) = (document.now(), document.saved());
        let [past, future] = document.steps(STEPS);
        let sight = document.sight;
        let eye = sight.eye.get_untracked();
        let tool = sight.tool.get_untracked();
        let [x, y, z] = eye.target.to_array();
        Self {
            saved: (scene != saved).then(|| (*saved).clone()),
            scene: (*scene).clone(),
            file: astra::reactive::untrack(|| document.file()),
            past,
            future,
            selection: document.selected(),
            closed: document.closed.get_untracked().into_iter().collect(),
            eye: [eye.yaw, eye.pitch, eye.distance, x, y, z],
            tool: TOOLS.iter().position(|t| *t == tool).unwrap_or(0) as u8,
            switches: [sight.world, sight.snap, sight.grid, sight.signs].map(|s| s.get_untracked()),
            shows: (
                crate::view::SHOWS
                    .iter()
                    .position(|(s, ..)| *s == sight.shows.get_untracked())
                    .unwrap_or(0) as u8,
                sight.numbers.get_untracked(),
            ),
            plays,
            window: place.map(|p| Window {
                corner: p.corner,
                size: [p.size.width, p.size.height],
                is_full: [p.maximized, p.fullscreen],
            }),
        }
    }
    pub fn file(&self) -> Option<PathBuf> {
        self.file.clone()
    }
    pub fn scene(&self) -> SceneFile {
        self.scene.clone()
    }
    pub fn place(&self) -> Option<WindowPlace> {
        let window = self.window.as_ref()?;
        let [width, height] = window.size;
        (width.is_finite() && height.is_finite()).then(|| WindowPlace {
            corner: window.corner,
            size: Size::new(width, height),
            maximized: window.is_full[0],
            fullscreen: window.is_full[1],
            focused: false,
        })
    }
    /// Brings a document with the same scene to this state.
    pub fn restore(self, document: Document) {
        document.recall(self.saved, [self.past, self.future]);
        document.selection.set(self.selection);
        document.closed.set(self.closed.into_iter().collect());
        let [yaw, pitch, distance, x, y, z] = self.eye;
        if self.eye.iter().all(|v| v.is_finite()) {
            document.sight.eye.set(Eye {
                yaw,
                pitch,
                distance,
                target: [x, y, z].into(),
            });
        }
        let sight = document.sight;
        sight.tool.set(TOOLS[usize::from(self.tool).min(2)]);
        let switches = [sight.world, sight.snap, sight.grid, sight.signs];
        for (switch, on) in switches.into_iter().zip(self.switches) {
            switch.set(on);
        }
        let (shows, numbers) = self.shows;
        if let Some((shows, ..)) = crate::view::SHOWS.get(usize::from(shows)) {
            sight.shows.set(*shows);
        }
        sight.numbers.set(numbers);
    }

    /// Has the next editor started with this.
    pub fn hand_over(&self, program: &Path) -> Result<(), String> {
        let folder = crate::files::folder().ok_or("there is no folder for the state")?;
        std::fs::create_dir_all(&folder).map_err(|e| e.to_string())?;
        let file = folder.join(format!("state-{}.json", std::process::id()));
        let text = serde_json::to_vec(self).map_err(|e| e.to_string())?;
        std::fs::write(&file, text).map_err(|e| e.to_string())?;
        let (program, state) = (program.display(), file.display());
        let what = format!("next\t{program}\t{state}");
        if what.contains('\n') {
            return Err("a path has a line break in it".into());
        }
        say(&what);
        Ok(())
    }
    /// What the editor before this one has left.
    pub fn take() -> Option<Self> {
        let file = PathBuf::from(std::env::var_os(STATE)?);
        let text = std::fs::read(&file).ok();
        let _ = std::fs::remove_file(&file);
        let state: Self = serde_json::from_slice(&text?).ok()?;
        // Everything in it is checked, as in any scene.
        let is_sound = |scene: &SceneFile| SceneFile::from_text(&scene.to_text()).is_ok();
        let sound = is_sound(&state.scene)
            && state.saved.iter().all(is_sound)
            && state.past.iter().chain(&state.future).all(is_sound);
        sound.then_some(state)
    }
}
