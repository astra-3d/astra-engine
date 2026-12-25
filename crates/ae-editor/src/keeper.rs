//! Writes the files of a panel beside the window, which must not wait for the disk.

use std::io::Result;
use std::sync::mpsc::{Sender, channel};
use std::sync::{Arc, Mutex, MutexGuard, PoisonError};
use std::thread::JoinHandle;

/// Saves one thing after the other in a thread, so that two never write the same file. It is done
/// with all of them before it goes away.
pub struct Writer<T: Send + 'static> {
    save: fn(&T) -> Result<()>,
    orders: Option<Sender<T>>,
    thread: Option<JoinHandle<()>>,
    trouble: Arc<Mutex<Option<String>>>,
}

fn lock(trouble: &Mutex<Option<String>>) -> MutexGuard<'_, Option<String>> {
    trouble.lock().unwrap_or_else(PoisonError::into_inner)
}

impl<T: Send + 'static> Writer<T> {
    /// `save` writes what has changed in something. It is often called when nothing has.
    pub fn new(save: fn(&T) -> Result<()>) -> Self {
        let (orders, waiting) = channel::<T>();
        let trouble = Arc::new(Mutex::new(None));
        let own = Arc::clone(&trouble);
        let work = move || {
            for thing in waiting {
                if let Err(error) = save(&thing) {
                    *lock(&own) = Some(error.to_string());
                }
            }
        };
        let thread = std::thread::Builder::new()
            .name("writer".into())
            .spawn(work);
        Self {
            save,
            orders: Some(orders),
            thread: thread.ok(),
            trouble,
        }
    }

    /// Saves what has changed, soon.
    pub fn save(&self, thing: T) {
        let sent = self.orders.as_ref().map(|orders| orders.send(thing));
        if let Some(Err(unsent)) = sent
            && let Err(error) = (self.save)(&unsent.0)
        {
            // Without its thread, the window has to wait.
            *lock(&self.trouble) = Some(error.to_string());
        }
    }

    /// Why something could not be saved, once.
    pub fn trouble(&self) -> Option<String> {
        lock(&self.trouble).take()
    }
}

impl<T: Send + 'static> Drop for Writer<T> {
    fn drop(&mut self) {
        self.orders = None;
        if let Some(thread) = self.thread.take() {
            _ = thread.join();
        }
    }
}
