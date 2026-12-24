//! What the player does with the interface.

use astra_core::{Point, Rect};
use astra_engine_client::prelude::*;
use astra_engine_client::scene::{self, Value};
use astra_engine_client::script::{Signal, Signals};

use crate::field;
use crate::layout::Laid;
use crate::parts::{SLIDER, SWITCH, Scrolled, Slider, Switch};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum What {
    /// Only stops clicks.
    Panel,
    Button,
    Slider,
    Switch,
    Field,
    /// What shows how far a panel is scrolled.
    Thumb,
}

impl What {
    /// Whether the keys can choose it.
    fn has_keys(self) -> bool {
        !matches!(self, Self::Panel | Self::Thumb)
    }
}

/// Something that the pointer can be on.
#[derive(Clone, Copy, Debug)]
pub(crate) struct Hit {
    pub entity: Entity,
    /// In points.
    pub area: Rect,
    pub what: What,
    /// The part of the screen in which it is seen, if it is in something that scrolls.
    pub view: Option<Rect>,
    pub scroller: Option<Entity>,
}

/// A panel that scrolls.
#[derive(Clone, Copy, Debug)]
pub(crate) struct Scroller {
    pub entity: Entity,
    /// What is seen of it.
    pub view: Rect,
    pub axis: usize,
    /// How much of it does not fit.
    pub rest: f32,
    /// Where its thumb is at the beginning, and how far it can go.
    pub start: f32,
    pub way: f32,
}

/// How far one line of the wheel goes, in points.
const LINE: f32 = 60.0;

/// Where the player is with the pointer or the keys.
#[derive(Resource, Default)]
pub(crate) struct Touched {
    /// Of the last picture, as that is what the player has seen. What is in front comes last.
    pub hits: Vec<Hit>,
    /// Under the pointer.
    pub near: Option<Entity>,
    /// Pressed, and not let go yet.
    pub held: Option<(Entity, What)>,
    /// Chosen with the keys.
    pub focus: Option<Entity>,
    /// The focus to which was scrolled last.
    shown: Option<Entity>,
    /// Those that scroll, the inner ones before what is around them.
    pub scrollers: Vec<Scroller>,
    /// Where the pointer has taken hold of a thumb.
    grab: f32,
}

impl Touched {
    /// The nearest one in a direction. What is to the side counts as further away.
    pub fn nearest(&self, now: Hit, [x, y]: [f32; 2]) -> Option<Entity> {
        let from = now.area.center();
        let far = |h: &Hit| {
            let to = h.area.center();
            let way = [to.x - from.x, to.y - from.y];
            let ahead = way[0] * x + way[1] * y;
            let aside = (way[0] * y).abs() + (way[1] * x).abs();
            (ahead > 1.0).then_some(ahead + 3.0 * aside)
        };
        let others = self.hits.iter().filter(|h| h.what.has_keys());
        let found = others.filter_map(|h| Some((far(h)?, h.entity)));
        let found = found.min_by(|a, b| a.0.total_cmp(&b.0));
        found.map(|(_, entity)| entity)
    }

    /// The next one in the order of the scene, or the one before.
    pub fn along(&self, now: Entity, is_back: bool) -> Option<Entity> {
        let all = || self.hits.iter().filter(|h| h.what.has_keys());
        let at = all().position(|h| h.entity == now)?;
        let count = all().count();
        let next = if is_back { at + count - 1 } else { at + 1 };
        all().nth(next % count).map(|h| h.entity)
    }
}

enum Act {
    Click(Entity),
    Flip(Entity),
    Slide(Entity, f32),
}

pub(crate) fn touch(world: &mut World) {
    if !world.resource::<Signals>().0.is_empty() {
        world.resource_mut::<Signals>().0.clear();
    }
    world.resource_scope(|world, mut touched: Mut<Touched>| {
        let touched = &mut *touched;
        if touched.hits.is_empty() && touched.held.is_none() {
            if world.resource::<Input>().is_covered() {
                world.resource_mut::<Input>().set_covered(false);
            }
            (touched.near, touched.focus, touched.shown) = (None, None, None);
            let written = field::write(world, touched);
            world.resource_mut::<Signals>().0.extend(written);
            return;
        }
        for act in listen(world, touched) {
            let signal = match act {
                Act::Click(entity) => (entity, Signal::Clicked),
                Act::Flip(entity) => {
                    let Some(switch) = world.get::<Switch>(entity) else {
                        continue;
                    };
                    let is_on = !switch.is_on;
                    set_switch(world, entity, is_on);
                    (entity, Signal::Changed(f32::from(u8::from(is_on))))
                }
                Act::Slide(entity, value) => {
                    if !set_slider(world, entity, value) {
                        continue;
                    }
                    let now = world.get::<Slider>(entity).map_or(value, |s| s.value);
                    (entity, Signal::Changed(now))
                }
            };
            world.resource_mut::<Signals>().0.push(signal);
        }
        let written = field::write(world, touched);
        world.resource_mut::<Signals>().0.extend(written);
        scroll(world, touched);
    });
}

fn listen(world: &mut World, touched: &mut Touched) -> Vec<Act> {
    let scale = world.resource::<Laid>().scale.max(1e-6);
    let input = world.resource::<Input>();
    let mut acts = Vec::new();
    // A locked pointer is not seen, so it does not touch anything.
    let pointer = input.pointer().filter(|_| !input.is_pointer_locked());
    let pointer = pointer.map(|[x, y]| Point::new(x / scale, y / scale));
    let under = |p: Point| {
        touched
            .hits
            .iter()
            .rev()
            .find(|h| h.area.contains(p) && h.view.is_none_or(|v| v.contains(p)))
            .copied()
    };
    let hit = pointer.and_then(under);
    let useful = hit.filter(|h| h.what != What::Panel);
    touched.near = useful.map(|h| h.entity);
    let mut is_covered = hit.is_some() || touched.held.is_some();
    if input.button_just_pressed(MouseButton::Left) {
        touched.held = useful.map(|h| (h.entity, h.what));
        let field = useful.filter(|h| h.what == What::Field);
        touched.focus = field.map(|h| h.entity);
        // What the pointer is on is seen already.
        touched.shown = touched.focus;
    }
    if let (Some((entity, What::Slider)), Some(p)) = (touched.held, pointer)
        && let Some(hit) = touched.hits.iter().find(|h| h.entity == entity)
        && let Some(slider) = world.get::<Slider>(entity)
    {
        let knob = hit.area.height().min(hit.area.width()) / 2.0;
        let part = (p.x - hit.area.x() - knob) / (hit.area.width() - 2.0 * knob).max(1e-6);
        let [least, most] = slider.range;
        acts.push(Act::Slide(
            entity,
            least + (most - least) * part.clamp(0.0, 1.0),
        ));
    }
    if !input.button(MouseButton::Left)
        && let Some((entity, what)) = touched.held.take()
        && touched.near == Some(entity)
    {
        match what {
            What::Button => acts.push(Act::Click(entity)),
            What::Switch => acts.push(Act::Flip(entity)),
            _ => {}
        }
    }
    let focused = touched.focus.and_then(|entity| {
        let is_it = |h: &&Hit| h.entity == entity && h.what.has_keys();
        touched.hits.iter().find(is_it).copied()
    });
    touched.focus = focused.map(|h| h.entity);
    if let Some(hit) = focused {
        keys(world, touched, hit, &mut acts);
        is_covered |= touched.near.is_some();
    }
    let mut input = world.resource_mut::<Input>();
    if input.is_covered() != is_covered {
        input.set_covered(is_covered);
    }
    acts
}

/// The arrow keys and the gamepad, once something has the focus.
fn keys(world: &World, touched: &mut Touched, now: Hit, acts: &mut Vec<Act>) {
    use GamepadButton::{DPadDown, DPadLeft, DPadRight, DPadUp, South};
    use KeyCode::{ArrowDown, ArrowLeft, ArrowRight, ArrowUp, Enter, Space};
    let input = world.resource::<Input>();
    let pressed = |keys: &[KeyCode], button| {
        keys.iter().any(|k| input.key_just_pressed(*k))
            || input.gamepads().any(|p| p.button_just_pressed(button))
    };
    if pressed(&[Enter, Space], South) {
        match now.what {
            What::Button => acts.push(Act::Click(now.entity)),
            What::Switch => acts.push(Act::Flip(now.entity)),
            _ => {}
        }
        return;
    }
    let sides = [
        (ArrowLeft, DPadLeft, [-1.0, 0.0]),
        (ArrowRight, DPadRight, [1.0, 0.0]),
        (ArrowUp, DPadUp, [0.0, -1.0]),
        (ArrowDown, DPadDown, [0.0, 1.0]),
    ];
    for (key, button, [x, y]) in sides {
        if !pressed(&[key], button) {
            continue;
        }
        if x != 0.0
            && let Some(slider) = world.get::<Slider>(now.entity)
        {
            let [least, most] = slider.range;
            let step = if slider.step > 0.0 {
                slider.step
            } else {
                (most - least) / 20.0
            };
            acts.push(Act::Slide(now.entity, slider.value + step * x));
            continue;
        }
        if let Some(entity) = touched.nearest(now, [x, y]) {
            touched.focus = Some(entity);
        }
    }
}

/// The wheel, the thumb beside a list, and the way to what the keys have chosen.
fn scroll(world: &mut World, touched: &mut Touched) {
    let scale = world.resource::<Laid>().scale.max(1e-6);
    let input = world.resource::<Input>();
    let [x, y] = input.scroll();
    let is_new = input.button_just_pressed(MouseButton::Left);
    let pointer = input.pointer();
    let pointer = pointer.map(|[x, y]| Point::new(x / scale, y / scale));
    if (x != 0.0 || y != 0.0) && input.is_covered() {
        // The camera of the game does not move too.
        world.resource_mut::<Input>().add_scroll([-x, -y]);
        let by = |s: &Scroller| if s.axis == 0 && x != 0.0 { x } else { y };
        let mut under = touched.scrollers.iter();
        let is_it = |s: &&Scroller| {
            let now = world.get::<Scrolled>(s.entity).map_or(0.0, |s| s.goal);
            let can = if by(s) > 0.0 { now > 0.0 } else { now < s.rest };
            can && pointer.is_some_and(|p| s.view.contains(p))
        };
        if let Some(scroller) = under.find(is_it)
            && let Some(mut own) = world.get_mut::<Scrolled>(scroller.entity)
        {
            own.goal = (own.goal - by(scroller) * LINE).clamp(0.0, scroller.rest);
        }
    }
    if let (Some((entity, What::Thumb)), Some(p)) = (touched.held, pointer)
        && let Some(scroller) = touched.scrollers.iter().find(|s| s.entity == entity)
        && let Some(mut own) = world.get_mut::<Scrolled>(entity)
    {
        let at = [p.x, p.y][scroller.axis] - scroller.start;
        if is_new {
            touched.grab = at - own.by / scroller.rest.max(1e-6) * scroller.way;
        }
        let part = (at - touched.grab) / scroller.way.max(1e-6);
        own.goal = part.clamp(0.0, 1.0) * scroller.rest;
        own.by = own.goal;
    }
    if touched.focus == touched.shown {
        return;
    }
    touched.shown = touched.focus;
    let Some(hit) = touched
        .hits
        .iter()
        .find(|h| Some(h.entity) == touched.focus)
    else {
        // Not in a picture yet, as when a menu has just opened.
        touched.shown = None;
        return;
    };
    let scroller = touched
        .scrollers
        .iter()
        .find(|s| Some(s.entity) == hit.scroller);
    if let Some(scroller) = scroller
        && let Some(mut own) = world.get_mut::<Scrolled>(scroller.entity)
    {
        const EDGE: f32 = 24.0;
        let side = |r: Rect| match scroller.axis {
            0 => (r.min.x, r.max.x),
            _ => (r.min.y, r.max.y),
        };
        let ((from, to), (first, last)) = (side(hit.area), side(scroller.view));
        // The picture shows where it is now, and it may be on its way already.
        let goal = if from - EDGE < first {
            own.by + from - EDGE - first
        } else if to + EDGE > last {
            own.by + to + EDGE - last
        } else {
            return;
        };
        own.goal = goal.clamp(0.0, scroller.rest);
    }
}

/// Moves a slider to a value, or to the next one that it can have. False if it is there.
pub(crate) fn set_slider(world: &mut World, entity: Entity, value: f32) -> bool {
    let Some(slider) = world.get::<Slider>(entity) else {
        return false;
    };
    let [least, most] = slider.range;
    let value = if slider.step > 0.0 {
        least + ((value - least) / slider.step).round() * slider.step
    } else {
        value
    };
    let value = value.max(least).min(most.max(least));
    if !value.is_finite() || slider.value == value {
        return false;
    }
    // What the scene has set stays in step, if it comes from one.
    if !scene::set(world, entity, SLIDER, "value", Value::Number(value))
        && let Some(mut slider) = world.get_mut::<Slider>(entity)
    {
        slider.value = value;
    }
    true
}

pub(crate) fn set_switch(world: &mut World, entity: Entity, is_on: bool) {
    if !scene::set(world, entity, SWITCH, "on", Value::Switch(is_on))
        && let Some(mut switch) = world.get_mut::<Switch>(entity)
    {
        switch.is_on = is_on;
    }
}
