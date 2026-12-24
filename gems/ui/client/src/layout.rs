//! Where everything of the interface is.

use std::collections::HashMap;
use std::path::Path;
use std::sync::Arc;

use astra_core::{FontFamily, FontWeight, TextAlign, TextStyle};
use astra_engine_client::ecs::query::QueryData;
use astra_engine_client::math::Vec3;
use astra_engine_client::prelude::{Camera, FrameTime, Sector, Smooth, Transform, *};
use astra_engine_client::render::{Hidden, Screen};
use astra_engine_client::scene::{Child, Inside as Children, Order};
use astra_text::{FontSystem, LayoutOptions, TextLayout};

use crate::parts::{
    Bar, Button, Field, Inside, Panel, Picture, Place, Scrolled, Slider, Switch, Text,
};

/// How many points a screen is high, or a little wider ones for its width.
const HEIGHT: f32 = 1080.0;
const WIDTH: f32 = 1440.0;

/// A text as it is drawn. Kept until the text changes.
#[derive(Component, Default)]
pub struct Shaped {
    pub(crate) lines: Option<Arc<TextLayout>>,
    /// The width at which its lines were broken.
    pub(crate) width: Option<f32>,
}

/// The fonts of the interface.
#[derive(Resource)]
pub(crate) struct Fonts {
    system: FontSystem,
    /// Whether the fonts of the computer are there too. Finding them takes a while, so only for
    /// texts that need them.
    has_all: bool,
    files: HashMap<Arc<Path>, Option<Vec<u8>>>,
    names: HashMap<Arc<Path>, FontFamily>,
}

const INTER: &[u8] = include_bytes!("../assets/InterVariable.ttf");

impl Default for Fonts {
    fn default() -> Self {
        let mut system = FontSystem::without_system_fonts();
        system.register_font(INTER.to_vec());
        Self {
            system,
            has_all: false,
            files: HashMap::new(),
            names: HashMap::new(),
        }
    }
}

/// Whether Inter has the letters of a text: Latin, Greek, Cyrillic, and signs.
fn is_common(text: &str) -> bool {
    text.chars()
        .all(|c| matches!(c, '\0'..='\u{52f}' | '\u{1e00}'..='\u{22ff}'))
}

impl Fonts {
    fn family(&mut self, file: Option<&Arc<Path>>) -> FontFamily {
        let inter = || FontFamily::named("Inter Variable");
        let Some(file) = file else { return inter() };
        if let Some(name) = self.names.get(file) {
            return name.clone();
        }
        let bytes = self.files.entry(Arc::clone(file)).or_insert_with(|| {
            let read = std::fs::read(file);
            if let Err(error) = &read {
                log::error!(file = %file.display(), "cannot read this font: {error}");
            }
            read.ok()
        });
        let names = bytes.clone().map(|b| self.system.register_font(b));
        let name = names.and_then(|n| n.first().map(|n| FontFamily::named(n)));
        let name = name.unwrap_or_else(inter);
        self.names.insert(Arc::clone(file), name.clone());
        name
    }

    pub fn shape(
        &mut self,
        text: &str,
        (size, is_bold, align): (f32, bool, f32),
        font: Option<&Arc<Path>>,
        width: Option<f32>,
    ) -> Arc<TextLayout> {
        if !self.has_all && !is_common(text) {
            self.has_all = true;
            self.system = FontSystem::new();
            self.system.register_font(INTER.to_vec());
            self.names.clear();
        }
        let weight = if is_bold {
            FontWeight::SEMI_BOLD
        } else {
            FontWeight::NORMAL
        };
        let mut style = TextStyle::new(self.family(font), size).with_weight(weight);
        // Scores and clocks do not tremble.
        style.tabular = true;
        let options = LayoutOptions {
            max_width: width,
            align: match align {
                0.0 => TextAlign::Start,
                1.0 => TextAlign::End,
                _ => TextAlign::Center,
            },
        };
        Arc::new(self.system.layout(text, &style, options))
    }
}

/// Everything that something of the interface can be.
#[derive(QueryData)]
pub(crate) struct Look {
    pub place: &'static Place,
    pub panel: Option<&'static Panel>,
    pub text: Option<&'static Text>,
    pub button: Option<&'static Button>,
    pub bar: Option<&'static Bar>,
    pub slider: Option<&'static Slider>,
    pub switch: Option<&'static Switch>,
    pub field: Option<&'static Field>,
    pub picture: Option<&'static Picture>,
    children: Option<&'static Children>,
}

/// One thing with its place. Parents are before their children, and what is behind comes first.
#[derive(Clone, Copy, Debug)]
pub(crate) struct Node {
    pub entity: Entity,
    /// Where it is, in points from the top left.
    pub corner: [f32; 2],
    pub size: [f32; 2],
    parent: Option<usize>,
    place: Place,
    /// Along which side its children follow each other.
    flow: Option<usize>,
    gap: f32,
    padding: f32,
    /// How large its own content is, such as a text.
    content: [f32; 2],
    /// How large its children are together, and the largest of them.
    sum: [f32; 2],
    most: [f32; 2],
    count: u16,
    fillers: u16,
    /// How large it would like to be.
    wish: [f32; 2],
    /// Where the next child goes, and what those get that take all room.
    next: f32,
    share: f32,
    /// Whether it scrolls, how far it is scrolled, and how much of it does not fit.
    pub scrolls: bool,
    pub by: f32,
    pub rest: f32,
    part: Option<f32>,
    /// The nearest one around it that scrolls.
    pub outer: Option<usize>,
}

impl Node {
    /// Along which side its children follow each other.
    pub fn flow(&self) -> usize {
        self.flow.unwrap_or(1)
    }
}

/// Where everything was in the last picture.
#[derive(Resource, Default)]
pub(crate) struct Laid {
    pub nodes: Vec<Node>,
    /// How many pixels a point has.
    pub scale: f32,
    roots: Vec<Root>,
    young: Vec<(Order, Entity)>,
}

struct Root {
    layer: i32,
    /// Far things first, and the screen last.
    near: f32,
    order: Order,
    entity: Entity,
    /// The point of the screen that it is over.
    over: Option<[f32; 2]>,
}

type RootData = (
    Entity,
    &'static Place,
    Option<&'static Child>,
    Option<&'static Order>,
    Option<(&'static Sector, &'static Transform)>,
    Option<&'static Smooth>,
);

type Seen<'a> = (
    &'a Camera,
    &'a Sector,
    &'a Transform,
    Option<&'a Smooth>,
    Option<&'a Elsewhere>,
);

type SaysOther = Or<(
    Changed<Text>,
    Changed<Button>,
    Changed<Switch>,
    Changed<Field>,
)>;

/// Forgets how texts were drawn that say something else now.
pub(crate) fn forget(mut texts: Query<&mut Shaped, SaysOther>) {
    for mut shaped in &mut texts {
        *shaped = Shaped::default();
    }
}

/// Turns places in the world into points of the screen.
struct Eye {
    place: (Sector, Transform),
    back: Quat,
    spread: [f32; 2],
    near: f32,
    area: [f32; 2],
}

impl Eye {
    /// The point, and how far away it is.
    fn point(&self, (sector, at): (Sector, Vec3)) -> Option<([f32; 2], f32)> {
        let way = at - self.place.1.translation + sector.way_from(self.place.0);
        let seen = self.back * way;
        if -seen.z <= self.near {
            return None;
        }
        let x = seen.x / -seen.z / self.spread[0];
        let y = seen.y / -seen.z / self.spread[1];
        // A little outside, as things have a size.
        (x.abs() < 1.2 && y.abs() < 1.2).then(|| {
            let [width, height] = self.area;
            let point = [(x + 1.0) / 2.0 * width, (1.0 - y) / 2.0 * height];
            (point, way.length())
        })
    }
}

#[allow(clippy::too_many_arguments)]
pub(crate) fn lay_out(
    screen: Res<Screen>,
    time: Res<FrameTime>,
    cameras: Query<Seen<'_>>,
    roots: Query<RootData, Without<Hidden>>,
    places: Query<(), With<Place>>,
    looks: Query<Look, Without<Hidden>>,
    orders: Query<&Order>,
    mut shaped: Query<&mut Shaped>,
    mut scrolled: Query<&mut Scrolled>,
    mut fonts: ResMut<Fonts>,
    mut laid: ResMut<Laid>,
) {
    let laid = &mut *laid;
    laid.nodes.clear();
    let [width, height] = screen.size.map(|side| side as f32);
    if !screen.has_overlay || width * height == 0.0 || places.is_empty() {
        return;
    }
    laid.scale = (height / HEIGHT).min(width / WIDTH);
    let area = [width / laid.scale, height / laid.scale];
    let eye = cameras
        .iter()
        .next()
        .map(|(camera, sector, transform, smooth, other)| {
            let now = (*sector, *transform);
            let place = smooth.map_or(now, |s| s.seen(now, time.fraction));
            let (camera, place) = other.map_or((camera, place), |other| {
                (&other.camera, (other.sector, other.transform))
            });
            let up = (camera.fov_y / 2.0).tan();
            Eye {
                place,
                back: place.1.rotation.inverse(),
                spread: [up * width / height, up],
                near: camera.near,
                area,
            }
        });

    laid.roots.clear();
    for (entity, place, child, order, at, smooth) in &roots {
        if child.is_some_and(|c| places.contains(c.parent())) {
            continue;
        }
        let mut root = Root {
            layer: place.layer,
            near: 0.0,
            order: order.copied().unwrap_or_default(),
            entity,
            over: None,
        };
        if let Some(reach) = place.over {
            let (Some(eye), Some((sector, transform))) = (&eye, at) else {
                continue;
            };
            let now = (*sector, *transform);
            let (sector, transform) = smooth.map_or(now, |s| s.seen(now, time.fraction));
            let point = eye.point((sector, transform.translation));
            let Some((point, _)) = point.filter(|(_, far)| *far <= reach) else {
                continue;
            };
            let far = point_distance(&eye.place, (sector, transform.translation));
            (root.near, root.over) = (-far, Some(point));
        }
        laid.roots.push(root);
    }
    laid.roots.sort_unstable_by(|a, b| {
        let front = a.layer.cmp(&b.layer).then(a.near.total_cmp(&b.near));
        front
            .then(a.order.cmp(&b.order))
            .then(a.entity.cmp(&b.entity))
    });

    let nodes = &mut laid.nodes;
    for root in &laid.roots {
        gather(nodes, &mut laid.young, &looks, &orders, root.entity, None);
    }
    for node in &mut *nodes {
        let Ok(look) = looks.get(node.entity) else {
            continue;
        };
        let width = (node.place.size[0] > 0.0).then_some(node.place.size[0]);
        node.content = content(&look, node.entity, width, &mut shaped, &mut fonts);
        if node.scrolls
            && let Ok(mut scrolled) = scrolled.get_mut(node.entity)
        {
            // It glides there, as a wheel goes in large steps.
            let elapsed = time.real.as_secs_f32();
            let left = scrolled.goal - scrolled.by;
            if elapsed == 0.0 || left.abs() < 0.5 {
                scrolled.by = scrolled.goal;
            } else {
                scrolled.by += left * (1.0 - (-24.0 * elapsed).exp());
            }
            // Whole pixels, so that letters stay sharp.
            node.by = (scrolled.by * laid.scale).round() / laid.scale;
            node.part = scrolled.part;
        }
    }
    measure(nodes, 0);
    arrange(nodes, 0, area, &laid.roots);
    // Lines are broken where they do not fit, and then there are more of them.
    for node in &mut *nodes {
        let is_wide = node.content[0] > node.size[0] + 0.5;
        let has_room = node.place.fills[0] || node.place.size[0] > 0.0;
        if (is_wide || has_room)
            && let Ok(look) = looks.get(node.entity)
            && look.text.is_some()
        {
            let width = Some(node.size[0]);
            node.content[1] = content(&look, node.entity, width, &mut shaped, &mut fonts)[1];
        }
    }
    measure(nodes, 1);
    arrange(nodes, 1, area, &laid.roots);
    for node in nodes.iter().filter(|n| n.scrolls) {
        let Ok(mut scrolled) = scrolled.get_mut(node.entity) else {
            continue;
        };
        if let Some(part) = scrolled.part.take() {
            scrolled.goal = part * node.rest;
            scrolled.by = scrolled.goal;
        }
        scrolled.goal = scrolled.goal.clamp(0.0, node.rest);
        scrolled.by = scrolled.by.clamp(0.0, node.rest);
    }
}

fn point_distance(eye: &(Sector, Transform), (sector, at): (Sector, Vec3)) -> f32 {
    (at - eye.1.translation + sector.way_from(eye.0)).length()
}

/// Puts something and what is inside of it on the list.
fn gather(
    nodes: &mut Vec<Node>,
    young: &mut Vec<(Order, Entity)>,
    looks: &Query<Look, Without<Hidden>>,
    orders: &Query<&Order>,
    entity: Entity,
    parent: Option<usize>,
) {
    let Ok(look) = looks.get(entity) else { return };
    let index = nodes.len();
    let panel = look.panel;
    let outer = parent.and_then(|p| match nodes[p].scrolls {
        true => Some(p),
        false => nodes[p].outer,
    });
    nodes.push(Node {
        entity,
        corner: [0.0; 2],
        size: [0.0; 2],
        parent,
        place: *look.place,
        flow: panel.and_then(|p| match p.inside {
            Inside::Freely => None,
            Inside::Row => Some(0),
            Inside::Column => Some(1),
        }),
        gap: panel.map_or(0.0, |p| p.gap),
        padding: panel.map_or(0.0, |p| p.padding),
        content: [0.0; 2],
        sum: [0.0; 2],
        most: [0.0; 2],
        count: 0,
        fillers: 0,
        wish: [0.0; 2],
        next: 0.0,
        share: 0.0,
        scrolls: panel.is_some_and(|p| p.scrolls && p.inside != Inside::Freely),
        by: 0.0,
        rest: 0.0,
        part: None,
        outer,
    });
    let Some(children) = look.children else {
        return;
    };
    // One list for all levels, so that nothing is allocated.
    let start = young.len();
    young.extend(
        children
            .iter()
            .map(|e| (orders.get(e).copied().unwrap_or_default(), e)),
    );
    young[start..].sort_unstable();
    let end = young.len();
    for i in start..end {
        gather(nodes, young, looks, orders, young[i].1, Some(index));
    }
    young.truncate(start);
}

/// How large the content of something is by itself.
fn content(
    look: &LookItem<'_, '_>,
    entity: Entity,
    width: Option<f32>,
    shaped: &mut Query<&mut Shaped>,
    fonts: &mut Fonts,
) -> [f32; 2] {
    let mut shape = |text: &str, style, font, width: Option<f32>| -> [f32; 2] {
        let Ok(mut shaped) = shaped.get_mut(entity) else {
            return [0.0; 2];
        };
        let shaped = shaped.bypass_change_detection();
        if shaped.lines.is_none() || shaped.width != width {
            shaped.lines = Some(fonts.shape(text, style, font, width));
            shaped.width = width;
        }
        let size = shaped.lines.as_ref().map(|l| l.size()).unwrap_or_default();
        [size.width.ceil(), size.height]
    };
    if let Some(text) = look.text {
        let style = (text.size, text.is_bold, text.align);
        return shape(&text.text, style, text.font.as_ref(), width);
    }
    if let Some(button) = look.button {
        let [x, y] = shape(&button.text, (button.size, true, 0.5), None, None);
        return [x + button.size * 1.8, y + button.size * 0.9];
    }
    if let Some(switch) = look.switch {
        let [x, y] = shape(&switch.text, (switch.size, false, 0.0), None, None);
        let [wide, high] = switch_size(switch.size);
        let gap = if x > 0.0 { switch.size * 0.6 } else { 0.0 };
        return [wide + gap + x, y.max(high)];
    }
    if let Some(field) = look.field {
        let text = if field.text.is_empty() {
            &field.hint
        } else {
            &field.text
        };
        shape(text, (field.size, false, 0.0), None, None);
        return [360.0, field.size * 1.9];
    }
    if let Some(picture) = look.picture {
        let size = picture.image.as_ref().map_or([128; 2], |(_, size)| *size);
        return size.map(|side| side as f32);
    }
    match (look.bar, look.slider) {
        (Some(_), _) => [280.0, 22.0],
        (_, Some(_)) => [280.0, 30.0],
        _ => [0.0; 2],
    }
}

/// The size of the part of a switch that moves, for letters of a size.
pub(crate) fn switch_size(letters: f32) -> [f32; 2] {
    [letters * 1.9, letters * 1.1]
}

/// How large everything wants to be along an axis, from the inside out.
fn measure(nodes: &mut [Node], axis: usize) {
    for i in (0..nodes.len()).rev() {
        let node = &mut nodes[i];
        let own = node.place.size[axis];
        let inside = if node.flow == Some(axis) {
            node.sum[axis] + node.gap * f32::from(node.count.saturating_sub(1))
        } else {
            node.most[axis]
        };
        let inside = if node.count > 0 {
            inside + 2.0 * node.padding
        } else {
            0.0
        };
        let wish = if own > 0.0 {
            own
        } else if node.scrolls && node.flow == Some(axis) && node.place.fills[axis] {
            // It takes the room that there is, and not what all of it needs.
            2.0 * node.padding
        } else {
            node.content[axis].max(inside)
        };
        node.wish[axis] = wish;
        node.fillers = 0;
        let offset = node.place.offset[axis];
        let Some(parent) = node.parent else { continue };
        let above = &mut nodes[parent];
        let needs = if above.flow == Some(axis) {
            wish
        } else {
            wish + offset.abs()
        };
        above.sum[axis] += wish;
        above.most[axis] = above.most[axis].max(needs);
        // They are the same for both axes.
        above.count += u16::from(axis == 0);
    }
    for i in 0..nodes.len() {
        if let (Some(parent), true) = (nodes[i].parent, nodes[i].place.fills[axis]) {
            nodes[parent].fillers += 1;
        }
    }
}

/// Where everything is along an axis, from the outside in.
fn arrange(nodes: &mut [Node], axis: usize, area: [f32; 2], roots: &[Root]) {
    let mut roots = roots.iter();
    for i in 0..nodes.len() {
        let node = nodes[i];
        let (at, offset) = (node.place.at[axis], node.place.offset[axis]);
        let wish = node.wish[axis];
        let is_free = node.scrolls && node.flow == Some(axis) && node.place.size[axis] <= 0.0;
        // What scrolls is never larger than its room.
        let within = |room: f32| {
            let most = (room - 2.0 * offset.abs()).max(0.0);
            if is_free { wish.min(most) } else { wish }
        };
        // The room that it is in: where it begins, how long it is.
        let (corner, size) = match node.parent {
            None => {
                // The list has everything that was found, in the same order.
                let root = roots.by_ref().find(|r| r.entity == node.entity);
                if let Some(point) = root.and_then(|r| r.over) {
                    (point[axis] - wish / 2.0 + offset, wish)
                } else {
                    let wish = within(area[axis]);
                    settle(0.0, area[axis], (at, offset), wish, node.place.fills[axis])
                }
            }
            Some(parent) => {
                let above = &mut nodes[parent];
                let start = above.corner[axis] + above.padding;
                let room = (above.size[axis] - 2.0 * above.padding).max(0.0);
                if above.flow == Some(axis) {
                    let size = if node.place.fills[axis] {
                        wish + above.share
                    } else {
                        wish
                    };
                    let corner = above.next;
                    above.next += size + above.gap;
                    (corner, size)
                } else {
                    settle(
                        start,
                        room,
                        (at, offset),
                        within(room),
                        node.place.fills[axis],
                    )
                }
            }
        };
        let node = &mut nodes[i];
        node.corner[axis] = corner;
        node.size[axis] = size;
        if node.flow == Some(axis) {
            let gaps = node.gap * f32::from(node.count.saturating_sub(1));
            let free = size - 2.0 * node.padding - gaps - node.sum[axis];
            node.next = corner + node.padding;
            node.share = free.max(0.0) / f32::from(node.fillers.max(1));
            if node.scrolls {
                node.rest = (-free).max(0.0);
                let by = node.part.map_or(node.by, |part| part * node.rest);
                node.by = by.clamp(0.0, node.rest);
                node.next -= node.by;
            }
        }
    }
}

/// Within a room of its own.
fn settle(start: f32, room: f32, (at, offset): (f32, f32), wish: f32, fills: bool) -> (f32, f32) {
    if fills {
        return (start + offset, (room - 2.0 * offset).max(0.0));
    }
    let inwards = if at == 1.0 { -offset } else { offset };
    (start + (room - wish) * at + inwards, wish)
}
