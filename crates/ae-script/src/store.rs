//! What a game keeps until the next time.

use std::collections::BTreeMap;
use std::path::{Path, PathBuf};
use std::thread::JoinHandle;
use std::time::{Duration, Instant};
use std::{env, fs, io};

use ae_core::log;
use ae_ecs::prelude::*;
use serde::Serialize;
use serde::de::DeserializeOwned;
use serde_json::{Map, Value, json};

use crate::Me;

/// The newest form of the file. Files of later versions of the engine are left alone.
const VERSION: u64 = 1;

/// Not more often than this, or a script that saves in each frame would keep the disk busy.
const PAUSE: Duration = Duration::from_secs(1);

/// What [`Me::save`] has kept, and the file in which it is.
///
/// It is written in the background, at most once in a second, and once more at the end. The file
/// is replaced as a whole, so a crash leaves the old one or the new one and never half of it.
#[derive(Resource)]
pub struct Saves {
    path: Option<PathBuf>,
    values: Option<BTreeMap<String, Value>>,
    is_changed: bool,
    written: Option<Instant>,
    writer: Option<JoinHandle<()>>,
}

impl Default for Saves {
    /// In the folder that the system has for data of programs, under the name of the program.
    fn default() -> Self {
        let name = env::current_exe().ok();
        let name = name.as_deref().and_then(Path::file_stem);
        let path = data_folder().and_then(|f| Some(f.join(name?).join("save.json")));
        let mut saves = Self::nowhere();
        saves.path = path;
        saves
    }
}

fn data_folder() -> Option<PathBuf> {
    let of = |name| {
        env::var_os(name)
            .filter(|v| !v.is_empty())
            .map(PathBuf::from)
    };
    if cfg!(windows) {
        of("APPDATA")
    } else if cfg!(target_os = "macos") {
        Some(of("HOME")?.join("Library/Application Support"))
    } else {
        of("XDG_DATA_HOME").or_else(|| Some(of("HOME")?.join(".local/share")))
    }
}

impl Saves {
    /// In a file of your own. Set it before the game starts.
    pub fn at(path: impl Into<PathBuf>) -> Self {
        let mut saves = Self::nowhere();
        saves.path = Some(path.into());
        saves
    }

    /// Only until the game ends. For tests.
    pub fn nowhere() -> Self {
        Self {
            path: None,
            values: None,
            is_changed: false,
            written: None,
            writer: None,
        }
    }

    /// The file, if there is one.
    pub fn path(&self) -> Option<&Path> {
        self.path.as_deref()
    }

    fn values(&mut self) -> &mut BTreeMap<String, Value> {
        self.values.get_or_insert_with(|| {
            let Some(path) = &self.path else {
                return BTreeMap::new();
            };
            match read(path) {
                Ok(values) => values,
                Err(error) => {
                    // Nothing is lost for good, as the next writing would replace it.
                    let aside = path.with_extension("broken.json");
                    let is_kept = fs::rename(path, &aside).is_ok();
                    log::error!(file = %path.display(), is_kept, "saved values are unreadable: {error}");
                    BTreeMap::new()
                }
            }
        })
    }

    pub(crate) fn put<T: Serialize + ?Sized>(&mut self, key: &str, value: &T) {
        let value = match serde_json::to_value(value) {
            Ok(value) => value,
            Err(error) => {
                log::error!(key, "this cannot be saved: {error}");
                return;
            }
        };
        if self.values().get(key) != Some(&value) {
            self.values().insert(key.into(), value);
            self.is_changed = true;
        }
    }

    pub(crate) fn of<T: DeserializeOwned>(&mut self, key: &str) -> Option<T> {
        T::deserialize(self.values().get(key)?).ok()
    }

    pub(crate) fn is_due(&self) -> bool {
        self.is_changed && self.written.is_none_or(|w| w.elapsed() >= PAUSE)
    }

    /// Begins to write what has changed.
    pub(crate) fn write(&mut self) {
        self.is_changed = false;
        self.written = Some(Instant::now());
        self.wait();
        let (Some(path), Some(values)) = (self.path.clone(), &self.values) else {
            return;
        };
        let text = text(values);
        self.writer = Some(std::thread::spawn(move || {
            if let Err(error) = replace(&path, &text) {
                log::error!(file = %path.display(), "could not save: {error}");
            }
        }));
    }

    fn wait(&mut self) {
        if let Some(writer) = self.writer.take() {
            _ = writer.join();
        }
    }
}

impl Drop for Saves {
    fn drop(&mut self) {
        if self.is_changed {
            self.write();
        }
        self.wait();
    }
}

fn text(values: &BTreeMap<String, Value>) -> String {
    let values: Map<String, Value> = values.clone().into_iter().collect();
    format!("{:#}\n", json!({ "version": VERSION, "values": values }))
}

fn read(path: &Path) -> io::Result<BTreeMap<String, Value>> {
    let text = match fs::read_to_string(path) {
        Ok(text) => text,
        Err(error) if error.kind() == io::ErrorKind::NotFound => return Ok(BTreeMap::new()),
        Err(error) => return Err(error),
    };
    let mut file: Value = serde_json::from_str(&text)?;
    if file["version"].as_u64() != Some(VERSION) {
        return Err(io::Error::other("it is of another version"));
    }
    Ok(serde_json::from_value(file["values"].take())?)
}

pub(crate) fn replace(path: &Path, text: &str) -> io::Result<()> {
    if let Some(folder) = path.parent() {
        fs::create_dir_all(folder)?;
    }
    let new = path.with_extension("new.json");
    let mut file = fs::File::create(&new)?;
    io::Write::write_all(&mut file, text.as_bytes())?;
    file.sync_all()?;
    fs::rename(new, path)
}

impl Me<'_> {
    /// Keeps a value until the next time that the game runs: numbers, texts, lists, and types of
    /// your own that have `serde::Serialize`.
    ///
    /// ```
    /// # fn example(me: &mut ae_script::Me, points: u32) {
    /// let best: u32 = me.saved("best").unwrap_or(0);
    /// if points > best {
    ///     me.save("best", &points);
    /// }
    /// # }
    /// ```
    ///
    /// The player can change the file, so do not trust it where others would suffer.
    pub fn save<T: Serialize + ?Sized>(&mut self, key: &str, value: &T) {
        self.world().resource_mut::<Saves>().put(key, value);
    }

    /// What was kept under a name. Nothing if there is none, or if it is something else than
    /// what is asked for.
    pub fn saved<T: DeserializeOwned>(&mut self, key: &str) -> Option<T> {
        self.world().resource_mut::<Saves>().of(key)
    }

    /// Forgets what was kept under a name.
    pub fn forget(&mut self, key: &str) {
        let mut saves = self.world().resource_mut::<Saves>();
        if saves.values().remove(key).is_some() {
            saves.is_changed = true;
        }
    }
}
