//! Threads that read models and find out where plants stand.

use std::path::PathBuf;
use std::sync::mpsc::{Receiver, SyncSender, sync_channel};
use std::sync::{Arc, Condvar, Mutex, MutexGuard, PoisonError};

use ae_gem_terrain::Land;
use ae_gem_vegetation::{CellId, Garden, Grower, Placed, PlantKind};
use astra_engine_client::render::{Detail, Model, ModelError};

const THREADS: usize = 2;
/// What waits for the next frame. When there is more, the threads pause.
const WAITING: usize = 32;

/// A cell of one kind.
pub type Key = (u8, CellId);

pub enum Order {
    Cell {
        key: Key,
        kind: Arc<PlantKind>,
        /// Which change it shows.
        stamp: u64,
    },
    Model {
        name: String,
        folder: PathBuf,
    },
}

pub enum Done {
    Cell {
        key: Key,
        stamp: u64,
        plants: std::io::Result<Vec<Placed>>,
    },
    Model {
        name: String,
        model: Box<Result<Model, ModelError>>,
    },
}

#[derive(Default)]
struct State {
    /// The next one is last.
    queue: Vec<Order>,
    is_closed: bool,
}

#[derive(Default)]
struct Orders {
    state: Mutex<State>,
    change: Condvar,
}

impl Orders {
    fn lock(&self) -> MutexGuard<'_, State> {
        self.state.lock().unwrap_or_else(PoisonError::into_inner)
    }

    fn next(&self) -> Option<Order> {
        let mut state = self.lock();
        loop {
            if state.is_closed {
                return None;
            }
            if let Some(order) = state.queue.pop() {
                return Some(order);
            }
            let waited = self.change.wait(state);
            state = waited.unwrap_or_else(PoisonError::into_inner);
        }
    }
}

pub struct Workers {
    orders: Arc<Orders>,
    done: Mutex<Receiver<Done>>,
}

fn read(name: &str, folder: &std::path::Path) -> Result<Model, ModelError> {
    let kept = name.replace(['/', '\\', ':'], "__") + ".mesh";
    let model = Model::read(folder.join(name))?;
    let model = model.kept_in(folder.join(".astra/meshes").join(kept));
    Ok(model.with_detail(Detail::Auto).ready())
}

impl Workers {
    pub fn new(garden: &Garden, land: Option<&Land>) -> Self {
        let orders = Arc::new(Orders::default());
        let (sender, done) = sync_channel(WAITING);
        for i in 0..THREADS {
            let orders = Arc::clone(&orders);
            let sender: SyncSender<Done> = sender.clone();
            let mut grower = Grower::new(garden.clone(), land.cloned());
            std::thread::Builder::new()
                .name(format!("plants {i}"))
                .spawn(move || {
                    while let Some(order) = orders.next() {
                        let done = match order {
                            Order::Cell { key, kind, stamp } => Done::Cell {
                                key,
                                stamp,
                                plants: grower.cell(&kind, key.1),
                            },
                            Order::Model { name, folder } => Done::Model {
                                model: Box::new(read(&name, &folder)),
                                name,
                            },
                        };
                        if sender.send(done).is_err() {
                            break;
                        }
                    }
                })
                .expect("the system can start a thread");
        }
        Self {
            orders,
            done: Mutex::new(done),
        }
    }

    /// Adds orders. The last one is done first.
    pub fn order(&self, new: Vec<Order>) {
        if !new.is_empty() {
            self.orders.lock().queue.extend(new);
            self.orders.change.notify_all();
        }
    }

    /// Takes back all orders for cells that nobody has begun.
    pub fn forget_cells(&self) -> Vec<Key> {
        let mut state = self.orders.lock();
        let mut keys = Vec::new();
        state.queue.retain(|order| match order {
            Order::Cell { key, .. } => {
                keys.push(*key);
                false
            }
            Order::Model { .. } => true,
        });
        keys
    }

    /// Something that is done. It does not wait.
    pub fn receive(&mut self) -> Option<Done> {
        let done = self.done.get_mut().unwrap_or_else(PoisonError::into_inner);
        done.try_recv().ok()
    }
}

impl Drop for Workers {
    fn drop(&mut self) {
        self.orders.lock().is_closed = true;
        self.orders.change.notify_all();
    }
}
