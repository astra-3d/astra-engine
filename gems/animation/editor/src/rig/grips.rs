//! What lies over the character: its joints, the hands and feet that can be held, and handles
//! that turn and move them.

use ae_editor::astra::layout::{Extent, SizeHint};
use ae_editor::astra::reactive::untrack;
use ae_editor::astra::render::Border;
use ae_editor::astra::ui::{
    AccessItem, AccessState, Element, Event, EventCx, MeasureCx, PaintCx, Propagation, Role, Widget,
};
use ae_editor::astra::{Color, CursorIcon, Key, Point, PointerButton, Rect};
use ae_editor::{Grip, Handles, Lens, Pull, Pulled, kit};
use ae_gem_animation::{HANDLES, Spot};
use astra_engine_client::math::Quat;
use astra_engine_client::prelude::Vec3;

use super::edit::Control;
use super::work::{Tool, Work, joint};

const NEAR: f32 = 8.0;
const ALONG: [Vec3; 3] = [Vec3::X, Vec3::Y, Vec3::Z];

pub fn grips(work: Work) -> Element {
    Element::new(Grips {
        work,
        over: None,
        pull: None,
    })
}

#[derive(Clone, Debug, PartialEq)]
enum Over {
    Handle(Grip),
    Control(Control),
}

/// A handle that is pulled.
struct Held {
    control: Control,
    pull: Pull,
    /// How it was at first.
    start: (Quat, Vec3),
}

struct Grips {
    work: Work,
    over: Option<Over>,
    pull: Option<Held>,
}

/// The axes of a control. Joints turn around their own, and the rest goes along the model.
fn axes(control: &Control, tool: Tool, spot: Spot) -> [Vec3; 3] {
    if matches!(control, Control::Joint(_)) && tool == Tool::Turn {
        ALONG.map(|a| spot.rotation * a)
    } else {
        ALONG
    }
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

    fn handles(&self) -> Option<(Control, Handles)> {
        let (control, spot) = self.own()?;
        let tool = self.work.tool.get();
        let handles = Handles {
            turns: tool == Tool::Turn,
            at: spot.translation,
            axes: axes(&control, tool, spot),
        };
        Some((control, handles))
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
        let own = self.handles();
        if let Some(grip) = own.and_then(|(_, handles)| handles.under(lens, p)) {
            return Some(Over::Handle(grip));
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

    fn take(&self, lens: Lens, grip: Grip, p: Point) -> Option<Held> {
        let (control, handles) = self.handles()?;
        Some(Held {
            start: self.work.now(&control),
            pull: handles.take(lens, grip, p)?,
            control,
        })
    }

    fn pull(&mut self, p: Point, in_steps: bool) {
        let work = self.work;
        let Some(held) = &mut self.pull else {
            return;
        };
        let pulled = held.pull.go(p, in_steps);
        if let Pulled::Moved(way) = pulled {
            work.put(&held.control, None, Some(held.start.1 + way));
        } else if let Some(by) = pulled.turn(ALONG) {
            let turn = match held.control {
                Control::Joint(_) => held.start.0 * by,
                _ => by * held.start.0,
            };
            work.put(&held.control, Some(turn), None);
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
        if let Some((_, handles)) = self.handles() {
            let over = match &self.over {
                Some(Over::Handle(grip)) => Some(*grip),
                _ => None,
            };
            handles.paint(cx, lens, self.pull.as_ref().map(|h| h.pull.grip).or(over));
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
                    Some(Over::Handle(grip)) => {
                        self.pull = untrack(|| self.take(lens, grip, *position));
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
