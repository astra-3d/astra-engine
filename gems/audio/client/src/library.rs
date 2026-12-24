//! Sound files, read in the background.

use std::collections::HashMap;
use std::path::Path;
use std::sync::Arc;
use std::sync::mpsc::{Receiver, Sender, channel};

use astra_engine_client::prelude::*;
use kira::sound::static_sound::StaticSoundData;
use kira::sound::streaming::StreamingSoundData;

/// Files that are larger are read while they play, as music would fill the memory.
const LARGE: u64 = 1 << 20;

/// What is known of a file.
#[derive(Clone)]
pub(crate) enum Known {
    /// It is being read.
    Waits,
    /// All of it is in memory.
    Whole(Box<StaticSoundData>),
    /// It is read again each time, and lasts so many seconds.
    Long(f64),
    /// It cannot be used.
    Broken,
}

impl Known {
    /// How many seconds it lasts, once that is known.
    pub fn length(&self) -> Option<f64> {
        match self {
            Self::Whole(data) => Some(data.duration().as_secs_f64()),
            Self::Long(length) => Some(*length),
            Self::Waits | Self::Broken => None,
        }
    }
}

type Answer = (Arc<Path>, Known);

/// One thread reads files, as soon as there is one to read.
struct Reader {
    wishes: Sender<Arc<Path>>,
    // Only because resources can be shared between threads.
    answers: std::sync::Mutex<Receiver<Answer>>,
}

/// Every sound that a game has used.
#[derive(Resource, Default)]
pub(crate) struct Library {
    known: HashMap<Arc<Path>, Known>,
    reader: Option<Reader>,
    waiting: usize,
}

fn read(path: &Path) -> Known {
    let is_large = std::fs::metadata(path).is_ok_and(|m| m.len() > LARGE);
    let read = if is_large {
        StreamingSoundData::from_file(path).map(|s| Known::Long(s.duration().as_secs_f64()))
    } else {
        StaticSoundData::from_file(path).map(|data| Known::Whole(data.into()))
    };
    read.unwrap_or_else(|error| {
        log::error!(file = %path.display(), "cannot play this sound: {error}");
        Known::Broken
    })
}

impl Library {
    /// What is known of a file. The first time, somebody begins to read it.
    pub fn get(&mut self, path: &Arc<Path>) -> &Known {
        if !self.known.contains_key(path) {
            self.known.insert(Arc::clone(path), Known::Waits);
            self.waiting += 1;
            let reader = self.reader.get_or_insert_with(|| {
                let (wishes, wished) = channel::<Arc<Path>>();
                let (send, answers) = channel();
                // It ends with the library, as then nobody can wish for anything.
                std::thread::spawn(move || {
                    for path in wished {
                        let known = read(&path);
                        if send.send((path, known)).is_err() {
                            break;
                        }
                    }
                });
                Reader {
                    wishes,
                    answers: answers.into(),
                }
            });
            _ = reader.wishes.send(Arc::clone(path));
        }
        &self.known[path]
    }

    /// Takes over what has been read since the last time.
    pub fn listen(&mut self) {
        if self.waiting == 0 {
            return;
        }
        let Some(reader) = &mut self.reader else {
            return;
        };
        let answers = reader.answers.get_mut().unwrap_or_else(|e| e.into_inner());
        while let Ok((path, known)) = answers.try_recv() {
            self.known.insert(path, known);
            self.waiting -= 1;
        }
    }
}
