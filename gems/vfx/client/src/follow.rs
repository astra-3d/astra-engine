//! Convert an entity pose to the same small coordinate frame used by the solver.
use super::*;
use astra_engine_client::render::Smooth;
use vfx_spark::Inputs;

pub(super) type Parents<'w, 's> =
    Query<'w, 's, (&'static Sector, &'static Transform, Option<&'static Smooth>)>;

#[derive(Default, Clone, Copy)]
pub(super) struct Placement {
    pub at: Position,
    pub turn: Quat,
    pub parameters: Parameters,
    pub extent: Option<Extent>,
}

pub(super) fn socket_position(
    socket: Attachment,
    sector: Sector,
    pose: Transform,
) -> Option<Position> {
    if !pose.translation.is_finite()
        || pose.translation.abs().max_element() > 1e6
        || !pose.rotation.is_normalized()
        || !pose.scale.is_finite()
    {
        return None;
    }
    let offset = pose.rotation * (socket.offset * pose.scale);
    if !offset.is_finite() || offset.length_squared() > 4096. * 4096. {
        return None;
    }
    Some(Position::new(sector, pose.translation) + offset)
}

impl Player {
    /// Resolve before culling. Never sleep a source whose old poses affect the result.
    pub(super) fn place(
        &mut self,
        request: Instance,
        start: Start,
        settings: Controls,
        parents: &Parents,
        fraction: f32,
        seed: Option<u32>,
    ) -> Option<bool> {
        let slot = request.slot as usize;
        let index = request.asset as usize;
        let bolt = self.bolts[index];
        let parameters = settings.parameters;
        let mut at = start.at;
        let mut turn = Quat::IDENTITY;
        let mut input = Inputs::default();
        if let Some(seed) = seed {
            input = input.seed(seed);
        }
        let mut extent = self.bounds[index];
        if let Some(socket) = settings.attachment {
            let (&sector, &pose, smooth) = parents.get(socket.entity).ok()?;
            let (sector, pose) =
                smooth.map_or((sector, pose), |prev| prev.seen((sector, pose), fraction));
            let source = socket_position(socket, sector, pose)?;
            match socket.space {
                Space::Local => {
                    at = source;
                    turn = pose.rotation;
                }
                Space::World if bolt => at = source,
                Space::World => {
                    let shift = source - start.at;
                    if shift.length_squared() > 4096. * 4096. {
                        return None;
                    }
                    input = input.source(shift.to_array(), pose.rotation.to_array())?;
                    extent = None;
                }
            }
        }
        if let Some(point) = parameters.target() {
            if !bolt {
                return None;
            }
            let delta = turn.conjugate() * (point - at);
            input = input.aim(delta.to_array())?;
            if let Some(bounds) = &mut extent {
                bounds.radius += 4. * delta.length();
                bounds.length += 3. * delta.length();
            }
        }
        if self.collide[index] {
            input = input.ground((at - self.ground?).to_array(), turn.to_array())?;
            extent = None;
        }
        if let Some(bounds) = &mut extent {
            let extra = (parameters.size() - 1.).max(0.) * bounds.diameter;
            bounds.radius += extra * 1.02;
            bounds.diameter *= parameters.size();
        }
        if let Some(socket) = settings.attachment
            && !bolt
            && (socket.space == Space::World || self.collide[index])
        {
            let previous = if self.handles[slot].is_some_and(|h| h.serial() == request.serial) {
                self.batch.appearance(request.slot).map_or(0, |a| a.step)
            } else {
                0
            };
            self.history
                .begin(request, previous, socket.space == Space::Local, input);
        }
        let changed = bolt && self.inputs[slot] != input;
        self.inputs[slot] = input;
        self.placed[slot] = Placement {
            at,
            turn,
            parameters,
            extent,
        };
        Some(changed)
    }
}
