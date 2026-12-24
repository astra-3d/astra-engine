//! Writes land into its files beside the window, which must not wait for the disk.

use std::sync::mpsc::{Sender, channel};
use std::sync::{Arc, Mutex, PoisonError};
use std::thread::JoinHandle;

use ae_gem_terrain::Land;

/// Saves one land after the other, so that two never write the same file. It is done with all of
/// them before it goes away.
pub(crate) struct Keeper {
    orders: Option<Sender<Land>>,
    thread: Option<JoinHandle<()>>,
    trouble: Arc<Mutex<Option<String>>>,
}

impl Default for Keeper {
    fn default() -> Self {
        let (orders, waiting) = channel::<Land>();
        let trouble = Arc::new(Mutex::new(None));
        let own = Arc::clone(&trouble);
        let work = move || {
            for land in waiting {
                // Several strokes may be in it already.
                if land.is_unsaved()
                    && let Err(error) = land.save()
                {
                    let mut trouble = own.lock().unwrap_or_else(PoisonError::into_inner);
                    *trouble = Some(error.to_string());
                }
            }
        };
        let thread = std::thread::Builder::new().name("land".into()).spawn(work);
        Self {
            orders: Some(orders),
            thread: thread.ok(),
            trouble,
        }
    }
}

impl Keeper {
    /// Saves what has changed, soon.
    pub fn save(&self, land: &Land) {
        let sent = self.orders.as_ref().map(|orders| orders.send(land.clone()));
        if !matches!(sent, Some(Ok(()))) {
            // Without its thread, the window has to wait.
            if let Err(error) = land.save() {
                *self.lock() = Some(error.to_string());
            }
        }
    }

    /// Why something could not be saved, once.
    pub fn trouble(&self) -> Option<String> {
        self.lock().take()
    }

    fn lock(&self) -> std::sync::MutexGuard<'_, Option<String>> {
        self.trouble.lock().unwrap_or_else(PoisonError::into_inner)
    }
}

impl Drop for Keeper {
    fn drop(&mut self) {
        self.orders = None;
        if let Some(thread) = self.thread.take() {
            _ = thread.join();
        }
    }
}
