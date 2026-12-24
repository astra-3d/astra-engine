//! What was changed about land, on top of its files.

use std::collections::{BTreeMap, HashMap, HashSet};
use std::fs::File;
use std::io::{ErrorKind, Result, Write};
use std::sync::{Arc, PoisonError, RwLock, RwLockReadGuard, RwLockWriteGuard};

use crate::{Area, Land, Page, PageId, Scale};

/// All copies of a [`Land`] have the same ones.
#[derive(Debug, Default)]
pub(crate) struct Edits {
    pages: HashMap<PageId, Edit>,
    unsaved: HashSet<PageId>,
    version: u64,
    /// The version that was saved last.
    saved: u64,
}

#[derive(Debug)]
struct Edit {
    version: u64,
    page: Arc<Page>,
}

pub(crate) type Shared = Arc<RwLock<Edits>>;

impl Edits {
    pub fn get(&self, id: PageId) -> Option<&Arc<Page>> {
        self.pages.get(&id).map(|edit| &edit.page)
    }
}

impl Land {
    /// Makes level land that is as large as wanted, in a folder that is empty or not there yet.
    ///
    /// Only the index is written, with 8 bytes for each square kilometre. Pages get files once
    /// something in them changes.
    ///
    /// # Errors
    ///
    /// If the folder has something in it, or cannot be written.
    pub fn create(folder: impl AsRef<std::path::Path>, scale: Scale, area: Area) -> Result<Self> {
        let folder = folder.as_ref();
        crate::cook::take_folder(folder)?;
        let land = Self::new(folder.into(), scale, area.sectors());
        land.write_index()?;
        Ok(land)
    }

    pub(crate) fn edits(&self) -> RwLockReadGuard<'_, Edits> {
        self.edits.read().unwrap_or_else(PoisonError::into_inner)
    }

    fn edits_mut(&self) -> RwLockWriteGuard<'_, Edits> {
        self.edits.write().unwrap_or_else(PoisonError::into_inner)
    }

    /// Goes up with every change that is made to this land while the program runs, by any copy.
    pub fn version(&self) -> u64 {
        self.edits().version
    }

    /// The pages that have changed since a [`version`](Self::version), as they are now.
    pub fn changes_since(&self, version: u64) -> Vec<(PageId, Arc<Page>)> {
        let edits = self.edits();
        let new = edits.pages.iter().filter(|(_, e)| e.version > version);
        new.map(|(id, edit)| (*id, Arc::clone(&edit.page)))
            .collect()
    }

    /// Puts pages in place of those that are there. All of them are seen at once.
    pub(crate) fn put(&self, pages: impl IntoIterator<Item = (PageId, Arc<Page>)>) {
        let mut edits = self.edits_mut();
        edits.version += 1;
        let version = edits.version;
        for (id, page) in pages {
            edits.unsaved.insert(id);
            edits.pages.insert(id, Edit { version, page });
        }
    }

    /// Whether something has changed that is not in the files yet.
    pub fn is_unsaved(&self) -> bool {
        !self.edits().unsaved.is_empty()
    }

    /// Writes what has changed into the files. A crash in the middle leaves every file either as
    /// it was or as it should be.
    ///
    /// # Errors
    ///
    /// If a file cannot be written. What is not written stays unsaved.
    pub fn save(&self) -> Result<()> {
        let mut files: BTreeMap<_, Vec<(u64, PageId, Arc<Page>)>> = BTreeMap::new();
        let version = {
            let edits = self.edits();
            for id in &edits.unsaved {
                let (path, place) = self.place(*id);
                let page = Arc::clone(&edits.pages[id].page);
                files.entry(path).or_default().push((place, *id, page));
            }
            edits.version
        };
        for (path, pages) in files {
            let mut bytes = match std::fs::read(&path) {
                Ok(bytes) => bytes,
                Err(e) if e.kind() == ErrorKind::NotFound => self.level_file(pages[0].1),
                Err(e) => return Err(e),
            };
            for (place, _, page) in &pages {
                Self::put_into(&mut bytes, *place, page);
            }
            let new = path.with_extension("new");
            let mut file = File::create(&new)?;
            file.write_all(&bytes)?;
            file.sync_data()?;
            drop(file);
            std::fs::rename(&new, &path)?;
            let mut edits = self.edits_mut();
            for (_, id, page) in &pages {
                // It may have changed again meanwhile.
                if Arc::ptr_eq(&edits.pages[id].page, page) {
                    edits.unsaved.remove(id);
                }
            }
        }
        // What was saved the last time has been seen by everybody, and can be read again.
        let mut edits = self.edits_mut();
        let Edits {
            pages,
            unsaved,
            saved,
            ..
        } = &mut *edits;
        pages.retain(|id, edit| edit.version > *saved || unsaved.contains(id));
        *saved = version;
        Ok(())
    }
}
