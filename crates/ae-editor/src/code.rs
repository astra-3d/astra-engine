//! Scripts on the disk: the list of them that the game is built with, new ones, and opening
//! them where people write code.

use std::collections::BTreeSet;
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};

/// Where scripts are in a project.
pub const FOLDER: &str = "scripts";
const LIST: &str = "mod.rs";
/// Scripts that are listed. More would not be written by people.
const MOST: usize = 5000;
const DEEPEST: usize = 8;

/// A new script.
#[derive(Clone, Debug, PartialEq)]
pub struct New {
    /// The name of the type, which scenes remember.
    pub name: String,
    pub file: PathBuf,
}

/// A name as people write it, as the name of a type: `door opener` is `DoorOpener`.
pub fn type_name(text: &str) -> Option<String> {
    let mut name = String::new();
    let mut is_new = true;
    for c in text.trim().chars() {
        if c.is_ascii_alphanumeric() {
            let c = if is_new { c.to_ascii_uppercase() } else { c };
            name.push(c);
            is_new = false;
        } else if matches!(c, ' ' | '_' | '-') {
            is_new = true;
        } else {
            return None;
        }
    }
    // What the prelude has would be in its way.
    let taken = [
        "App",
        "Camera",
        "Entity",
        "Gem",
        "Gpu",
        "Hue",
        "Input",
        "Me",
        "Mesh",
        "Model",
        "Option",
        "Quat",
        "Query",
        "Scene",
        "Script",
        "Self",
        "String",
        "Sun",
        "Transform",
        "Vec2",
        "Vec3",
        "World",
    ];
    let is_name = name.starts_with(|c: char| c.is_ascii_alphabetic());
    (is_name && !taken.contains(&name.as_str()) && name.len() <= 60).then_some(name)
}

/// `DoorOpener` as `door_opener`.
fn file_name(name: &str) -> String {
    let mut file = String::new();
    let mut before = '_';
    for c in name.chars() {
        if c.is_ascii_uppercase() && (before.is_ascii_lowercase() || before.is_ascii_digit()) {
            file.push('_');
        }
        file.push(c.to_ascii_lowercase());
        before = c;
    }
    file
}

/// Writes a new script that does nothing yet.
pub fn create(project: &Path, name: &str) -> Result<New, String> {
    let name = type_name(name).ok_or(
        "A script needs a name of its own, of the letters A to Z and digits, that begins with a letter.",
    )?;
    let folder = project.join(FOLDER);
    std::fs::create_dir_all(&folder).map_err(|e| e.to_string())?;
    let file = folder.join(format!("{}.rs", file_name(&name)));
    let is_taken = scripts(project).iter().any(|s| s.types.contains(&name));
    if is_taken || file_name(&name) == "mod" {
        return Err(format!("There is already a script {name}."));
    }
    let text = TEMPLATE.replace("NAME", &name);
    // Never over something that is there.
    let written = std::fs::File::create_new(&file)
        .and_then(|mut f| std::io::Write::write_all(&mut f, text.as_bytes()));
    written.map_err(|e| format!("The script was not written: {e}"))?;
    Ok(New { name, file })
}

const TEMPLATE: &str = r#"use astra_engine_client::prelude::*;

script! {
    /// What it does, as the editor shows it.
    pub struct NAME {
        /// How fast it is.
        #[range(0.0..=100.0)]
        #[unit("m/s")]
        speed: f32 = 1.0,
    }
}

impl Script for NAME {
    /// Once, before everything else.
    fn start(&mut self, me: &mut Me) {
        log::info!("{} is there", me.name());
    }

    /// Every frame.
    fn update(&mut self, _me: &mut Me) {}

    /// Every tick, for movement and rules.
    fn fixed_update(&mut self, _me: &mut Me) {}
}
"#;

#[derive(Debug, PartialEq)]
struct Script {
    /// Relative to the folder of scripts, with `/`.
    path: String,
    types: Vec<String>,
}

/// Every file of scripts, sorted.
fn scripts(project: &Path) -> Vec<Script> {
    let mut found = vec![];
    let mut waiting = vec![(project.join(FOLDER), String::new(), 0)];
    while let Some((folder, path, depth)) = waiting.pop() {
        for entry in std::fs::read_dir(folder).into_iter().flatten().flatten() {
            let name = entry.file_name().to_string_lossy().into_owned();
            let Ok(kind) = entry.file_type() else {
                continue;
            };
            let path = if path.is_empty() {
                name.clone()
            } else {
                format!("{path}/{name}")
            };
            // The path is written into code.
            let is_plain = !path.contains(['"', '\\']) && !path.contains(char::is_control);
            if name.starts_with('.') || !is_plain || found.len() >= MOST {
                continue;
            }
            if kind.is_dir() && depth < DEEPEST {
                waiting.push((entry.path(), path, depth + 1));
            } else if kind.is_file() && name.ends_with(".rs") && path != LIST {
                let text = std::fs::read_to_string(entry.path()).unwrap_or_default();
                let types = types(&text);
                found.push(Script { path, types });
            }
        }
    }
    found.sort_by(|a, b| a.path.cmp(&b.path));
    found
}

/// The types that a file declares with `script!`.
fn types(text: &str) -> Vec<String> {
    let lines = text.lines().map(|l| l.split("//").next().unwrap_or(l));
    let text = lines.collect::<Vec<_>>().join("\n");
    let parts = text.split("script!").skip(1);
    let name = |part: &str| {
        let (_, after) = part.split_once("struct ")?;
        let name = after.trim_start();
        let end = name.find(|c: char| !c.is_alphanumeric() && c != '_');
        let name = &name[..end.unwrap_or(name.len())];
        (!name.is_empty()).then(|| name.to_owned())
    };
    parts.filter_map(name).collect()
}

/// A path as the name of a module.
fn module(path: &str, taken: &mut BTreeSet<String>) -> String {
    let stem = path.trim_end_matches(".rs");
    let mut name: String = stem
        .chars()
        .map(|c| if c.is_ascii_alphanumeric() { c } else { '_' })
        .collect();
    name.make_ascii_lowercase();
    let words = [
        "abstract", "as", "async", "await", "become", "box", "break", "const", "continue", "crate",
        "do", "dyn", "else", "enum", "extern", "false", "final", "fn", "for", "gen", "if", "impl",
        "in", "let", "loop", "macro", "match", "mod", "move", "mut", "override", "priv", "pub",
        "ref", "return", "self", "static", "struct", "super", "trait", "true", "try", "type",
        "typeof", "unsafe", "unsized", "use", "virtual", "where", "while", "yield", "add", "_",
    ];
    if words.contains(&name.as_str()) {
        name.push('_');
    }
    if name.starts_with(|c: char| c.is_ascii_digit()) {
        name.insert(0, 'n');
    }
    while !taken.insert(name.clone()) {
        name.push('_');
    }
    name
}

/// The file that brings all scripts into the game.
fn list(scripts: &[Script]) -> String {
    let mut text = String::from(
        "//! Every script in this folder. The editor writes this file, so do not change it.\n\n\
         use astra_engine_client::prelude::*;\n\n",
    );
    let mut taken = BTreeSet::new();
    let mut adds = vec![];
    for script in scripts {
        let module = module(&script.path, &mut taken);
        text += &format!("#[path = \"{}\"]\npub mod {module};\n", script.path);
        adds.extend(script.types.iter().map(|t| format!("{module}::{t}")));
    }
    if !scripts.is_empty() {
        text.push('\n');
    }
    text += "/// Adds all of them to the game.\n";
    if adds.is_empty() {
        return text + "pub fn add(_app: &mut App) {}\n";
    }
    text += "pub fn add(app: &mut App) {\n";
    for add in adds {
        text += &format!("    app.add_script::<{add}>();\n");
    }
    text + "}\n"
}

/// Brings the list of scripts up to date, if the project has a folder for them. Says whether
/// it was another one.
pub fn sync(project: &Path) -> Result<bool, String> {
    let folder = project.join(FOLDER);
    if !folder.is_dir() {
        return Ok(false);
    }
    let (file, text) = (folder.join(LIST), list(&scripts(project)));
    if std::fs::read_to_string(&file).is_ok_and(|now| now == text) {
        return Ok(false);
    }
    let written = std::fs::write(&file, text);
    written.map_err(|e| format!("The list of scripts was not written: {e}"))?;
    Ok(true)
}

/// Finds a file that the compiler names. It names them from the folder of the workspace.
pub fn find(from: &Path, name: &str) -> Option<PathBuf> {
    let name = Path::new(name);
    if name.is_absolute() {
        return name.is_file().then(|| name.into());
    }
    let mut above = from.ancestors().map(|folder| folder.join(name));
    above.find(|file| file.is_file())
}

/// A program that people write code with.
#[derive(Clone, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub struct Program {
    pub name: String,
    pub path: PathBuf,
}
impl Program {
    pub fn at(path: PathBuf) -> Self {
        let stem = path.file_stem().unwrap_or_default().to_string_lossy();
        let known = KNOWN
            .iter()
            .find(|(file, _)| stem.eq_ignore_ascii_case(file));
        let name = known.map_or(stem.into_owned(), |(_, name)| (*name).to_owned());
        Self { name, path }
    }
}
/// Programs by the names of their files, the likely ones first.
const KNOWN: [(&str, &str); 11] = [
    ("code", "Visual Studio Code"),
    ("cursor", "Cursor"),
    ("windsurf", "Windsurf"),
    ("codium", "VSCodium"),
    ("rscode", "RSCode"),
    ("zed", "Zed"),
    ("zeditor", "Zed"),
    ("rustrover", "RustRover"),
    ("clion", "CLion"),
    ("subl", "Sublime Text"),
    ("sublime_text", "Sublime Text"),
];
/// Programs for the Mac that are not relatives of Visual Studio Code, which tell by
/// themselves.
const APPS: [&str; 7] = [
    "Zed",
    "RustRover",
    "CLion",
    "Sublime Text",
    "Nova",
    "Xcode",
    "TextMate",
];

/// Every program for code on this computer that is known.
pub fn programs() -> Vec<Program> {
    let mut found = vec![];
    if cfg!(target_os = "macos") {
        let home = std::env::var_os("HOME").map(|home| Path::new(&home).join("Applications"));
        for folder in [Some(PathBuf::from("/Applications")), home]
            .into_iter()
            .flatten()
        {
            for entry in std::fs::read_dir(folder).into_iter().flatten().flatten() {
                let program = Program::at(entry.path());
                let is_app = entry.path().extension().is_some_and(|e| e == "app");
                let is_known =
                    || APPS.contains(&&*program.name) || starter(&program.path).is_some();
                if is_app && is_known() {
                    found.push(program);
                }
            }
        }
        found.sort();
    } else {
        found.extend(
            KNOWN
                .iter()
                .filter_map(|(file, _)| Some(Program::at(on_path(file)?))),
        );
        found.dedup_by(|a, b| a.name == b.name);
    }
    found
}
/// The command line of a program for the Mac that is made from Visual Studio Code.
fn starter(app: &Path) -> Option<PathBuf> {
    let inside = app.join("Contents/Resources/app");
    if !inside.join("product.json").is_file() {
        return None;
    }
    let mut files: Vec<_> = std::fs::read_dir(inside.join("bin"))
        .ok()?
        .flatten()
        .collect();
    files.retain(|f| !f.file_name().to_string_lossy().contains("tunnel"));
    files.sort_by_key(std::fs::DirEntry::file_name);
    files.into_iter().map(|f| f.path()).find(|f| f.is_file())
}

/// What has to be run for a program to show a line of a file.
fn call(program: &Path, file: &Path, line: u32) -> (PathBuf, Vec<String>) {
    let name = file.display().to_string();
    let at = format!("{name}:{line}");
    let goto = || vec!["--goto".into(), at.clone()];
    let jetbrains = || vec!["--line".into(), line.to_string(), name.clone()];
    let stem = program.file_stem().unwrap_or_default();
    let stem = stem.to_string_lossy().to_lowercase();
    if program.extension().is_some_and(|e| e == "app") {
        if let Some(starter) = starter(program) {
            return (starter, goto());
        }
        let inside = program.join("Contents");
        let (tool, args) = match &*stem {
            "zed" => (inside.join("MacOS/cli"), vec![at.clone()]),
            "sublime text" => (inside.join("SharedSupport/bin/subl"), vec![at.clone()]),
            "rustrover" | "clion" => (inside.join("MacOS").join(&stem), jetbrains()),
            "xcode" => {
                let args = vec!["--line".into(), line.to_string(), name.clone()];
                ("/usr/bin/xed".into(), args)
            }
            _ => (PathBuf::new(), vec![]),
        };
        if tool.is_file() {
            return (tool, args);
        }
        let app = program.display().to_string();
        return ("/usr/bin/open".into(), vec!["-a".into(), app, name]);
    }
    let args = match &*stem {
        "code" | "cursor" | "windsurf" | "codium" | "vscodium" | "rscode" => goto(),
        "zed" | "zeditor" | "subl" | "sublime_text" => vec![at],
        "rustrover" | "rustrover64" | "clion" | "clion64" => jetbrains(),
        _ => vec![name],
    };
    (program.into(), args)
}

/// Opens a file at a line in a program, or in what the system has for text. Says which.
pub fn open(program: Option<&Program>, file: &Path, line: u32) -> Result<String, String> {
    let name = file.display().to_string();
    let (tool, args) = match program {
        Some(program) if program.path.exists() => call(&program.path, file, line),
        Some(program) => return Err(format!("{} is not there any more.", program.name)),
        // Never what the system would do with the ending, which could be to run it.
        None if cfg!(target_os = "macos") => ("/usr/bin/open".into(), vec!["-t".into(), name]),
        None if cfg!(target_os = "windows") => {
            let notepad = on_path("notepad").ok_or("There is no program for code.")?;
            (notepad, vec![name])
        }
        None => {
            let open = on_path("xdg-open").ok_or("There is no program for code.")?;
            (open, vec![name])
        }
    };
    let mut command = Command::new(tool);
    command
        .args(args)
        .stdin(Stdio::null())
        .stdout(Stdio::null());
    // Meant for the editor of the engine and not for what it starts.
    command
        .env_remove("ASTRA_EDITOR_RELAY")
        .env_remove("ASTRA_EDITOR_STATE");
    let mut child = command
        .stderr(Stdio::null())
        .spawn()
        .map_err(|e| format!("The script cannot be opened: {e}"))?;
    // Waited for elsewhere, so that nothing is left behind and the window goes on.
    std::thread::spawn(move || child.wait());
    Ok(program.map_or("the text editor", |p| &p.name).to_owned())
}

fn on_path(name: &str) -> Option<PathBuf> {
    let endings: &[&str] = if cfg!(target_os = "windows") {
        &["exe"]
    } else {
        &[""]
    };
    let folders = std::env::var_os("PATH")?;
    std::env::split_paths(&folders)
        .filter(|folder| folder.is_absolute())
        .flat_map(|folder| {
            let file = folder.join(name);
            endings.iter().map(move |e| match *e {
                "" => file.clone(),
                e => file.with_extension(e),
            })
        })
        .find(|file| file.is_file())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn names_become_types_and_files() {
        let good = [
            ("door opener", "DoorOpener", "door_opener"),
            ("Spin", "Spin", "spin"),
            ("enemy-2 brain", "Enemy2Brain", "enemy2_brain"),
        ];
        for (text, name, file) in good {
            assert_eq!(type_name(text).as_deref(), Some(name));
            assert_eq!(file_name(name), file);
        }
        for bad in ["", "2d", "../x", "a.b", "Script", "vec3", "ö"] {
            assert_eq!(type_name(bad), None, "{bad}");
        }
    }

    #[test]
    fn programs_are_started_at_the_line() {
        let folder = tempfile::tempdir().unwrap();
        let app = folder.path().join("Mine.app");
        let file = Path::new("/a b/x.rs");
        let (tool, args) = call(&app, file, 7);
        assert!(tool.ends_with("open") && args.last().unwrap() == "/a b/x.rs");
        // Every relative of Visual Studio Code is known by how it is made.
        let inside = app.join("Contents/Resources/app");
        std::fs::create_dir_all(inside.join("bin")).unwrap();
        std::fs::write(inside.join("product.json"), "{}").unwrap();
        for name in ["code-tunnel", "mine"] {
            std::fs::write(inside.join("bin").join(name), "").unwrap();
        }
        let (tool, args) = call(&app, file, 7);
        assert!(tool.ends_with("bin/mine") && args == ["--goto", "/a b/x.rs:7"]);
        let (_, args) = call(Path::new("/usr/bin/zed"), file, 7);
        assert_eq!(args, ["/a b/x.rs:7"]);
        let (_, args) = call(Path::new("/usr/bin/other"), file, 7);
        assert_eq!(args, ["/a b/x.rs"]);
        assert_eq!(Program::at("/usr/bin/codium".into()).name, "VSCodium");
    }

    #[test]
    fn the_list_follows_the_folder() {
        let project = tempfile::tempdir().unwrap();
        let folder = project.path().join(FOLDER);
        assert_eq!(sync(project.path()), Ok(false));
        assert!(!folder.exists());
        let new = create(project.path(), "door opener").unwrap();
        assert!(new.name == "DoorOpener" && new.file.ends_with("scripts/door_opener.rs"));
        assert!(create(project.path(), "Door Opener").is_err());
        std::fs::create_dir(folder.join("foes")).unwrap();
        let two = "// script! { struct Not {} }\nscript! {\n pub struct A {}\n}\n\
                   script! { /// struct x\n pub struct B{ } }";
        std::fs::write(folder.join("foes/move.rs"), two).unwrap();
        std::fs::write(folder.join("move.rs"), "pub fn help() {}").unwrap();
        assert_eq!(sync(project.path()), Ok(true));
        assert_eq!(sync(project.path()), Ok(false));
        let text = std::fs::read_to_string(folder.join(LIST)).unwrap();
        for line in [
            "#[path = \"foes/move.rs\"]\npub mod foes_move;",
            "#[path = \"move.rs\"]\npub mod move_;",
            "app.add_script::<door_opener::DoorOpener>();",
            "app.add_script::<foes_move::A>();\n    app.add_script::<foes_move::B>();",
        ] {
            assert!(text.contains(line), "{line}\n{text}");
        }
        assert!(!text.contains("Not"));
        let found = find(&folder.join("foes"), "scripts/move.rs");
        assert_eq!(found, Some(folder.join("move.rs")));
    }
}
