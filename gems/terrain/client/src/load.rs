//! Threads that read pages.

use std::collections::HashSet;
use std::io::Result;
use std::sync::mpsc::{Receiver, SyncSender, sync_channel};
use std::sync::{Arc, Condvar, Mutex, MutexGuard};

use ae_gem_terrain::{Land, Page, PageId};

/// Reading waits for the disk most of the time, so more threads would not need more cores.
const THREADS: usize = 2;

/// Pages that wait for the next frame. When there are more, the threads pause.
const WAITING: usize = 16;

pub struct Loader {
    orders: Arc<Orders>,
    pages: Mutex<Receiver<(PageId, Result<Page>)>>,
}

#[derive(Default)]
struct Orders {
    state: Mutex<State>,
    change: Condvar,
}

#[derive(Default)]
struct State {
    /// The next one is last.
    queue: Vec<PageId>,
    /// Given to a thread, and not yet received.
    busy: HashSet<PageId>,
    is_closed: bool,
}

impl Orders {
    fn lock(&self) -> MutexGuard<'_, State> {
        self.state.lock().expect("no panic while held")
    }

    fn next(&self) -> Option<PageId> {
        let mut state = self.lock();
        loop {
            if state.is_closed {
                return None;
            }
            if let Some(id) = state.queue.pop() {
                state.busy.insert(id);
                return Some(id);
            }
            state = self.change.wait(state).expect("no panic while held");
        }
    }
}

impl Loader {
    pub fn new(land: &Land) -> Self {
        let orders = Arc::new(Orders::default());
        let (sender, pages) = sync_channel(WAITING);
        for i in 0..THREADS {
            let (orders, land) = (orders.clone(), land.clone());
            let sender: SyncSender<_> = sender.clone();
            std::thread::Builder::new()
                .name(format!("terrain {i}"))
                .spawn(move || {
                    while let Some(id) = orders.next() {
                        if sender.send((id, land.read(id))).is_err() {
                            break;
                        }
                    }
                })
                .expect("the system can start a thread");
        }
        Self {
            orders,
            pages: Mutex::new(pages),
        }
    }

    /// Replaces the pages to read, the next one last. Returns how many there are, with those
    /// being read.
    pub fn order(&self, pages: impl Iterator<Item = PageId>) -> usize {
        let mut state = self.orders.lock();
        let State { queue, busy, .. } = &mut *state;
        queue.clear();
        queue.extend(pages.filter(|id| !busy.contains(id)));
        let count = queue.len() + busy.len();
        if !queue.is_empty() {
            self.orders.change.notify_all();
        }
        count
    }

    /// A page that has been read. Does not wait for one.
    pub fn receive(&mut self) -> Option<(PageId, Result<Page>)> {
        let pages = self.pages.get_mut().expect("no panic while held");
        let (id, page) = pages.try_recv().ok()?;
        self.orders.lock().busy.remove(&id);
        Some((id, page))
    }
}

impl Drop for Loader {
    fn drop(&mut self) {
        self.orders.lock().is_closed = true;
        self.orders.change.notify_all();
    }
}
