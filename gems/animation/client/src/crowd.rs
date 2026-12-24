//! Characters whose bones the GPU works out. It is told only when something begins. For heroes,
//! which are those with a [`Figure`], it gets the pose of each tick from the CPU.

use std::collections::HashMap;
use std::sync::Arc;

use ae_gem_animation::{Animator, Face, Figure, Motions, Spot, seconds};
use astra_engine_client::app::FrameTime;
use astra_engine_client::ecs::entity::EntityHashMap;
use astra_engine_client::math::{Affine3A, Vec3A, Vec4};
use astra_engine_client::prelude::*;
use astra_engine_client::render::{
    CULL_PASS, Hidden, Instances, OPAQUE_PASS, Posed, Rig, SCENE_WGSL, SHADE_WGSL, SceneBuffers,
    Screen, View, wgpu, wgsl,
};
use bytemuck::{Pod, Zeroable};

/// Parts of a second in which the GPU counts. After twelve days it begins again. The difference
/// of two times stays right if it is less than six days, see [`REFRESH`].
const UNIT: f64 = 4096.0;

/// Everybody is written down again after so many seconds, or who does the same for days would
/// stop.
const REFRESH: f64 = 24.0 * 3600.0;

const LOOPS: u32 = 1;
const BACKWARDS: u32 = 2;
const HERO: u32 = 4;

/// What stands for no joint where a joint has 14 bits.
const NO_JOINT: u32 = 0x3fff;

/// Joints that reach less far than this, in metres, are no longer worked out when that is only
/// a few pixels.
const CUTS: [f32; 2] = [0.13, 0.4];

/// So many pixels tall, somebody is small in the picture, or very small. As in `crowd.wgsl`.
const SMALL: [f32; 2] = [70.0, 35.0];

/// How often those are worked out who are small and very small in the picture, in seconds.
const PACES: [f32; 2] = [1.0 / 30.0, 1.0 / 15.0];

/// Seconds in which somebody goes over from the crowd to the heroes, or back.
const SWITCH: f64 = 0.15;

/// Nobody sees what a face does if its owner has fewer pixels than this.
const FACE: f32 = 90.0;

/// As in `crowd.wgsl`.
#[repr(C)]
#[derive(Clone, Copy, Debug, Default, PartialEq, Pod, Zeroable)]
struct Character {
    slot: u32,
    pose: u32,
    rig: u32,
    flags: u32,
    samples: u32,
    steps: u32,
    start: u32,
    period: u32,
    fade_end: u32,
    fade: u32,
    stride: u32,
    /// Where its weights are among the faces, or 0.
    face: u32,
}

#[repr(C)]
#[derive(Clone, Copy, Debug, Default, Pod, Zeroable)]
struct Now {
    time: u32,
    count: u32,
    fraction: f32,
    frame: u32,
    paces: [u32; 2],
    padding: [u32; 2],
}

/// The movements of a model on the GPU.
struct Loaded {
    /// Its first row.
    rig: u32,
    /// The rows that each character needs.
    rows: u32,
    /// The first row, the number of steps and what belongs to one step, of each movement.
    motions: Vec<[u32; 3]>,
}

struct Known {
    place: u32,
    pose: u32,
    rows: u32,
    /// Whether its last pose came from the CPU. None before the first one.
    is_hero: Option<bool>,
    /// Until when it goes over from one to the other.
    switches: f64,
}

impl Known {
    /// The end of the way over from the crowd to the heroes or back, if there is one.
    fn switch(&mut self, is_hero: bool, now: f64) -> Option<f64> {
        if self
            .is_hero
            .replace(is_hero)
            .is_some_and(|was| was != is_hero)
        {
            self.switches = now + SWITCH;
        }
        (self.switches > now).then_some(self.switches)
    }
}

/// Everybody who moves.
#[derive(Resource, Default)]
pub(crate) struct Crowd {
    characters: Vec<Character>,
    free: Vec<u32>,
    of: EntityHashMap<Known>,
    gone: Vec<Entity>,
    /// Rows among the poses that nobody uses, by how many they are.
    free_rows: HashMap<u32, Vec<u32>>,
    rows: u32,
    /// All rigs and movements, in rows.
    rigs: Vec<[u32; 4]>,
    loaded: HashMap<(MeshId, usize), Loaded>,
    /// Movements stay as long as their address is a key.
    kept: Vec<Arc<Motions>>,
    has_new_rigs: bool,
    /// The first and the one after the last that has changed.
    changed: Option<[u32; 2]>,
    /// The poses of those whom the CPU works out, after the last two ticks.
    heroes: Vec<[f32; 4]>,
    has_new_heroes: bool,
    /// What the faces show that are near enough, see [`SceneBuffers::set_faces`].
    faces: Vec<u32>,
    now: Now,
    /// When everybody was written down.
    refreshed: f64,
}

impl Crowd {
    pub(crate) fn count(&self) -> usize {
        self.of.len()
    }

    fn write(&mut self, place: u32, character: Character) {
        let old = &mut self.characters[place as usize];
        if *old != character {
            *old = character;
            let [low, high] = self.changed.unwrap_or([place, place]);
            self.changed = Some([low.min(place), high.max(place + 1)]);
        }
    }

    fn leave(&mut self, entity: Entity) {
        if let Some(known) = self.of.remove(&entity) {
            self.write(known.place, Character::default());
            self.free.push(known.place);
            let free = self.free_rows.entry(known.rows).or_default();
            free.push(known.pose);
        }
    }

    /// Finds the movements of a mesh, or brings them to the GPU.
    fn load(&mut self, scene: &mut Scene, mesh: MeshId, motions: &Arc<Motions>) -> bool {
        let key = (mesh, Arc::as_ptr(motions) as usize);
        if self.loaded.contains_key(&key) {
            return true;
        }
        let (Some(rig), Some(way)) = (scene.rig(mesh).cloned(), scene.skin_way(mesh)) else {
            return false;
        };
        let Some(bones) = binds(&rig, motions) else {
            return false;
        };
        let first = self.rigs.len() as u32;
        let (joints, count) = (motions.joints.len() as u32, bones.len() as u32);
        if joints >= NO_JOINT {
            return false;
        }
        let (_, tall) = scene.bounds(mesh);
        let (center, radius) = ball(&rig, &bones, motions, scene.bounds(mesh));
        scene.set_bounds(mesh, center, radius);
        let reaches = reaches(&rig, &bones, motions);
        let levels = first + 4;
        self.rigs.push([joints, count, way, 0]);
        self.rigs
            .push(center.extend(radius).to_array().map(f32::to_bits));
        self.rigs.push([0; 4]);
        let [near, far] = CUTS;
        self.rigs.push([0.0, near, far, tall].map(f32::to_bits));
        let mut starts = [levels, 0, 0, 0];
        for (level, cut) in [0.0, near, far].into_iter().enumerate() {
            starts[level] = self.rigs.len() as u32;
            self.level(cut, &bones, &reaches, motions);
        }
        self.rigs[first as usize + 2] = starts;
        let mut places = Vec::with_capacity(motions.all.len());
        for motion in &motions.all {
            let (steps, stride) = (motion.steps() as u32, motion.stride() as u32);
            places.push([self.rigs.len() as u32, steps, stride]);
            for track in motion.tracks() {
                let turn = Vec4::from(track.still.rotation) * f32::from(i16::MAX);
                let [a, b] = halves(turn.round().to_array().map(|v| v as i16));
                let place = track.still.translation.extend(track.still.scale);
                let wide = track.wide.extend(track.grows);
                self.rigs.push([a, b, track.turn, track.place]);
                self.rigs.push(place.to_array().map(f32::to_bits));
                self.rigs.push(wide.to_array().map(f32::to_bits));
            }
            for pair in motion.samples().chunks(2) {
                let [a, b] = halves(pair[0]);
                let [c, d] = pair.get(1).map_or([0; 2], |s| halves(*s));
                self.rigs.push([a, b, c, d]);
            }
        }
        let loaded = Loaded {
            rig: first,
            rows: 1 + count * 3 + joints * 5,
            motions: places,
        };
        self.loaded.insert(key, loaded);
        self.kept.push(Arc::clone(motions));
        self.has_new_rigs = true;
        true
    }

    /// Writes down which joints are worked out for those who are small in the picture. The bones
    /// of all others go with the next joint above that is.
    fn level(&mut self, cut: f32, bones: &[(usize, Affine3A)], reaches: &[f32], motions: &Motions) {
        let joints = &motions.joints;
        let is_kept = |joint: usize| reaches[joint] >= cut || joints[joint].parent.is_none();
        // At which level each of them is no longer worked out.
        let last = |joint: usize| CUTS.iter().filter(|c| reaches[joint] >= **c).count() as u32;
        let kept: Vec<usize> = (0..joints.len()).filter(|j| is_kept(*j)).collect();
        self.rigs.push([kept.len() as u32, 0, 0, 0]);
        for four in kept.chunks(4) {
            let mut row = [0; 4];
            for (to, &joint) in row.iter_mut().zip(four) {
                let parent = joints[joint].parent.map_or(NO_JOINT, |p| p as u32);
                *to = joint as u32 | parent << 14 | last(joint) << 28;
            }
            self.rigs.push(row);
        }
        for &(joint, bind) in bones {
            let (mut at, mut bind) = (joint, bind);
            while !is_kept(at)
                && let Some(parent) = joints[at].parent
            {
                bind = matrix(joints[at].rest) * bind;
                at = parent;
            }
            for i in 0..3 {
                let m = bind.matrix3.row(i);
                let row = [m.x, m.y, m.z, bind.translation[i]];
                self.rigs.push(row.map(f32::to_bits));
            }
            self.rigs.push([at as u32, 0, 0, 0]);
        }
    }
}

fn halves([a, b, c, d]: [i16; 4]) -> [u32; 2] {
    let pair = |a: i16, b: i16| u32::from(a as u16) | u32::from(b as u16) << 16;
    [pair(a, b), pair(c, d)]
}

/// How far what hangs on each joint reaches from it, in metres of the model, with the skin.
/// Those with less than one of [`CUTS`] stay still on the joint above when they are only a few
/// pixels large: first the fingers, then hands, feet and the head.
fn reaches(rig: &Rig, bones: &[(usize, Affine3A)], motions: &Motions) -> Vec<f32> {
    let mut rest: Vec<Spot> = motions.joints.iter().map(|j| j.rest).collect();
    motions.stand(&mut rest);
    let mut skins: Vec<Vec<Vec3>> = vec![Vec::new(); rest.len()];
    for (bone, (joint, bind)) in rig.bones.iter().zip(bones) {
        let [a, b] = bone.bounds;
        if a.cmpgt(b).any() {
            continue;
        }
        let matrix = matrix(rest[*joint]) * *bind;
        for corner in 0..8 {
            let side = |i: usize| if corner >> i & 1 == 0 { a[i] } else { b[i] };
            let corner = Vec3::new(side(0), side(1), side(2));
            skins[*joint].push(matrix.transform_point3(corner));
        }
    }
    (0..rest.len())
        .map(|joint| {
            let all = skins[motions.under(joint)].iter().flatten();
            let far = all.map(|corner| corner.distance(rest[joint].translation));
            far.fold(0.0, f32::max)
        })
        .collect()
}

type Hero = (
    Entity,
    &'static Figure,
    &'static Animator,
    &'static MeshInstance,
);

impl Crowd {
    /// Takes the poses of all heroes after a tick.
    fn bring<'a>(
        &mut self,
        now: f64,
        instances: &Instances,
        heroes: impl Iterator<Item = (Entity, &'a Figure, &'a Animator, &'a MeshInstance)>,
    ) {
        self.heroes.clear();
        self.has_new_heroes = true;
        for (entity, figure, animator, &MeshInstance(mesh)) in heroes {
            let key = (mesh, Arc::as_ptr(animator.motions()) as usize);
            let (Some(known), Some(loaded)) = (self.of.get_mut(&entity), self.loaded.get(&key))
            else {
                continue;
            };
            let Some(slot) = instances.id(entity) else {
                continue;
            };
            let end = known.switch(true, now);
            let [gone, pace] = figure.between().map(u32::from);
            let samples = self.heroes.len() as u32;
            let poses = figure.poses();
            let is_there = figure.is_watched()
                && poses
                    .iter()
                    .all(|p| p.len() == animator.motions().joints.len());
            if is_there {
                for spot in poses.into_iter().flatten() {
                    self.heroes.push(spot.rotation.into());
                    self.heroes.push(spot.translation.extend(spot.scale).into());
                }
            }
            let character = Character {
                slot: slot.slot(),
                pose: known.pose,
                rig: loaded.rig,
                flags: HERO,
                samples,
                // Without a pose it keeps the last one.
                steps: u32::from(is_there),
                // Between its last two poses are so many ticks, and so many have gone by.
                start: gone,
                period: pace,
                fade_end: end.map_or(0, units),
                fade: end.map_or(0, |_| units(SWITCH)),
                face: self.characters[known.place as usize].face,
                ..Default::default()
            };
            let place = known.place;
            self.write(place, character);
        }
    }
}

fn matrix(spot: Spot) -> Affine3A {
    Affine3A::from_scale_rotation_translation(
        Vec3::splat(spot.scale),
        spot.rotation,
        spot.translation,
    )
}

/// The joint of each bone, and the way from the shape to it. None if the movements are of another
/// model.
fn binds(rig: &Rig, motions: &Motions) -> Option<Vec<(usize, Affine3A)>> {
    let mut rest: Vec<Spot> = motions.joints.iter().map(|j| j.rest).collect();
    motions.stand(&mut rest);
    let bones = rig.bones.iter().map(|bone| {
        let joint = motions.joints.iter().position(|j| j.node == bone.node)?;
        let bind = bone.bind.unwrap_or_else(|| matrix(rest[joint]).inverse());
        Some((joint, bind))
    });
    bones.collect()
}

/// A ball that holds the shape in all movements.
fn ball(
    rig: &Rig,
    bones: &[(usize, Affine3A)],
    motions: &Motions,
    (center, radius): (Vec3, f32),
) -> (Vec3, f32) {
    let radius = Vec3A::splat(radius);
    let (mut low, mut high) = (Vec3A::from(center) - radius, Vec3A::from(center) + radius);
    let mut spots = Vec::new();
    for (number, motion) in motions.all.iter().enumerate() {
        for step in 0..=motion.steps() {
            let part = step as f32 / motion.steps() as f32;
            motions.sample(number, part, &mut spots);
            motions.stand(&mut spots);
            for (bone, (joint, bind)) in rig.bones.iter().zip(bones) {
                let [a, b] = bone.bounds.map(Vec3A::from);
                if a.cmpgt(b).any() {
                    continue;
                }
                let matrix = matrix(spots[*joint]) * *bind;
                let middle = matrix.transform_point3a((a + b) * 0.5);
                let half = matrix.matrix3.abs() * ((b - a) * 0.5);
                (low, high) = (low.min(middle - half), high.max(middle + half));
            }
        }
    }
    let center = (low + high) * 0.5;
    (center.into(), (high - low).length() * 0.5)
}

fn units(seconds: f64) -> u32 {
    (seconds * UNIT).round() as i64 as u32
}

pub(crate) fn leave(gone: On<Remove<Animator>>, mut crowd: ResMut<Crowd>) {
    crowd.gone.push(gone.entity);
}

pub(crate) fn lose_shape(gone: On<Remove<MeshInstance>>, mut crowd: ResMut<Crowd>) {
    if crowd.of.contains_key(&gone.entity) {
        crowd.gone.push(gone.entity);
    }
}

type Moving = (
    Entity,
    &'static Animator,
    &'static MeshInstance,
    Option<&'static Posed>,
);
type News = (
    Or<(Changed<Animator>, Changed<MeshInstance>, Added<Posed>)>,
    Without<Hidden>,
);

/// Gives everybody a place for their bones, before the scene looks for what has changed.
pub(crate) fn enter(
    mut crowd: ResMut<Crowd>,
    mut scene: ResMut<Scene>,
    news: Query<Moving, News>,
    mut commands: Commands,
) {
    let crowd = &mut *crowd;
    let gone = std::mem::take(&mut crowd.gone);
    for &entity in &gone {
        crowd.leave(entity);
    }
    for (entity, animator, &MeshInstance(mesh), posed) in &news {
        if !crowd.load(&mut scene, mesh, animator.motions()) {
            continue;
        }
        let key = (mesh, Arc::as_ptr(animator.motions()) as usize);
        let rows = crowd.loaded[&key].rows;
        if crowd.of.get(&entity).is_none_or(|k| k.rows != rows) {
            crowd.leave(entity);
            let free = crowd.free_rows.get_mut(&rows).and_then(Vec::pop);
            let pose = free.unwrap_or_else(|| {
                crowd.rows += rows;
                // Bones begin after the row in front of them.
                crowd.rows - rows + 1
            });
            let place = crowd.free.pop().unwrap_or_else(|| {
                crowd.characters.push(Character::default());
                crowd.characters.len() as u32 - 1
            });
            let known = Known {
                place,
                pose,
                rows,
                is_hero: None,
                switches: 0.0,
            };
            crowd.of.insert(entity, known);
        }
        let pose = Posed(crowd.of[&entity].pose);
        if posed != Some(&pose) {
            commands.entity(entity).insert(pose);
        }
    }
    for entity in gone {
        // Some have only got another shape.
        if !crowd.of.contains_key(&entity)
            && let Ok(mut entity) = commands.get_entity(entity)
        {
            entity.try_remove::<Posed>();
        }
    }
}

/// Only faces that are near enough are worked out.
pub(crate) fn watch_faces(
    world: &mut World,
    faces: &mut QueryState<(&mut Face, &MeshInstance, &Sector, &Transform)>,
) {
    let size = world.get_resource::<Screen>().map(|s| s.size);
    let size = size.filter(|size| !size.contains(&0));
    let Some(view) = size.and_then(|size| View::of_frame(world, size)) else {
        return;
    };
    world.resource_scope(|world, scene: Mut<Scene>| {
        for (mut face, &MeshInstance(mesh), sector, transform) in faces.iter_mut(world) {
            let (center, radius) = scene.bounds(mesh);
            let center = transform.translation + transform.rotation * (center * transform.scale);
            let size = transform.scale.abs().max_element();
            let is_seen = view.sees(*sector, center, radius * size * 1.5)
                && view.pixels(*sector, center, radius * size * 2.0) > FACE;
            if face.is_watched() != is_seen {
                face.set_watched(is_seen);
            }
        }
    });
}

/// Writes down what all faces show between the last two ticks.
pub(crate) fn show_faces(
    mut crowd: ResMut<Crowd>,
    scene: Res<Scene>,
    frame: Res<FrameTime>,
    faces: Query<(Entity, &Face, &MeshInstance), Without<Hidden>>,
) {
    let crowd = &mut *crowd;
    crowd.faces.clear();
    for (entity, face, &MeshInstance(mesh)) in &faces {
        let Some(place) = crowd.of.get(&entity).map(|k| k.place) else {
            continue;
        };
        let [before, after] = face.weights();
        let is_seen =
            face.is_watched() && [before, after].iter().any(|w| w.iter().any(|v| *v != 0.0));
        let head = scene.shape_head(mesh).filter(|_| is_seen);
        // The renderer and the movements have read the same file in the same way.
        let names = scene.rig(mesh).map(|rig| &rig.shapes);
        let order = |name: &String| face.motions().shapes.iter().position(|n| n == name);
        let mut character = crowd.characters[place as usize];
        character.face = 0;
        if let (Some(head), Some(names)) = (head, names) {
            if crowd.faces.is_empty() {
                // 0 is nobody.
                crowd.faces.push(0);
            }
            crowd.faces.extend(head);
            character.face = crowd.faces.len() as u32;
            let same = *names == face.motions().shapes;
            crowd
                .faces
                .extend(names.iter().enumerate().map(|(i, name)| {
                    let i = if same { Some(i) } else { order(name) };
                    let weight =
                        i.map_or(0.0, |i| before[i] + (after[i] - before[i]) * frame.fraction);
                    weight.to_bits()
                }));
        }
        crowd.write(place, character);
    }
}

/// One who is no longer a hero is written down again.
pub(crate) fn come_down(gone: On<Remove<Figure>>, mut all: Query<&mut Animator>) {
    if let Ok(mut animator) = all.get_mut(gone.entity) {
        animator.set_changed();
    }
}

/// Only those who may be in the picture are worked out, and those who are far away less often.
/// Others go on without a pose.
pub(crate) fn watch(
    world: &mut World,
    figures: &mut QueryState<(&mut Figure, &MeshInstance, &Sector, &Transform)>,
) {
    let size = world.get_resource::<Screen>().map(|s| s.size);
    let size = size.filter(|size| !size.contains(&0));
    let view = size.and_then(|size| View::of_frame(world, size));
    let Some(view) = view else {
        return;
    };
    let tick = world.resource::<TickTime>().delta.as_secs_f32();
    let paces = PACES.map(|pace| (pace / tick.max(1e-3)).round().clamp(1.0, 8.0) as u8);
    world.resource_scope(|world, scene: Mut<Scene>| {
        for (mut figure, &MeshInstance(mesh), sector, transform) in figures.iter_mut(world) {
            let (center, radius) = scene.bounds(mesh);
            let center = transform.translation + transform.rotation * (center * transform.scale);
            let size = transform.scale.abs().max_element();
            // More than is seen, because the pose comes only with the next tick.
            let is_seen = view.sees(*sector, center, radius * size * 1.5 + 1.0);
            if figure.is_watched() != is_seen {
                figure.set_watched(is_seen);
            }
            let tall = figure.plan().motions().size() * size;
            let pixels = view.pixels(*sector, center, tall);
            let pace = match pixels {
                p if p > SMALL[0] => 1,
                p if p > SMALL[1] => paces[0],
                _ => paces[1],
            };
            if figure.pace() != pace {
                figure.set_pace(pace);
            }
        }
    });
}

/// Writes down what everybody does, after the scene has given them their places.
pub(crate) fn tell(
    mut crowd: ResMut<Crowd>,
    ticks: Res<TickTime>,
    frame: Res<FrameTime>,
    instances: Res<Instances>,
    news: Query<Moving, (News, Without<Figure>)>,
    all: Query<Moving, (Without<Hidden>, Without<Figure>)>,
    (heroes, new_heroes): (Query<Hero, Without<Hidden>>, Query<(), Changed<Figure>>),
) {
    let crowd = &mut *crowd;
    // Things are shown between the last two ticks, and movements with them.
    let tick = ticks.delta.as_secs_f64();
    let now = seconds(&ticks) - tick * f64::from(1.0 - frame.fraction);
    let is_old = (now - crowd.refreshed).abs() > REFRESH;
    if is_old {
        crowd.refreshed = now;
    }
    let old = is_old.then(|| all.iter()).into_iter().flatten();
    for (entity, animator, &MeshInstance(mesh), _) in news.iter().chain(old) {
        let key = (mesh, Arc::as_ptr(animator.motions()) as usize);
        let (Some(known), Some(loaded)) = (crowd.of.get_mut(&entity), crowd.loaded.get(&key))
        else {
            continue;
        };
        let (Some(slot), Some(&[samples, steps, stride])) =
            (instances.id(entity), loaded.motions.get(animator.motion()))
        else {
            continue;
        };
        let speed = f64::from(animator.speed().abs());
        let length = f64::from(animator.motions().all[animator.motion()].length);
        let (changed, fade) = animator.fade();
        // Something that has no length stands still.
        let period = ((length / speed * UNIT) as u32).min(i32::MAX as u32);
        let mut start = animator.start();
        let age = ((now - start) * UNIT) as i64;
        if age > (REFRESH * UNIT) as i64 && period > 0 {
            // The same part of the movement, but not days ago.
            let period = i64::from(period);
            let skipped = if animator.is_loop() {
                age / period * period
            } else {
                (age - period).max(0)
            };
            start += skipped as f64 / UNIT;
        }
        let faded = (changed + f64::from(fade)).max(now - 1.0);
        let (faded, fade) = match known.switch(false, now) {
            Some(end) if end > faded => (end, SWITCH as f32),
            _ => (faded, fade),
        };
        let character = Character {
            slot: slot.slot(),
            pose: known.pose,
            rig: loaded.rig,
            flags: (u32::from(animator.is_loop()) * LOOPS)
                | (u32::from(animator.speed() < 0.0) * BACKWARDS),
            samples,
            steps,
            start: units(start),
            period,
            fade_end: units(faded),
            fade: units(f64::from(fade)),
            stride,
            face: crowd.characters[known.place as usize].face,
        };
        let place = known.place;
        crowd.write(place, character);
    }
    if !new_heroes.is_empty() {
        crowd.bring(now, &instances, heroes.iter());
    }
    crowd.now = Now {
        time: units(now),
        count: crowd.characters.len() as u32,
        fraction: frame.fraction,
        frame: crowd.now.frame.wrapping_add(1),
        // On a slow machine everybody is worked out in each frame, or they would stutter.
        paces: PACES.map(|pace| {
            let each = frame.delta.as_secs_f32().max(1e-3);
            ((pace / each).round() as u32).clamp(1, 8)
        }),
        padding: [0; 2],
    };
}

/// What the GPU has.
#[derive(Resource)]
pub(crate) struct OnGpu {
    pipeline: wgpu::ComputePipeline,
    now: wgpu::Buffer,
    rigs: wgpu::Buffer,
    characters: wgpu::Buffer,
    heroes: wgpu::Buffer,
}

fn buffer(gpu: &Gpu, label: &str, size: u64) -> wgpu::Buffer {
    gpu.device.create_buffer(&wgpu::BufferDescriptor {
        label: Some(label),
        size: size.max(256),
        usage: wgpu::BufferUsages::STORAGE | wgpu::BufferUsages::COPY_DST,
        mapped_at_creation: false,
    })
}

pub(crate) fn start(gpu: Res<Gpu>, mut graph: ResMut<RenderGraph>, mut commands: Commands) {
    let module = gpu.shader("crowd", &[SCENE_WGSL, SHADE_WGSL, wgsl!("crowd.wgsl")]);
    let pipeline = gpu
        .device
        .create_compute_pipeline(&wgpu::ComputePipelineDescriptor {
            label: Some("crowd"),
            layout: None,
            module: &module,
            entry_point: Some("crowd"),
            compilation_options: Default::default(),
            cache: None,
        });
    commands.insert_resource(OnGpu {
        pipeline,
        now: gpu.device.create_buffer(&wgpu::BufferDescriptor {
            label: Some("crowd time"),
            size: size_of::<Now>() as u64,
            usage: wgpu::BufferUsages::UNIFORM | wgpu::BufferUsages::COPY_DST,
            mapped_at_creation: false,
        }),
        rigs: buffer(&gpu, "rigs", 0),
        characters: buffer(&gpu, "characters", 0),
        heroes: buffer(&gpu, "heroes", 0),
    });
    graph.add(
        Pass::new("animation")
            .after(CULL_PASS)
            .before(OPAQUE_PASS)
            .always()
            .run(|world, cx| {
                let crowd = world.resource::<Crowd>();
                if crowd.of.is_empty() {
                    return;
                }
                let on_gpu = world.resource::<OnGpu>();
                let scene = world.resource::<SceneBuffers>();
                let [view, instances, sectors] = scene.seen();
                let all = [
                    view,
                    instances,
                    sectors,
                    scene.poses(),
                    &on_gpu.rigs,
                    &on_gpu.characters,
                    &on_gpu.now,
                    &on_gpu.heroes,
                ];
                let mut binding = 0..;
                let entries = all.map(|buffer| wgpu::BindGroupEntry {
                    binding: binding.next().expect("there are enough numbers"),
                    resource: buffer.as_entire_binding(),
                });
                let group = cx.gpu.device.create_bind_group(&wgpu::BindGroupDescriptor {
                    label: Some("crowd"),
                    layout: &on_gpu.pipeline.get_bind_group_layout(0),
                    entries: &entries,
                });
                let timing = cx.compute_timing();
                let mut pass = cx.encoder.begin_compute_pass(&wgpu::ComputePassDescriptor {
                    label: Some("animation"),
                    timestamp_writes: timing,
                });
                pass.set_pipeline(&on_gpu.pipeline);
                pass.set_bind_group(0, &group, &[]);
                pass.dispatch_workgroups(crowd.now.count.div_ceil(64), 1, 1);
            }),
    );
}

/// Sends what is new.
pub(crate) fn send(
    gpu: Res<Gpu>,
    mut crowd: ResMut<Crowd>,
    mut on_gpu: ResMut<OnGpu>,
    mut scene: ResMut<SceneBuffers>,
) {
    if crowd.of.is_empty() && crowd.changed.is_none() {
        return;
    }
    if std::mem::take(&mut crowd.has_new_rigs) {
        let bytes: &[u8] = bytemuck::cast_slice(&crowd.rigs);
        if on_gpu.rigs.size() < bytes.len() as u64 {
            let size = (bytes.len() as u64).next_power_of_two();
            on_gpu.rigs = buffer(&gpu, "rigs", size);
        }
        gpu.queue.write_buffer(&on_gpu.rigs, 0, bytes);
    }
    scene.reserve_poses(&gpu, crowd.rows);
    if !crowd.faces.is_empty() {
        scene.set_faces(&gpu, &crowd.faces);
    }
    let each = size_of::<Character>() as u64;
    if let Some([low, high]) = crowd.changed.take() {
        let size = crowd.characters.len() as u64 * each;
        let mut range = low as usize..high as usize;
        if on_gpu.characters.size() < size {
            on_gpu.characters = buffer(&gpu, "characters", size.next_power_of_two());
            range = 0..crowd.characters.len();
        }
        let start = range.start as u64 * each;
        let bytes = bytemuck::cast_slice(&crowd.characters[range]);
        gpu.queue.write_buffer(&on_gpu.characters, start, bytes);
    }
    if std::mem::take(&mut crowd.has_new_heroes) {
        let bytes: &[u8] = bytemuck::cast_slice(&crowd.heroes);
        if on_gpu.heroes.size() < bytes.len() as u64 {
            let size = (bytes.len() as u64).next_power_of_two();
            on_gpu.heroes = buffer(&gpu, "heroes", size);
        }
        gpu.queue.write_buffer(&on_gpu.heroes, 0, bytes);
    }
    gpu.queue
        .write_buffer(&on_gpu.now, 0, bytemuck::bytes_of(&crowd.now));
}
