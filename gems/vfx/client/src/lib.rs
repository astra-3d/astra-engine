//! Plays a checked Astra VFX effect in the HDR scene.
//!
//! # Owns
//!
//! Live asset limits, the connection to the game clock and the scene pass.
//!
//! # Does not own
//!
//! The document format, particle motion, trail history or lightning generation.
//!
//! # Network
//!
//! Replicated effects use the server clock and seed. Simulation stays local.

#[cfg(feature = "network")]
pub use ae_gem_vfx::network;

mod asset;
mod budget;
mod draw;
mod follow;
mod ground;
mod history;
mod lights;
mod part;
pub use ground::VfxGround;

use ae_gem_atmosphere_client::{AirOnGpu, AirStartup};
pub use ae_gem_vfx::{
    Attachment, CAPACITY, Controls, EffectEnded, EffectId, Handle, Parameters, Playback, Space,
    Start, Value, VfxGem,
};
pub use asset::{VfxAsset, VfxAssets};
use astra_engine_client::prelude::*;
use astra_engine_client::render::{LocalLights, RenderSet, SceneStartup, Veils};
pub use budget::{VfxBudget, VfxViewport};
pub use lights::VfxLights;
pub use part::{EFFECT, Effect, EffectFiles, Effective};
use vfx_spark::{Batch, Extent, Instance, Limits};

/// Add after choosing a scene renderer. Also register VfxGem.
#[derive(Clone, Copy, Default, Debug)]
pub struct VfxViewGem;

impl Gem for VfxViewGem {
    fn info(&self) -> GemInfo {
        gem_info!()
    }

    fn requires(&self, needs: &mut Requirements) {
        needs.gem::<VfxGem>();
    }

    fn build(&self, app: &mut App) {
        part::add(app);
        app.init_resource::<VfxStats>()
            .init_resource::<VfxLights>()
            .init_resource::<VfxBudget>()
            .add_systems(
                FixedLast,
                history::record.after(astra_engine_client::world::Settle),
            )
            .add_systems(
                RenderStartup,
                (part::find, startup)
                    .chain()
                    .after(SceneStartup)
                    .after(AirStartup),
            )
            .add_systems(
                Render,
                budget::capture.pipe(prepare).in_set(RenderSet::Prepare),
            );
    }
}

/// Frame counters. The GPU never has to return a count to the CPU.
#[derive(Default, Resource, Clone, Copy, Debug)]
pub struct VfxStats {
    /// Requests outside the wake margin. They hold no pool pages.
    pub culled: u32,
    /// Instances reconstructing the live interval before drawing.
    pub warming: u32,
    /// Instances with a nonzero draw weight, before clipping individual particles.
    pub visible: u32,
    /// Instances with reduced or zero detail.
    pub reduced: u32,
    /// Number of instances in the simulation.
    pub running: u32,
    /// Candidate particles, including shorter-lived particles.
    pub points: u32,
    /// Pieces of lightning.
    pub pieces: u32,
    /// Requests dropped this frame.
    pub dropped: u32,
    /// Draw ranges after filtering. Each range holds up to 64 pieces.
    pub groups: u32,
    /// Number of compute dispatches including catch-up.
    pub dispatches: u32,
}

#[derive(Resource)]
struct Player {
    assets: Vec<(EffectId, Option<u32>)>,
    lit: Vec<bool>,
    bounds: Vec<Option<Extent>>,
    levels: Vec<budget::Level>,
    batch: Batch,
    history: history::History,
    requests: Vec<Instance>,
    expired: Vec<Handle>,
    placed: Vec<follow::Placement>,
    inputs: Vec<vfx_spark::Inputs>,
    bolts: Vec<bool>,
    collide: Vec<bool>,
    ground: Option<Position>,
    priorities: Vec<u8>,
    handles: Vec<Option<Handle>>,
    last: Vec<Instance>,
    behind: bool,
    only_dots: bool,
}

fn startup(
    mut commands: Commands,
    gpu: Res<Gpu>,
    air: Option<Res<AirOnGpu>>,
    (lights, veils): (Res<LocalLights>, Res<Veils>),
    mut graph: ResMut<RenderGraph>,
    (asset, assets): (Option<Res<VfxAsset>>, Option<Res<VfxAssets>>),
    ground: Option<Res<VfxGround>>,
) {
    let mut entries: Vec<_> = if let Some(assets) = assets.as_ref() {
        assets.entries.iter().collect()
    } else {
        asset.as_deref().into_iter().collect()
    };
    if entries.is_empty() {
        return;
    }
    entries.sort_unstable_by_key(|a| a.id.0);
    let plans: Vec<_> = entries.iter().map(|a| a.plan.clone()).collect();
    let core = vfx_gpu::Gpu::new(gpu.device.clone(), gpu.queue.clone());
    let grid = ground
        .as_deref()
        .filter(|_| entries.iter().any(|a| a.collide));
    let Some(batch) = Batch::with_ground(&core, &plans, Limits::default(), grid.map(|g| &g.field))
    else {
        log::error!("unsupported live effect plan");
        return;
    };
    commands.insert_resource(Player {
        batch,
        history: history::History::new(&plans),
        bounds: entries.iter().map(|a| Extent::of(&a.plan)).collect(),
        levels: vec![budget::Level::default(); CAPACITY],
        lit: entries.iter().map(|a| a.lit).collect(),
        assets: entries.iter().map(|a| (a.id, a.plan.steps)).collect(),
        requests: Vec::with_capacity(CAPACITY),
        expired: Vec::with_capacity(CAPACITY),
        placed: vec![follow::Placement::default(); CAPACITY],
        inputs: vec![vfx_spark::Inputs::default(); CAPACITY],
        bolts: entries.iter().map(|a| !a.plan.bolts.is_empty()).collect(),
        collide: entries.iter().map(|a| a.collide).collect(),
        ground: grid.map(|g| g.origin),
        priorities: vec![0; CAPACITY],
        handles: vec![None; CAPACITY],
        last: Vec::with_capacity(CAPACITY),
        behind: false,
        only_dots: false,
    });
    draw::register(&gpu, &mut graph, air.as_deref(), &lights, &veils);
}

// Convert complete ticks before adding the sub-tick fraction. Tick periods are
// rounded down to whole nanoseconds, so recover the integer frequency first.
fn step_at(start: u64, time: &TickTime, fraction: f32) -> Option<u32> {
    let elapsed = time.tick.checked_sub(start)?;
    let hz = 1_000_000_000_u64.checked_div(time.delta.as_nanos() as u64)?;
    let ticks = elapsed.checked_mul(60)?;
    if hz == 0 {
        return None;
    }
    let extra = ((ticks % hz) as f64 + f64::from(fraction.clamp(0., 1.)) * 60.) / hz as f64;
    u32::try_from(ticks / hz + extra.floor() as u64).ok()
}

fn prepare(
    In(screen): In<budget::Screen>,
    budget: Res<VfxBudget>,
    player: Option<ResMut<Player>>,
    mut playback: ResMut<Playback>,
    (time, frame): (Res<TickTime>, Res<FrameTime>),
    parents: follow::Parents,
    (mut stats, mut commands): (ResMut<VfxStats>, Commands),
) {
    let Some(mut player) = player else { return };
    if playback.is_empty() && player.last.is_empty() {
        if stats.dispatches != 0 || stats.dropped != 0 || stats.culled != 0 {
            *stats = VfxStats::default();
        }
        return;
    }
    let player = &mut *player;
    stats.culled = 0;
    player.history.replay.clear();
    player.requests.clear();
    player.expired.clear();
    let mut redraw = false;
    for (handle, start, priority) in playback.requests() {
        let Ok(index) = player.assets.binary_search_by_key(&start.id.0, |a| a.0.0) else {
            player.expired.push(handle);
            continue;
        };
        let sample = playback.server_sample(handle);
        let clock = TickTime {
            tick: sample.map_or(time.tick, |s| s.0),
            delta: time.delta,
        };
        let Some(mut target) = step_at(start.tick, &clock, frame.fraction) else {
            continue;
        };
        // A delayed sample can hold the network tick while the local
        // fraction wraps to zero. Never rewind an already displayed step.
        if sample.is_some()
            && player.handles[handle.slot() as usize] == Some(handle)
            && let Some(previous) = player.batch.appearance(handle.slot())
        {
            target = target.max(previous.step);
        }
        if player.assets[index].1.is_some_and(|end| target > end) {
            let socket = playback.controls(handle).and_then(|c| c.attachment);
            if let Some(socket) = socket {
                let id = start.id;
                let ended = EffectEnded { id, handle };
                commands.queue(move |world: &mut World| {
                    astra_engine_client::script::tell(world, Some(socket.entity), ended);
                });
            }
            player.expired.push(handle);
            continue;
        }
        if target == 0 {
            continue;
        }
        let slot = handle.slot();
        let request = Instance {
            slot,
            serial: handle.serial(),
            asset: index as u32,
            target,
        };
        let settings = playback.controls(handle).unwrap_or_default();
        let Some(changed) = player.place(
            request,
            start,
            settings,
            &parents,
            frame.fraction,
            sample.map(|s| s.1),
        ) else {
            player.expired.push(handle);
            continue;
        };
        redraw |= changed;
        let place = player.placed[slot as usize];
        if let Some(bound) = place.extent {
            let active = player.handles[slot as usize] == Some(handle);
            if screen.hidden
                || screen
                    .lens
                    .as_ref()
                    .is_some_and(|view| !view.keep(place.at, bound, active))
            {
                stats.culled += 1;
                player.handles[slot as usize] = None;
                continue;
            }
        }
        player.handles[slot as usize] = Some(handle);
        player.priorities[slot as usize] = priority;
        player.requests.push(request);
    }
    for handle in player.expired.drain(..) {
        playback.cancel(handle);
    }
    player.requests.sort_unstable_by_key(|r| {
        (
            std::cmp::Reverse(player.priorities[r.slot as usize]),
            r.slot,
        )
    });
    stats.dispatches = 0;
    stats.dropped = 0;
    if redraw || player.behind || player.last != player.requests {
        advance(player, &mut playback, &mut stats);
        player.distribute(screen.lens.as_ref(), *budget, &mut stats);
        stats.groups = player
            .batch
            .publish(|span| player.levels[span.owner as usize].shows(span.part, span.lines != 0));
    }
}

/// Finish simulation after running Render without recording the graph.
/// Normal frames submit it with the draw. This does not wait for the GPU.
pub fn submit_simulation(world: &World) {
    if let Some(player) = world.get_resource::<Player>() {
        player.batch.submit_pending();
    }
}

fn advance(player: &mut Player, playback: &mut Playback, stats: &mut VfxStats) {
    for _ in 0..8 {
        player.history.apply(&mut player.inputs);
        let result = player.batch.stage_with(&player.requests, &player.inputs);
        stats.running = result.running;
        stats.dropped += result.dropped;
        // Do not let a rejected request restart on the next catch-up tick.
        if result.dropped != 0 {
            player.requests.retain(|request| {
                if player.batch.appearance(request.slot).is_some() {
                    return true;
                }
                if let Some(handle) = player.handles[request.slot as usize].take() {
                    playback.cancel(handle);
                }
                false
            });
        }
        stats.points = result.points;
        stats.pieces = result.pieces;
        stats.dispatches += result.dispatches;
        player.behind = result.behind;
        if !result.behind {
            break;
        }
    }
    std::mem::swap(&mut player.last, &mut player.requests);
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn steps_follow_ticks_without_accumulating_rounding_error() {
        for hz in [20, 30, 60, 144, 1000] {
            let time = TickTime {
                tick: 10 + hz as u64,
                delta: TickRate::new(hz).unwrap().period(),
            };
            assert_eq!(step_at(10, &time, 0.), Some(60));
            assert_eq!(step_at(time.tick + 1, &time, 0.), None);
        }
        let time = TickTime {
            tick: 11,
            delta: TickRate::DEFAULT.period(),
        };
        assert_eq!(step_at(10, &time, 0.5), Some(4));
    }
}
