//! A cosmetic effect requested by the game.
//!
//! # Owns
//!
//! The identity, origin and start tick of a live effect.
//!
//! # Does not own
//!
//! Files, simulation, drawing or gameplay decisions.
//!
//! # Network
//!
//! The optional network module replicates a fixed start, seed and parameters.
//! No particles, previous frames or persistent state travel with it.

#[cfg(feature = "network")]
pub mod network;

mod controls;
use astra_engine::prelude::*;
pub use controls::{Attachment, Controls, Parameters, Space, Value};

/// Adds bounded playback to this region.
#[derive(Default, Clone, Copy, Debug)]
pub struct VfxGem;

impl Gem for VfxGem {
    fn info(&self) -> GemInfo {
        gem_info!()
    }

    fn build(&self, app: &mut App) {
        app.init_resource::<Playback>();
    }
}

/// A name in the game's asset list, never a file path.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub struct EffectId(pub u32);

/// A request for a single effect at a fixed position.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Start {
    /// Which asset to play.
    pub id: EffectId,
    /// Origin of the effect.
    pub at: Position,
    /// The tick at which the effect is at time zero.
    pub tick: u64,
}

/// What scripts hear when an effect that is attached to their object has played to its end.
/// One that is stopped early, or that never ends, does not tell. Never on a server.
///
/// ```
/// use ae_gem_vfx::EffectEnded;
/// use astra_engine::prelude::*;
///
/// script! {
///     /// Goes when its smoke is gone.
///     pub struct Smokes {}
/// }
///
/// impl Script for Smokes {
///     fn start(&mut self, me: &mut Me) {
///         me.listen(|_: &mut Self, me: &mut Me, _: &EffectEnded| me.destroy());
///     }
/// }
/// ```
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct EffectEnded {
    /// Which asset it was.
    pub id: EffectId,
    /// Which of the effects it was.
    pub handle: Handle,
}

/// Maximum number of effects in a region, including the primary slot.
pub const CAPACITY: usize = 1024;

/// A slot and its generation. Old handles cannot stop a replacement.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Handle {
    slot: u32,
    serial: u64,
}

impl Handle {
    /// An index in the region's pool.
    pub fn slot(self) -> u32 {
        self.slot
    }
    /// Identifies the occupant of this slot.
    pub fn serial(self) -> u64 {
        self.serial
    }
}

/// The game can play one primary effect and many independent effects.
#[derive(Resource, Debug)]
pub struct Playback {
    slots: Vec<Option<(Handle, Start, u8)>>,
    settings: Vec<Controls>,
    #[cfg(feature = "network")]
    remote: network::Remote,
    attached: usize,
    free: Vec<u32>,
    active: Vec<u32>,
    index: Vec<usize>,
    generation: u64,
}

impl Default for Playback {
    fn default() -> Self {
        Self {
            slots: vec![None; CAPACITY],
            attached: 0,
            #[cfg(feature = "network")]
            remote: network::Remote::default(),
            settings: vec![Controls::default(); CAPACITY],
            active: Vec::with_capacity(CAPACITY),
            index: vec![0; CAPACITY],
            free: (1..CAPACITY as u32).rev().collect(),
            generation: 0,
        }
    }
}

fn valid_position(at: Position) -> bool {
    let p = at.local;
    let half = astra_engine::world::SECTOR_SIZE * 0.5;
    p.is_finite()
        && p.y.abs() <= 1e6
        && (-half..=half).contains(&p.x)
        && (-half..=half).contains(&p.z)
}

impl Playback {
    fn put(&mut self, slot: u32, start: Start, priority: u8) -> Handle {
        self.generation = self.generation.wrapping_add(1);
        let handle = Handle {
            slot,
            serial: self.generation,
        };
        if self.slots[slot as usize].is_none() {
            self.index[slot as usize] = self.active.len();
            self.active.push(slot);
        }
        self.attached -= usize::from(self.settings[slot as usize].attachment.is_some());
        #[cfg(feature = "network")]
        {
            self.remote.seeds[slot as usize] = None;
        }
        self.settings[slot as usize] = Controls::default();
        self.slots[slot as usize] = Some((handle, start, priority));
        handle
    }

    /// Replace the primary request. Invalid coordinates leave it alone.
    pub fn play(&mut self, start: Start) -> bool {
        if !valid_position(start.at) {
            return false;
        }
        self.put(0, start, u8::MAX);
        true
    }

    /// Stop the primary request.
    pub fn stop(&mut self) {
        if let Some((handle, _, _)) = self.slots[0] {
            self.cancel(handle);
        }
    }

    /// Current primary request and its serial.
    pub fn current(&self) -> Option<(u64, Start)> {
        self.slots[0].map(|(handle, start, _)| (handle.serial, start))
    }

    /// Start another effect. Only a higher priority can displace an existing one.
    pub fn spawn(&mut self, start: Start, priority: u8) -> Option<Handle> {
        if !valid_position(start.at) {
            return None;
        }
        let slot = self.free.pop().or_else(|| {
            self.slots[1..]
                .iter()
                .flatten()
                .filter(|entry| entry.2 < priority)
                .min_by_key(|entry| (entry.2, entry.0.serial))
                .map(|entry| entry.0.slot)
        })?;
        Some(self.put(slot, start, priority))
    }

    /// Stop this effect if the handle is still current.
    pub fn cancel(&mut self, handle: Handle) -> bool {
        let entry = &mut self.slots[handle.slot as usize];
        if !entry.is_some_and(|e| e.0 == handle) {
            return false;
        }
        *entry = None;
        let settings = &mut self.settings[handle.slot as usize];
        self.attached -= usize::from(settings.attachment.take().is_some());
        let at = self.index[handle.slot as usize];
        self.active.swap_remove(at);
        if let Some(&other) = self.active.get(at) {
            self.index[other as usize] = at;
        }
        if handle.slot != 0 {
            self.free.push(handle.slot);
        }
        true
    }

    /// The server tick and random seed for a replicated start. Local effects
    /// follow the game clock and use their document seed.
    pub fn server_sample(&self, handle: Handle) -> Option<(u64, u32)> {
        #[cfg(feature = "network")]
        if self.slots[handle.slot as usize]?.0 == handle {
            return Some((self.remote.tick, self.remote.seeds[handle.slot as usize]?));
        }
        #[cfg(not(feature = "network"))]
        let _ = handle;
        None
    }

    /// Whether any emitter needs a parent pose.
    pub fn has_attachments(&self) -> bool {
        self.attached != 0
    }

    /// Whether the region has no requests, including future ones.
    pub fn is_empty(&self) -> bool {
        self.active.is_empty()
    }

    /// All current requests. A cancellation may change their order.
    pub fn requests(&self) -> impl Iterator<Item = (Handle, Start, u8)> + '_ {
        self.active
            .iter()
            .filter_map(|&slot| self.slots[slot as usize])
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn one_region_can_restart_without_affecting_another() {
        let mut a = App::new();
        let mut b = App::new();
        for app in [&mut a, &mut b] {
            app.add_gem(VfxGem).run_ticks(1).unwrap();
        }
        let mut slot = a.world_mut().resource_mut::<Playback>();
        let mut start = Start {
            id: EffectId(1),
            at: Position::new(Sector::ORIGIN, Vec3::ZERO),
            tick: 1,
        };
        assert!(slot.play(start));
        let first = slot.current();
        assert!(slot.play(start));
        assert_ne!(first, slot.current());
        let second = slot.current();
        start.at.local.y = f32::NAN;
        assert!(!slot.play(start));
        assert_eq!(second, slot.current());
        assert!(b.world().resource::<Playback>().current().is_none());
        slot.stop();
        assert!(slot.current().is_none());
    }
}

#[cfg(test)]
mod capacity_tests {
    use super::*;

    #[test]
    fn full_slots_keep_priority_and_reject_stale_handles() {
        let mut pool = Playback::default();
        let start = Start {
            id: EffectId(4),
            at: Position::new(Sector::ORIGIN, Vec3::ZERO),
            tick: 1,
        };
        let first = pool.spawn(start, 0).unwrap();
        for _ in 2..CAPACITY {
            pool.spawn(start, 1).unwrap();
        }
        assert!(pool.spawn(start, 0).is_none());
        let new = pool.spawn(start, 2).unwrap();
        assert_eq!(new.slot(), first.slot());
        assert!(!pool.cancel(first));
        assert!(pool.cancel(new));
        assert!(!pool.cancel(new));
        assert_eq!(pool.requests().count(), CAPACITY - 2);
    }
}
