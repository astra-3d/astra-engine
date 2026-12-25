//! What lies over the scene: looking around, selecting, handles for what is selected, icons for
//! what has no shape, and the axes in the corner.

use crate::document::{Document, Tool};
use crate::eye::Eye;
use crate::held::{Spot, Stroke};
use crate::lens::{LONG, Lens, far};
use crate::look::{self, AXES, IconText};
use crate::parts::changing;
use crate::view::Side;
use astra::layout::{Extent, SizeHint};
use astra::reactive::untrack;
use astra::render::Border;
use astra::ui::{
    ArrangeCx, Element, Event, EventCx, MeasureCx, PaintCx, Propagation, Role, Widget,
};
use astra::widgets::{Dropdown, TextCache};
use astra::{Color, CursorIcon, Key, NamedKey, Point, PointerButton, Rect, Vec2};
use astra_engine_client::math::{Affine3A, Quat};
use astra_engine_client::prelude::Vec3;
use astra_engine_client::scene::{CAMERA, LIGHT, Object, ObjectId, Place, SHAPE, SUN, SceneFile};
use std::collections::{BTreeSet, HashMap};
use std::f32::consts::TAU;
use std::time::Duration;

/// The key of the part of the interface gem that says where something is on the screen.
pub const PLACE: &str = "place";
const ALONG: [Vec3; 3] = [Vec3::X, Vec3::Y, Vec3::Z];
const NAMES: [&str; 3] = ["X", "Y", "Z"];
/// How near the pointer has to be to a handle, in pixels.
const NEAR: f32 = 8.;
/// Pieces of a ring.
const ROUND: u8 = 48;
/// The steps of handles: metres, degrees, and shares of the size.
const STEPS: [f32; 3] = [0.5, 15., 0.1];

pub fn hands(document: Document) -> Element {
    let sight = document.sight;
    let tools = [
        (Tool::Move, look::MOVE, "Move  ·  W"),
        (Tool::Turn, look::TURN, "Turn  ·  E"),
        (Tool::Size, look::SIZE, "Size  ·  R"),
    ];
    let tools = tools.map(|(t, icon, name)| {
        changing(move || (icon, sight.has(t)), name, move |_| sight.take(t))
    });
    let switches = [
        (sight.snap, look::SNAP, "Move, turn and size in steps"),
        (
            sight.world,
            look::WORLD,
            "Handles along the world, not the object",
        ),
    ];
    let switches = switches.map(|(on, icon, name)| {
        changing(
            move || (icon, on.get()),
            name,
            move |_| on.update(|v| *v = !*v),
        )
    });
    let hands = Hands {
        document,
        rested: 0.,
        drag: None,
        over: None,
        spot: None,
        flying: BTreeSet::new(),
        time: None,
        texts: Default::default(),
        signs: HashMap::new(),
    };
    Element::new(hands).children(tools).children(switches)
}

/// Where a place of the window is in the scene: on what is there, or else on the floor.
pub fn ground(document: Document, p: Point) -> Option<Vec3> {
    let lens = Lens {
        eye: document.sight.eye.get_untracked(),
        area: document.sight.area.get_untracked(),
    };
    let (from, way) = (lens.eye.position(), lens.ray(p));
    if let Some((_, far)) = document.stage(|s| s.cast(from, way)) {
        return Some(from + way * far);
    }
    let far = -from.y / way.y;
    // Not at the horizon, where nobody would find it again.
    (far.is_finite() && far > 0. && far < lens.eye.distance * 20.).then(|| from + way * far)
}

/// What a handle does to an object: a new place, or one in the world.
type Change = Box<dyn Fn(&Place, Affine3A) -> Result<Place, Affine3A>>;

/// What is selected, as far as it can be taken hold of.
struct Thing {
    place: Vec3,
    turn: Quat,
}
impl Thing {
    fn selected(document: Document) -> Option<Self> {
        let id = document.active()?;
        let scene = document.scene();
        if (scene.get(id)).is_some_and(|o| is_interface(&scene, o) && !is_over(o)) {
            return None;
        }
        let world = scene.in_world(id);
        let (_, turn, place) = world.to_scale_rotation_translation();
        let turn = turn.normalize();
        (turn.is_finite() && place.is_finite()).then_some(Self { place, turn })
    }
    fn axis(&self, i: usize, tool: Tool, world: bool) -> Vec3 {
        // Sizes only go along the axes of the object itself.
        if world && tool != Tool::Size {
            ALONG[i]
        } else {
            self.turn * ALONG[i]
        }
    }
    /// The lines of a handle.
    fn handle(&self, tool: Tool, axis: Vec3, lens: Lens) -> Option<Vec<Point>> {
        let reach = lens.reach(self.place);
        let points: Vec<_> = match tool {
            Tool::Move | Tool::Size => vec![self.place, self.place + axis * reach],
            Tool::Turn => {
                let side = axis.any_orthonormal_vector();
                let other = axis.cross(side);
                let at = |j: u8| {
                    let (s, c) = (f32::from(j) / f32::from(ROUND) * TAU).sin_cos();
                    self.place + (side * c + other * s) * reach * 0.8
                };
                (0..=ROUND).map(at).collect()
            }
        };
        points.into_iter().map(|p| lens.at(p)).collect()
    }
}
/// A handle that is pulled.
struct Pull {
    /// None for the one in the middle.
    axis: Option<usize>,
    along: Vec3,
    /// In the middle of what is moved.
    pivot: Vec3,
    /// What the pointer changes by going one pixel to the right and one down.
    by: Vec2,
    /// For rings: their middle, 1 or -1 for the way round, and how far it went.
    ring: Option<(Point, f32, f32)>,
    last: Point,
    from: Point,
    /// Everything that is moved, as it was.
    start: Vec<(ObjectId, Place, Affine3A)>,
}
/// What the pointer does.
enum Drag {
    /// Looks around, moves along, or goes around what is looked at. It is a click until the
    /// pointer has gone a little.
    Eye(Go, Point, f32),
    /// Selects what is in a rectangle.
    Area(Point, Point),
    Handle(Box<Pull>),
    Stroke(Stroke),
}
#[derive(Clone, Copy, PartialEq)]
enum Go {
    Look,
    Along,
    Around,
}
/// So many seconds after a touch, a brush that sprays touches again.
const AGAIN: f32 = 0.04;
struct Hands {
    document: Document,
    /// Seconds since a brush that sprays has touched something.
    rested: f32,
    drag: Option<Drag>,
    /// The handle under the pointer. The one in the middle is 3.
    over: Option<usize>,
    /// Where the pointer is on something, while it holds what a panel gave it.
    spot: Option<Spot>,
    /// Keys that move the eye while it looks around.
    flying: BTreeSet<char>,
    time: Option<Duration>,
    texts: [TextCache; 3],
    signs: HashMap<String, IconText>,
}
/// The middle of the axes in the corner.
fn corner(r: Rect) -> Point {
    Point::new(r.max.x - 48., r.y() + 48.)
}
/// The balls at the ends of the axes, the farthest first: where, which axis, and if it is
/// the positive end.
fn balls(eye: Eye, r: Rect) -> [(Point, usize, bool); 6] {
    let [right, up, forward] = eye.axes();
    let mut all = [0, 1, 2, 3, 4, 5].map(|i| {
        let along = if i < 3 { ALONG[i] } else { -ALONG[i - 3] };
        let by = Vec2::new(along.dot(right), -along.dot(up)) * 28.;
        (along.dot(forward), (corner(r) + by, i % 3, i < 3))
    });
    all.sort_by(|a, b| b.0.total_cmp(&a.0));
    all.map(|(_, ball)| ball)
}
/// Whether an object is a part of the interface, or only has scripts and holds nothing but such
/// parts. Then it has no place in the world, except if it is [`over`](is_over) one.
pub fn is_interface(scene: &SceneFile, object: &Object) -> bool {
    if object.part(PLACE).is_some() {
        return true;
    }
    // Types have capital letters, and only scripts are types.
    let mut parts = object.parts.iter();
    if !parts.all(|p| p.kind.starts_with(char::is_uppercase)) {
        return false;
    }
    let inside = scene.objects().iter();
    let mut inside = inside.filter(|o| o.parent == Some(object.id)).peekable();
    inside.peek().is_some() && inside.all(|o| o.part(PLACE).is_some() && !is_over(o))
}
/// Whether it is a part of the interface over a place in the world, like a name.
fn is_over(object: &Object) -> bool {
    let place = object.part(PLACE);
    place.is_some_and(|p| p.settings.contains_key("on"))
}
impl Hands {
    /// Whether a stroke goes on that touches also while the pointer rests.
    fn sprays(&self) -> bool {
        let held = self.document.sight.held.get_untracked();
        matches!(self.drag, Some(Drag::Stroke(_))) && held.is_some_and(|(_, held)| held.goes_on())
    }
    fn lens(&self, area: Rect) -> Lens {
        Lens {
            eye: self.document.sight.eye.get(),
            area,
        }
    }
    fn axes(&self, thing: &Thing) -> [Vec3; 3] {
        let (tool, world) = (
            self.document.sight.tool.get(),
            self.document.sight.world.get(),
        );
        [0, 1, 2].map(|i| thing.axis(i, tool, world))
    }
    fn handle_at(&self, r: Rect, p: Point) -> Option<(Thing, usize)> {
        let thing = Thing::selected(self.document)?;
        let (lens, tool) = (self.lens(r), self.document.sight.tool.get());
        let middle = lens.at(thing.place)? - p;
        if tool != Tool::Turn && middle.x.hypot(middle.y) < NEAR {
            return Some((thing, 3));
        }
        let axes = self.axes(&thing);
        let all = (0..3).filter_map(|i| Some((far(&thing.handle(tool, axes[i], lens)?, p), i)));
        let (near, i) = all.min_by(|a, b| a.0.total_cmp(&b.0))?;
        (near <= NEAR).then_some((thing, i))
    }
    fn take(&self, thing: &Thing, i: usize, r: Rect, from: Point) -> Option<Pull> {
        let (lens, tool) = (self.lens(r), self.document.sight.tool.get());
        let middle = lens.at(thing.place)?;
        let reach = lens.reach(thing.place);
        let scene = self.document.now();
        let ids = scene.roots_of(&self.document.selected());
        let start = ids.into_iter().filter_map(|id| {
            let object = scene.get(id)?;
            Some((id, object.place, scene.in_world(id)))
        });
        let mut pull = Pull {
            axis: (i < 3).then_some(i),
            along: self.axes(thing).get(i).copied().unwrap_or_default(),
            pivot: thing.place,
            by: Vec2::ZERO,
            ring: None,
            last: from,
            from,
            start: start.collect(),
        };
        if tool == Tool::Turn {
            let to = pull.along.dot(lens.eye.axes()[2]);
            pull.ring = Some((middle, if to < 0. { 1. } else { -1. }, 0.));
        } else if i == 3 {
            // To the right and up is larger.
            pull.by = Vec2::new(1., -1.) * (1. / LONG);
        } else {
            let way = lens.at(thing.place + pull.along * reach)? - middle;
            let long = way.x * way.x + way.y * way.y;
            // It points at the eye, so no movement would be along it.
            if long < 25. {
                return None;
            }
            let whole = if tool == Tool::Size { 1. } else { reach };
            pull.by = way * (whole / long);
        }
        Some(pull)
    }
    fn pull(&mut self, r: Rect, p: Point, keys_snap: bool) {
        let document = self.document;
        let sight = document.sight;
        let tool = sight.tool.get_untracked();
        let snap = sight.snap.get_untracked() != keys_snap;
        let lens = untrack(|| self.lens(r));
        let Some(Drag::Handle(pull)) = &mut self.drag else {
            return;
        };
        let way = p - pull.from;
        let along = way.x * pull.by.x + way.y * pull.by.y;
        let step = |value: f32, step: f32| {
            if snap {
                (value / step).round() * step
            } else {
                value
            }
        };
        let change: Change = match tool {
            Tool::Turn => {
                if let Some((middle, sign, went)) = &mut pull.ring {
                    let angle = |p: Point| (middle.y - p.y).atan2(p.x - middle.x).to_degrees();
                    let turned = angle(p) - angle(pull.last);
                    // The short way round, bit by bit, so that it can go round more than once.
                    *went += (turned - (turned / 360.).round() * 360.) * *sign;
                }
                let went = pull.ring.map_or(0., |(_, _, went)| went);
                let angle = step((went * 10.).round() / 10., STEPS[1]).to_radians();
                let turn = Affine3A::from_translation(pull.pivot)
                    * Affine3A::from_quat(Quat::from_axis_angle(pull.along.normalize(), angle))
                    * Affine3A::from_translation(-pull.pivot);
                Box::new(move |_, world| Err(turn * world))
            }
            Tool::Move => {
                let by = if pull.axis.is_some() {
                    // As fine as a pixel, and not finer.
                    let fine = pull.by.x.hypot(pull.by.y).max(1e-6);
                    let digit = 10_f32.powf(fine.log10().floor());
                    pull.along * step((along / digit).round() * digit, STEPS[0])
                } else {
                    // In the plane of the picture.
                    let [right, up, _] = lens.eye.axes();
                    let pixel = lens.reach(pull.pivot) / LONG;
                    let by = (right * way.x - up * way.y) * pixel;
                    let digit = 10_f32.powf(pixel.max(1e-6).log10().floor());
                    let fine = by
                        .to_array()
                        .map(|v| step((v / digit).round() * digit, STEPS[0]));
                    Vec3::from(fine)
                };
                Box::new(move |_, world| Err(Affine3A::from_translation(by) * world))
            }
            Tool::Size => {
                let times = step(((1. + along) * 100.).round() / 100., STEPS[2]).max(0.01);
                let axis = pull.axis;
                Box::new(move |place, _| {
                    let mut place = *place;
                    for (i, scale) in place.scale.iter_mut().enumerate() {
                        if axis.is_none_or(|a| a == i) {
                            *scale = (*scale * times * 1e4).round() / 1e4;
                        }
                    }
                    Ok(place)
                })
            }
        };
        pull.last = p;
        let start = pull.start.clone();
        document.adjust("handle", |s| {
            for (id, place, world) in start {
                match change(&place, world) {
                    Ok(place) => {
                        if let Some(object) = s.get_mut(id) {
                            object.place = place;
                        }
                    }
                    Err(world) => {
                        s.place_in_world(id, world);
                        // What the handle does not touch keeps the numbers that it had.
                        if let Some(object) = s.get_mut(id) {
                            object.place.scale = place.scale;
                            if tool == Tool::Move {
                                object.place.rotation = place.rotation;
                                let tidy = |v: f32| (v * 1e4).round() / 1e4;
                                object.place.position = object.place.position.map(tidy);
                            }
                        }
                    }
                }
            }
        });
    }
    /// The icons of what has no shape: which, what for, where, and how far away.
    fn signs(&self, lens: Lens) -> Vec<(ObjectId, Option<String>, Point, f32)> {
        if !self.document.sight.signs.get() {
            return vec![];
        }
        let scene = self.document.scene();
        let tree = scene.tree();
        let signs = tree
            .iter()
            .filter(|b| b.is_on && b.object.part(SHAPE).is_none());
        // Empty objects are many, and only matter while one works with them.
        let active = self.document.active();
        let signs = signs.filter(|b| !b.object.parts.is_empty() || active == Some(b.object.id));
        let signs = signs.filter_map(|b| {
            let place = Vec3::from(b.world.translation);
            let at = lens.at(place).filter(|p| lens.area.contains(*p))?;
            if is_interface(&scene, b.object) {
                return None;
            }
            let kind = b.object.parts.first().map(|p| p.kind.clone());
            Some((b.object.id, kind, at, lens.depth(place)))
        });
        let mut signs: Vec<_> = signs.collect();
        signs.sort_by(|a, b| b.3.total_cmp(&a.3));
        signs
    }
    fn object_at(&self, r: Rect, p: Point) -> Option<ObjectId> {
        let lens = self.lens(r);
        // The nearest ones are drawn last.
        let signs = self.signs(lens);
        let sign = signs.iter().rev().find(|(_, _, at, _)| {
            let v = *at - p;
            v.x.hypot(v.y) < 12.
        });
        if let Some((id, ..)) = sign {
            return Some(*id);
        }
        let (from, way) = (lens.eye.position(), lens.ray(p));
        self.document.stage(|s| s.cast(from, way)).map(|(id, _)| id)
    }
    fn select_area(&self, r: Rect, a: Point, b: Point, add: bool) {
        let lens = self.lens(r);
        let area = Rect::new(a.x.min(b.x), a.y.min(b.y), a.x.max(b.x), a.y.max(b.y));
        let scene = self.document.now();
        let mut ids = if add {
            self.document.selected()
        } else {
            vec![]
        };
        for branch in scene.tree().iter().filter(|b| b.is_on) {
            let id = branch.object.id;
            // Its middle has to be in there, so that a floor is not always selected too.
            let at = lens.at(branch.world.translation.into());
            if at.is_some_and(|p| area.contains(p)) && !ids.contains(&id) {
                ids.push(id);
            }
        }
        self.document.select(ids);
    }
    fn change_eye(&self, by: impl Fn(&mut Eye)) {
        self.document.sight.eye.update(|eye| by(eye));
    }

    /// Lines that show what the parts of a selected object do.
    fn guides(&self, cx: &mut PaintCx<'_>, lens: Lens) {
        let Some(id) = self.document.active() else {
            return;
        };
        let Some(object) = self.document.object(id) else {
            return;
        };
        let world = self.document.scene().in_world(id);
        let (_, turn, place) = world.to_scale_rotation_translation();
        let turn = turn.normalize();
        let kinds = self.document.kinds();
        let mut draw = |points: &[Vec3], color: Color| {
            for pair in points.windows(2) {
                if let (Some(a), Some(b)) = (lens.at(pair[0]), lens.at(pair[1])) {
                    cx.list().line(a, b, 1.3, color);
                }
            }
        };
        let ring = |middle: Vec3, a: Vec3, b: Vec3| -> Vec<Vec3> {
            let at = |i: u8| {
                let (s, c) = (f32::from(i) / f32::from(ROUND) * TAU).sin_cos();
                middle + a * c + b * s
            };
            (0..=ROUND).map(at).collect()
        };
        let [x, y, z] = ALONG.map(|a| turn * a);
        for part in object.parts.iter().filter(|p| !p.off) {
            let Some(kind) = kinds.get(&part.kind) else {
                continue;
            };
            let set = kind.read(part);
            let color = look::part(kind.key).1.fade(0.75);
            match kind.key {
                LIGHT if set.choice("shines") == "In a cone" => {
                    let far = set.number("range");
                    for (key, fade) in [("outer", 1.), ("inner", 0.5)] {
                        let angle = set.number(key).min(89.).to_radians();
                        let (middle, wide) = (place - z * far * angle.cos(), far * angle.sin());
                        draw(&ring(middle, x * wide, y * wide), color.fade(fade));
                        if key == "outer" {
                            for side in [x, -x, y, -y] {
                                draw(&[place, middle + side * wide], color);
                            }
                        }
                    }
                }
                LIGHT => {
                    let far = set.number("range");
                    for (a, b) in [(x, y), (y, z), (z, x)] {
                        draw(&ring(place, a * far, b * far), color.fade(0.7));
                    }
                }
                SUN => {
                    let size = lens.reach(place) * 0.35;
                    draw(&ring(place, x * size, y * size), color);
                    for i in 0..8_u8 {
                        let (s, c) = (f32::from(i) / 8. * TAU).sin_cos();
                        let from = place + (x * c + y * s) * size;
                        draw(&[from, from - z * size * 4.], color);
                    }
                }
                CAMERA => {
                    // The shape of most screens.
                    let up = (set.number("view").to_radians() / 2.).tan();
                    let far = lens.reach(place) * 1.6;
                    let corners = [(-1., -1.), (1., -1.), (1., 1.), (-1., 1.), (-1., -1.)];
                    let corners = corners.map(|(a, b): (f32, f32)| {
                        place + (x * a * up * 16. / 9. + y * b * up - z) * far
                    });
                    draw(&corners, color);
                    for corner in &corners[..4] {
                        draw(&[place, *corner], color);
                    }
                }
                _ => {}
            }
        }
        for (key, lines) in self.document.stage(|s| s.outlines(id)) {
            let color = look::part(key).1.fade(0.85);
            for line in lines {
                let line: Vec<Vec3> = line.iter().map(|p| place + turn * *p).collect();
                draw(&line, color);
            }
        }
    }
}
/// Ends the stroke of what a panel gave the pointer.
fn rest(document: Document) {
    if let Some((_, held)) = document.sight.held.get_untracked() {
        held.rest();
    }
}
/// The line that goes beside another one, as seen from above.
fn beside(places: &[Vec3], far: f32) -> Vec<Vec3> {
    let at = |i: usize| {
        let (before, after) = (i.saturating_sub(1), (i + 1).min(places.len() - 1));
        let way = (places[after] - places[before])
            .with_y(0.)
            .normalize_or_zero();
        places[i] + Vec3::new(-way.z, 0., way.x) * far
    };
    (0..places.len()).map(at).collect()
}
fn dot(cx: &mut PaintCx<'_>, p: Point, radius: f32, color: Color) {
    let dot = Rect::from_xywh(p.x - radius, p.y - radius, 2. * radius, 2. * radius);
    cx.list().fill_rounded_rect(dot, radius, color);
}
impl Widget for Hands {
    fn mounted(&mut self, cx: &mut EventCx<'_>) {
        // Without this, keys reach nothing until somebody clicks.
        cx.request_focus();
    }
    fn measure(&mut self, _: &mut MeasureCx<'_>) -> SizeHint {
        SizeHint::new(Extent::expanding(0., 0.), Extent::expanding(0., 0.))
    }
    fn arrange(&mut self, cx: &mut ArrangeCx<'_>) {
        let r = cx.rect();
        for i in 0..cx.child_count() {
            // A line is between the tools and the switches.
            let more = if i > 2 { 7. } else { 0. };
            let y = r.y() + 14. + i as f32 * 28. + more;
            let place = Rect::from_xywh(r.x() + 14., y, 26., 26.);
            cx.place_child(i, if r.is_empty() { Rect::ZERO } else { place });
        }
    }
    fn paint(&mut self, cx: &mut PaintCx<'_>) {
        let r = cx.rect();
        if r.is_empty() {
            return;
        }
        if !self.flying.is_empty() {
            cx.request_animation();
        }
        let lens = self.lens(r);
        cx.list().push_clip(r);
        self.guides(cx, lens);
        let selection = self.document.selection.get();
        for (id, kind, at, _) in self.signs(lens) {
            let (icon, color) = match &kind {
                Some(kind) => look::part(kind),
                None => (look::OBJECT, look::LABEL),
            };
            let chosen = selection.contains(&id);
            let color = if chosen { Color::WHITE } else { color };
            let text = self.signs.entry(kind.unwrap_or_default()).or_default();
            text.paint(cx, icon, at, 24., color);
        }
        let held = self.document.sight.held.get();
        if let Some((_, held)) = &held {
            let (radius, color) = held.mark();
            if let Some((places, half)) = held.trail() {
                for side in [-half, 0., half] {
                    let strength = if side == 0. { 0.5 } else { 1. };
                    for pair in beside(&places, side).windows(2) {
                        if let (Some(a), Some(b)) = (lens.at(pair[0]), lens.at(pair[1])) {
                            cx.list().line(a, b, 4., Color::BLACK.fade(0.35 * strength));
                            cx.list().line(a, b, 2., Color::WHITE.fade(strength));
                        }
                    }
                }
            }
            if let Some(spot) = &self.spot {
                for line in spot.lines(self.document, lens, radius, held.core()) {
                    for pair in line.places.windows(2) {
                        let [(a, sees_a), (b, sees_b)] = [pair[0], pair[1]];
                        let (Some(a), Some(b)) = (lens.at(a), lens.at(b)) else {
                            continue;
                        };
                        // What is behind a hill is only a hint.
                        let seen = if sees_a && sees_b { 1.0 } else { 0.2 };
                        let strength = line.strength * seen;
                        // Seen on snow and on coal.
                        cx.list()
                            .line(a, b, 3.5, Color::BLACK.fade(0.35 * strength));
                        cx.list().line(a, b, 1.8, color.fade(strength));
                    }
                }
                if let Some(middle) = lens.at(spot.place) {
                    dot(cx, middle, 4.5, Color::BLACK.fade(0.5));
                    dot(cx, middle, 3., color);
                }
            }
        } else if let Some(thing) = Thing::selected(self.document) {
            let tool = self.document.sight.tool.get();
            let held = match &self.drag {
                Some(Drag::Handle(pull)) => Some(pull.axis.unwrap_or(3)),
                _ => self.over,
            };
            let axes = self.axes(&thing);
            for (i, color) in AXES.into_iter().enumerate() {
                let Some(line) = thing.handle(tool, axes[i], lens) else {
                    continue;
                };
                let color = if held == Some(i) { Color::WHITE } else { color };
                cx.list().polyline(&line, 2.5, color);
                let end = line[line.len() - 1];
                match tool {
                    Tool::Move => dot(cx, end, 5.5, color),
                    Tool::Size => {
                        let square = Rect::from_xywh(end.x - 5., end.y - 5., 10., 10.);
                        cx.list().fill_rect(square, color);
                    }
                    Tool::Turn => {}
                }
            }
            if let Some(middle) = lens.at(thing.place).filter(|_| tool != Tool::Turn) {
                let ink = if held == Some(3) {
                    Color::WHITE
                } else {
                    look::TITLE
                };
                let square = Rect::from_xywh(middle.x - 5., middle.y - 5., 10., 10.);
                cx.list().fill_rounded_rect(square, 2., look::CARD);
                cx.list()
                    .stroke_rounded_rect(square, 2., Border::new(1.5, ink));
            }
        }
        if let Some(Drag::Area(a, b)) = self.drag {
            let area = Rect::new(a.x.min(b.x), a.y.min(b.y), a.x.max(b.x), a.y.max(b.y));
            cx.list().fill_rect(area, look::SELECTED.fade(0.18));
            let edge = Border::new(1., look::EDGE);
            cx.list().stroke_rounded_rect(area, 0., edge);
        }
        cx.list().pop_clip();
        for back in [
            Rect::from_xywh(r.x() + 11., r.y() + 11., 32., 88.),
            Rect::from_xywh(r.x() + 11., r.y() + 102., 32., 60.),
        ] {
            cx.list().fill_rounded_rect(back, 5., look::CARD);
        }
        let middle = corner(r);
        for (p, axis, positive) in balls(lens.eye, r) {
            let color = AXES[axis];
            if positive {
                cx.list().line(middle, p, 2., color);
                dot(cx, p, 8., color);
                let text = self.texts[axis].get(cx.fonts(), NAMES[axis], &look::text(0.8));
                let size = text.size();
                let at = Point::new(p.x - size.width / 2., p.y - size.height / 2.);
                cx.list().text(at, &text, look::CARD);
            } else {
                dot(cx, p, 5., color.mix(look::CANVAS, 0.6));
            }
        }
    }
    fn event(&mut self, cx: &mut EventCx<'_>, event: &Event) -> Propagation {
        let (r, document) = (cx.rect(), self.document);
        let held = cx.modifiers();
        match event {
            Event::PointerDown {
                position,
                button,
                clicks,
            } => {
                cx.request_focus();
                let p = *position;
                let go = match button {
                    PointerButton::Primary if held.alt => Some(Go::Around),
                    PointerButton::Primary => None,
                    PointerButton::Secondary => Some(Go::Look),
                    _ => Some(Go::Along),
                };
                if let Some(go) = go {
                    self.drag = Some(Drag::Eye(go, p, 0.));
                    return Propagation::Stop;
                }
                let near = |(at, ..): &(Point, usize, bool)| {
                    let v = *at - p;
                    v.x.hypot(v.y) < 10.
                };
                let balls = untrack(|| balls(self.lens(r).eye, r));
                // The nearest ones are drawn last.
                if let Some((_, axis, positive)) = balls.iter().rev().find(|b| near(b)) {
                    Side::along(*axis, *positive).look(document);
                    return Propagation::Stop;
                }
                if document.sight.held.get_untracked().is_some() {
                    let lens = untrack(|| self.lens(r));
                    let stroke = untrack(|| Stroke::begin(document, lens, p, held.shift));
                    self.drag = stroke.map(Drag::Stroke);
                    (self.rested, self.time) = (0., None);
                    if self.sprays() {
                        cx.request_animation();
                    }
                    cx.request_paint();
                    return Propagation::Stop;
                }
                let handle = untrack(|| {
                    let (thing, i) = self.handle_at(r, p)?;
                    self.take(&thing, i, r, p)
                });
                if let Some(pull) = handle {
                    document.settle();
                    self.drag = Some(Drag::Handle(Box::new(pull)));
                } else if *clicks == 2 {
                    document.focus();
                } else {
                    self.drag = Some(Drag::Area(p, p));
                }
                cx.request_paint();
            }
            Event::PointerMove { position } => {
                let p = *position;
                let has_tool = document.sight.held.get_untracked().is_some();
                if has_tool && matches!(self.drag, None | Some(Drag::Stroke(_))) {
                    let lens = untrack(|| self.lens(r));
                    self.spot = untrack(|| Spot::find(document, lens, p));
                    if let Some(Drag::Stroke(stroke)) = &mut self.drag {
                        untrack(|| stroke.go(document, lens, p, held.shift));
                    }
                    cx.set_cursor(CursorIcon::Crosshair);
                    cx.request_paint();
                    return Propagation::Stop;
                }
                match &mut self.drag {
                    Some(Drag::Handle(_)) => {
                        self.pull(r, p, held.command() || held.ctrl);
                        cx.set_cursor(CursorIcon::Grabbing);
                    }
                    Some(Drag::Area(_, to)) => {
                        *to = p;
                        cx.request_paint();
                    }
                    Some(Drag::Eye(go, from, way)) => {
                        let by = p - *from;
                        // Hands shake a little when they click.
                        if *way == 0. && by.x.hypot(by.y) < 3. {
                            return Propagation::Stop;
                        }
                        *way += by.x.hypot(by.y);
                        *from = p;
                        let go = *go;
                        let high = r.height().max(1.);
                        self.change_eye(|eye| match go {
                            Go::Look => eye.look(-by.x * 0.004, by.y * 0.004),
                            Go::Along => eye.pan(by.x / high, by.y / high),
                            Go::Around => eye.orbit(-by.x * 0.008, by.y * 0.008),
                        });
                        cx.set_cursor(CursorIcon::Grabbing);
                    }
                    Some(Drag::Stroke(_)) => {}
                    None => {
                        let over = untrack(|| self.handle_at(r, p)).map(|(_, i)| i);
                        if over != self.over {
                            self.over = over;
                            cx.request_paint();
                        }
                        if over.is_some() {
                            cx.set_cursor(CursorIcon::Grab);
                        }
                    }
                }
            }
            Event::PointerUp { position, .. } => {
                let add = held.shift || held.command();
                match self.drag.take() {
                    Some(Drag::Area(from, _)) => {
                        let v = *position - from;
                        if v.x.hypot(v.y) > 4. {
                            untrack(|| self.select_area(r, from, *position, add));
                        } else {
                            match untrack(|| self.object_at(r, *position)) {
                                Some(id) if add => document.toggle(id),
                                Some(id) => document.select(vec![id]),
                                None if !add => document.select(vec![]),
                                None => {}
                            }
                        }
                    }
                    Some(Drag::Handle(_)) => document.settle(),
                    Some(Drag::Stroke(_)) => rest(document),
                    // A click with the other button opens the menu of what is there.
                    Some(Drag::Eye(Go::Look, at, 0.)) => {
                        let found = untrack(|| self.object_at(r, at));
                        let entries = untrack(|| match found {
                            Some(id) => {
                                if !document.selected().contains(&id) {
                                    document.select(vec![id]);
                                }
                                crate::bars::on_objects(document)
                            }
                            None => crate::bars::objects(document, ground(document, at)),
                        });
                        let at = Rect::from_xywh(at.x, at.y, 0., 0.);
                        Dropdown::new(entries).open_at(cx, at);
                    }
                    _ => {}
                }
                self.flying.clear();
                cx.request_paint();
            }
            Event::PointerLeave => {
                self.over = None;
                self.spot = None;
                cx.request_paint();
            }
            Event::WindowFocusLost | Event::FocusOut => {
                if let Some(Drag::Stroke(_)) = self.drag.take() {
                    rest(document);
                }
                self.flying.clear();
                cx.request_paint();
            }
            Event::Scroll { delta, .. } => {
                let steps = delta.zoom_steps();
                self.change_eye(|eye| eye.zoom(steps));
            }
            Event::AnimationFrame { elapsed } => {
                let before = self.time.replace(*elapsed);
                let time = before.map_or(0., |b| elapsed.saturating_sub(b).as_secs_f32());
                if self.sprays() {
                    self.rested += time;
                    if self.rested >= AGAIN {
                        self.rested = 0.;
                        let lens = untrack(|| self.lens(r));
                        if let Some(Drag::Stroke(stroke)) = &mut self.drag {
                            untrack(|| stroke.again(document, lens, held.shift));
                        }
                        cx.request_paint();
                    }
                    cx.request_animation();
                    return Propagation::Stop;
                }
                if self.flying.is_empty() {
                    self.time = None;
                    return Propagation::Stop;
                }
                let axis = |plus, minus| {
                    let on = |key| f32::from(u8::from(self.flying.contains(&key)));
                    on(plus) - on(minus)
                };
                let way = Vec3::new(axis('d', 'a'), axis('e', 'q'), axis('w', 's'));
                // Large scenes are crossed as quickly as small ones.
                let fast = if held.shift { 4. } else { 1. };
                let far = document.sight.eye.get_untracked().distance.clamp(2., 2000.);
                let by = way * (time.min(0.1) * fast * far);
                self.change_eye(|eye| eye.fly(by));
                cx.request_animation();
            }
            Event::Key(k) if !held.command() => {
                let looks = matches!(self.drag, Some(Drag::Eye(Go::Look, ..)));
                if let Key::Character(text) = &k.key {
                    let key = text.to_lowercase().chars().next().unwrap_or(' ');
                    if !k.pressed {
                        return if self.flying.remove(&key) {
                            Propagation::Stop
                        } else {
                            Propagation::Continue
                        };
                    }
                    if looks && "wasdqe".contains(key) {
                        // It is not a click any more.
                        if let Some(Drag::Eye(_, _, way)) = &mut self.drag {
                            *way += 1.;
                        }
                        self.flying.insert(key);
                        cx.request_animation();
                        cx.request_paint();
                        return Propagation::Stop;
                    }
                    let times = match key {
                        '[' => 1. / 1.2,
                        ']' => 1.2,
                        _ => return Propagation::Continue,
                    };
                    if let Some((_, held)) = document.sight.held.get_untracked() {
                        held.resize(times);
                        return Propagation::Stop;
                    }
                    return Propagation::Continue;
                }
                if !k.pressed {
                    return Propagation::Continue;
                }
                match &k.key {
                    Key::Named(NamedKey::ArrowLeft) => self.change_eye(|e| e.orbit(0.1, 0.)),
                    Key::Named(NamedKey::ArrowRight) => self.change_eye(|e| e.orbit(-0.1, 0.)),
                    Key::Named(NamedKey::ArrowUp) => self.change_eye(|e| e.orbit(0., 0.08)),
                    Key::Named(NamedKey::ArrowDown) => self.change_eye(|e| e.orbit(0., -0.08)),
                    Key::Named(NamedKey::Escape) => {
                        if document.sight.held.get_untracked().is_some() {
                            document.sight.leave();
                        } else {
                            document.select(vec![]);
                        }
                    }
                    _ => return Propagation::Continue,
                }
            }
            _ => return Propagation::Continue,
        }
        Propagation::Stop
    }
    fn accepts_focus(&self) -> bool {
        true
    }
    fn role(&self) -> Role {
        Role::Group
    }
    fn label(&self) -> Option<String> {
        Some("Scene view".into())
    }
}
