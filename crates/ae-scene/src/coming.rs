//! Scenes that are read while the game goes on, so that nobody waits when they are shown.

use std::collections::{HashMap, HashSet};
use std::fmt;
use std::panic::{AssertUnwindSafe, catch_unwind};
use std::path::Path;
use std::sync::{Arc, Mutex, OnceLock, PoisonError};
use std::time::{Duration, Instant};

use ae_core::log;
use ae_ecs::prelude::*;
use ae_ecs::tasks::{AsyncComputeTaskPool, TaskPool, TaskPoolBuilder};

use crate::{PartKinds, Patterns, SceneFile, Shown};

/// How long the world works on what was read, in each tick and frame. One thing is always done.
const BUDGET: Duration = Duration::from_millis(3);

/// Threads for what takes long. Not those of the ticks, which must not wait for it.
pub fn helpers() -> &'static TaskPool {
    AsyncComputeTaskPool::get_or_init(|| {
        let cores = std::thread::available_parallelism().map_or(2, usize::from);
        TaskPoolBuilder::new()
            .num_threads((cores / 2).max(1))
            .thread_name("ae-work".into())
            .build()
    })
}

/// Puts into the world what was read.
pub type Arrive = Box<dyn FnOnce(&mut World) + Send>;

/// Something that a part needs and that takes long, such as the file of a model, for
/// [`PartKind::read_ahead`](crate::PartKind::read_ahead).
pub struct Ahead {
    /// What it is. The same one is read once, however many parts need it.
    pub key: String,
    /// Reads it, in another thread.
    pub read: Box<dyn FnOnce() -> Arrive + Send>,
}

impl fmt::Debug for Ahead {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_tuple("Ahead").field(&self.key).finish()
    }
}

/// What another thread gives when it is done.
struct Later<T>(Arc<OnceLock<Mutex<Option<T>>>>);

impl<T: Send + 'static> Later<T> {
    /// Nothing comes out if it panics.
    fn new(work: impl FnOnce() -> T + Send + 'static) -> Self {
        let done = Arc::new(OnceLock::new());
        let into = Arc::clone(&done);
        let job = async move {
            let result = catch_unwind(AssertUnwindSafe(work)).ok();
            _ = into.set(Mutex::new(result));
        };
        helpers().spawn(job).detach();
        Self(done)
    }

    fn is_done(&self) -> bool {
        self.0.get().is_some()
    }

    fn take(&self) -> Option<T> {
        let mut result = self.0.get()?.lock().unwrap_or_else(PoisonError::into_inner);
        result.take()
    }
}

struct Read {
    source: SceneFile,
    full: SceneFile,
    patterns: Patterns,
}

enum Stage {
    File(Later<Result<Read, String>>),
    Parts {
        file: Arc<SceneFile>,
        all: usize,
        left: Vec<Later<Arrive>>,
    },
    Failed,
}

/// The scenes that are read ahead. [`load`] begins it.
#[derive(Resource, Default)]
pub(crate) struct Coming(HashMap<String, Stage>);

/// Begins to read a scene of the project, with the models and whatever else its parts need, while
/// everything goes on. [`loaded`] says how far it is, and [`take_loaded`] gives it. It needs a
/// [`SceneFileGem`](crate::SceneFileGem).
pub fn load(world: &mut World, path: &str) {
    let folder = world.get_resource_or_init::<Shown>().folder.clone();
    let patterns = world.get_resource_or_init::<Patterns>().clone();
    let mut coming = world.get_resource_or_init::<Coming>();
    if !matches!(coming.0.get(path), None | Some(Stage::Failed)) {
        return;
    }
    let file = folder.join(path);
    let read = move || {
        let source = SceneFile::read(file).map_err(|e| e.to_string())?;
        let mut patterns = patterns;
        let full = patterns.fill(&source, &folder).file;
        Ok(Read {
            source,
            full,
            patterns,
        })
    };
    let stage = Stage::File(Later::new(read));
    coming.0.insert(path.into(), stage);
}

/// How much of a scene was [read ahead](load), from 0 to 1. Nothing if nobody has asked for it,
/// or if it cannot be read, which the console explains.
pub fn loaded(world: &World, path: &str) -> Option<f32> {
    match world.get_resource::<Coming>()?.0.get(path)? {
        Stage::File(_) => Some(0.0),
        // The file itself counts as one.
        Stage::Parts { all, left, .. } => Some((all + 1 - left.len()) as f32 / (all + 1) as f32),
        Stage::Failed => None,
    }
}

/// A scene that was [read ahead](load), if all of it is there. It is forgotten here.
pub fn take_loaded(world: &mut World, path: &str) -> Option<Arc<SceneFile>> {
    if loaded(world, path)? < 1.0 {
        return None;
    }
    match world.get_resource_mut::<Coming>()?.0.remove(path)? {
        Stage::Parts { file, .. } => Some(file),
        _ => None,
    }
}

/// Whether [`go_on`] has something to do.
pub(crate) fn is_coming(coming: Option<Res<Coming>>) -> bool {
    let is_open = |stage: &Stage| match stage {
        Stage::File(_) => true,
        Stage::Parts { left, .. } => !left.is_empty(),
        Stage::Failed => false,
    };
    coming.is_some_and(|c| c.0.values().any(is_open))
}

/// Takes what other threads have read into the world.
pub(crate) fn go_on(world: &mut World) {
    let start = Instant::now();
    let Some(mut coming) = world.get_resource_mut::<Coming>() else {
        return;
    };
    let mut stages = std::mem::take(&mut coming.0);
    for (path, stage) in &mut stages {
        if let Stage::File(later) = stage {
            if !later.is_done() {
                continue;
            }
            *stage = match later.take() {
                Some(Ok(read)) => begin(world, read),
                Some(Err(error)) => {
                    log::error!(scene = path, "{error}");
                    Stage::Failed
                }
                None => Stage::Failed,
            };
        }
        let Stage::Parts { left, .. } = stage else {
            continue;
        };
        while start.elapsed() < BUDGET {
            let Some(at) = left.iter().position(Later::is_done) else {
                break;
            };
            // Without it, the part is built as if nothing was read.
            if let Some(arrive) = left.swap_remove(at).take() {
                arrive(world);
            }
        }
    }
    // Something that has arrived can have asked for more.
    let mut coming = world.get_resource_or_init::<Coming>();
    stages.extend(std::mem::take(&mut coming.0));
    coming.0 = stages;
}

fn begin(world: &mut World, read: Read) -> Stage {
    world
        .get_resource_or_init::<Patterns>()
        .learn(read.patterns);
    let folder = world.get_resource_or_init::<Shown>().folder.clone();
    let kinds = world.get_resource::<PartKinds>().cloned();
    let kinds = kinds.unwrap_or_default();
    let left = ahead(world, &kinds, &read.full, &folder);
    Stage::Parts {
        file: Arc::new(read.source),
        all: left.len(),
        left,
    }
}

fn ahead(world: &World, kinds: &PartKinds, file: &SceneFile, folder: &Path) -> Vec<Later<Arrive>> {
    let mut known = HashSet::new();
    let mut all = Vec::new();
    // Also of those that are turned off, as they are often there to be copied.
    let parts = file.objects().iter().flat_map(|o| &o.parts);
    for part in parts.filter(|p| !p.off) {
        let need = kinds.get(&part.kind);
        let Some(need) = need.and_then(|k| k.needs(world, part, folder)) else {
            continue;
        };
        if known.insert(need.key) {
            all.push(Later::new(need.read));
        }
    }
    all
}
