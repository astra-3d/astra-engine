//! Turns declared passes into an order and a set of textures. Knows nothing of the GPU.

use std::fmt;

/// A texture as the graph sees it, before one is created.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct TargetId(pub(super) usize);

/// What a pass does with textures and where it stands.
#[derive(Clone, Debug, Default)]
pub(super) struct PassNode {
    pub name: &'static str,
    pub reads: Vec<TargetId>,
    pub writes: Vec<TargetId>,
    pub after: Vec<&'static str>,
    pub before: Vec<&'static str>,
    /// Runs even if nobody uses what it writes.
    pub always: bool,
}

/// The order of the passes and which textures can share memory.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub(super) struct Plan {
    /// Indices of the passes that run, in order.
    pub order: Vec<usize>,
    /// For each texture, the index of the real one that holds it. `None` if it is unused
    /// or comes from outside.
    pub slots: Vec<Option<usize>>,
    /// For each real texture, one of the declared ones it holds. All have equal descriptions.
    pub slot_examples: Vec<TargetId>,
}

/// Why the passes cannot be put in order.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum GraphError {
    /// Two passes have this name.
    DuplicatePass(&'static str),
    /// These passes wait for each other.
    Cycle(Vec<&'static str>),
    /// A pass reads a texture that no pass writes.
    NeverWritten {
        /// The pass that reads.
        pass: &'static str,
        /// The name of the texture.
        texture: &'static str,
    },
    /// A pass has to run before all passes that write a texture that it reads.
    ReadTooEarly {
        /// The pass.
        pass: &'static str,
        /// The texture.
        texture: &'static str,
    },
}

impl fmt::Display for GraphError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::DuplicatePass(name) => write!(f, "two render passes are called `{name}`"),
            Self::Cycle(names) => write!(
                f,
                "these render passes wait for each other: {}",
                names.join(", ")
            ),
            Self::NeverWritten { pass, texture } => write!(
                f,
                "the render pass `{pass}` reads `{texture}`, which no pass writes"
            ),
            Self::ReadTooEarly { pass, texture } => write!(
                f,
                "the render pass `{pass}` runs before every pass that writes `{texture}`, which it reads"
            ),
        }
    }
}

impl std::error::Error for GraphError {}

/// What the planner needs to know about a texture.
#[derive(Clone, Copy, Debug)]
pub(super) struct TextureNode<K> {
    pub name: &'static str,
    /// Textures with equal keys can share memory. `None` for one from outside, which is
    /// what the frame is for.
    pub key: Option<K>,
}

/// Plans a frame.
///
/// 1. `after` and `before` always hold. Names of absent passes are ignored, since the gem
///    that brings them may be left out.
/// 2. A pass that only reads a texture runs after all that write it.
/// 3. Passes that write the same texture run in the order they were added.
///
/// Each gives way where one before it says the opposite.
pub(super) fn plan<K: PartialEq + Copy>(
    passes: &[PassNode],
    textures: &[TextureNode<K>],
) -> Result<Plan, GraphError> {
    let count = passes.len();
    let find = |name: &str| passes.iter().position(|p| p.name == name);
    for (i, pass) in passes.iter().enumerate() {
        if find(pass.name) != Some(i) {
            return Err(GraphError::DuplicatePass(pass.name));
        }
    }

    // `reach[a][b]`: a runs before b, directly or not. Graphs have tens of passes.
    let mut reach = vec![vec![false; count]; count];
    for (i, pass) in passes.iter().enumerate() {
        for other in pass.after.iter().filter_map(|name| find(name)) {
            connect(&mut reach, other, i);
        }
        for other in pass.before.iter().filter_map(|name| find(name)) {
            connect(&mut reach, i, other);
        }
    }
    let circle: Vec<_> = (0..count).filter(|&i| reach[i][i]).collect();
    if !circle.is_empty() {
        let names = circle.into_iter().map(|i| passes[i].name).collect();
        return Err(GraphError::Cycle(names));
    }
    // Implied edges are only added where they contradict nothing, so no circle can form.
    for id in (0..textures.len()).map(TargetId) {
        let writers: Vec<_> = (0..count)
            .filter(|&i| passes[i].writes.contains(&id))
            .collect();
        for reader in
            (0..count).filter(|&i| passes[i].reads.contains(&id) && !passes[i].writes.contains(&id))
        {
            if writers.is_empty() && textures[id.0].key.is_some() {
                return Err(GraphError::NeverWritten {
                    pass: passes[reader].name,
                    texture: textures[id.0].name,
                });
            }
            for &writer in &writers {
                if !reach[reader][writer] {
                    connect(&mut reach, writer, reader);
                }
            }
        }
    }

    for id in (0..textures.len()).map(TargetId) {
        let writers: Vec<_> = (0..count)
            .filter(|&i| passes[i].writes.contains(&id))
            .collect();
        for (n, &first) in writers.iter().enumerate() {
            for &second in &writers[n + 1..] {
                if !reach[second][first] {
                    connect(&mut reach, first, second);
                }
            }
        }
    }
    // Explicit orders can put a reader before every pass that would fill what it reads.
    for (reader, pass) in passes.iter().enumerate() {
        for &id in pass.reads.iter().filter(|id| textures[id.0].key.is_some()) {
            let is_filled = |w: usize| passes[w].writes.contains(&id) && reach[w][reader];
            if !pass.writes.contains(&id) && !(0..count).any(is_filled) {
                return Err(GraphError::ReadTooEarly {
                    pass: pass.name,
                    texture: textures[id.0].name,
                });
            }
        }
    }

    // A pass is needed if it writes something that is needed: a texture from outside, or
    // one that a needed pass uses.
    let mut needed: Vec<bool> = passes.iter().map(|p| p.always).collect();
    loop {
        let next = (0..count).find(|&i| {
            !needed[i]
                && passes[i].writes.iter().any(|w| {
                    textures[w.0].key.is_none()
                        || (0..count).any(|j| {
                            needed[j]
                                && reach[i][j]
                                && (passes[j].reads.contains(w) || passes[j].writes.contains(w))
                        })
                })
        });
        match next {
            Some(i) => needed[i] = true,
            None => break,
        }
    }

    // The number of passes before it puts each pass after all that it waits for.
    let mut order: Vec<_> = (0..count).filter(|&i| needed[i]).collect();
    order.sort_by_key(|&i| ((0..count).filter(|&j| reach[j][i]).count(), i));

    let mut plan = Plan {
        slots: vec![None; textures.len()],
        ..Plan::default()
    };
    // The last step at which each real texture is in use.
    let mut busy_until: Vec<usize> = Vec::new();
    let uses = |step: usize, id: TargetId| {
        let pass: &PassNode = &passes[order[step]];
        pass.reads.contains(&id) || pass.writes.contains(&id)
    };
    for step in 0..order.len() {
        for id in (0..textures.len()).map(TargetId) {
            let Some(key) = textures[id.0].key else {
                continue;
            };
            if plan.slots[id.0].is_some() || !uses(step, id) {
                continue;
            }
            let last = (step..order.len())
                .rfind(|&s| uses(s, id))
                .expect("it is used in this step");
            let free = (0..busy_until.len()).find(|&slot| {
                busy_until[slot] < step && textures[plan.slot_examples[slot].0].key == Some(key)
            });
            let slot = free.unwrap_or_else(|| {
                busy_until.push(0);
                plan.slot_examples.push(id);
                busy_until.len() - 1
            });
            busy_until[slot] = last;
            plan.slots[id.0] = Some(slot);
        }
    }
    plan.order = order;
    Ok(plan)
}

/// Records that `a` runs before `b`, and everything that follows from it.
fn connect(reach: &mut [Vec<bool>], a: usize, b: usize) {
    if reach[a][b] {
        return;
    }
    let count = reach.len();
    let before: Vec<_> = (0..count).filter(|&i| i == a || reach[i][a]).collect();
    let after: Vec<_> = (0..count).filter(|&i| i == b || reach[b][i]).collect();
    for i in before {
        for &j in &after {
            reach[i][j] = true;
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const SCREEN: TargetId = TargetId(0);
    const A: TargetId = TargetId(1);
    const B: TargetId = TargetId(2);
    const C: TargetId = TargetId(3);

    fn textures() -> Vec<TextureNode<u32>> {
        [
            ("screen", None),
            ("a", Some(1)),
            ("b", Some(1)),
            ("c", Some(2)),
        ]
        .map(|(name, key)| TextureNode { name, key })
        .to_vec()
    }

    fn pass(name: &'static str, reads: &[TargetId], writes: &[TargetId]) -> PassNode {
        PassNode {
            name,
            reads: reads.to_vec(),
            writes: writes.to_vec(),
            ..PassNode::default()
        }
    }

    fn names(passes: &[PassNode], plan: &Plan) -> Vec<&'static str> {
        plan.order.iter().map(|&i| passes[i].name).collect()
    }

    #[test]
    fn readers_follow_writers_in_any_order_of_adding() {
        let passes = [
            pass("show", &[A], &[SCREEN]),
            pass("draw", &[], &[A]),
            pass("more", &[], &[A]),
        ];
        let plan = plan(&passes, &textures()).unwrap();
        assert_eq!(names(&passes, &plan), ["draw", "more", "show"]);
    }

    #[test]
    fn an_explicit_place_wins_over_the_order_of_adding() {
        let mut passes = [
            pass("overlay", &[], &[SCREEN]),
            pass("opaque", &[], &[SCREEN]),
        ];
        passes[0].after = vec!["opaque", "a pass of an absent gem"];
        let plan = plan(&passes, &textures()).unwrap();
        assert_eq!(names(&passes, &plan), ["opaque", "overlay"]);
    }

    #[test]
    fn passes_nobody_needs_are_dropped() {
        let mut passes = [
            pass("unused", &[], &[A]),
            pass("unused too", &[A], &[B]),
            pass("draw", &[], &[SCREEN]),
            pass("capture", &[C], &[]),
            pass("for capture", &[], &[C]),
        ];
        passes[3].always = true;
        let plan = plan(&passes, &textures()).unwrap();
        assert_eq!(names(&passes, &plan), ["draw", "for capture", "capture"]);
        assert_eq!(plan.slots[A.0], None);
    }

    #[test]
    fn textures_share_memory_once_the_first_is_done() {
        let passes = [
            pass("one", &[], &[A]),
            pass("two", &[A], &[C]),
            pass("three", &[C], &[B]),
            pass("four", &[B], &[SCREEN]),
        ];
        let shared = plan(&passes, &textures()).unwrap();
        assert_eq!(shared.slots, [None, Some(0), Some(0), Some(1)]);

        // Read and written in one pass, they must differ.
        let passes = [
            pass("one", &[], &[A]),
            pass("two", &[A], &[B]),
            pass("three", &[B], &[SCREEN]),
        ];
        let apart = plan(&passes, &textures()).unwrap();
        assert_ne!(apart.slots[A.0], apart.slots[B.0]);
    }

    #[test]
    fn what_reads_the_depth_waits_for_passes_that_were_added_later() {
        // Sky goes over the picture where nothing solid is, so it has to be the last.
        let passes = [
            pass("opaque", &[], &[SCREEN, A]),
            pass("sky", &[A], &[SCREEN]),
            pass("terrain", &[], &[SCREEN, A]),
        ];
        let plan = plan(&passes, &textures()).unwrap();
        assert_eq!(names(&passes, &plan), ["opaque", "terrain", "sky"]);
    }

    #[test]
    fn nothing_reads_what_is_not_there_yet() {
        // Shade from the depth, that the pass which makes the depth wants to use.
        let shade = pass("shade", &[A], &[B]);
        let opaque = pass("opaque", &[B], &[A, SCREEN]);
        assert_eq!(
            plan(&[opaque.clone(), shade.clone()], &textures()).unwrap_err(),
            GraphError::ReadTooEarly {
                pass: "opaque",
                texture: "b"
            }
        );
        // With a pass that makes the depth before, all is well.
        let depth = PassNode {
            before: vec!["shade"],
            ..pass("depth", &[], &[A])
        };
        let shade = PassNode {
            before: vec!["opaque"],
            ..shade
        };
        let passes = [opaque, shade, depth];
        let plan = plan(&passes, &textures()).unwrap();
        assert_eq!(names(&passes, &plan), ["depth", "shade", "opaque"]);
    }

    #[test]
    fn mistakes_are_named() {
        let mut passes = [pass("x", &[], &[SCREEN]), pass("y", &[], &[SCREEN])];
        passes[0].after = vec!["y"];
        passes[1].after = vec!["x"];
        let error = plan(&passes, &textures()).unwrap_err();
        assert_eq!(error, GraphError::Cycle(vec!["x", "y"]));

        let error = plan(&[pass("x", &[A], &[SCREEN])], &textures()).unwrap_err();
        assert!(error.to_string().contains("reads `a`"), "{error}");

        let twice = [pass("x", &[], &[SCREEN]), pass("x", &[], &[SCREEN])];
        assert_eq!(
            plan(&twice, &textures()).unwrap_err(),
            GraphError::DuplicatePass("x")
        );
    }
}
