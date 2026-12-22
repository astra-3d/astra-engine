//! Changing systems while the application runs, in development.
//!
//! `dx`, the tool of Dioxus, watches the sources, compiles what changed and sends it here.
//! Bevy's systems look up their newest code when `HotPatchChanges` changes.

use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::{Arc, Once};

use ae_core::log;
use ae_ecs::HotPatchChanges;
use ae_ecs::prelude::*;
use dioxus_devtools::subsecond;

/// Patches that this process has received. Shared, because code belongs to the process and
/// not to one application.
static PATCHES: AtomicU64 = AtomicU64::new(0);

/// Connects to `dx`. Does nothing if the process was not started by it.
pub(crate) fn connect() {
    static ONCE: Once = Once::new();
    ONCE.call_once(|| {
        subsecond::register_handler(Arc::new(|| {
            PATCHES.fetch_add(1, Ordering::Release);
        }));
        dioxus_devtools::connect_subsecond();
    });
}

/// Lets the systems of a world know about patches since the last call.
pub(crate) fn update(world: &mut World, seen: &mut u64) {
    let patches = PATCHES.load(Ordering::Acquire);
    if *seen != patches {
        *seen = patches;
        world.insert_resource(HotPatchChanges);
        log::info!(patches, "running new code");
    }
}
