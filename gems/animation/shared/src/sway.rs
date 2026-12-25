//! Hair, tails, ears and capes, which nobody has to move: they swing with the body that carries
//! them, hang down, and do not go through it.
//!
//! Each joint that swings has a weight at the end of its bone. A soft spring pulls the weight to
//! where the movement wants it, so what an animator has made is still seen. The spring is solved
//! for the end of the tick, which cannot become unstable however firm it is.

use std::fmt;
use std::sync::Arc;

use astra_engine::prelude::*;
use astra_engine::scene::{AddPart, Holds, PartKind, Property, Settings};

use crate::build::words;
use crate::touch::Around;
use crate::{Animator, Figure, Motions, Spot};

/// How joints swing that hang on a body.
#[derive(Clone, Debug, PartialEq)]
pub struct Sway {
    /// The joint with which it begins. All below it swing too. Several can be named, with commas
    /// between them. If it is empty, everything swings whose name says that it is hair, a tail, an ear, a
    /// cape, a skirt and so on.
    pub joints: String,
    /// How much it holds its form, from 0 for a chain to 1 for a stiff ear.
    pub firm: f32,
    /// How soon it comes to rest, from 0 to 1.
    pub calm: f32,
    /// How much its weight counts. 1 is as on earth, and 0 is like under water.
    pub heavy: f32,
    /// How much the air holds it back when its body goes fast.
    pub air: f32,
    /// How far all joints together may bend away from the movement, in degrees.
    pub bends: f32,
}

impl Default for Sway {
    fn default() -> Self {
        Self {
            joints: String::new(),
            firm: 0.4,
            calm: 0.45,
            heavy: 1.0,
            air: 1.0,
            bends: 80.0,
        }
    }
}

/// Words in the names of joints that swing by themselves.
const KNOWN: &[&str] = &[
    "hair", "ponytail", "pigtail", "braid", "bangs", "fringe", "tail", "ear", "mane", "beard",
    "cape", "cloak", "skirt", "dress", "robe", "coat", "cloth", "scarf", "ribbon", "tassel",
    "rope", "chain", "strap", "antenna", "tentacle", "whisker", "earring", "necklace", "flap",
];

fn is_known(name: &str) -> bool {
    let words = words(name);
    let word = |w: &String| {
        let w = w.trim_end_matches(char::is_numeric);
        KNOWN.contains(&w) || w.strip_suffix('s').is_some_and(|w| KNOWN.contains(&w))
    };
    let helps = |w: &String| ["ik", "pole", "target", "ctrl"].contains(&w.as_str());
    words.iter().any(word) && !words.iter().any(helps)
}

/// A joint that swings.
#[derive(Clone, Copy, Debug)]
struct Link {
    joint: usize,
    /// The end of the bone, seen from the joint.
    end: Vec3,
    /// How it is turned back when the model stands as in its file.
    rest: Quat,
    /// How much it is held by the spring, in 1/s², what brakes it, in 1/s, and the others.
    spring: f32,
    brake: f32,
    heavy: f32,
    air: f32,
    /// The cosine and the sine of the most that it bends.
    bends: [f32; 2],
    /// How near places on it may come to each [`Bone`]. As drawn is always allowed. The last
    /// place is its end, and the others are evenly before it.
    near: [[f32; MOST]; MARKS],
    /// How many places there are.
    marks: usize,
    /// How high its end is when it lies on the ground.
    low: f32,
}

/// A part of the body through which nothing goes.
#[derive(Clone, Copy, Debug)]
struct Bone {
    joint: usize,
    end: Vec3,
}

/// The most places on a joint that keep away from the body. A cape is one long joint, and its
/// middle must not go through a back either.
const MARKS: usize = 4;

/// So many parts of the body are looked at.
const MOST: usize = 10;

/// What swings on a model, made ready once for all who have it.
pub(crate) struct Swings {
    links: Vec<Link>,
    bones: Vec<Bone>,
    /// The joints above all of them, which have to be known first.
    above: Vec<usize>,
}

impl fmt::Debug for Swings {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{} joints that swing", self.links.len())
    }
}

/// The nearest place on a line to another place.
fn nearest(from: Vec3, to: Vec3, place: Vec3) -> Vec3 {
    let way = to - from;
    let part = (place - from).dot(way) / way.length_squared().max(1e-12);
    from + way * part.clamp(0.0, 1.0)
}

impl Swings {
    /// None if no joint swings. The names that are not there are told.
    pub fn new(motions: &Motions, all: &[Sway], mut missing: impl FnMut(&str)) -> Option<Self> {
        let count = motions.joints.len();
        // Which of the settings each joint has. The first one that names it decides.
        let mut whose: Vec<Option<usize>> = vec![None; count];
        for (i, sway) in all.iter().enumerate() {
            let mut give = |joint: usize| {
                for own in &mut whose[motions.under(joint)] {
                    own.get_or_insert(i);
                }
            };
            let names = || sway.joints.split(',').map(str::trim);
            for name in names().filter(|n| !n.is_empty()) {
                match motions.joint(name) {
                    Some(joint) => give(joint),
                    None => missing(name),
                }
            }
        }
        // Afterwards those that are known, so that they do not take away what has a name.
        for (i, _) in all
            .iter()
            .enumerate()
            .filter(|(_, s)| s.joints.trim().is_empty())
        {
            for joint in 0..count {
                if is_known(&motions.joints[joint].name) {
                    for own in &mut whose[motions.under(joint)] {
                        own.get_or_insert(i);
                    }
                }
            }
        }
        let rest = motions.upright();
        let flesh = |joint: usize| motions.flesh.get(joint).copied().unwrap_or_default();
        let mut bones: Vec<(f32, Bone, f32)> = (0..count)
            .filter(|joint| whose[*joint].is_none())
            .filter_map(|joint| {
                let (own, size) = (flesh(joint), rest[joint].scale);
                let (thick, long) = (own.thick * size, own.end.length() * size);
                let end = own.end;
                (thick > 0.0).then_some((thick * (thick + long), Bone { joint, end }, thick))
            })
            .collect();
        // The largest ones.
        bones.sort_by(|a, b| b.0.total_cmp(&a.0));
        bones.truncate(MOST);
        // How many joints follow each other in the chain that a joint belongs to.
        let deep = |joint: usize| {
            let mut first = joint;
            while let Some(above) = motions.joints[first].parent.filter(|p| whose[*p].is_some()) {
                first = above;
            }
            let depth = |mut at: usize| {
                let mut depth = 1;
                while at != first {
                    at = motions.joints[at].parent.unwrap_or(first);
                    depth += 1;
                }
                depth
            };
            let has_more = |j: &usize| flesh(*j).thick > 0.0 || !is_leaf(motions, *j);
            motions
                .under(first)
                .filter(has_more)
                .map(depth)
                .max()
                .unwrap_or(1)
        };
        let mut links = Vec::new();
        for joint in 0..count {
            let Some(sway) = whose[joint].map(|i| &all[i]) else {
                continue;
            };
            let own = flesh(joint);
            let (at, size) = (rest[joint], rest[joint].scale);
            // The empty end of a chain has nothing to turn.
            if own.end.length() * size < 1e-4 || (own.thick <= 0.0 && is_leaf(motions, joint)) {
                continue;
            }
            let long = own.end.length() * size;
            let is_long = own.thick > 0.0 && long > 0.3 * motions.size() * 0.5;
            let marks = if is_long { MARKS } else { 1 };
            let mut near = [[0.0; MOST]; MARKS];
            for (mark, near) in near.iter_mut().take(marks).enumerate() {
                let part = (mark + 1) as f32 / marks as f32;
                let place = at.translation + at.rotation * (own.end * (size * part));
                for (near, (_, bone, thick)) in near.iter_mut().zip(&bones) {
                    let from = rest[bone.joint];
                    let to = from.translation + from.rotation * (bone.end * from.scale);
                    let far = nearest(from.translation, to, place).distance(place);
                    // What is wide and flat, such as a cape, is not thick.
                    let own = if is_long { 0.0 } else { own.thick * size * 0.5 };
                    *near = (thick + own).min(far * 0.97);
                }
            }
            // A chain of many joints is as firm as one of a few, and bends as far as a whole.
            let many = deep(joint).max(1) as f32;
            // From half a swing in a second up to eight.
            let rate = 0.5 * 16_f32.powf(sway.firm.clamp(0.0, 1.0)) * std::f32::consts::TAU;
            let rate = rate * (1.0 + 0.45 * (many - 1.0));
            let bends = sway.bends.clamp(1.0, 175.0) * (1.5 / many).min(1.0);
            let bends = bends.to_radians();
            links.push(Link {
                joint,
                end: own.end,
                rest: at.rotation.inverse(),
                spring: rate * rate,
                brake: 2.0 * rate * (0.03 + sway.calm.clamp(0.0, 1.0)),
                heavy: sway.heavy.clamp(-10.0, 10.0) * 9.81,
                air: sway.air.clamp(0.0, 20.0),
                bends: [bends.cos(), bends.sin()],
                near,
                marks,
                low: if is_long { 0.0 } else { own.thick * size * 0.7 },
            });
        }
        if links.is_empty() {
            return None;
        }
        let mut is_above = vec![false; count];
        let roots = links.iter().map(|l| l.joint);
        for joint in roots.chain(bones.iter().map(|b| b.1.joint)) {
            let mut next = Some(joint);
            while let Some(at) = next {
                is_above[at] |= whose[at].is_none();
                next = motions.joints[at].parent;
            }
        }
        Some(Self {
            links,
            bones: bones.into_iter().map(|b| b.1).collect(),
            above: (0..count).filter(|j| is_above[*j]).collect(),
        })
    }
}

fn is_leaf(motions: &Motions, joint: usize) -> bool {
    motions.under(joint).len() == 1
}

/// What swings on one figure.
#[derive(Clone, Debug)]
pub(crate) struct Swinging {
    swings: Arc<Swings>,
    /// The end of each bone, where it was wanted, and how fast it goes, seen from the model in the
    /// units of the world.
    ends: Vec<[Vec3; 3]>,
    /// Where the model was then.
    before: Option<(Position, Quat)>,
}

/// No tick is longer for something that swings.
const LONGEST: f32 = 1.0 / 45.0;

impl Swinging {
    pub fn new(swings: Arc<Swings>) -> Self {
        Self {
            swings,
            ends: Vec::new(),
            before: None,
        }
    }

    /// It begins to swing from where the next pose has it.
    pub fn rest(&mut self) {
        self.before = None;
    }

    /// The joints that swing.
    pub fn joints(&self) -> impl Iterator<Item = usize> + '_ {
        self.swings.links.iter().map(|l| l.joint)
    }

    /// Changes a pose. `is_limp` if the pose has nothing to say, as nobody moves the body.
    pub fn apply(
        &mut self,
        motions: &Motions,
        pose: &mut [Spot],
        all: &mut Vec<Spot>,
        around: &Around<'_>,
        is_limp: bool,
    ) {
        let swings = &*self.swings;
        let size = around.transform.scale.y.abs();
        if size < 1e-4 {
            return;
        }
        if is_limp {
            for link in &swings.links {
                pose[link.joint] = motions.joints[link.joint].rest;
            }
        }
        all.clear();
        all.resize(pose.len(), Spot::IDENTITY);
        let above = |all: &[Spot], joint: usize| {
            let parent = motions.joints[joint].parent;
            parent.map_or(Spot::IDENTITY, |p| all[p])
        };
        for &joint in &swings.above {
            all[joint] = above(all, joint).around(pose[joint]);
        }
        let turn = around.transform.rotation;
        let back = turn.inverse();
        // Everything stays where it is in the world while the model goes away.
        let moved = self
            .before
            .replace((around.here, turn))
            .and_then(|(here, was)| {
                let way = back * (here - around.here);
                let is_near = way.length() < (60.0 * around.tick).max(0.5);
                (is_near && self.ends.len() == swings.links.len()).then_some((way, back * was))
            });
        if let Some((way, turned)) = moved {
            for [end, wish, speed] in &mut self.ends {
                *end = way + turned * *end;
                *wish = way + turned * *wish;
                *speed = turned * *speed;
            }
        }
        let steps = (around.tick / LONGEST).ceil().clamp(1.0, 4.0);
        let tick = around.tick / steps;
        let down = back * Vec3::NEG_Y;
        let wind = back * around.wind;
        self.ends.resize(swings.links.len(), [Vec3::ZERO; 3]);
        let mut body = [[Vec3::ZERO; 2]; MOST];
        for (body, bone) in body.iter_mut().zip(&swings.bones) {
            let own = all[bone.joint];
            let start = own.translation * size;
            *body = [
                start,
                start + own.rotation * (bone.end * (own.scale * size)),
            ];
        }
        let body = &body[..swings.bones.len()];
        // The wishes go evenly from the last pose to this one, for all steps.
        for step in 1..=steps as usize {
            let part = 1.0 / (steps - (step - 1) as f32);
            let is_last = step == steps as usize;
            for (link, [end, wish, speed]) in swings.links.iter().zip(&mut self.ends) {
                let from = above(all, link.joint).around(pose[link.joint]);
                let at = from.translation * size;
                let long = link.end * (from.scale * size);
                let should = at + from.rotation * long;
                let long = long.length();
                if moved.is_none() {
                    (*end, *wish, *speed) = (should, should, Vec3::ZERO);
                }
                let goal = wish.lerp(should, part);
                let own = (goal - *wish) / tick;
                *wish = goal;
                // As it stands in its file, its weight has already done what it does.
                let known = from.rotation * link.rest * Vec3::NEG_Y;
                let pull = (down - known) * link.heavy + wind * link.air;
                let force = (goal - *end) * link.spring + own * link.brake + pull;
                let holds = 1.0 + tick * (link.brake + link.air) + tick * tick * link.spring;
                let was = *end;
                let fast = (*speed + force * tick) / holds;
                let mut to = was + fast * tick;
                // The ground, as long as the movement does not go below it.
                to.y = to.y.max((link.low * size).min(goal.y));
                for (mark, near) in link.near.iter().take(link.marks).enumerate() {
                    let part = (mark + 1) as f32 / link.marks as f32;
                    for (&[start, stop], near) in body.iter().zip(near) {
                        let place = at.lerp(to, part);
                        let on = nearest(start, stop, place);
                        let near = near * size;
                        let way = place - on;
                        let far = way.length();
                        if far < near {
                            to += way.normalize_or(Vec3::Y) * ((near - far) / part);
                        }
                    }
                }
                // As long as it is, and not bent too far.
                let ahead = (goal - at).normalize_or(Vec3::Y);
                let way = (to - at).normalize_or(ahead);
                let cos = way.dot(ahead);
                let way = if cos < link.bends[0] {
                    let aside = (way - ahead * cos).normalize_or(ahead.any_orthonormal_vector());
                    ahead * link.bends[0] + aside * link.bends[1]
                } else {
                    way
                };
                *end = at + way * long;
                *speed = ((*end - was) / tick).clamp_length_max(40.0);
                let turned = Quat::from_rotation_arc((should - at).normalize_or(ahead), way);
                all[link.joint] = Spot {
                    rotation: (turned * from.rotation).normalize(),
                    ..from
                };
                if is_last {
                    let above = above(all, link.joint).rotation;
                    let own = above.inverse() * all[link.joint].rotation;
                    pose[link.joint].rotation = own.normalize();
                }
            }
        }
    }
}

/// The wind, for everything that [swings](Sway). Without this resource the air is still.
#[derive(Resource, Clone, Copy, Debug, PartialEq)]
pub struct Breeze {
    /// Where it goes, in m/s.
    pub way: Vec3,
    /// How much it comes and goes, from 0 to 1.
    pub gusts: f32,
}

impl Breeze {
    /// The wind at a place and a time in seconds. Gusts go over the land with it.
    pub fn at(&self, place: Position, now: f64) -> Vec3 {
        let local = place.local;
        let speed = self.way.length();
        let along = local.dot(self.way.normalize_or_zero()) * 0.12;
        let time = (now % 10_000.0) as f32;
        let wave = |rate: f32, more: f32| (time * rate - along * more).sin();
        let gust =
            0.5 * wave(0.9 + speed * 0.05, 1.0) + 0.3 * wave(2.3, 1.7) + 0.2 * wave(5.1, 3.1);
        self.way * (1.0 + gust * self.gusts.clamp(0.0, 1.0))
    }
}

/// The key of the part that lets hair, tails and capes swing.
pub const SWINGS: &str = "swings";

/// On a model whose hair, tail or cape swings. It needs an [`Animator`].
#[derive(Component, Clone, Debug, PartialEq)]
pub struct Sways(pub Vec<Sway>);

/// What each of them has, and the part itself. The list for others comes after these.
const EACH: [Property; 6] = [
    Property::new(
        "joints",
        "Joints",
        "Where it begins, such as Tail1. All that hangs on it swings too. Several names have \
                 commas between them. If it is empty, everything swings that is called hair, tail, \
                 ear, cape, skirt and the like.",
        Holds::Text(""),
    ),
    Property::number(
        "firm",
        "Firm",
        "How much it holds its form: 0 is a chain, and 1 is a stiff ear.",
        0.4,
        (0.0, 1.0),
        "",
    ),
    Property::number(
        "calm",
        "Calm",
        "How soon it comes to rest.",
        0.45,
        (0.0, 1.0),
        "",
    ),
    Property::number(
        "heavy",
        "Heavy",
        "How much it hangs down. 1 is as on earth.",
        1.0,
        (0.0, 4.0),
        "",
    ),
    Property::number(
        "air",
        "Air",
        "How much air and wind take it along.",
        1.0,
        (0.0, 10.0),
        "",
    ),
    Property::number(
        "bends",
        "Bends",
        "How far all joints together may bend away from the movement.",
        80.0,
        (1.0, 175.0),
        "°",
    ),
];

const PROPERTIES: &[Property] = &{
    let [joints, firm, calm, heavy, air, bends] = EACH;
    let more = Property::new(
        "more",
        "Others",
        "What swings in another way, such as a cape beside hair.",
        Holds::List {
            of: &[Property::new(
                Settings::ITEM,
                "Swings",
                "Other joints, and how they swing.",
                Holds::Group(&EACH),
            )],
            default: &[],
        },
    );
    [joints, firm, calm, heavy, air, bends, more]
};

fn sway(set: &Settings<'_>) -> Sway {
    Sway {
        joints: set.text("joints").to_owned(),
        firm: set.number("firm"),
        calm: set.number("calm"),
        heavy: set.number("heavy"),
        air: set.number("air"),
        bends: set.number("bends"),
    }
}

fn sways(set: &Settings<'_>) -> Sways {
    let more = set.list("more").map(|item| item.group(Settings::ITEM));
    Sways(
        std::iter::once(sway(set))
            .chain(more.map(|s| sway(&s)))
            .collect(),
    )
}

/// A model, its settings, and what came of them.
type Known = (Arc<Motions>, Vec<Sway>, Option<Arc<Swings>>);

/// What is ready for a model and its settings, so that a crowd shares it.
#[derive(Resource, Default)]
pub(crate) struct Ready {
    all: Vec<Known>,
}

/// What came for a model that has nothing to swing.
#[derive(Component)]
pub(crate) struct Stiff;

pub(crate) fn add(app: &mut App) {
    app.init_resource::<Ready>();
    app.add_part(PartKind::with(
        SWINGS,
        "Hair, tail, cape",
        "Lets parts of a model swing that hang on it, by themselves. It needs the part \
         \"Animation\" and joints for what swings.",
        PROPERTIES,
        |world, entity, set, _| {
            let mut entity = world.entity_mut(entity);
            if let Some(mut figure) = entity.get_mut::<Figure>() {
                figure.set_swings(None);
            }
            entity.remove::<Stiff>().insert(sways(set));
        },
        |world, entity| {
            let mut entity = world.entity_mut(entity);
            if let Some(mut figure) = entity.get_mut::<Figure>() {
                figure.set_swings(None);
            }
            entity.remove::<(Sways, Stiff)>();
        },
    ));
}

type Waiting<'a> = (Entity, &'a Sways, &'a Animator, Option<&'a mut Figure>);

/// Lets those swing who have just come, or have another figure.
pub(crate) fn begin(
    mut all: Query<Waiting<'_>, Without<Stiff>>,
    mut ready: ResMut<Ready>,
    mut commands: Commands,
) {
    for (entity, sways, animator, figure) in &mut all {
        if figure.as_ref().is_some_and(|f| f.swings() > 0) {
            continue;
        }
        let motions = animator.motions();
        let known = ready
            .all
            .iter()
            .position(|(m, s, _)| Arc::ptr_eq(m, motions) && *s == sways.0);
        let place = known.unwrap_or_else(|| {
            let swings = Swings::new(motions, &sways.0, |name| {
                log::warn!("there is no joint {name} that could swing");
            });
            if swings.is_none() {
                log::warn!("nothing swings on this model. Name its joints in the part");
            }
            let swings = swings.map(Arc::new);
            ready
                .all
                .push((Arc::clone(motions), sways.0.clone(), swings));
            ready.all.len() - 1
        });
        let Some(swings) = &ready.all[place].2 else {
            commands.entity(entity).insert(Stiff);
            continue;
        };
        let swings = Some(Arc::clone(swings));
        if let Some(mut figure) = figure {
            figure.set_swings(swings);
        } else {
            let mut figure = Figure::over(Arc::clone(motions));
            figure.set_swings(swings);
            commands.entity(entity).insert(figure);
        }
    }
}
