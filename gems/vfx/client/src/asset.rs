//! The live profile of the editor format. All limits apply before creating GPU resources.

use std::io::{self, Read};
use std::path::Path;

use ae_gem_vfx::EffectId;
use astra_engine_client::prelude::*;
use vfx_model::{Effect, Kind};
use vfx_plan::Plan;

const BYTES: usize = 64 * 1024;
const PARTICLES: u32 = 65_536;
const SAMPLES: u32 = 262_144;
const PIECES: u32 = 65_536;

fn invalid(reason: impl ToString) -> io::Error {
    io::Error::new(io::ErrorKind::InvalidData, reason.to_string())
}

/// One checked effect. Insert it in the client before render startup.
#[derive(Resource)]
pub struct VfxAsset {
    pub(crate) id: EffectId,
    pub(crate) lit: bool,
    pub(crate) collide: bool,
    pub(crate) plan: std::sync::Arc<Plan>,
}

impl VfxAsset {
    /// Receive the ambient, sun and local light of the scene. By default the
    /// effect emits its own light. Lightning stays emissive in either case.
    #[must_use]
    pub fn lit(mut self) -> Self {
        self.lit = true;
        self
    }

    /// Use the fixed terrain installed before startup. Only particles have
    /// trajectories. Lightning still uses the colliders in its file.
    #[must_use]
    pub fn on_ground(mut self) -> Option<Self> {
        if self.plan.particles.is_empty() {
            return None;
        }
        self.collide = true;
        Some(self)
    }

    /// Load from a game-controlled path during loading.
    ///
    /// # Errors
    ///
    /// Returns the file error, or InvalidData for a rejected effect.
    pub fn load(id: EffectId, path: impl AsRef<Path>) -> io::Result<Self> {
        let mut bytes = Vec::new();
        std::fs::File::open(path)?
            .take(BYTES as u64 + 1)
            .read_to_end(&mut bytes)?;
        Self::from_bytes(id, &bytes)
    }

    /// Check an embedded or already loaded .avfx file.
    ///
    /// # Errors
    ///
    /// Rejects invalid files and effects outside the single-emitter live profile.
    pub fn from_bytes(id: EffectId, bytes: &[u8]) -> io::Result<Self> {
        if bytes.len() > BYTES {
            return Err(invalid("live effects are limited to 64 KiB"));
        }
        let text = std::str::from_utf8(bytes).map_err(invalid)?;
        // Bound the cost of link resolution and graph traversal in the editor reader.
        let doc: serde_json::Value = serde_json::from_str(text).map_err(invalid)?;
        for (name, limit) in [("nodes", 64), ("links", 128)] {
            if doc[name].as_array().is_some_and(|list| list.len() > limit) {
                return Err(invalid(format!(
                    "live effects allow at most {limit} {name}"
                )));
            }
        }
        drop(doc);
        let effect = Effect::from_json(text).map_err(invalid)?;
        validate(&effect)?;
        let plan = Plan::new(&effect);
        if let Some(room) = plan.particles.first() {
            if room.capacity > PARTICLES || room.capacity.saturating_mul(room.rows) > SAMPLES {
                return Err(invalid("particle or trail storage exceeds the live budget"));
            }
            if plan.frame(0).particles[0].sources.is_empty() {
                return Err(invalid("particles need an active source with a shape"));
            }
        }
        Ok(Self {
            id,
            lit: false,
            collide: false,
            plan: plan.into(),
        })
    }
}

fn validate(effect: &Effect) -> io::Result<()> {
    use Kind::*;
    let active = || effect.nodes().iter().filter(|node| !node.off);
    let mut emitters = active().filter(|n| matches!(n.kind(), Particles | Lightning));
    let Some(emitter) = emitters.next() else {
        return Err(invalid("expected particles or lightning"));
    };
    if emitters.next().is_some() {
        return Err(invalid("only one active emitter is supported"));
    }
    for node in active() {
        match node.kind() {
            Shape | Source | Push | Pull | Vortex | Turbulence | Drag | Particles | Lightning
            | Note | Gradient | Curve | Wave | Envelope | Scene | Sheet => {}
            _ => return Err(invalid(format!("unsupported node: {}", node.kind().name()))),
        }
        if node.kind() == Shape && node.choice("look") == Some("Rock") {
            return Err(invalid("rock surfaces are not live effects"));
        }
        for input in ["sources", "forces", "colliders", "shapes", "within"] {
            if effect.links_to(node.id(), input).count() > 8 {
                return Err(invalid(format!("too many inputs for {input}")));
            }
        }
        for input in [
            "rate", "life", "amount", "trail", "branches", "size", "width",
        ] {
            if effect.links_to(node.id(), input).next().is_some() {
                return Err(invalid(format!(
                    "the live profile requires constant {input}"
                )));
            }
        }
    }
    let rate = emitter.number("rate").unwrap_or_default();
    let life = emitter.number("life").unwrap_or_default();
    if rate <= 0. || life <= 0. || life > 10. {
        return Err(invalid(
            "expected a positive rate and lifetime up to ten seconds",
        ));
    }
    let ticks = (life / vfx_plan::STEP).ceil() as u32 + 2;
    if emitter.kind() == Lightning {
        for key in ["start", "end"] {
            if !effect.links_to(emitter.id(), key).any(|l| {
                effect
                    .node(l.from.0)
                    .is_some_and(|n| !n.off && n.kind() == Shape)
            }) {
                return Err(invalid("lightning needs two active shapes"));
            }
        }
        // The core may round up by one per step. Include the forced first strike.
        let upper = (rate * vfx_plan::STEP).ceil() as u32 * ticks;
        let forks = (emitter.number("branches").unwrap_or_default() * 24.).round() as u32;
        if upper.saturating_mul(256 + forks * 128) > PIECES {
            return Err(invalid("too many simultaneous lightning pieces"));
        }
    } else {
        let births: u64 = effect
            .links_to(emitter.id(), "sources")
            .filter_map(|link| effect.node(link.from.0))
            .filter(|n| !n.off)
            .map(|n| (rate * n.number("amount").unwrap_or_default() * vfx_plan::STEP).ceil() as u64)
            .sum();
        if births == 0 || births * u64::from(ticks) > u64::from(PARTICLES) {
            return Err(invalid("particle count outside the live budget"));
        }
    }
    Ok(())
}

/// A bounded set of effects loaded before render startup. Insert this or a single VfxAsset.
#[derive(Default, Resource)]
pub struct VfxAssets {
    pub(crate) entries: Vec<VfxAsset>,
}

impl VfxAssets {
    /// Register one file. IDs must be unique.
    ///
    /// # Errors
    ///
    /// A duplicate or a full asset list leaves the registry unchanged.
    pub fn add(&mut self, asset: VfxAsset) -> io::Result<()> {
        if self.entries.len() >= ae_gem_vfx::CAPACITY
            || self.entries.iter().any(|v| v.id == asset.id)
        {
            return Err(invalid("duplicate effect ID or full effect list"));
        }
        self.entries.push(asset);
        Ok(())
    }
}
