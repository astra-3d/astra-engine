//! What lies over the picture: the cameras and actors of the film, the ways that they go, and
//! handles that move and turn them.

use ae_editor::astra::layout::{Extent, SizeHint};
use ae_editor::astra::reactive::untrack;
use ae_editor::astra::render::Border;
use ae_editor::astra::ui::{
    AccessItem, AccessState, Element, Event, EventCx, MeasureCx, PaintCx, Propagation, Role, Widget,
};
use ae_editor::astra::{Color, CursorIcon, Key, NamedKey, Point, PointerButton, Rect};
use ae_editor::timeline::Act;
use ae_editor::{Grip, Handles, Lens, Pull, Pulled};
use ae_gem_film::ANGLE;
use astra_engine_client::prelude::Vec3;

use crate::edit::Track;
use crate::work::{Spot, Tool, Work};

const NEAR: f32 = 11.0;
const ALONG: [Vec3; 3] = [Vec3::X, Vec3::Y, Vec3::Z];
/// Pieces of a way for each second, and at most.
const PIECES: f32 = 8.0;
const MOST: usize = 400;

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
    Thing(Track),
}

/// A handle that is pulled.
struct Held {
    track: Track,
    pull: Pull,
    start: Spot,
}

struct Grips {
    work: Work,
    over: Option<Over>,
    pull: Option<Held>,
}

impl Grips {
    fn lens(&self, r: Rect) -> Lens {
        self.work.preview.get().lens(r)
    }

    /// Nothing lies over the film as it will be.
    fn is_hidden(&self) -> bool {
        self.work.plays.get() || self.work.preview.get().is_through()
    }

    /// The camera or the actor of the line that is chosen.
    fn own(&self) -> Option<Track> {
        let track = self.work.track()?;
        match track {
            Track::Camera(_) => Some(track),
            _ => track.actor().map(Track::Place),
        }
    }

    fn handles(&self) -> Option<(Track, Spot, Handles)> {
        let track = self.own()?;
        let spot = self.work.spot(&track)?;
        // Whoever looks at somebody is turned by that.
        let is_held = match track {
            Track::Camera(i) => self
                .work
                .open
                .with(|d| d.0.cameras.get(i).is_some_and(|c| c.looks_at.is_some())),
            _ => false,
        };
        let turns = self.work.tool.get() == Tool::Turn && !is_held;
        let axes = if turns {
            ALONG.map(|a| spot.turn * a)
        } else {
            ALONG
        };
        let at = spot.at;
        Some((track, spot, Handles { turns, at, axes }))
    }

    /// All cameras and actors, with where they are in the window.
    fn all(&self, lens: Lens) -> Vec<(Track, Spot, Point)> {
        let (cameras, actors) = self
            .work
            .open
            .with(|d| (d.0.cameras.len(), d.0.actors.len()));
        let cameras = (0..cameras).map(Track::Camera);
        let all = cameras.chain((0..actors).map(Track::Place));
        let place = |track: Track| {
            let spot = self.work.spot(&track)?;
            Some((track, spot, lens.at(spot.at)?))
        };
        all.filter_map(place).collect()
    }

    fn under(&self, lens: Lens, p: Point) -> Option<Over> {
        if self.is_hidden() {
            return None;
        }
        let own = self.handles();
        let grip = own.and_then(|(.., handles)| handles.under(lens, p));
        if let Some(grip) = grip {
            return Some(Over::Handle(grip));
        }
        let near = self.all(lens).into_iter();
        let near = near.map(|(track, _, at)| ((at.x - p.x).hypot(at.y - p.y), track));
        let near = near.min_by(|a, b| a.0.total_cmp(&b.0));
        near.filter(|(far, _)| *far < NEAR)
            .map(|(_, track)| Over::Thing(track))
    }

    fn take(&self, lens: Lens, grip: Grip, p: Point) -> Option<Held> {
        let (track, start, handles) = self.handles()?;
        let pull = handles.take(lens, grip, p)?;
        Some(Held { track, pull, start })
    }

    fn pull(&mut self, p: Point, in_steps: bool) {
        let Some(held) = &mut self.pull else {
            return;
        };
        let start = held.start;
        let pulled = held.pull.go(p, in_steps);
        if let Pulled::Moved(way) = pulled {
            self.work.put(&held.track, Some(start.at + way), None, None);
        } else if let Some(by) = pulled.turn(ALONG) {
            self.work
                .put(&held.track, None, Some(start.turn * by), None);
        }
    }

    /// The way of a camera or an actor through the whole film, and its keys.
    fn way(&self, track: &Track) -> Option<(Vec<Vec3>, Vec<Vec3>)> {
        let film = self.work.open.get();
        let (keys, follows) = match track {
            Track::Camera(i) => {
                let camera = film.0.cameras.get(*i)?;
                (&camera.place, camera.follows.is_some())
            }
            Track::Place(i) => (&film.0.actors.get(*i)?.place, false),
            _ => return None,
        };
        let (first, last) = (keys.first()?, keys.last()?);
        // Of one that goes with somebody the way is only true for now.
        let beside = if follows {
            let time = self.work.sheet.time.get();
            let own = ae_gem_animation::at(keys, time, None)?;
            self.work.spot(track)?.at - own
        } else {
            Vec3::ZERO
        };
        let long = last.at - first.at;
        let count = ((long * PIECES) as usize).clamp(1, MOST);
        let at = |i: usize| {
            let time = first.at + long * i as f32 / count as f32;
            ae_gem_animation::at(keys, time, None).map(|p| p + beside)
        };
        let line = (0..=count).filter_map(at).collect();
        Some((line, keys.iter().map(|k| k.to + beside).collect()))
    }

    fn paint_camera(&self, cx: &mut PaintCx<'_>, lens: Lens, i: usize, spot: Spot, ink: Color) {
        let film = self.work.open.get();
        let time = self.work.sheet.time.get();
        let Some(camera) = film.0.cameras.get(i) else {
            return;
        };
        let angle = ae_gem_animation::at(&camera.angle, time, None).unwrap_or(ANGLE);
        // As large in the window wherever it is.
        let far = lens.reach(spot.at).min(6.0) * 0.6;
        let high = (angle.to_radians() / 2.0).tan() * far;
        let wide = high * 16.0 / 9.0;
        let corner = |x: f32, y: f32| {
            let at = Vec3::new(wide * x, high * y, -far);
            lens.at(spot.at + spot.turn * at)
        };
        let corners = [(-1.0, -1.0), (1.0, -1.0), (1.0, 1.0), (-1.0, 1.0)];
        let corners = corners.map(|(x, y)| corner(x, y));
        let Some(eye) = lens.at(spot.at) else { return };
        for (i, from) in corners.iter().enumerate() {
            let (Some(from), Some(to)) = (from, corners[(i + 1) % 4]) else {
                continue;
            };
            cx.list().line(eye, *from, 1.2, ink);
            cx.list().line(*from, to, 1.2, ink);
        }
        // What is up in its picture.
        if let (Some(a), Some(b), Some(c)) = (corner(-0.3, 1.1), corner(0.3, 1.1), corner(0.0, 1.5))
        {
            cx.list().polyline(&[a, c, b], 1.2, ink);
        }
    }
}

impl Widget for Grips {
    fn measure(&mut self, _: &mut MeasureCx<'_>) -> SizeHint {
        SizeHint::new(Extent::expanding(0.0, 0.0), Extent::expanding(0.0, 0.0))
    }

    fn paint(&mut self, cx: &mut PaintCx<'_>) {
        let r = cx.rect();
        // It follows what the preview does.
        let _ = self.work.preview.get().round();
        if r.is_empty() || self.is_hidden() {
            return;
        }
        let lens = self.lens(r);
        cx.list().push_clip(r);
        let own = self.own();
        if let Some((line, keys)) = own.as_ref().and_then(|own| self.way(own)) {
            let ink = own.as_ref().map_or(Color::WHITE, |t| t.look().1);
            let line: Vec<Option<Point>> = line.into_iter().map(|p| lens.at(p)).collect();
            for pair in line.windows(2) {
                if let [Some(a), Some(b)] = pair {
                    cx.list().line(*a, *b, 1.5, ink.with_alpha(0.7));
                }
            }
            for at in keys.into_iter().filter_map(|k| lens.at(k)) {
                let ball = Rect::from_xywh(at.x - 3.0, at.y - 3.0, 6.0, 6.0);
                cx.list().fill_rounded_rect(ball, 3.0, ink);
            }
        }
        for (track, spot, at) in self.all(lens) {
            let is_over = matches!(&self.over, Some(Over::Thing(t)) if *t == track);
            let ink = if own.as_ref() == Some(&track) || is_over {
                Color::WHITE
            } else {
                track.look().1
            };
            if let Track::Camera(i) = track {
                self.paint_camera(cx, lens, i, spot, ink);
            }
            let ring = Rect::from_xywh(at.x - 5.0, at.y - 5.0, 10.0, 10.0);
            cx.list().fill_rounded_rect(ring, 5.0, ink.with_alpha(0.3));
            cx.list()
                .stroke_rounded_rect(ring, 5.0, Border::new(1.5, ink));
        }
        if let Some((.., handles)) = self.handles() {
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
                let lens = untrack(|| self.lens(r));
                match untrack(|| self.under(lens, *position)) {
                    Some(Over::Thing(track)) => self.work.choose(&track),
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
                    untrack(|| self.pull(*position, in_steps));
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
                let is =
                    |key: &str| matches!(&k.key, Key::Character(c) if c.eq_ignore_ascii_case(key));
                if is("w") {
                    self.work.tool.set_if_changed(Tool::Move);
                } else if is("e") {
                    self.work.tool.set_if_changed(Tool::Turn);
                } else if is(" ") || k.key.is(NamedKey::Space) {
                    self.work.act(Act::Play);
                } else {
                    return Propagation::Continue;
                }
            }
            _ => return Propagation::Continue,
        }
        Propagation::Stop
    }

    /// Everywhere else one takes hold of the picture below, and goes around in the scene.
    fn hit_test(&self, at: Point, r: Rect) -> bool {
        r.contains(at)
            && (self.pull.is_some() || untrack(|| self.under(self.lens(r), at)).is_some())
    }

    fn accepts_focus(&self) -> bool {
        true
    }

    fn role(&self) -> Role {
        Role::Group
    }

    fn label(&self) -> Option<String> {
        Some("Cameras and actors".into())
    }

    fn access_items(&self, r: Rect, _: &ae_editor::astra::style::Styles) -> Vec<AccessItem> {
        untrack(|| {
            if self.is_hidden() {
                return Vec::new();
            }
            let all = self.all(self.lens(r)).into_iter();
            let all = all.filter(|(.., at)| r.contains(*at));
            let film = self.work.open.get();
            let item = |(track, _, at): (Track, Spot, Point)| AccessItem {
                role: Role::ListItem,
                label: format!("Take {}", track.title(&film.0)),
                rect: Rect::from_xywh(at.x - NEAR, at.y - NEAR, NEAR * 2.0, NEAR * 2.0),
                state: AccessState::default(),
                ..Default::default()
            };
            all.map(item).collect()
        })
    }
}
