//! What lies over the character: its joints, the hands and feet that can be held, and handles
//! that turn and move them.

use std::f32::consts::TAU;

use ae_editor::astra::layout::{Extent, SizeHint};
use ae_editor::astra::reactive::untrack;
use ae_editor::astra::render::Border;
use ae_editor::astra::ui::{
    AccessItem, AccessState, Element, Event, EventCx, MeasureCx, PaintCx, Propagation, Role, Widget,
};
use ae_editor::astra::{Color, CursorIcon, Key, Point, PointerButton, Rect, Vec2};
use ae_editor::{LONG, Lens, far, kit};
use ae_gem_animation::{HANDLES, Spot};
use astra_engine_client::math::Quat;
use astra_engine_client::prelude::Vec3;

use super::edit::Control;
use super::work::{Tool, Work, joint};

const NEAR: f32 = 8.0;
const ALONG: [Vec3; 3] = [Vec3::X, Vec3::Y, Vec3::Z];
/// Pieces of a ring.
const ROUND: u8 = 48;

pub fn grips(work: Work) -> Element {
    Element::new(Grips {
        work,
        over: None,
        pull: None,
    })
}

#[derive(Clone, Debug, PartialEq)]
enum Over {
    /// An arrow or a ring.
    Axis(usize),
    /// The square in the middle, which moves along the picture.
    Free,
    Control(Control),
}

/// A handle that is pulled.
struct Pull {
    control: Control,
    over: Over,
    from: Point,
    last: Point,
    /// How it was at first.
    start: (Quat, Vec3),
    /// Metres along right and up of the picture, or along the axis, for a pixel.
    by: [(Vec3, Vec2); 2],
    /// For rings: the middle, 1 or -1 for the way round, and how far it went.
    ring: (Point, f32, f32),
    axis: Vec3,
}

struct Grips {
    work: Work,
    over: Option<Over>,
    pull: Option<Pull>,
}

/// The axes of a control. Joints turn around their own, and the rest goes along the model.
fn axes(control: &Control, tool: Tool, spot: Spot) -> [Vec3; 3] {
    if matches!(control, Control::Joint(_)) && tool == Tool::Turn {
        ALONG.map(|a| spot.rotation * a)
    } else {
        ALONG
    }
}

fn handle(lens: Lens, tool: Tool, at: Vec3, axis: Vec3) -> Option<Vec<Point>> {
    let reach = lens.reach(at) * 0.8;
    let points: Vec<Vec3> = match tool {
        Tool::Move => vec![at, at + axis * reach],
        Tool::Turn => {
            let side = axis.any_orthonormal_vector();
            let other = axis.cross(side);
            let point = |i: u8| {
                let (s, c) = (f32::from(i) / f32::from(ROUND) * TAU).sin_cos();
                at + (side * c + other * s) * reach * 0.75
            };
            (0..=ROUND).map(point).collect()
        }
    };
    points.into_iter().map(|p| lens.at(p)).collect()
}

fn distance(a: Point, b: Point) -> f32 {
    (a.x - b.x).hypot(a.y - b.y)
}

impl Grips {
    fn lens(&self, r: Rect) -> Lens {
        self.work.preview.get_untracked().lens(r)
    }

    /// The control that has handles, and where it is.
    fn own(&self) -> Option<(Control, Spot)> {
        let control = self.work.control()?;
        let spot = self.work.place(&control)?;
        Some((control, spot))
    }

    /// Everything that can be chosen, with its place in the window. What is held comes first.
    fn all(&self, lens: Lens) -> Vec<(Control, Point)> {
        let motions = self.work.motions.get();
        let Some(motions) = motions else {
            return Vec::new();
        };
        let handles = HANDLES.iter().map(|name| Control::Handle((*name).into()));
        let joints = motions.joints.iter().filter(|j| !j.name.is_empty());
        let joints = joints.map(|j| Control::Joint(j.name.clone()));
        let place = |c: Control| {
            let at = lens.at(self.work.place(&c)?.translation)?;
            Some((c, at))
        };
        handles.chain(joints).filter_map(place).collect()
    }

    fn under(&self, lens: Lens, p: Point) -> Option<Over> {
        if let Some((control, spot)) = self.own() {
            let tool = self.work.tool.get();
            let at = spot.translation;
            if tool == Tool::Move && lens.at(at).is_some_and(|m| distance(m, p) < NEAR) {
                return Some(Over::Free);
            }
            let all = axes(&control, tool, spot).into_iter().enumerate();
            let all = all.filter_map(|(i, axis)| {
                let line = handle(lens, tool, at, axis)?;
                Some((far(&line, p), i))
            });
            let near = all.min_by(|a, b| a.0.total_cmp(&b.0));
            if let Some((_, i)) = near.filter(|(far, _)| *far < NEAR) {
                return Some(Over::Axis(i));
            }
        }
        let near = self.all(lens).into_iter().map(|(control, at)| {
            // A hand that can be held wins over its joint.
            let more = if matches!(control, Control::Handle(_)) {
                4.0
            } else {
                0.0
            };
            (distance(at, p) - more, control)
        });
        let near = near.min_by(|a, b| a.0.total_cmp(&b.0));
        near.filter(|(far, _)| *far < NEAR)
            .map(|(_, control)| Over::Control(control))
    }

    fn take(&self, lens: Lens, over: Over, p: Point) -> Option<Pull> {
        let (control, spot) = self.own()?;
        let at = spot.translation;
        let tool = self.work.tool.get();
        let axes = axes(&control, tool, spot);
        let middle = lens.at(at)?;
        // How far something goes in the picture along a direction, turned round.
        let small = lens.reach(at) / LONG;
        let along = |way: Vec3| {
            let seen = lens.at(at + way * small * 20.0)? - middle;
            let long = (seen.x * seen.x + seen.y * seen.y).max(20.0);
            Some((way, seen * (small * 20.0 / long)))
        };
        let none = (Vec3::ZERO, Vec2::new(0.0, 0.0));
        let (by, axis) = match &over {
            Over::Axis(i) => ([along(axes[*i]).unwrap_or(none), none], *i),
            _ => {
                let [right, up, _] = lens.eye.axes();
                ([along(right)?, along(up)?], 0)
            }
        };
        let is_near = (at - lens.eye.position()).dot(axes[axis]) < 0.0;
        Some(Pull {
            start: self.work.now(&control),
            axis: ALONG[axis],
            ring: (middle, if is_near { -1.0 } else { 1.0 }, 0.0),
            control,
            over,
            from: p,
            last: p,
            by,
        })
    }

    fn pull(&mut self, p: Point, in_steps: bool) {
        let work = self.work;
        let Some(pull) = &mut self.pull else {
            return;
        };
        if work.tool.get_untracked() == Tool::Turn {
            let (middle, way, gone) = &mut pull.ring;
            let angle = |q: Point| (q.y - middle.y).atan2(q.x - middle.x);
            let by = angle(p) - angle(pull.last);
            // The short way round.
            *gone += (by + TAU / 2.0).rem_euclid(TAU) - TAU / 2.0;
            pull.last = p;
            let step = 15.0_f32.to_radians();
            let mut angle = *gone * *way;
            if in_steps {
                angle = (angle / step).round() * step;
            }
            let by = Quat::from_axis_angle(pull.axis, angle);
            let turn = match pull.control {
                Control::Joint(_) => pull.start.0 * by,
                _ => by * pull.start.0,
            };
            work.put(&pull.control, Some(turn), None);
        } else {
            let gone = p - pull.from;
            let along = |(way, by): (Vec3, Vec2)| way * (gone.x * by.x + gone.y * by.y);
            let place = pull.start.1 + along(pull.by[0]) + along(pull.by[1]);
            work.put(&pull.control, None, Some(place));
        }
    }
}

fn dot(cx: &mut PaintCx<'_>, at: Point, half: f32, ink: Color) {
    let ball = Rect::from_xywh(at.x - half, at.y - half, half * 2.0, half * 2.0);
    cx.list().fill_rounded_rect(ball, half, ink);
}

impl Widget for Grips {
    fn measure(&mut self, _: &mut MeasureCx<'_>) -> SizeHint {
        SizeHint::new(Extent::expanding(0.0, 0.0), Extent::expanding(0.0, 0.0))
    }

    fn paint(&mut self, cx: &mut PaintCx<'_>) {
        let r = cx.rect();
        if r.is_empty() || self.work.plays.get() {
            return;
        }
        let lens = self.work.preview.get().lens(r);
        let Some(motions) = self.work.motions.get() else {
            return;
        };
        cx.list().push_clip(r);
        let spots = self.work.spots.get();
        let at: Vec<Option<Point>> = spots.iter().map(|s| lens.at(s.translation)).collect();
        for (i, joint) in motions.joints.iter().enumerate() {
            let above = joint.parent.and_then(|p| *at.get(p)?);
            if let (Some(from), Some(Some(to))) = (above, at.get(i)) {
                let ink = Color::WHITE.with_alpha(0.3);
                cx.list().line(from, *to, 1.0, ink);
            }
        }
        let own = self.work.control();
        let keyed = self.work.open.with(|d| super::edit::controls(&d.0));
        for (control, at) in self.all(lens).iter().rev() {
            let is_over = matches!(&self.over, Some(Over::Control(c)) if c == control);
            let ink = if own.as_ref() == Some(control) || is_over {
                Color::WHITE
            } else {
                control.look().1
            };
            let has_keys = keyed.contains(control);
            if matches!(control, Control::Handle(_)) {
                let ring = Rect::from_xywh(at.x - 8.0, at.y - 8.0, 16.0, 16.0);
                if has_keys {
                    cx.list().fill_rounded_rect(ring, 8.0, ink.with_alpha(0.3));
                }
                cx.list()
                    .stroke_rounded_rect(ring, 8.0, Border::new(2.0, ink));
            } else {
                let ink = if has_keys || ink == Color::WHITE {
                    ink
                } else {
                    kit::TITLE.with_alpha(0.75)
                };
                dot(cx, *at, if is_over { 4.5 } else { 3.0 }, ink);
            }
        }
        if let Some((control, spot)) = self.own() {
            let tool = self.work.tool.get();
            let held = self.pull.as_ref().map(|p| &p.over).or(self.over.as_ref());
            let axes = axes(&control, tool, spot);
            for (i, color) in kit::AXES.into_iter().enumerate() {
                let Some(line) = handle(lens, tool, spot.translation, axes[i]) else {
                    continue;
                };
                let is_held = held == Some(&Over::Axis(i));
                let ink = if is_held { Color::WHITE } else { color };
                cx.list().polyline(&line, 2.5, ink);
                if tool == Tool::Move {
                    dot(cx, line[1], 5.0, ink);
                }
            }
            if let Some(at) = lens.at(spot.translation).filter(|_| tool == Tool::Move) {
                let is_held = held == Some(&Over::Free);
                let ink = if is_held { Color::WHITE } else { kit::TITLE };
                let square = Rect::from_xywh(at.x - 5.0, at.y - 5.0, 10.0, 10.0);
                cx.list().fill_rounded_rect(square, 2.0, kit::CARD);
                cx.list()
                    .stroke_rounded_rect(square, 2.0, Border::new(1.5, ink));
            }
        }
        cx.list().pop_clip();
    }

    fn event(&mut self, cx: &mut EventCx<'_>, event: &Event) -> Propagation {
        let r = cx.rect();
        match event {
            Event::PointerDown {
                position,
                button: PointerButton::Primary,
                ..
            } => {
                cx.request_focus();
                let lens = self.lens(r);
                match untrack(|| self.under(lens, *position)) {
                    Some(Over::Control(control)) => self.work.choose(&control),
                    Some(over) => {
                        self.pull = untrack(|| self.take(lens, over, *position));
                        self.work.open.hold(self.pull.is_some());
                    }
                    None => return Propagation::Continue,
                }
                cx.request_paint();
            }
            Event::PointerMove { position } => {
                if self.pull.is_some() {
                    let in_steps = cx.modifiers().command() || cx.modifiers().ctrl;
                    self.pull(*position, in_steps);
                    cx.set_cursor(CursorIcon::Grabbing);
                    return Propagation::Stop;
                }
                let over = untrack(|| self.under(self.lens(r), *position));
                if over.is_some() {
                    cx.set_cursor(CursorIcon::Grab);
                }
                if over != self.over {
                    self.over = over;
                    cx.request_paint();
                }
            }
            Event::PointerLeave => {
                self.over = None;
                cx.request_paint();
            }
            Event::PointerUp { .. } | Event::WindowFocusLost => {
                if self.pull.take().is_none() {
                    return Propagation::Continue;
                }
                self.work.open.hold(false);
                cx.request_paint();
            }
            Event::Key(k) if k.pressed && !k.modifiers.command() => {
                let tool = match &k.key {
                    Key::Character(c) if c.eq_ignore_ascii_case("w") => Tool::Move,
                    Key::Character(c) if c.eq_ignore_ascii_case("e") => Tool::Turn,
                    _ => return Propagation::Continue,
                };
                self.work.tool.set_if_changed(tool);
            }
            _ => return Propagation::Continue,
        }
        Propagation::Stop
    }

    /// Everywhere else one takes hold of the picture below, and goes around the character.
    fn hit_test(&self, at: Point, r: Rect) -> bool {
        r.contains(at)
            && !self.work.plays.get_untracked()
            && (self.pull.is_some() || untrack(|| self.under(self.lens(r), at)).is_some())
    }

    fn accepts_focus(&self) -> bool {
        true
    }

    fn role(&self) -> Role {
        Role::Group
    }

    fn label(&self) -> Option<String> {
        Some("Joints".into())
    }

    fn access_items(&self, r: Rect, _: &ae_editor::astra::style::Styles) -> Vec<AccessItem> {
        let all = untrack(|| self.all(self.lens(r)));
        let handles = all.into_iter();
        let handles = handles.filter(|(c, at)| matches!(c, Control::Handle(_)) && r.contains(*at));
        let item = |(control, at): (Control, Point)| AccessItem {
            role: Role::ListItem,
            label: format!("Take {}", control.name()),
            rect: Rect::from_xywh(at.x - NEAR, at.y - NEAR, NEAR * 2.0, NEAR * 2.0),
            state: AccessState::default(),
            ..Default::default()
        };
        handles.map(item).collect()
    }
}

/// How deep a joint is below the first one, for the list.
pub fn depth(motions: &ae_gem_animation::Motions, control: &Control) -> usize {
    let mut above = joint(motions, control).and_then(|j| motions.joints[j].parent);
    let mut deep = 0;
    while let Some(joint) = above {
        deep += 1;
        above = motions.joints[joint].parent;
    }
    deep
}
